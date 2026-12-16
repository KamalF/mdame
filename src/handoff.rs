//! The handoff: `mdame <path>`, where a running mdame serves that path,
//! opens a tab on that mdame instead of a second server.
//!
//! The two sides meet in `<state folder>/instances`, which only this user
//! can enter. Each mdame on 127.0.0.1 or ::1 keeps a file there that names
//! the folder that it serves, and holds a lock on it for as long as it runs.
//! A command whose path is in that folder leaves a one-use code for that
//! mdame, as an empty file, then opens the URL with the code. The mdame
//! takes the code when the browser comes. So mdame listens for no command,
//! and a process that a sandbox keeps out of the state folder finds no
//! mdame and makes no code.

use std::fmt::Write as _;
use std::fs::{self, File, TryLockError};
use std::io::{self, Write as _};
use std::net::SocketAddr;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use cap_std::fs::Dir;
use serde::{Deserialize, Serialize};

use crate::app::{self, Args, OPENED_CODE_LIFE, PRINTED_CODE_LIFE};
use crate::config::private_folder;
use crate::error::io_message;
use crate::token::{is_token, new_token, open_private};
use crate::workspace::in_git_or_mdame;

/// The folder where the two sides meet, in the state folder.
const INSTANCES: &str = "instances";

/// The folder that a mdame serves. Not its path: the folder may move, and
/// another one may take its path. The mdame holds the folder open, so no
/// other one gets its inode.
#[derive(Serialize, Deserialize)]
struct Root {
    dev: u64,
    ino: u64,
    machine: String,
}

impl Root {
    fn is_at(&self, path: &Path) -> bool {
        fs::metadata(path).is_ok_and(|found| (found.dev(), found.ino()) == (self.dev, self.ino))
    }
}

/// Tells apart two machines that share a home folder, with its locks, over
/// NFS. Not the host name: a container that shares the home folder has its
/// own. Only Linux gives it.
fn machine() -> String {
    fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default()
}

/// What a running mdame keeps in `instances`.
pub struct Instance {
    dir: PathBuf,
    addr: SocketAddr,
    /// The OS drops its lock when this mdame stops, however it stops.
    _locked: File,
}

impl Instance {
    /// Tells the commands that this mdame serves `root` at `addr`. The file
    /// has the address as its name: the bind of the port proves that no
    /// other mdame uses it.
    pub fn new(state_dir: &Path, addr: SocketAddr, root: &Dir) -> Result<Instance, String> {
        // Both: who can write in the state folder can replace `instances`.
        private_folder(state_dir)?;
        let dir = state_dir.join(INSTANCES);
        private_folder(&dir)?;
        // Those of the mdame that had this address before.
        drop_codes(&dir, addr);
        let path = dir.join(addr.to_string());
        let locked = || {
            let root = root.try_clone()?.into_std_file().metadata()?;
            let root = Root {
                dev: root.dev(),
                ino: root.ino(),
                machine: machine(),
            };
            // Locked and complete before it takes its name, so that no
            // command takes it for the file of a mdame that stopped.
            let new = dir.join(format!("{addr}.new"));
            let mut options = File::options();
            options.write(true).create_new(true).mode(0o600);
            let file = options.open(&new)?;
            file.try_lock()?;
            serde_json::to_writer(&file, &root)?;
            fs::rename(&new, &path)?;
            io::Result::Ok(file)
        };
        match locked() {
            Ok(_locked) => Ok(Instance { dir, addr, _locked }),
            Err(error) => Err(format!("{}: {}", path.display(), io_message(&error))),
        }
    }

    /// Whether a command left `code` for this mdame, and its time has not
    /// passed. Its file goes, so that the code opens once.
    pub fn take_code(&self, code: &str) -> bool {
        // Before the path: a client chose the text.
        if !is_token(code) {
            return false;
        }
        let path = code_file(&self.dir, self.addr, code);
        let end = open_private(&path).and_then(|file| file.metadata()?.modified());
        end.is_ok_and(|end| end > SystemTime::now()) && fs::remove_file(&path).is_ok()
    }

    /// Drops the codes that no browser came for yet.
    pub fn drop_codes(&self) {
        drop_codes(&self.dir, self.addr);
    }
}

/// The address is in the name, so that only the mdame there takes the code:
/// another one would not see that a code was used twice.
fn code_file(dir: &Path, addr: SocketAddr, code: &str) -> PathBuf {
    dir.join(format!("{addr}.{code}"))
}

/// Also drops the file that a crash of `Instance::new` left.
fn drop_codes(dir: &Path, addr: SocketAddr) {
    let prefix = format!("{addr}.");
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry
            .file_name()
            .as_encoded_bytes()
            .starts_with(prefix.as_bytes())
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Leaves a one-use code for the mdame at `addr`. The time of its file is
/// when the code ends.
fn leave_code(dir: &Path, addr: SocketAddr, life: Duration) -> io::Result<String> {
    let code = new_token().map_err(io::Error::other)?;
    let mut options = File::options();
    options.write(true).create_new(true).mode(0o600);
    let file = options.open(code_file(dir, addr, &code))?;
    file.set_modified(SystemTime::now() + life)?;
    Ok(code)
}

/// Whether the command asks for no server of its own: a port, an address
/// or `--read-only` each need a new mdame.
pub fn may_hand_off(args: &Args) -> bool {
    args.port.is_none() && args.host.is_none() && !args.read_only
}

/// Opens the path of `args` in a running mdame that serves it, if the
/// command may hand off. `Ok(true)` if one did. With `--reuse`, no such
/// mdame is an error.
pub fn hand_off(args: &Args, state_dir: &Path) -> Result<bool, String> {
    if !may_hand_off(args) {
        return Ok(false);
    }
    let path = args
        .path
        .canonicalize()
        .map_err(|error| format!("{}: {}", args.path.display(), io_message(&error)))?;
    let print = args.no_open || !app::can_show_browser();
    match find(state_dir, &path, print) {
        Ok((addr, url)) => {
            show(addr, &url, &path, print, args.no_open);
            Ok(true)
        }
        Err(reason) if args.reuse => Err(reason),
        Err(reason) => {
            tracing::debug!("no handoff: {reason}");
            Ok(false)
        }
    }
}

/// The address of the first running mdame that serves `path`, a canonical
/// path, and a URL that opens `path` there, once. `print` says that the
/// command prints the URL: a person may open it minutes later.
pub fn find(state_dir: &Path, path: &Path, print: bool) -> Result<(SocketAddr, String), String> {
    let dir = state_dir.join(INSTANCES);
    let (shown, shown_dir) = (path.display(), dir.display());
    let entries = fs::read_dir(&dir).into_iter().flatten().flatten();
    let served = entries.filter_map(|entry| {
        // The codes have no address as their name.
        let addr: SocketAddr = entry.file_name().to_str()?.parse().ok()?;
        Some((addr, page(&running(&entry.path())?, path)?))
    });
    let Some((addr, page)) = served.min() else {
        let place = match path.is_dir() {
            true => shown.to_string(),
            false => format!("a folder that holds {shown}"),
        };
        return Err(format!(
            "start mdame in {place} first: no running mdame serves it. \
             If a sandbox hides {shown_dir} from this command, open {shown} in mdame yourself"
        ));
    };
    let life = if print {
        PRINTED_CODE_LIFE
    } else {
        OPENED_CODE_LIFE
    };
    let code = leave_code(&dir, addr, life).map_err(|error| {
        format!(
            "open {shown} in mdame yourself: this command cannot write in {shown_dir}: {}",
            io_message(&error)
        )
    })?;
    Ok((addr, app::code_url(addr, &page, &code)))
}

/// The folder of the mdame whose file is at `path`, if it still runs: it
/// holds the lock of that file. Shared, so that two commands at once do not
/// take each other for a mdame.
fn running(path: &Path) -> Option<Root> {
    let file = open_private(path).ok()?;
    let Err(TryLockError::WouldBlock) = file.try_lock_shared() else {
        return None;
    };
    let root: Root = serde_json::from_reader(file).ok()?;
    (root.machine == machine()).then_some(root)
}

/// The page that shows `path`, a canonical path, in the mdame of `root`:
/// the root folder, or a file in it. A subfolder makes a workspace of its
/// own, and mdame opens no file in `.git` or `.mdame`.
fn page(root: &Root, path: &Path) -> Option<String> {
    let folder = path.ancestors().find(|folder| root.is_at(folder))?;
    let relative = path.strip_prefix(folder).ok()?;
    if relative.as_os_str().is_empty() {
        return Some(String::new());
    }
    if !path.is_file() || in_git_or_mdame(relative) {
        return None;
    }
    Some(format!("view/{}", encode_path(relative.to_str()?)))
}

/// Percent-encodes each byte of `path` but letters, digits, `-._~` and the
/// slashes between its names.
fn encode_path(path: &str) -> String {
    let mut encoded = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

/// Opens the browser on `url`, as a first start does, or prints it if
/// `print`. Not println: a closed stdout must not stop the command with a
/// panic.
fn show(addr: SocketAddr, url: &str, path: &Path, print: bool, no_open: bool) {
    let mut out = io::stdout();
    if !print && app::open_browser(url) {
        let _ = writeln!(out, "mdame on http://{addr} opened {}", path.display());
        return;
    }
    let _ = writeln!(out, "mdame on {url}");
    if print && !no_open {
        tracing::info!("no display: open the URL above in a browser");
    }
}
