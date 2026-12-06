use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, Weak, mpsc};
use std::time::{Duration, Instant};

use notify_debouncer_full::notify::{
    self, PathOp, RecommendedWatcher, RecursiveMode, WatchPathConfig, WatcherKind,
    event::{CreateKind, DataChange, EventKind, EventKindMask, ModifyKind, RemoveKind, RenameMode},
};
use notify_debouncer_full::{DebounceEventResult, Debouncer, NoCache, new_debouncer_opt};
use serde::Serialize;
use tokio::sync::broadcast;

use crate::tree;
use crate::workspace::OWN_DIR;

pub const EVENT_CAPACITY: usize = 256;

/// A batch with more events than this, for example after a `git checkout`,
/// is sent as one `resync`.
const BURST_THRESHOLD: usize = 100;

const DEBOUNCE: Duration = Duration::from_millis(200);

// The cache of file ids that macOS would get pairs renames, but it walks
// the root on each rescan, through symlinks and ignored folders.
type Debounced = Debouncer<RecommendedWatcher, NoCache>;

/// Watches the workspace until it is dropped.
pub struct Watcher {
    _debouncer: Arc<Mutex<Debounced>>,
    started: Mutex<mpsc::Receiver<()>>,
}

impl Watcher {
    /// Blocks until the folders of the workspace are watched.
    pub fn wait_started(&self) {
        // The sender is dropped then.
        let started = self.started.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = started.recv();
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Changed { path: String },
    Created { path: String },
    Removed { path: String },
    Renamed { from: String, to: String },
    Resync,
}

/// Sends the events under `root` on `sender` until the watcher is dropped.
pub fn start(root: &Path, sender: broadcast::Sender<Event>) -> notify::Result<Watcher> {
    let (batches, received) = mpsc::sync_channel(16);
    let handler = move |batch| {
        let _ = batches.send(batch);
    };
    let mut debouncer = new_debouncer_opt::<_, RecommendedWatcher, _>(config(), handler, NoCache)?;
    if watches_whole_trees() {
        debouncer.watch(root, RecursiveMode::Recursive)?;
    }
    let folders = Folders {
        root: root.to_owned(),
        watched: HashSet::new(),
        resync: false,
    };
    let debouncer = Arc::new(Mutex::new(debouncer));
    let weak = Arc::downgrade(&debouncer);
    let (done, started) = mpsc::channel();
    // Walking the workspace blocks: not on a thread of tokio.
    std::thread::spawn(move || forward(&received, &weak, folders, &sender, done));
    Ok(Watcher {
        _debouncer: debouncer,
        started: Mutex::new(started),
    })
}

fn config() -> notify_debouncer_full::Config {
    let notify = notify::Config::default()
        // A symlinked folder can point out of the workspace: its events
        // would leak outside names, and a link to `/` would watch the whole
        // disk.
        .with_follow_symlinks(false)
        // No access events: mdame's own walk opens each folder that the
        // tree shows, and a resync makes each tab walk it again.
        .with_event_kinds(EventKindMask::CORE);
    notify_debouncer_full::Config::default()
        .with_timeout(DEBOUNCE)
        .with_notify_config(notify)
}

/// FSEvents watches a whole tree at the cost of one folder. inotify costs
/// one watch per folder: there, mdame watches only the folders that the
/// tree shows.
fn watches_whole_trees() -> bool {
    Debounced::kind() == WatcherKind::Fsevent
}

/// Sends the events of each batch, after a new walk if the batch may have
/// changed the folders that the tree shows.
fn forward(
    received: &mpsc::Receiver<DebounceEventResult>,
    debouncer: &Weak<Mutex<Debounced>>,
    mut folders: Folders,
    sender: &broadcast::Sender<Event>,
    started: mpsc::Sender<()>,
) {
    // `None` once the watcher is dropped.
    let update = |folders: &mut Folders, batch: &[notify::Event]| {
        let debouncer = debouncer.upgrade()?;
        let mut debouncer = debouncer.lock().unwrap_or_else(PoisonError::into_inner);
        Some(folders.update(&mut debouncer, batch))
    };
    // Here, not in `start`: watching 15,000 folders one by one takes 0.8 s.
    if update(&mut folders, &[]).is_none() {
        return;
    }
    // A tab may have connected during the first walk, and missed changes.
    // Sent before `wait_started` returns, so that a receiver that
    // subscribes after it gets only later events.
    let _ = sender.send(Event::Resync);
    drop(started);
    let mut renamed = Vec::new();
    for first in received {
        // A walk of a large workspace is slow: one walk serves every batch
        // that waits.
        let batch: Vec<_> = std::iter::once(first)
            .chain(received.try_iter())
            .flat_map(unpack)
            .collect();
        let found = if batch.iter().any(|event| folders.changed_by(event)) {
            let Some(found) = update(&mut folders, &batch) else {
                return;
            };
            found
        } else {
            Some(Vec::new())
        };
        let mut events = match found {
            Some(found) => events(&folders, &batch, &found, watches_whole_trees()),
            None => vec![Event::Resync],
        };
        drop_echoes(&mut events, &mut renamed, Instant::now());
        for event in events {
            // An error only means that no tab is connected.
            let _ = sender.send(event);
        }
    }
}

fn unpack(batch: DebounceEventResult) -> Vec<notify::Event> {
    match batch {
        Ok(batch) => batch.into_iter().map(|event| event.event).collect(),
        Err(errors) => {
            for error in errors {
                tracing::warn!("watcher: {error}");
            }
            Vec::new()
        }
    }
}

/// How long a renamed path can still get the echo of its rename.
const ECHO: Duration = Duration::from_secs(1);

/// A watched folder reports its own move too, as a removal, a moment after
/// its parent reports the rename: maybe in the next batch. A removal of a
/// path renamed less than `ECHO` ago is that echo. `renamed` keeps the
/// paths renamed in the batches before.
fn drop_echoes(events: &mut Vec<Event>, renamed: &mut Vec<(String, Instant)>, now: Instant) {
    renamed.retain(|(_, at)| now.duration_since(*at) < ECHO);
    for event in events.iter() {
        if let Event::Renamed { from, .. } = event {
            renamed.push((from.clone(), now));
        }
    }
    events.retain(|event| {
        !matches!(event, Event::Removed { path } if renamed.iter().any(|(from, _)| from == path))
    });
}

/// The folders that the tree shows, as of the last walk.
struct Folders {
    root: PathBuf,
    watched: HashSet<PathBuf>,
    /// A walk refused the root: the next walk that accepts it cannot tell
    /// new folders from old ones, and the tabs get a resync.
    resync: bool,
}

impl Folders {
    /// Walks the workspace again after `batch`, and watches what it finds.
    /// Gives the entries of the folders that were not watched before: they
    /// may have been written before their folder's watch. `None` when the
    /// tabs need a resync instead.
    fn update(
        &mut self,
        debouncer: &mut Debounced,
        batch: &[notify::Event],
    ) -> Option<Vec<PathBuf>> {
        // Events were lost, and with them the removals that dropped
        // watches: every folder is watched again.
        let rescan = batch.iter().any(notify::Event::need_rescan);
        // notify drops the watches of a folder removed or moved away, and
        // of the folders below it, even if the path is back by now. FSEvents
        // never tells the side of a rename (`Any`): a folder swapped for
        // another one then counts as new, and its entries are sent.
        let gone: HashSet<&Path> = batch
            .iter()
            .filter(|event| {
                matches!(
                    event.kind,
                    EventKind::Remove(_)
                        | EventKind::Modify(ModifyKind::Name(
                            RenameMode::From | RenameMode::Both | RenameMode::Any
                        ))
                )
            })
            .filter_map(|event| event.paths.first().map(PathBuf::as_path))
            .collect();
        self.watched
            .retain(|folder| !folder.ancestors().any(|path| gone.contains(path)));
        // At the start, the resync after the first walk covers what was
        // written before the watches.
        let start = self.watched.is_empty();
        let before = self.watched.clone();
        let mut found = Vec::new();
        let mut refused = false;
        // A folder may have changed between the walk and its watch: a
        // second walk finds it. Not more, so that a stream of new folders
        // cannot hold the events back.
        for walk in 0..2 {
            let mut folders = HashSet::new();
            found.clear();
            let walked = tree::walk(&self.root, |entry| {
                let is_folder = entry.file_type().is_some_and(|kind| kind.is_dir());
                Some((entry.path().to_owned(), is_folder))
            })
            .unwrap_or_default();
            // The walk refused the root, maybe for a moment, such as for a
            // lack of file descriptors. The root gets a watch: the next
            // change of a folder or an ignore file there walks again. The
            // other watches stay, unless events were lost: a kept folder may
            // have moved out of the workspace, or become a link, by now, and
            // the next walk that accepts the root watches it again as new.
            // No watch stays if a link leads to the root by now.
            refused = walked.is_empty();
            let all = rescan && walk == 0;
            if refused && self.root.canonicalize().is_ok_and(|real| real == self.root) {
                if !all {
                    folders.extend(self.watched.iter().cloned());
                }
                folders.insert(self.root.clone());
            }
            for (path, is_folder) in walked {
                let parent = path.parent().filter(|parent| folders.contains(*parent));
                if !start && parent.is_some_and(|parent| !before.contains(parent)) {
                    found.push(path.clone());
                }
                if is_folder {
                    folders.insert(path);
                }
            }
            let added = !watches_whole_trees()
                && watch_folders(debouncer, &self.watched, &mut folders, all);
            self.watched = folders;
            if !added {
                break;
            }
        }
        if refused {
            self.resync = true;
            return Some(found);
        }
        (!std::mem::take(&mut self.resync)).then_some(found)
    }

    /// Whether `event` may change the folders that the tree shows: only a
    /// shown folder, a new folder or an ignore file can, and only in a
    /// shown folder. After a rescan, events were lost. A link to a folder
    /// is not one: the walk does not follow links.
    fn changed_by(&self, event: &notify::Event) -> bool {
        let is_ignore_file = |path: &Path| {
            path.file_name()
                .is_some_and(|name| name == ".gitignore" || name == ".ignore")
        };
        let changes = |path: &PathBuf| match event.kind {
            EventKind::Modify(ModifyKind::Metadata(_)) => false,
            EventKind::Modify(ModifyKind::Data(_)) => is_ignore_file(path),
            _ => is_ignore_file(path) || self.watched.contains(path) || is_folder(path),
        };
        event.need_rescan()
            || event
                .paths
                .iter()
                .any(|path| self.relative(path).is_some() && changes(path))
    }

    /// `None` for paths outside the folders that the tree shows, under
    /// `.mdame/`, or not UTF-8.
    fn relative(&self, path: &Path) -> Option<String> {
        if !path
            .parent()
            .is_some_and(|parent| self.watched.contains(parent))
        {
            return None;
        }
        let relative = path.strip_prefix(&self.root).ok()?;
        if relative.starts_with(OWN_DIR) {
            return None;
        }
        let relative = relative.to_str()?;
        (!relative.is_empty()).then(|| relative.to_owned())
    }
}

/// Watches the folders of `new` that `old` lacks, or all of them, and
/// leaves out of `new` those that are gone. Gives whether it watched any.
fn watch_folders(
    debouncer: &mut Debounced,
    old: &HashSet<PathBuf>,
    new: &mut HashSet<PathBuf>,
    all: bool,
) -> bool {
    // notify has dropped the watch of a folder deleted or moved away, and
    // each call waits for its thread, busy with the events of the removal.
    for hidden in old
        .difference(new)
        .filter(|folder| folder.symlink_metadata().is_ok())
    {
        let _ = debouncer.unwatch(hidden);
    }
    let added: Vec<PathBuf> = if all {
        new.iter().cloned().collect()
    } else {
        new.difference(old).cloned().collect()
    };
    let mut watched = false;
    for folder in added {
        let watch = PathOp::Watch(folder.clone(), folder_watch());
        match debouncer
            .update_paths([watch])
            .map_err(|error| error.source)
        {
            Ok(()) => watched = true,
            // Watched if it comes back.
            Err(error) if vanished(&error) => {
                new.remove(&folder);
            }
            // Left in `new`, so that the warning is not repeated.
            Err(error) if denied(&error) => {
                tracing::warn!("not watched: {}", folder.display());
            }
            Err(error) => {
                tracing::warn!("live updates miss some folders: {error}");
                break;
            }
        }
    }
    watched
}

/// A link that replaced a folder since the walk is watched as a link, not
/// followed: a link to a hung mount would block the watcher, and one out of
/// the workspace would send outside names. Only inotify reads the setting:
/// FSEvents watches the whole root, and reports a change under the path
/// where it happens.
fn folder_watch() -> WatchPathConfig {
    WatchPathConfig::new(RecursiveMode::NonRecursive).with_dereference_symlinks(false)
}

/// Not `is_dir()`, which follows a link: a link to a hung mount would block
/// the watcher.
fn is_folder(path: &Path) -> bool {
    path.symlink_metadata()
        .is_ok_and(|metadata| metadata.is_dir())
}

fn vanished(error: &notify::Error) -> bool {
    matches!(error.kind, notify::ErrorKind::PathNotFound)
}

fn denied(error: &notify::Error) -> bool {
    matches!(&error.kind, notify::ErrorKind::Io(io) if io.kind() == ErrorKind::PermissionDenied)
}

/// Turns one debounced batch into events with workspace-relative paths.
/// `found` holds the entries of the folders that mdame started to watch
/// after the batch. With `fsevents`, the disk gives the kinds.
fn events(
    folders: &Folders,
    batch: &[notify::Event],
    found: &[PathBuf],
    fsevents: bool,
) -> Vec<Event> {
    // The events of the folders that the tree hides reach the watcher on
    // macOS: they count for nothing.
    let batch: Vec<_> = batch
        .iter()
        .filter(|event| {
            event.need_rescan()
                || event
                    .paths
                    .iter()
                    .any(|path| folders.relative(path).is_some())
        })
        .collect();
    if batch.len() > BURST_THRESHOLD {
        return vec![Event::Resync];
    }
    let mut events = Vec::new();
    for notify_event in batch {
        if notify_event.need_rescan() {
            return vec![Event::Resync];
        }
        let path = |index: usize| {
            let path = notify_event.paths.get(index)?;
            folders.relative(path)
        };
        let kind = if fsevents {
            kind_from_disk(notify_event)
        } else {
            notify_event.kind
        };
        let event = match kind {
            EventKind::Create(_) | EventKind::Modify(ModifyKind::Name(RenameMode::To)) => {
                path(0).map(|path| Event::Created { path })
            }
            EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(RenameMode::From)) => {
                path(0).map(|path| Event::Removed { path })
            }
            // A move into or out of the workspace, or of `.mdame/`, has
            // only one side.
            EventKind::Modify(ModifyKind::Name(RenameMode::Both)) => match (path(0), path(1)) {
                (Some(from), Some(to)) => Some(Event::Renamed { from, to }),
                (None, Some(path)) => Some(Event::Created { path }),
                (Some(path), None) => Some(Event::Removed { path }),
                (None, None) => None,
            },
            // inotify always tells which side of a rename it saw.
            EventKind::Modify(ModifyKind::Name(_)) => return vec![Event::Resync],
            EventKind::Modify(_) => path(0).map(|path| Event::Changed { path }),
            EventKind::Access(_) | EventKind::Any | EventKind::Other => None,
        };
        if let Some(event) = event {
            push(&mut events, event);
        }
    }
    // A new folder may hold entries written before its watch, even if its
    // own event comes in a later batch. Not a renamed folder: its entries
    // are the same. A file written into it before the walk gets no
    // `created` either: notify dropped its watch, so the file sent no event.
    let renamed: Vec<PathBuf> = events
        .iter()
        .filter_map(|event| match event {
            Event::Renamed { to, .. } => Some(PathBuf::from(to)),
            _ => None,
        })
        .collect();
    for path in found.iter().filter_map(|path| folders.relative(path)) {
        if !renamed
            .iter()
            .any(|folder| Path::new(&path).starts_with(folder))
        {
            push(&mut events, Event::Created { path });
            if events.len() > BURST_THRESHOLD {
                return vec![Event::Resync];
            }
        }
    }
    events
}

/// For each path, FSEvents reports all the flags that the path collected, in
/// no order, and never the side of a rename: only the disk tells whether
/// the path is gone. A path that is there was created after a creation, a
/// rename or a removal, and changed after anything else. After a removal,
/// the path is there only if it was created again.
fn kind_from_disk(event: &notify::Event) -> EventKind {
    // Not `exists()`, which follows a link: a link to a hung mount would
    // block the watcher.
    let gone = || {
        event.paths.first().is_some_and(|path| {
            path.symlink_metadata()
                .is_err_and(|error| error.kind() == ErrorKind::NotFound)
        })
    };
    match event.kind {
        EventKind::Access(_) | EventKind::Any | EventKind::Other => event.kind,
        _ if gone() => EventKind::Remove(RemoveKind::Any),
        EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_)) => {
            EventKind::Create(CreateKind::Any)
        }
        _ => EventKind::Modify(ModifyKind::Data(DataChange::Any)),
    }
}

/// Sends no event twice in a row for a path, and no change to a file just
/// created. Nothing else is merged: a delete then create, or a rename to a
/// backup then create, can be a save or a folder swapped for another, and
/// the browser tells them apart by asking for the open file again.
fn push(events: &mut Vec<Event>, event: Event) {
    let paths = paths_of(&event);
    let last = events
        .iter()
        .rev()
        .find(|earlier| paths_of(earlier).iter().any(|path| paths.contains(path)));
    let created = matches!(
        (&event, last),
        (Event::Changed { path }, Some(Event::Created { path: created })) if path == created
    );
    if !created && last != Some(&event) {
        events.push(event);
    }
}

fn paths_of(event: &Event) -> Vec<&str> {
    match event {
        Event::Created { path } | Event::Changed { path } | Event::Removed { path } => vec![path],
        Event::Renamed { from, to } => vec![from, to],
        Event::Resync => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify_debouncer_full::notify::event::{
        AccessKind, CreateKind, DataChange, Flag, MetadataKind, RemoveKind,
    };

    fn notify_event(kind: EventKind, paths: &[&str]) -> notify::Event {
        paths.iter().fold(notify::Event::new(kind), |event, path| {
            event.add_path(PathBuf::from(path))
        })
    }

    fn create(path: &str) -> notify::Event {
        notify_event(EventKind::Create(CreateKind::File), &[path])
    }

    fn remove(path: &str) -> notify::Event {
        notify_event(EventKind::Remove(RemoveKind::File), &[path])
    }

    fn write(path: &str) -> notify::Event {
        notify_event(
            EventKind::Modify(ModifyKind::Data(DataChange::Any)),
            &[path],
        )
    }

    fn rename(from: &str, to: &str) -> notify::Event {
        notify_event(
            EventKind::Modify(ModifyKind::Name(RenameMode::Both)),
            &[from, to],
        )
    }

    fn path(path: &str) -> String {
        path.to_owned()
    }

    fn map(batch: &[notify::Event]) -> Vec<Event> {
        let folders = Folders {
            root: PathBuf::from("/ws"),
            watched: HashSet::from(["/ws".into(), "/ws/sub".into()]),
            resync: false,
        };
        events(&folders, batch, &[], false)
    }

    #[test]
    fn only_folders_and_ignore_files_change_the_shown_folders() {
        let tmp = crate::workspace::tempdir();
        let root = tmp.path().to_owned();
        std::fs::create_dir(root.join("new")).unwrap();
        std::os::unix::fs::symlink(root.join("new"), root.join("link")).unwrap();
        let folders = Folders {
            watched: HashSet::from([root.clone(), root.join("sub")]),
            root,
            resync: false,
        };
        let at = |name: &str| folders.root.join(name).to_str().unwrap().to_owned();
        let changes = |event: notify::Event| folders.changed_by(&event);
        assert!(changes(create(&at("new"))));
        assert!(changes(remove(&at("sub"))));
        assert!(changes(rename(&at("sub"), &at("moved"))));
        assert!(changes(create(&at(".gitignore"))));
        assert!(changes(write(&at(".ignore"))));
        assert!(!changes(create(&at("a.md"))));
        assert!(!changes(remove(&at("a.md"))));
        assert!(!changes(rename(&at("a.md"), &at("b.md"))));
        assert!(!changes(write(&at("a.md"))));
        assert!(!changes(create(&at("hidden/new"))));
        assert!(!changes(create(&at("link"))));
        let metadata = EventKind::Modify(ModifyKind::Metadata(MetadataKind::Any));
        assert!(!changes(notify_event(metadata, &[&at("new")])));
    }

    #[test]
    fn the_entries_of_a_new_folder_over_the_burst_threshold_give_resync() {
        let folders = Folders {
            root: PathBuf::from("/ws"),
            watched: HashSet::from(["/ws".into(), "/ws/new".into()]),
            resync: false,
        };
        let batch = [create("/ws/new")];
        let found = |count: usize| -> Vec<PathBuf> {
            (0..count)
                .map(|i| PathBuf::from(format!("/ws/new/{i}.md")))
                .collect()
        };
        let under = events(&folders, &batch, &found(BURST_THRESHOLD - 1), false);
        assert_eq!(under.len(), BURST_THRESHOLD);
        let over = events(&folders, &batch, &found(BURST_THRESHOLD), false);
        assert_eq!(over, [Event::Resync]);
    }

    #[cfg(target_os = "linux")]
    fn debouncer() -> (Debounced, std::sync::mpsc::Receiver<DebounceEventResult>) {
        let (sender, received) = std::sync::mpsc::channel();
        let debouncer =
            new_debouncer_opt::<_, RecommendedWatcher, _>(config(), sender, NoCache).unwrap();
        (debouncer, received)
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_vanished_folder_leaves_the_set_and_a_denied_one_stays() {
        use std::fs::{self, Permissions};
        use std::os::unix::fs::PermissionsExt;

        let tmp = crate::workspace::tempdir();
        let root = tmp.path().to_owned();
        let denied = root.join("b");
        fs::create_dir(&denied).unwrap();
        fs::set_permissions(&denied, Permissions::from_mode(0o000)).unwrap();
        fs::create_dir(root.join("c")).unwrap();
        // In any order, the vanished and the denied folders leave `c` watched.
        let mut new = HashSet::from([root.join("a"), denied.clone(), root.join("c")]);
        let (mut debouncer, _received) = debouncer();
        assert!(watch_folders(
            &mut debouncer,
            &HashSet::new(),
            &mut new,
            false
        ));
        fs::set_permissions(&denied, Permissions::from_mode(0o755)).unwrap();
        assert_eq!(new, HashSet::from([denied, root.join("c")]));
    }

    /// The walk found `a` as a folder, then a link replaced it before its
    /// watch: a link to a hung mount would block the watcher.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_folder_replaced_by_a_link_is_not_watched_through_it() {
        use std::fs;

        let tmp = crate::workspace::tempdir();
        let (root, target) = (tmp.path().join("ws"), tmp.path().join("target"));
        fs::create_dir(&root).unwrap();
        fs::create_dir(&target).unwrap();
        std::os::unix::fs::symlink(&target, root.join("a")).unwrap();
        let mut new = HashSet::from([root.clone(), root.join("a")]);
        let (mut debouncer, received) = debouncer();
        watch_folders(&mut debouncer, &HashSet::new(), &mut new, false);

        fs::write(target.join("through-link.md"), "").unwrap();
        // Written after: its event comes in the same batch or a later one.
        fs::write(root.join("control.md"), "").unwrap();
        let mut paths = Vec::new();
        while !paths.contains(&root.join("control.md")) {
            let batch = received.recv_timeout(Duration::from_secs(5));
            let batch = batch.expect("the event of control.md").unwrap();
            paths.extend(batch.into_iter().flat_map(|event| event.event.paths));
        }
        let through = paths
            .iter()
            .filter(|path| path.ends_with("through-link.md"));
        assert_eq!(through.count(), 0, "{paths:?}");
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_walk_that_refuses_the_root_leaves_the_watches() {
        let tmp = crate::workspace::tempdir();
        let root = tmp.path().canonicalize().unwrap();
        std::fs::create_dir(root.join("docs")).unwrap();
        let (mut debouncer, _received) = debouncer();
        let mut folders = Folders {
            root: root.clone(),
            watched: HashSet::new(),
            resync: false,
        };
        folders.update(&mut debouncer, &[]);
        // A FIFO refuses the root for good; a lack of descriptors, for a
        // moment.
        let made = std::process::Command::new("mkfifo")
            .arg(root.join(".gitignore"))
            .status();
        assert!(made.unwrap().success());
        folders.update(&mut debouncer, &[]);
        assert_eq!(
            folders.watched,
            HashSet::from([root.clone(), root.join("docs")])
        );
        // A folder renamed meanwhile would look new: the tabs get a resync.
        std::fs::remove_file(root.join(".gitignore")).unwrap();
        assert_eq!(folders.update(&mut debouncer, &[]), None);
        std::process::Command::new("mkfifo")
            .arg(root.join(".gitignore"))
            .status()
            .unwrap();

        let mut fresh = Folders {
            root: root.clone(),
            watched: HashSet::new(),
            resync: false,
        };
        fresh.update(&mut debouncer, &[]);
        assert_eq!(fresh.watched, HashSet::from([root]));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn after_a_rescan_with_the_root_refused_the_next_walk_watches_again() {
        let tmp = crate::workspace::tempdir();
        let root = tmp.path().canonicalize().unwrap();
        std::fs::create_dir(root.join("docs")).unwrap();
        let (mut debouncer, received) = debouncer();
        let mut folders = Folders {
            root: root.clone(),
            watched: HashSet::new(),
            resync: false,
        };
        folders.update(&mut debouncer, &[]);
        std::fs::remove_dir(root.join("docs")).unwrap();
        std::fs::create_dir(root.join("docs")).unwrap();
        let fifo = root.join(".gitignore");
        let made = std::process::Command::new("mkfifo").arg(&fifo).status();
        assert!(made.unwrap().success());
        // The batch is lost, as in an overflow.
        while received.recv_timeout(Duration::from_millis(500)).is_ok() {}
        let rescan = notify::Event::new(EventKind::Other).set_flag(Flag::Rescan);
        folders.update(&mut debouncer, &[rescan]);
        assert_eq!(folders.watched, HashSet::from([root.clone()]));

        std::fs::remove_file(&fifo).unwrap();
        while received.recv_timeout(Duration::from_millis(500)).is_ok() {}
        folders.update(&mut debouncer, &[]);
        let written = root.join("docs/a.md");
        std::fs::write(&written, "").unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while let Ok(batch) =
            received.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        {
            if batch
                .unwrap()
                .iter()
                .any(|event| event.paths.contains(&written))
            {
                return;
            }
        }
        panic!("no event for {}", written.display());
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_walk_that_accepts_the_root_after_only_its_watch_stayed_asks_for_a_resync() {
        let tmp = crate::workspace::tempdir();
        let root = tmp.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("docs/deep")).unwrap();
        std::fs::write(root.join("docs/deep/a.md"), "").unwrap();
        let fifo = root.join(".gitignore");
        let made = std::process::Command::new("mkfifo").arg(&fifo).status();
        assert!(made.unwrap().success());
        let (mut debouncer, _received) = debouncer();
        let mut folders = Folders {
            root: root.clone(),
            watched: HashSet::new(),
            resync: false,
        };
        assert_eq!(folders.update(&mut debouncer, &[]), Some(Vec::new()));

        std::fs::remove_file(&fifo).unwrap();
        assert_eq!(folders.update(&mut debouncer, &[]), None);
        assert!(folders.watched.contains(&root.join("docs/deep")));
        assert_eq!(folders.update(&mut debouncer, &[]), Some(Vec::new()));
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_root_that_a_link_leads_to_by_now_keeps_no_watch() {
        let tmp = crate::workspace::tempdir();
        let outside = crate::workspace::tempdir();
        let root = tmp.path().canonicalize().unwrap().join("ws");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        let (mut debouncer, _received) = debouncer();
        let mut folders = Folders {
            root: root.clone(),
            watched: HashSet::new(),
            resync: false,
        };
        folders.update(&mut debouncer, &[]);
        std::fs::rename(&root, tmp.path().join("old")).unwrap();
        let made = std::process::Command::new("mkfifo")
            .arg(outside.path().join(".gitignore"))
            .status();
        assert!(made.unwrap().success());
        std::os::unix::fs::symlink(outside.path(), &root).unwrap();
        folders.update(&mut debouncer, &[]);
        assert_eq!(folders.watched, HashSet::new());
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_rescan_with_the_root_refused_watches_no_kept_folder_again() {
        let tmp = crate::workspace::tempdir();
        let outside = crate::workspace::tempdir();
        let root = tmp.path().canonicalize().unwrap();
        std::fs::create_dir(root.join("docs")).unwrap();
        let (mut debouncer, received) = debouncer();
        let mut folders = Folders {
            root: root.clone(),
            watched: HashSet::new(),
            resync: false,
        };
        folders.update(&mut debouncer, &[]);
        std::fs::remove_dir(root.join("docs")).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join("docs")).unwrap();
        let made = std::process::Command::new("mkfifo")
            .arg(root.join(".gitignore"))
            .status();
        assert!(made.unwrap().success());
        // The batch that removed `docs` is lost, as in an overflow.
        while received.recv_timeout(Duration::from_millis(500)).is_ok() {}
        let rescan = notify::Event::new(EventKind::Other).set_flag(Flag::Rescan);
        folders.update(&mut debouncer, &[rescan]);

        std::fs::write(outside.path().join("secret.md"), "").unwrap();
        let docs = root.join("docs");
        let deadline = Instant::now() + Duration::from_secs(1);
        while let Ok(batch) =
            received.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        {
            let paths = batch
                .unwrap()
                .into_iter()
                .flat_map(|event| event.event.paths);
            assert!(!paths.into_iter().any(|path| path.starts_with(&docs)));
        }
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn after_a_rescan_a_folder_created_again_is_watched_again() {
        let tmp = crate::workspace::tempdir();
        let root = tmp.path().canonicalize().unwrap();
        std::fs::create_dir(root.join("docs")).unwrap();
        let (mut debouncer, received) = debouncer();
        let mut folders = Folders {
            root: root.clone(),
            watched: HashSet::new(),
            resync: false,
        };
        folders.update(&mut debouncer, &[]);
        std::fs::remove_dir(root.join("docs")).unwrap();
        std::fs::create_dir(root.join("docs")).unwrap();
        // notify drops the watch of `docs`, and the batch is lost, as in an
        // overflow.
        while received.recv_timeout(Duration::from_millis(500)).is_ok() {}
        let rescan = notify::Event::new(EventKind::Other).set_flag(Flag::Rescan);
        folders.update(&mut debouncer, &[rescan]);

        let written = root.join("docs/a.md");
        std::fs::write(&written, "").unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while let Ok(batch) =
            received.recv_timeout(deadline.saturating_duration_since(Instant::now()))
        {
            if batch
                .unwrap()
                .iter()
                .any(|event| event.paths.contains(&written))
            {
                return;
            }
        }
        panic!("no event for {}", written.display());
    }

    #[test]
    fn a_burst_in_a_folder_that_the_tree_hides_sends_nothing() {
        let batch: Vec<_> = (0..=BURST_THRESHOLD)
            .map(|i| write(&format!("/ws/target/{i}.md")))
            .collect();
        assert_eq!(map(&batch), []);
    }

    #[test]
    fn the_entries_of_a_new_folder_are_created_unless_it_was_renamed() {
        let folders = Folders {
            root: PathBuf::from("/ws"),
            watched: HashSet::from(["/ws".into(), "/ws/sub".into(), "/ws/b".into()]),
            resync: false,
        };
        let found = [PathBuf::from("/ws/b/y.md")];
        assert_eq!(
            events(&folders, &[create("/ws/sub/x.md")], &found, false),
            [
                Event::Created {
                    path: path("sub/x.md")
                },
                Event::Created {
                    path: path("b/y.md")
                },
            ]
        );
        assert_eq!(
            events(&folders, &[rename("/ws/old", "/ws/b")], &found, false),
            [Event::Renamed {
                from: path("old"),
                to: path("b")
            }]
        );
    }

    #[test]
    fn a_path_in_a_folder_that_the_tree_hides_is_skipped() {
        let batch = [
            write("/ws/build/a.md"),
            rename("/ws/build/b.md", "/ws/b.md"),
        ];
        assert_eq!(map(&batch), [Event::Created { path: path("b.md") }]);
    }

    #[test]
    fn each_kind_maps_to_its_event() {
        let batch = [
            write("/ws/a.md"),
            create("/ws/notes"),
            remove("/ws/old.md"),
            rename("/ws/b.md", "/ws/sub/b.md"),
        ];
        assert_eq!(
            map(&batch),
            [
                Event::Changed { path: path("a.md") },
                Event::Created {
                    path: path("notes")
                },
                Event::Removed {
                    path: path("old.md")
                },
                Event::Renamed {
                    from: path("b.md"),
                    to: path("sub/b.md")
                },
            ]
        );
    }

    #[test]
    fn moves_across_the_root_have_one_side() {
        let batch = [
            notify_event(
                EventKind::Modify(ModifyKind::Name(RenameMode::To)),
                &["/ws/in.md"],
            ),
            notify_event(
                EventKind::Modify(ModifyKind::Name(RenameMode::From)),
                &["/ws/out.md"],
            ),
            rename("/elsewhere/c.md", "/ws/c.md"),
            rename("/ws/d.md", "/elsewhere/d.md"),
        ];
        assert_eq!(
            map(&batch),
            [
                Event::Created {
                    path: path("in.md")
                },
                Event::Removed {
                    path: path("out.md")
                },
                Event::Created { path: path("c.md") },
                Event::Removed { path: path("d.md") },
            ]
        );
    }

    #[test]
    fn a_removal_after_a_creation_after_a_removal_is_sent() {
        let batch = [remove("/ws/a.md"), create("/ws/a.md"), remove("/ws/a.md")];
        assert_eq!(
            map(&batch),
            [
                Event::Removed { path: path("a.md") },
                Event::Created { path: path("a.md") },
                Event::Removed { path: path("a.md") },
            ]
        );
    }

    #[test]
    fn delete_then_create_is_not_merged() {
        let batch = [remove("/ws/a.md"), create("/ws/a.md")];
        assert_eq!(
            map(&batch),
            [
                Event::Removed { path: path("a.md") },
                Event::Created { path: path("a.md") },
            ]
        );
    }

    #[test]
    fn rename_to_a_backup_then_create_is_not_merged() {
        let batch = [rename("/ws/a.md", "/ws/a.md~"), create("/ws/a.md")];
        assert_eq!(
            map(&batch),
            [
                Event::Renamed {
                    from: path("a.md"),
                    to: path("a.md~")
                },
                Event::Created { path: path("a.md") },
            ]
        );
    }

    #[test]
    fn folder_replaced_is_not_a_change() {
        let removed = notify_event(EventKind::Remove(RemoveKind::Folder), &["/ws/docs"]);
        let replacements = [
            notify_event(EventKind::Create(CreateKind::Folder), &["/ws/docs"]),
            notify_event(
                EventKind::Modify(ModifyKind::Name(RenameMode::To)),
                &["/ws/docs"],
            ),
            create("/ws/docs"),
        ];
        for replacement in replacements {
            assert_eq!(
                map(&[removed.clone(), replacement]),
                [
                    Event::Removed { path: path("docs") },
                    Event::Created { path: path("docs") },
                ]
            );
        }
    }

    #[test]
    fn change_after_create_is_not_sent() {
        let batch = [create("/ws/a.md"), create("/ws/b.md"), write("/ws/a.md")];
        assert_eq!(
            map(&batch),
            [
                Event::Created { path: path("a.md") },
                Event::Created { path: path("b.md") },
            ]
        );
    }

    #[test]
    fn duplicates_are_sent_once() {
        let batch = [write("/ws/a.md"), write("/ws/a.md")];
        assert_eq!(map(&batch), [Event::Changed { path: path("a.md") }]);
    }

    #[test]
    fn mdame_folder_and_outside_paths_are_skipped() {
        let batch = [
            create("/ws/.mdame/history/a.md/1.md"),
            write("/ws/.mdame"),
            write("/other/a.md"),
            write("/ws"),
            notify_event(EventKind::Access(AccessKind::Any), &["/ws/a.md"]),
        ];
        assert_eq!(map(&batch), []);
        assert_eq!(
            map(&[write("/ws/.mdamex.md")]),
            [Event::Changed {
                path: path(".mdamex.md")
            }]
        );
    }

    /// Maps `batch`, made of `(kind, name)` in a folder that holds `here.md`
    /// only, as on FSEvents.
    fn on_fsevents(batch: &[(EventKind, &str)]) -> Vec<Event> {
        let root = crate::workspace::tempdir();
        std::fs::write(root.path().join("here.md"), "").unwrap();
        let folders = Folders {
            root: root.path().to_owned(),
            watched: HashSet::from([root.path().to_owned()]),
            resync: false,
        };
        let batch: Vec<_> = batch
            .iter()
            .map(|(kind, name)| notify::Event::new(*kind).add_path(root.path().join(name)))
            .collect();
        events(&folders, &batch, &[], true)
    }

    const CREATE: EventKind = EventKind::Create(CreateKind::File);
    const REMOVE: EventKind = EventKind::Remove(RemoveKind::File);
    const RENAME: EventKind = EventKind::Modify(ModifyKind::Name(RenameMode::Any));
    const WRITE: EventKind = EventKind::Modify(ModifyKind::Data(DataChange::Content));

    #[test]
    fn on_fsevents_the_disk_gives_the_kind_of_an_event() {
        for kind in [CREATE, REMOVE, RENAME, WRITE] {
            assert_eq!(
                on_fsevents(&[(kind, "gone.md")]),
                [Event::Removed {
                    path: path("gone.md")
                }],
                "{kind:?}"
            );
        }
        let here = |kind| on_fsevents(&[(kind, "here.md")]);
        let created = [Event::Created {
            path: path("here.md"),
        }];
        let changed = [Event::Changed {
            path: path("here.md"),
        }];
        assert_eq!(here(CREATE), created);
        assert_eq!(here(RENAME), created);
        assert_eq!(here(REMOVE), created);
        assert_eq!(here(WRITE), changed);
    }

    #[test]
    fn on_fsevents_the_flags_of_a_path_give_one_event() {
        let deleted = on_fsevents(&[(CREATE, "gone.md"), (REMOVE, "gone.md"), (WRITE, "gone.md")]);
        assert_eq!(
            deleted,
            [Event::Removed {
                path: path("gone.md")
            }]
        );
        let written = on_fsevents(&[(CREATE, "here.md"), (WRITE, "here.md")]);
        assert_eq!(
            written,
            [Event::Created {
                path: path("here.md")
            }]
        );
        let created_again = on_fsevents(&[(REMOVE, "here.md"), (CREATE, "here.md")]);
        assert_eq!(
            created_again,
            [Event::Created {
                path: path("here.md")
            }]
        );
        let renamed = on_fsevents(&[(RENAME, "gone.md"), (RENAME, "here.md")]);
        assert_eq!(
            renamed,
            [
                Event::Removed {
                    path: path("gone.md")
                },
                Event::Created {
                    path: path("here.md")
                }
            ]
        );
    }

    #[test]
    fn burst_and_rescan_give_resync() {
        let burst: Vec<_> = (0..=BURST_THRESHOLD)
            .map(|i| write(&format!("/ws/{i}.md")))
            .collect();
        assert_eq!(map(&burst), [Event::Resync]);
        assert_eq!(map(&burst[1..]).len(), BURST_THRESHOLD);

        let rescan = notify_event(EventKind::Other, &[]).set_flag(Flag::Rescan);
        assert_eq!(map(&[write("/ws/a.md"), rescan]), [Event::Resync]);
    }

    #[test]
    fn only_a_denied_or_vanished_folder_is_skipped() {
        let io = |kind| notify::Error::io(std::io::Error::from(kind));
        assert!(denied(&io(ErrorKind::PermissionDenied)));
        assert!(vanished(&notify::Error::path_not_found()));
        let limit = notify::Error::new(notify::ErrorKind::MaxFilesWatch);
        assert!(!denied(&limit) && !vanished(&limit));
    }

    #[test]
    fn a_removal_of_a_path_renamed_less_than_a_second_ago_is_dropped() {
        let start = Instant::now();
        let mut renamed = Vec::new();
        let mut batch = vec![Event::Renamed {
            from: path("sub"),
            to: path("moved"),
        }];
        drop_echoes(&mut batch, &mut renamed, start);
        assert_eq!(batch.len(), 1);

        let removed = || vec![Event::Removed { path: path("sub") }];
        let mut echo = removed();
        drop_echoes(&mut echo, &mut renamed, start + ECHO / 2);
        assert_eq!(echo, []);
        let mut later = removed();
        drop_echoes(&mut later, &mut renamed, start + ECHO);
        assert_eq!(later, removed());
    }

    #[test]
    fn events_serialize_with_a_type_field() {
        let json = |event| serde_json::to_string(&event).unwrap();
        assert_eq!(
            json(Event::Renamed {
                from: path("a.md"),
                to: path("b.md")
            }),
            r#"{"type":"renamed","from":"a.md","to":"b.md"}"#
        );
        assert_eq!(json(Event::Resync), r#"{"type":"resync"}"#);
    }
}
