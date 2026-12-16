use std::collections::BTreeMap;
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use cap_std::fs::Dir;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use rustix::fs::OFlags;
use serde::Serialize;

use crate::document::modified_secs;
use crate::render::Family;
use crate::workspace::{Workspace, is_git_or_mdame, is_hidden};

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Dir,
    File,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Node {
    pub name: String,
    /// Relative to the workspace root, with `/` between parts.
    pub path: String,
    pub kind: Kind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<Family>,
    /// Unix seconds. For a folder, its newest file.
    pub modified: u64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

/// The viewable files of the workspace, by folder. Folders with no viewable
/// file are left out.
pub fn build(workspace: &Workspace) -> Node {
    let mut top = Folder::default();
    for (path, file) in files(workspace) {
        let parts: Vec<&str> = path.split('/').collect();
        top.insert(&parts, file);
    }
    top.into_node(String::new(), String::new())
}

/// The viewable files of the workspace, each with its path, in no order.
pub fn files(workspace: &Workspace) -> Vec<(String, File)> {
    let hidden_root = is_hidden(&workspace.root);
    walk(&workspace.root, |path, _| {
        // Paths that are not UTF-8 could not be asked for again by the page.
        let path = path.to_str()?;
        let file = viewable_file(&workspace.dir, hidden_root, path)?;
        Some((path.to_owned(), file))
    })
}

/// On 15,000 folders, 4 threads walk in 0.19 s, and 12 in 0.12 s. But each
/// thread can compile a crafted ignore file: see `MAX_IGNORE_BYTES`.
const WALK_THREADS: usize = 4;

/// One walk at a time: `MAX_IGNORE_BYTES` then bounds the memory of all the
/// walks, not of each one. The requests of clients first wait for their
/// turn in `queue::WALKS`, with no thread.
pub(crate) static WALKING: Mutex<()> = Mutex::new(());

/// Crafted patterns cost memory as the square of their number when a name
/// is matched against them: 32 KiB of `?N` lines asked for 8 GB. The
/// largest real files, in Chromium and Firefox, hold 10 KB.
const MAX_IGNORE_FILE: u64 = 16 * 1024;

/// The ignore files that one walk reads, in bytes. The walk builds the globs
/// of up to `WALK_THREADS` files at once, at about 700 times their size for
/// crafted patterns, and keeps those of each folder above the one that it
/// reads.
const MAX_IGNORE_BYTES: u64 = 1024 * 1024;

/// The ignore rules of a folder, and those of the folders above it. mdame
/// reads the files itself, and gives their lines to the `ignore` crate: the
/// walker of the crate would wait for ever on a FIFO, and read `/dev/zero`
/// without end. A cloned repository can hold a link to either.
struct Rules {
    above: Option<Arc<Rules>>,
    ignore: Gitignore,
    gitignore: Gitignore,
    /// From git's `info/exclude`.
    exclude: Gitignore,
    /// Git's rules of the folders above do not count from here down.
    is_repository: bool,
}

impl Rules {
    /// The first rule that matches decides: those of `.ignore`, then of
    /// `.gitignore`, then of `info/exclude`, each from the closest folder up.
    fn hide(&self, path: &Path, is_folder: bool, global: &Gitignore) -> bool {
        let folders = || std::iter::successors(Some(self), |rules| rules.above.as_deref());
        let repository = folders().position(|rules| rules.is_repository);
        let of_git = repository.map_or(usize::MAX, |above| above + 1);
        folders()
            .map(|rules| &rules.ignore)
            .chain(folders().take(of_git).map(|rules| &rules.gitignore))
            .chain(folders().take(of_git).map(|rules| &rules.exclude))
            .chain([global])
            .map(|rules| rules.matched(path, is_folder))
            .find(|found| !found.is_none())
            .is_some_and(|found| found.is_ignore())
    }
}

/// Reads the ignore files of one walk.
struct Reader {
    in_repo: bool,
    /// The bytes read so far, up to `MAX_IGNORE_BYTES`.
    read: AtomicU64,
}

impl Reader {
    /// The rules that count in `folder`, below those of `above`.
    fn rules(&self, folder: &Path, above: &Arc<Rules>) -> Arc<Rules> {
        let ignore = self.text(&folder.join(".ignore"));
        let gitignore = self.text(&folder.join(".gitignore"));
        let git = self.git_folder(folder);
        let exclude = match &git {
            Some(git) => self.text(&git.join("info/exclude")),
            None => String::new(),
        };
        if ignore.is_empty() && gitignore.is_empty() && git.is_none() {
            return above.clone();
        }
        let globs = |text: &str| {
            let mut builder = GitignoreBuilder::new(folder);
            for line in text.trim_start_matches('\u{feff}').lines() {
                // A line that is not a glob counts for nothing, as in git.
                let _ = builder.add_line(None, line);
            }
            builder.build().unwrap_or_else(|_| Gitignore::empty())
        };
        Arc::new(Rules {
            above: Some(above.clone()),
            ignore: globs(&ignore),
            gitignore: globs(&gitignore),
            exclude: globs(&exclude),
            is_repository: self.in_repo && git.is_some(),
        })
    }

    /// The folder that holds git's `info/exclude`, if `folder` is a
    /// repository. In a worktree or a submodule, `.git` is a file that names
    /// a folder, where `commondir` may name another one.
    fn git_folder(&self, folder: &Path) -> Option<PathBuf> {
        let dot_git = folder.join(".git");
        if dot_git.metadata().ok()?.is_dir() {
            return Some(dot_git);
        }
        let text = self.text(&dot_git);
        let gitdir = text.lines().next().unwrap_or_default();
        let gitdir = folder.join(gitdir.strip_prefix("gitdir: ").unwrap_or(".git"));
        let common = self.text(&gitdir.join("commondir"));
        Some(gitdir.join(common.lines().next().unwrap_or_default()))
    }

    /// The text of the file at `path`, empty if it is missing or not a
    /// regular file. Of a longer file, the lines of its first 16 KiB.
    fn text(&self, path: &Path) -> String {
        // Before the open: the open of a FIFO frees a writer that waits for
        // a reader, which then loses its pipe.
        match path.metadata() {
            Err(_) => return String::new(),
            Ok(file) if !file.is_file() => {
                tracing::warn!("{} is not a regular file: it hides nothing", path.display());
                return String::new();
            }
            Ok(_) => {}
        }
        let mut text = Vec::new();
        // Another file may be there by now: `O_NONBLOCK` keeps the open of a
        // FIFO from waiting for a writer, and the type is checked again. An
        // error gives what was read before it.
        let _ = std::fs::File::options()
            .read(true)
            .custom_flags(OFlags::NONBLOCK.bits() as i32)
            .open(path)
            .and_then(|file| match file.metadata()?.is_file() {
                true => file.take(MAX_IGNORE_FILE + 1).read_to_end(&mut text),
                false => Ok(0),
            });
        let size = text.len() as u64;
        let before = self.read.fetch_add(size, Ordering::Relaxed);
        if before + size > MAX_IGNORE_BYTES {
            // One warning for each walk.
            if before <= MAX_IGNORE_BYTES {
                tracing::warn!(
                    "the ignore files hold more than 1 MiB in all: {} and the next ones hide nothing",
                    path.display()
                );
            }
            return String::new();
        }
        if size > MAX_IGNORE_FILE {
            tracing::warn!(
                "{} is over 16 KiB: the lines after that hide nothing",
                path.display()
            );
            let end = text.iter().rposition(|&byte| byte == b'\n');
            text.truncate(end.unwrap_or(0));
        }
        String::from_utf8_lossy(&text).into_owned()
    }
}

/// What `keep` gives for each entry of the workspace that the tree may
/// show, folders included: gitignored entries, `.git` and `.mdame` stay
/// out. `keep` gets the path from the root, and whether it is a folder. A
/// folder comes before its entries, and the rest of the order changes from
/// walk to walk. Empty, without the root either, if the root is gone or
/// cannot be read.
pub fn walk<T: Send>(root: &Path, keep: impl Fn(&Path, bool) -> Option<T> + Sync) -> Vec<T> {
    let _walking = lock(&WALKING);
    // A link that took the place of the root leads to another folder.
    if root.is_symlink() || root.read_dir().is_err() {
        return Vec::new();
    }
    let Ok(root) = root.canonicalize() else {
        return Vec::new();
    };
    // A notes folder can have a .gitignore without being a git repository.
    // Ignore files above the root, and the global one of git, count only
    // inside a repository, as in git: a `.gitignore` in a home folder
    // without `.git` must not hide the notes below it.
    let in_repo = root.ancestors().any(|dir| dir.join(".git").exists());
    let global = if in_repo {
        Gitignore::global().0
    } else {
        Gitignore::empty()
    };
    let reader = Reader {
        in_repo,
        read: AtomicU64::new(0),
    };
    let mut rules = Arc::new(Rules {
        above: None,
        ignore: Gitignore::empty(),
        gitignore: Gitignore::empty(),
        exclude: Gitignore::empty(),
        is_repository: false,
    });
    if in_repo {
        let above: Vec<&Path> = root.ancestors().skip(1).collect();
        for folder in above.into_iter().rev() {
            rules = reader.rules(folder, &rules);
        }
    }
    let keep = |path: &Path, is_folder| keep(path.strip_prefix(&root).ok()?, is_folder);
    // What `keep` gives for `folder` and its files, and the folders in it.
    let visit = |folder: &Path, above: &Arc<Rules>| {
        let rules = reader.rules(folder, above);
        let mut kept = Vec::from_iter(keep(folder, true));
        let mut left = Vec::new();
        for entry in folder.read_dir().into_iter().flatten().flatten() {
            let path = entry.path();
            let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
            // From `/`, as in a container: no notes there, and 80,000 entries.
            let of_kernel = path == Path::new("/proc") || path == Path::new("/sys");
            let own = is_git_or_mdame(&entry.file_name());
            if own || of_kernel || rules.hide(&path, is_folder, &global) {
                continue;
            }
            if is_folder {
                left.push((path, rules.clone()));
            } else {
                kept.extend(keep(&path, false));
            }
        }
        (kept, left)
    };
    let walk = Mutex::new(Walk {
        kept: Vec::new(),
        left: vec![(root.clone(), rules)],
        busy: 0,
    });
    let changed = Condvar::new();
    std::thread::scope(|scope| {
        for _ in 0..WALK_THREADS {
            scope.spawn(|| {
                loop {
                    let mut state = changed
                        .wait_while(lock(&walk), |walk| walk.left.is_empty() && walk.busy > 0)
                        .unwrap_or_else(PoisonError::into_inner);
                    let Some((folder, rules)) = state.left.pop() else {
                        break;
                    };
                    state.busy += 1;
                    drop(state);
                    let _busy = Busy(&walk, &changed);
                    let (kept, left) = visit(&folder, &rules);
                    let mut state = lock(&walk);
                    state.kept.extend(kept);
                    state.left.extend(left);
                }
            });
        }
    });
    walk.into_inner()
        .unwrap_or_else(PoisonError::into_inner)
        .kept
}

struct Walk<T> {
    kept: Vec<T>,
    /// The folders still to visit, with the rules of the folder above.
    left: Vec<(PathBuf, Arc<Rules>)>,
    /// The threads that visit a folder now: each may find more folders.
    busy: usize,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Counts down `busy` at the end of a visit, also when the visit panics:
/// the other threads, and then every later walk, would wait for ever.
struct Busy<'a, T>(&'a Mutex<Walk<T>>, &'a Condvar);

impl<T> Drop for Busy<'_, T> {
    fn drop(&mut self) {
        lock(self.0).busy -= 1;
        self.1.notify_all();
    }
}

/// The family and modified time of a viewable file, or `None` for
/// anything else. In hidden folders, only markdown is viewable, also when
/// the root itself is hidden or in one.
/// The `Dir` follows a symlink only while it stays in the workspace, so a
/// link to a file inside counts as a file and a link out is left out; the
/// walk does not enter a link to a folder.
fn viewable_file(dir: &Dir, hidden_root: bool, relative: &str) -> Option<File> {
    let family = Family::of(relative)?;
    if family != Family::Markdown && (hidden_root || is_hidden(Path::new(relative))) {
        return None;
    }
    let metadata = dir
        .metadata(relative)
        .ok()
        .filter(|metadata| metadata.is_file())?;
    Some(File {
        family,
        modified: modified_secs(&metadata)?,
    })
}

pub struct File {
    pub family: Family,
    pub modified: u64,
}

#[derive(Default)]
struct Folder {
    folders: BTreeMap<String, Folder>,
    files: BTreeMap<String, File>,
}

impl Folder {
    fn insert(&mut self, parts: &[&str], file: File) {
        match parts {
            [name] => {
                self.files.insert(name.to_string(), file);
            }
            [folder, rest @ ..] => self
                .folders
                .entry(folder.to_string())
                .or_default()
                .insert(rest, file),
            [] => {}
        }
    }

    fn into_node(self, name: String, path: String) -> Node {
        let join = |child: &str| {
            if path.is_empty() {
                child.to_owned()
            } else {
                format!("{path}/{child}")
            }
        };
        let folders = self.folders.into_iter().map(|(child, folder)| {
            let child_path = join(&child);
            folder.into_node(child, child_path)
        });
        let files = self.files.into_iter().map(|(child, file)| Node {
            path: join(&child),
            name: child,
            kind: Kind::File,
            family: Some(file.family),
            modified: file.modified,
            children: Vec::new(),
        });
        let children: Vec<Node> = folders.chain(files).collect();
        let modified = children
            .iter()
            .map(|child| child.modified)
            .max()
            .unwrap_or(0);
        Node {
            name,
            path,
            kind: Kind::Dir,
            family: None,
            modified,
            children,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn write(root: &Path, path: &str, seconds: u64) {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let file = fs::File::create(&path).unwrap();
        file.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(seconds))
            .unwrap();
    }

    fn walk(root: &Path) -> Node {
        build(&Workspace::open(root).unwrap())
    }

    fn tree_paths(node: &Node) -> Vec<String> {
        let mut all = vec![node.path.clone()];
        for child in &node.children {
            all.extend(tree_paths(child));
        }
        all
    }

    #[test]
    fn nests_viewable_files_by_folder() {
        let root = crate::workspace::tempdir();
        write(root.path(), "README.md", 10);
        write(root.path(), "docs/SPEC.md", 30);
        write(root.path(), "docs/img/logo.PNG", 20);
        write(root.path(), "src/main.rs", 40);

        let tree = walk(root.path());
        assert_eq!(
            tree_paths(&tree),
            [
                "",
                "docs",
                "docs/img",
                "docs/img/logo.PNG",
                "docs/SPEC.md",
                "README.md"
            ]
        );
        assert_eq!(tree.children[0].kind, Kind::Dir);
        assert_eq!(tree.children[1].kind, Kind::File);
    }

    #[test]
    fn folder_date_is_its_newest_file() {
        let root = crate::workspace::tempdir();
        write(root.path(), "notes/old.md", 10);
        write(root.path(), "notes/sub/new.md", 50);

        let tree = walk(root.path());
        assert_eq!(tree.modified, 50);
        assert_eq!(tree.children[0].modified, 50);
    }

    #[test]
    fn gitignore_applies_without_git() {
        let root = crate::workspace::tempdir();
        fs::write(root.path().join(".gitignore"), "drafts/\n").unwrap();
        write(root.path(), "drafts/wip.md", 1);
        write(root.path(), "notes.md", 1);

        assert_eq!(tree_paths(&walk(root.path())), ["", "notes.md"]);
    }

    #[test]
    fn markdown_in_a_hidden_folder_is_listed() {
        let root = crate::workspace::tempdir();
        write(root.path(), ".claude/plans/a.md", 1);
        write(root.path(), "docs/.drafts/b.markdown", 1);

        assert_eq!(
            tree_paths(&walk(root.path())),
            [
                "",
                ".claude",
                ".claude/plans",
                ".claude/plans/a.md",
                "docs",
                "docs/.drafts",
                "docs/.drafts/b.markdown"
            ]
        );
    }

    #[test]
    fn a_hidden_markdown_file_is_listed() {
        let root = crate::workspace::tempdir();
        write(root.path(), ".notes.md", 1);

        assert_eq!(tree_paths(&walk(root.path())), ["", ".notes.md"]);
    }

    #[test]
    fn other_types_in_a_hidden_folder_stay_out() {
        let root = crate::workspace::tempdir();
        write(root.path(), ".claude/settings.json", 1);
        write(root.path(), ".github/logo.png", 1);
        write(root.path(), ".notes.txt", 1);
        write(root.path(), "a.json", 1);

        assert_eq!(tree_paths(&walk(root.path())), ["", "a.json"]);
    }

    #[test]
    fn a_hidden_root_lists_only_markdown() {
        let parent = crate::workspace::tempdir();
        let root = parent.path().join(".claude");
        write(&root, "settings.json", 1);
        write(&root, "plans/a.md", 1);

        assert_eq!(tree_paths(&walk(&root)), ["", "plans", "plans/a.md"]);
    }

    /// `walk`, which fails this test rather than block it on a FIFO. The walk
    /// that blocks still holds the walk lock, so the other tests that walk
    /// wait too.
    fn walk_within_seconds(root: &Path) -> Node {
        let (sender, receiver) = std::sync::mpsc::channel();
        let root = root.to_owned();
        std::thread::spawn(move || sender.send(build(&Workspace::open(&root).unwrap())));
        let wait = std::time::Duration::from_secs(5);
        receiver.recv_timeout(wait).expect("the walk ends")
    }

    fn mkfifo(path: &Path) {
        let made = std::process::Command::new("mkfifo").arg(path).status();
        assert!(made.unwrap().success());
    }

    #[test]
    fn an_ignore_file_that_is_not_a_regular_file_gives_no_rules() {
        use std::os::unix::fs::symlink;
        let root = crate::workspace::tempdir();
        for folder in ["device", "fifo", "repo", "worktree"] {
            write(root.path(), &format!("{folder}/a.md"), 1);
        }
        mkfifo(&root.path().join(".ignore"));
        mkfifo(&root.path().join("fifo/.gitignore"));
        symlink("/dev/zero", root.path().join("device/.ignore")).unwrap();
        fs::create_dir_all(root.path().join("repo/.git/info")).unwrap();
        mkfifo(&root.path().join("repo/.git/info/exclude"));
        let git = crate::workspace::tempdir();
        mkfifo(&git.path().join("commondir"));
        let dot_git = format!("gitdir: {}\n", git.path().display());
        fs::write(root.path().join("worktree/.git"), dot_git).unwrap();

        let paths = tree_paths(&walk_within_seconds(root.path()));
        let files: Vec<_> = paths.iter().filter(|path| path.ends_with(".md")).collect();
        assert_eq!(
            files,
            ["device/a.md", "fifo/a.md", "repo/a.md", "worktree/a.md"]
        );
    }

    /// A `gitdir:` that is not absolute, as in a submodule, counts from the
    /// folder that holds `.git`.
    #[test]
    fn the_exclude_of_a_worktree_or_a_submodule_applies() {
        let root = crate::workspace::tempdir();
        let git = crate::workspace::tempdir();
        fs::create_dir_all(git.path().join("common/info")).unwrap();
        fs::write(git.path().join("common/info/exclude"), "b.md\n").unwrap();
        fs::write(git.path().join("commondir"), "./common\n").unwrap();
        write(root.path(), "a.md", 1);
        write(root.path(), "b.md", 1);
        let name = git.path().file_name().unwrap().to_str().unwrap();
        for gitdir in [git.path().to_str().unwrap(), &format!("../{name}")] {
            let dot_git = format!("gitdir: {gitdir}\n");
            fs::write(root.path().join(".git"), dot_git).unwrap();
            assert_eq!(tree_paths(&walk(root.path())), ["", "a.md"], "{gitdir}");
        }
    }

    #[test]
    fn a_panic_ends_its_walk_and_not_the_next_one() {
        let root = crate::workspace::tempdir();
        write(root.path(), "a/b.md", 1);
        let path = root.path().to_owned();
        let (done, ended) = std::sync::mpsc::channel();
        // Not joined: a walk that waits for a lost thread never ends.
        std::thread::spawn(move || {
            let panics = || {
                super::walk(&path, |path, _| {
                    assert!(!path.ends_with("b.md"));
                    Some(())
                })
            };
            let failed = std::panic::catch_unwind(panics).is_err();
            let next = super::walk(&path, |_, _| Some(())).len();
            let _ = done.send((failed, next));
        });
        let ended = ended.recv_timeout(std::time::Duration::from_secs(30));
        assert_eq!(ended, Ok((true, 3)));
    }

    #[test]
    fn the_lines_of_an_ignore_file_count_up_to_16_kib() {
        let root = crate::workspace::tempdir();
        // The cut leaves `lat` or `late` of the last line, which must not
        // count.
        let blank = "\n".repeat(MAX_IGNORE_FILE as usize - 12);
        let text = format!("early.md\n{blank}late.md\n");
        fs::write(root.path().join(".gitignore"), text).unwrap();
        for file in ["early.md", "late.md", "lat/a.md", "late/a.md"] {
            write(root.path(), file, 1);
        }

        assert_eq!(
            tree_paths(&walk(root.path())),
            ["", "lat", "lat/a.md", "late", "late/a.md", "late.md"]
        );
    }

    #[test]
    fn the_ignore_files_of_a_walk_stop_at_1_mib() {
        let root = crate::workspace::tempdir();
        let fit = MAX_IGNORE_BYTES / MAX_IGNORE_FILE;
        let text = format!("{}a.md\n", "\n".repeat(MAX_IGNORE_FILE as usize - 5));
        for index in 0..fit + 2 {
            write(root.path(), &format!("{index}/a.md"), 1);
            fs::write(root.path().join(format!("{index}/.gitignore")), &text).unwrap();
        }

        let paths = tree_paths(&walk(root.path()));
        let shown = paths.iter().filter(|path| path.ends_with("/a.md")).count();
        assert_eq!(shown, 2);
    }

    #[test]
    fn git_and_mdame_are_never_listed() {
        let root = crate::workspace::tempdir();
        write(root.path(), ".git/a.md", 1);
        write(root.path(), ".mdame/history/a.md/1.md", 1);
        write(root.path(), "sub/.git/b.md", 1);
        write(root.path(), "sub/.mdame/c.md", 1);
        write(root.path(), "sub/.GIT/e.md", 1);
        write(root.path(), "sub/d.md", 1);

        assert_eq!(tree_paths(&walk(root.path())), ["", "sub", "sub/d.md"]);
    }

    #[test]
    fn gitignore_applies_in_hidden_folders() {
        let root = crate::workspace::tempdir();
        fs::write(root.path().join(".gitignore"), ".claude/local/\n").unwrap();
        write(root.path(), ".claude/local/a.md", 1);
        write(root.path(), ".claude/plans/b.md", 1);

        assert_eq!(
            tree_paths(&walk(root.path())),
            ["", ".claude", ".claude/plans", ".claude/plans/b.md"]
        );
    }

    #[test]
    fn gitignore_above_the_root_applies_only_in_a_repository() {
        let parent = crate::workspace::tempdir();
        fs::write(parent.path().join(".gitignore"), "*.md\n").unwrap();
        write(parent.path(), "ws/a.md", 1);
        let root = parent.path().join("ws");
        assert_eq!(tree_paths(&walk(&root)), ["", "a.md"]);

        fs::create_dir(parent.path().join(".git")).unwrap();
        assert_eq!(tree_paths(&walk(&root)), [""]);
    }

    #[test]
    fn a_gitignore_of_a_subfolder_adds_to_those_above_it() {
        for repository in [true, false] {
            let root = crate::workspace::tempdir();
            if repository {
                fs::create_dir(root.path().join(".git")).unwrap();
            }
            fs::write(root.path().join(".gitignore"), "a.md\n").unwrap();
            for file in ["sub/a.md", "sub/b.md", "sub/c.md"] {
                write(root.path(), file, 1);
            }
            fs::write(root.path().join("sub/.gitignore"), "b.md\n").unwrap();
            assert_eq!(tree_paths(&walk(root.path())), ["", "sub", "sub/c.md"]);
        }
    }

    #[test]
    fn gitignore_above_the_repository_does_not_apply() {
        let parent = crate::workspace::tempdir();
        fs::write(parent.path().join(".gitignore"), "*.md\n").unwrap();
        write(parent.path(), "repo/a.md", 1);
        let root = parent.path().join("repo");
        fs::create_dir(root.join(".git")).unwrap();
        assert_eq!(tree_paths(&walk(&root)), ["", "a.md"]);
    }

    #[test]
    fn links_inside_are_listed_but_links_out_and_linked_folders_are_not() {
        let outside = crate::workspace::tempdir();
        write(outside.path(), "secret.md", 1);
        write(outside.path(), "folder/inner.md", 1);
        let root = crate::workspace::tempdir();
        write(root.path(), "a.md", 1);
        let link = |target: &Path, name: &str| {
            std::os::unix::fs::symlink(target, root.path().join(name)).unwrap();
        };
        link(Path::new("a.md"), "b.md");
        link(&outside.path().join("secret.md"), "absolute.md");
        link(
            &Path::new("..")
                .join(outside.path().file_name().unwrap())
                .join("secret.md"),
            "up.md",
        );
        link(&outside.path().join("folder"), "linked");

        assert_eq!(tree_paths(&walk(root.path())), ["", "a.md", "b.md"]);
    }

    /// `Dir` keeps the folder that mdame opened, but the watcher goes by the
    /// paths that the walk gives.
    #[test]
    fn a_link_in_place_of_the_root_is_not_walked() {
        let outside = crate::workspace::tempdir();
        write(outside.path(), "docs/secret.md", 1);
        let parent = crate::workspace::tempdir();
        let root = parent.path().join("ws");
        std::os::unix::fs::symlink(outside.path(), &root).unwrap();

        let walked = super::walk(&root, |path, _| Some(path.to_owned()));
        assert_eq!(walked, Vec::<PathBuf>::new());
    }

    #[test]
    fn the_walk_gives_a_folder_before_its_entries() {
        let root = crate::workspace::tempdir();
        for a in 0..4 {
            for b in 0..4 {
                write(root.path(), &format!("{a}/{b}/c.md"), 1);
            }
        }
        // The order changes from walk to walk.
        for _ in 0..20 {
            let walked = super::walk(root.path(), |path, _| Some(path.to_owned()));
            assert_eq!(walked.len(), 1 + 4 + 16 + 16);
            for (i, path) in walked.iter().enumerate().skip(1) {
                let parent = path.parent().unwrap();
                assert!(walked[..i].iter().any(|seen| seen == parent), "{walked:?}");
            }
        }
    }

    #[test]
    fn empty_workspace_is_an_empty_root() {
        let root = crate::workspace::tempdir();
        write(root.path(), "main.rs", 1);
        let tree = walk(root.path());
        assert!(tree.children.is_empty());
        assert_eq!(tree.modified, 0);
    }
}
