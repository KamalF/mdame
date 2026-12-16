use std::ffi::OsStr;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{self, ErrorKind, Read, Seek, Write};
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::UNIX_EPOCH;

use cap_std::fs::{Dir, File, Metadata, MetadataExt, OpenOptions};
use rustix::fs::AtFlags;
#[cfg(not(target_os = "linux"))]
use rustix::fs::statat;
#[cfg(target_os = "linux")]
use rustix::fs::{StatxFlags, statx};
use serde::Serialize;

use crate::error::io_message;
use crate::history::{self, Revision};
use crate::render::{self, Family};
use crate::workspace::{fd_path, in_git_or_mdame, is_hidden, open_regular};

/// Bigger files are not rendered: the page would freeze. The editor can
/// still open them. Its preview checks the limit too, so that it sends no
/// text over it.
pub const RENDER_LIMIT: u64 = 1024 * 1024;

pub const EDIT_LIMIT: u64 = 8 * 1024 * 1024;

/// A pasted or dropped image: a screenshot is a few MB.
pub const IMAGE_LIMIT: u64 = 16 * 1024 * 1024;

#[derive(Debug, Serialize)]
pub struct View {
    pub html: String,
    /// The text that `html` was rendered from, for the change bars. `None`
    /// for an image, and over `RENDER_LIMIT`.
    pub source: Option<String>,
    pub family: Family,
    /// What the file keeps when it moves: see `file_id`.
    pub id: Option<String>,
    pub modified: u64,
    pub size: u64,
    pub too_large: bool,
    /// Whether the page offers the editor. The editor's routes check again,
    /// on the open file.
    pub editable: bool,
}

/// The rendered file at `path`, relative to the workspace root. A file
/// that exists with no family gives `Unsupported`.
pub fn view(dir: &Dir, path: &str) -> io::Result<View> {
    // Before the read: the file can move during a slow render.
    let id = file_id(dir, path);
    let (file, metadata) = open_file(dir, path, OpenOptions::new().read(true))?;
    let family = Family::of(path).ok_or_else(not_viewable)?;
    let size = metadata.len();
    let source = match family {
        Family::Image => None,
        _ => match read_at_most(&file, RENDER_LIMIT) {
            Ok(bytes) => Some(String::from_utf8_lossy(&bytes).into_owned()),
            Err(error) if error.kind() == ErrorKind::FileTooLarge => None,
            Err(error) => return Err(error),
        },
    };
    let html = match family {
        Family::Image => Some(render::file(family, path, "")),
        _ => source
            .as_deref()
            .map(|text| render::file(family, path, text)),
    };
    let too_large = html.is_none();
    let html = html.unwrap_or_else(|| {
        let notice = if size > EDIT_LIMIT {
            "This file is over 8 MB, too large to show or to edit."
        } else {
            "This file is over 1 MB, too large to show. Open it in the editor."
        };
        format!("<p class=\"mdame-notice\">{notice}</p>")
    });
    Ok(View {
        html,
        source,
        family,
        id,
        modified: modified_secs(&metadata).unwrap_or(0),
        size,
        too_large,
        editable: size <= EDIT_LIMIT
            && fd_path(dir).is_ok_and(|root| editable_name(&root.join(path)).is_ok()),
    })
}

/// The editor's preview: `text` as the view would show it at `path`.
pub fn preview(path: &str, text: &str) -> io::Result<String> {
    let family = Family::of(path).ok_or_else(not_viewable)?;
    if text.len() as u64 > RENDER_LIMIT {
        return Ok(
            "<p class=\"mdame-notice\">This file is over 1 MB, too large to preview.</p>"
                .to_owned(),
        );
    }
    Ok(render::file(family, path, text))
}

fn unsupported(why: &'static str) -> io::Error {
    io::Error::new(ErrorKind::Unsupported, why)
}

fn not_viewable() -> io::Error {
    unsupported("not a viewable file")
}

pub struct Raw {
    pub file: std::fs::File,
    /// The length of the file at its open.
    pub len: u64,
    pub content_type: &'static str,
}

/// The file at `path`, open, and the type to serve it with.
pub fn raw(dir: &Dir, path: &str) -> io::Result<Raw> {
    let (file, metadata) = open_file(dir, path, OpenOptions::new().read(true))?;
    Ok(Raw {
        file: file.into_std(),
        len: metadata.len(),
        content_type: render::raw_type(path),
    })
}

#[derive(Debug, Serialize)]
pub struct Source {
    pub content: String,
    /// Sent in the `ETag` header.
    #[serde(skip)]
    pub version: String,
    pub id: Option<String>,
    pub modified: u64,
}

/// The text of the file at `path`, for the editor. Over `EDIT_LIMIT` gives
/// `FileTooLarge`. A file that the editor may not open, or that is not
/// UTF-8, gives `Unsupported`: a lossy load would corrupt the file on the
/// next save.
pub fn source(dir: &Dir, path: &str) -> io::Result<Source> {
    let id = file_id(dir, path);
    let (file, metadata, _) = open_editable(dir, path, OpenOptions::new().read(true))?;
    let bytes = read_at_most(&file, EDIT_LIMIT)?;
    let version = version(&bytes);
    let content = String::from_utf8(bytes).map_err(|_| not_text())?;
    Ok(Source {
        content,
        version,
        id,
        modified: modified_secs(&metadata).unwrap_or(0),
    })
}

/// The text of the file at `path`, for the search. Over `RENDER_LIMIT`
/// gives `FileTooLarge`, and a file that is not UTF-8 gives `Unsupported`.
pub fn text(dir: &Dir, path: &str) -> io::Result<String> {
    let (file, _) = open_file(dir, path, OpenOptions::new().read(true))?;
    String::from_utf8(read_at_most(&file, RENDER_LIMIT)?).map_err(|_| not_text())
}

/// The revisions of the file at `path`, newest first.
pub fn revisions(dir: &Dir, path: &str) -> io::Result<Vec<Revision>> {
    let (_, _, real) = open_editable(dir, path, OpenOptions::new().read(true))?;
    match history::open_root(dir)? {
        Some(history) => history::list(&history, &real),
        None => Ok(Vec::new()),
    }
}

pub fn revision(dir: &Dir, path: &str, id: &str) -> io::Result<String> {
    let (_, _, real) = open_editable(dir, path, OpenOptions::new().read(true))?;
    let history = history::open_root(dir)?.ok_or_else(history::no_revision)?;
    let bytes = read_at_most(&history::open(&history, &real, id)?, EDIT_LIMIT)?;
    String::from_utf8(bytes).map_err(|_| not_text())
}

pub fn version(bytes: &[u8]) -> String {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("the file changed on disk")]
    Changed,
    /// Nothing was written: the file keeps its content.
    #[error("cannot keep the old version in the history folder: {}", io_message(.0))]
    Snapshot(io::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
}

#[derive(Debug, Serialize)]
pub struct Saved {
    /// Sent in the `ETag` header.
    #[serde(skip)]
    pub version: String,
    pub modified: u64,
}

/// Two saves of one file from the same version would both pass the check,
/// and their writes could mix: saves run one at a time.
static SAVES: Mutex<()> = Mutex::new(());

/// Writes `content` to `path` if the file on disk still has `base_version`,
/// after a snapshot of the old content in the folder that `history` opens.
/// That folder then keeps the newest `keep` snapshots of the file. A
/// deleted file has changed too.
///
/// The file is written in place, not renamed over: its permissions and
/// hard links stay.
pub fn save(
    dir: &Dir,
    // Opening it can create it: a save that makes no snapshot must not.
    history: impl FnOnce() -> io::Result<Dir>,
    keep: usize,
    path: &str,
    content: &str,
    base_version: &str,
) -> Result<Saved, SaveError> {
    if content.len() as u64 > EDIT_LIMIT {
        return Err(too_large().into());
    }
    let _one_at_a_time = SAVES.lock().unwrap_or_else(PoisonError::into_inner);
    // One handle for the check and the write: a file that mdame may not
    // write fails before the snapshot, and the write goes to the file whose
    // version was checked.
    let (mut file, _, real) =
        match open_editable(dir, path, OpenOptions::new().read(true).write(true)) {
            // A folder of the path that is now a file gives NotADirectory.
            Err(error)
                if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) =>
            {
                return Err(SaveError::Changed);
            }
            opened => opened?,
        };
    let old = read_at_most(&file, EDIT_LIMIT)?;
    if version(&old) != base_version {
        return Err(SaveError::Changed);
    }
    // Ctrl+S pressed out of habit would fill the history with copies of the
    // file and push the real revisions out.
    if old == content.as_bytes() {
        return Ok(saved(base_version.to_owned(), &file)?);
    }
    // Writing over an empty file loses nothing.
    let history = if old.is_empty() {
        None
    } else {
        let history = history().map_err(SaveError::Snapshot)?;
        let made = history::snapshot(&history, &real, &old, history::now_ms())
            .map_err(SaveError::Snapshot)?;
        Some((history, made))
    };
    // A program that saves by renaming a new file over the path may have
    // done so during the snapshot: the text written to the old file would
    // then be in no file.
    if !is_at(dir, path, &file) {
        return Err(SaveError::Changed);
    }
    file.set_len(0)?;
    file.rewind()?;
    file.write_all(content.as_bytes())?;
    // After the write: with `keep` at 0, the snapshot must still cover a
    // crash during the write.
    if let Some((history, made)) = history
        && let Err(error) = history::prune(&history, &real, keep, &made)
    {
        // The file is saved: only old revisions are left over.
        let real = real.display();
        tracing::warn!("old revisions not deleted: {real}: {}", io_message(&error));
    }
    Ok(saved(version(content.as_bytes()), &file)?)
}

/// Creates an empty file at `path`. An existing file gives `AlreadyExists`.
/// A type that the editor cannot open, or that the tree hides, gives
/// `Unsupported`.
pub fn create(dir: &Dir, path: &str) -> io::Result<Saved> {
    let (folder, name) = new_file_folder(dir, path, editable_name)?;
    let file = folder.open_with(name, OpenOptions::new().write(true).create_new(true))?;
    saved(version(b""), &file)
}

/// Opens the folder of a new file at `path`, and gives it with the name of
/// the file. `check` takes the path asked and the real path of the folder.
/// The file is then created through this handle: a folder swapped after
/// the check cannot move it.
fn new_file_folder<'a>(
    dir: &Dir,
    path: &'a str,
    check: fn(&Path) -> io::Result<()>,
) -> io::Result<(Dir, &'a str)> {
    if Path::new(path).is_absolute() {
        return Err(outside());
    }
    let root = fd_path(dir)?;
    check(&root.join(path))?;
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    // `Path` drops a last `.`: the checks would see the folder's name.
    if matches!(name, "" | "." | "..") {
        return Err(unsupported("the path must end with a file name"));
    }
    let folder = match folder {
        "" => dir.try_clone()?,
        _ => dir.open_dir(folder)?,
    };
    check(&root.join(real_path(&root, &folder)?).join(name))?;
    Ok((folder, name))
}

/// Saves the bytes of a pasted or dropped image at `path`, or at
/// `name-2.png`, `name-3.png`… when the name is taken: it never writes over
/// a file. Gives the path that it took. A type that is not an image, or a
/// hidden folder, gives `Unsupported`.
pub fn save_image(dir: &Dir, path: &str, bytes: &[u8]) -> io::Result<String> {
    let (folder, name) = new_file_folder(dir, path, image_name)?;
    let prefix = &path[..path.len() - name.len()];
    // `image_name` found an image extension.
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    for number in 1..=IMAGE_NUMBERS {
        let free = match number {
            1 => name.to_owned(),
            _ => format!("{stem}-{number}.{extension}"),
        };
        let mut file =
            match folder.open_with(&free, OpenOptions::new().write(true).create_new(true)) {
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                opened => opened?,
            };
        if let Err(error) = file.write_all(bytes) {
            // Half an image would show as broken.
            let _ = folder.remove_file(&free);
            return Err(error);
        }
        return Ok(format!("{prefix}{free}"));
    }
    Err(io::Error::new(
        ErrorKind::AlreadyExists,
        format!("{IMAGE_NUMBERS} files have this name"),
    ))
}

const IMAGE_NUMBERS: usize = 100;

/// An image goes where the tree shows it: never in a hidden folder.
fn image_name(path: &Path) -> io::Result<()> {
    if family_of(path) != Some(Family::Image) {
        return Err(unsupported("not a type of image that mdame shows"));
    }
    if is_hidden(path) {
        return Err(unsupported(
            "mdame saves no hidden image, and no image in a hidden folder",
        ));
    }
    Ok(())
}

/// From the name alone: the root's path may not be UTF-8.
fn family_of(path: &Path) -> Option<Family> {
    Family::of(path.file_name()?.to_str()?)
}

fn saved(version: String, file: &File) -> io::Result<Saved> {
    let modified = modified_secs(&file.metadata()?).unwrap_or(0);
    Ok(Saved { version, modified })
}

/// The editor opens, saves and creates the text types that the view shows.
/// A hidden file, or a file in a hidden folder, must be markdown, and never
/// under `.git` or `.mdame`: a leaked token then cannot rewrite
/// `.git/config`, an agent's settings or a snapshot. The name asked counts,
/// and so does where the open file is: a link, or an entry swapped during the request,
/// may lead from `notes.md` to `.git/config`.
///
/// Also gives where the file is: its revisions go under that path, so that
/// a link or a `..` does not split them.
fn open_editable(
    dir: &Dir,
    path: &str,
    options: &OpenOptions,
) -> io::Result<(File, Metadata, PathBuf)> {
    let (file, metadata) = open_file(dir, path, options)?;
    let root = fd_path(dir)?;
    editable_name(&root.join(path))?;
    let checked =
        real_path(&root, &file).and_then(|real| editable_name(&root.join(&real)).map(|()| real));
    match checked {
        // A program saved the file by a rename after the open: the open file
        // is deleted, or now has the name of a backup.
        Err(_) if !is_at(dir, path, &file) => open_editable(dir, path, options),
        checked => checked.map(|real| (file, metadata, real)),
    }
}

fn is_at(dir: &Dir, path: &str, file: &File) -> bool {
    let (Ok(opened), Ok(on_path)) = (file.metadata(), dir.metadata(path)) else {
        return false;
    };
    // A file renamed over loses its last link a moment before the path
    // leads to the new file.
    opened.nlink() > 0 && (opened.dev(), opened.ino()) == (on_path.dev(), on_path.ino())
}

/// Where `handle` is, relative to `root`, as the kernel knows it. The path
/// asked may lead elsewhere, through a link or a swapped entry.
fn real_path(root: &Path, handle: &impl AsFd) -> io::Result<PathBuf> {
    let path = fd_path(handle)?;
    match path.strip_prefix(root) {
        Ok(relative) => Ok(relative.to_path_buf()),
        Err(_) => Err(outside()),
    }
}

/// As cap-std refuses a path out: no OS error code, so the API says
/// "path outside the workspace".
fn outside() -> io::Error {
    io::Error::new(ErrorKind::PermissionDenied, "outside the workspace")
}

/// `path` is the whole path, the root's included: in a root such as
/// `~/.claude`, the rules of hidden folders apply to every file.
fn editable_name(path: &Path) -> io::Result<()> {
    if in_git_or_mdame(path) {
        return Err(unsupported("mdame does not edit files in .git or .mdame"));
    }
    let family = family_of(path);
    if family != Some(Family::Markdown) && is_hidden(path) {
        return Err(unsupported(
            "a hidden file, or a file in a hidden folder, must be markdown",
        ));
    }
    if matches!(family, None | Some(Family::Image)) {
        return Err(unsupported("not a type of text file that mdame edits"));
    }
    Ok(())
}

fn not_text() -> io::Error {
    unsupported("not a UTF-8 text file")
}

/// The type is checked before the open too, so that mdame opens no FIFO
/// or device unless one is swapped in: the open of a FIFO frees a writer
/// that waits for a reader, which then loses its pipe.
fn open_file(dir: &Dir, path: &str, options: &OpenOptions) -> io::Result<(File, Metadata)> {
    if !dir.metadata(path)?.is_file() {
        return Err(io::Error::new(ErrorKind::NotFound, "not a file"));
    }
    open_regular(dir, path, options)
}

/// Over `limit` gives `FileTooLarge`.
fn read_at_most(file: &File, limit: u64) -> io::Result<Vec<u8>> {
    if file.metadata()?.len() > limit {
        return Err(too_large());
    }
    let mut bytes = Vec::new();
    // The file can grow after the check of its size.
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(too_large());
    }
    Ok(bytes)
}

fn too_large() -> io::Error {
    io::Error::new(ErrorKind::FileTooLarge, "file too large")
}

/// What the file at `path` keeps when it moves: its inode number, with its
/// birth time, since ext4 gives the number of a removed file to the next new
/// one. `None` if the file system has no birth time. A link has an id of its
/// own, since it moves without its target.
///
/// Not from the metadata of cap-std: it panics on a modified time that is
/// out of range, and has no birth time in a static build for a file in a
/// subfolder.
pub fn file_id(dir: &Dir, path: &str) -> Option<String> {
    let path = Path::new(path);
    let name = path.file_name()?;
    match path.parent()? {
        folder if folder.as_os_str().is_empty() => id_in(dir, name),
        folder => id_in(&dir.open_dir(folder).ok()?, name),
    }
}

#[cfg(target_os = "linux")]
fn id_in(folder: &Dir, name: &OsStr) -> Option<String> {
    let wanted = StatxFlags::INO | StatxFlags::BTIME;
    let found = statx(folder, name, AtFlags::SYMLINK_NOFOLLOW, wanted).ok()?;
    let born = found.stx_btime;
    (found.stx_mask & StatxFlags::BTIME.bits() != 0)
        .then(|| format!("{}-{}.{}", found.stx_ino, born.tv_sec, born.tv_nsec))
}

#[cfg(not(target_os = "linux"))]
fn id_in(folder: &Dir, name: &OsStr) -> Option<String> {
    let found = statat(folder, name, AtFlags::SYMLINK_NOFOLLOW).ok()?;
    let (born, nanos) = (found.st_birthtime, found.st_birthtime_nsec);
    Some(format!("{}-{born}.{nanos}", found.st_ino))
}

/// Unix seconds, or `None` where the OS gives no modified time.
pub fn modified_secs(metadata: &Metadata) -> Option<u64> {
    let modified = metadata.modified().ok()?.into_std();
    Some(modified.duration_since(UNIX_EPOCH).ok()?.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cap_std::ambient_authority;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn read_at_most_refuses_a_file_over_the_limit() {
        let tmp = crate::workspace::tempdir();
        std::fs::write(tmp.path().join("a.txt"), "abcd").unwrap();
        let dir = Dir::open_ambient_dir(tmp.path(), ambient_authority()).unwrap();

        let bytes = read_at_most(&dir.open("a.txt").unwrap(), 4).unwrap();
        assert_eq!(bytes, b"abcd");
        let error = read_at_most(&dir.open("a.txt").unwrap(), 3).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::FileTooLarge);
    }

    /// cap-std panics on the metadata of such a file, and the watcher calls
    /// `file_id` on its only thread.
    #[test]
    fn a_file_with_the_oldest_modified_time_has_an_id() {
        use rustix::fs::{AtFlags, CWD, Timespec, Timestamps, utimensat};
        let tmp = crate::workspace::tempdir();
        std::fs::create_dir(tmp.path().join("docs")).unwrap();
        let dir = Dir::open_ambient_dir(tmp.path(), ambient_authority()).unwrap();
        for path in ["a.md", "docs/a.md"] {
            let file = tmp.path().join(path);
            std::fs::write(&file, "").unwrap();
            let oldest = Timespec {
                tv_sec: i64::MIN,
                tv_nsec: 0,
            };
            let times = Timestamps {
                last_access: oldest,
                last_modification: oldest,
            };
            utimensat(CWD, &file, &times, AtFlags::empty()).unwrap();
            assert!(file_id(&dir, path).is_some(), "{path}");
        }
        assert_ne!(file_id(&dir, "a.md"), file_id(&dir, "docs/a.md"));
        assert_eq!(file_id(&dir, "none.md"), None);
    }

    #[test]
    fn two_saves_from_one_version_let_one_through() {
        let tmp = crate::workspace::tempdir();
        std::fs::create_dir(tmp.path().join("history")).unwrap();
        let dir = Dir::open_ambient_dir(tmp.path(), ambient_authority()).unwrap();
        let history = dir.open_dir("history").unwrap();
        let contents = ["a".repeat(1 << 20), "b".repeat(1 << 20)];
        // Without the lock, both saves pass the check in most rounds.
        for _ in 0..20 {
            dir.write("a.md", "old\n").unwrap();
            let barrier = std::sync::Barrier::new(2);
            let saved = std::thread::scope(|scope| {
                let saves = contents.clone().map(|content| {
                    let (dir, history, barrier) = (&dir, &history, &barrier);
                    scope.spawn(move || {
                        barrier.wait();
                        save(
                            dir,
                            || history.try_clone(),
                            20,
                            "a.md",
                            &content,
                            &version(b"old\n"),
                        )
                    })
                });
                saves.map(|save| save.join().unwrap().is_ok())
            });

            assert_eq!(saved.iter().filter(|ok| **ok).count(), 1);
            assert!(contents.contains(&dir.read_to_string("a.md").unwrap()));
        }
    }

    #[test]
    fn a_file_renamed_over_during_the_save_is_left_alone() {
        let tmp = crate::workspace::tempdir();
        std::fs::create_dir(tmp.path().join("history")).unwrap();
        let dir = Dir::open_ambient_dir(tmp.path(), ambient_authority()).unwrap();
        dir.write("a.md", "old\n").unwrap();
        // Another editor saves by rename while mdame opens the history.
        let history = || {
            dir.write("new.md", "theirs\n")?;
            dir.rename("new.md", &dir, "a.md")?;
            dir.open_dir("history")
        };
        let saved = save(&dir, history, 20, "a.md", "ours\n", &version(b"old\n"));

        assert!(matches!(saved, Err(SaveError::Changed)));
        assert_eq!(dir.read_to_string("a.md").unwrap(), "theirs\n");
    }

    #[test]
    fn a_file_renamed_over_after_the_open_is_opened_again() {
        let tmp = crate::workspace::tempdir();
        let dir = Dir::open_ambient_dir(tmp.path(), ambient_authority()).unwrap();
        dir.write("a.md", "old\n").unwrap();
        let stop = AtomicBool::new(false);
        let failed = std::thread::scope(|scope| {
            scope.spawn(|| {
                while !stop.load(Ordering::Relaxed) {
                    dir.write("new.md", "theirs\n").unwrap();
                    dir.rename("new.md", &dir, "a.md").unwrap();
                }
            });
            // Without the second open, about one in three fails.
            let failed = (0..2000).filter_map(|_| source(&dir, "a.md").err()).next();
            stop.store(true, Ordering::Relaxed);
            failed
        });

        assert!(failed.is_none(), "{failed:?}");
    }

    #[test]
    fn a_hidden_root_edits_only_markdown() {
        let tmp = crate::workspace::tempdir();
        let root = tmp.path().join(".claude");
        std::fs::create_dir(&root).unwrap();
        let dir = Dir::open_ambient_dir(&root, ambient_authority()).unwrap();
        dir.write("settings.json", "{}\n").unwrap();
        dir.write("plan.md", "# Plan\n").unwrap();

        assert!(view(&dir, "plan.md").unwrap().editable);
        assert!(!view(&dir, "settings.json").unwrap().editable);
        let saved = save(
            &dir,
            || {
                dir.create_dir_all("history")
                    .and_then(|()| dir.open_dir("history"))
            },
            20,
            "settings.json",
            "{\"x\": 1}\n",
            &version(b"{}\n"),
        );
        assert!(
            matches!(&saved, Err(SaveError::Io(error)) if error.kind() == ErrorKind::Unsupported),
            "{saved:?}"
        );
        assert_eq!(dir.read_to_string("settings.json").unwrap(), "{}\n");
        let created = create(&dir, "hooks.json").unwrap_err();
        assert_eq!(created.kind(), ErrorKind::Unsupported);
        assert!(create(&dir, "notes.md").is_ok());
    }

    // macOS refuses a name that is not UTF-8.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_root_whose_path_is_not_utf8_edits_its_files() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        let tmp = crate::workspace::tempdir();
        let root = tmp.path().join(OsStr::from_bytes(b"caf\xe9"));
        std::fs::create_dir(&root).unwrap();
        let dir = Dir::open_ambient_dir(&root, ambient_authority()).unwrap();
        dir.write("a.md", "# A\n").unwrap();

        assert!(view(&dir, "a.md").unwrap().editable);
        assert!(create(&dir, "b.md").is_ok());
    }

    #[test]
    fn version_follows_the_content() {
        assert_eq!(version(b"# A\n"), version(b"# A\n"));
        assert_ne!(version(b"# A\n"), version(b"# B\n"));
        assert_eq!(version(b"").len(), 16);
    }
}
