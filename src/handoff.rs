//! The handoff: `mdame <path>`, where a running mdame serves that path,
//! opens a tab on that mdame instead of a second server.
//!
//! Each mdame on loopback listens on a Unix socket in the state folder,
//! not on its TCP port: a request carries the token, and a port that
//! another program holds now would get it. Each side takes the other only
//! if the kernel says that it runs as the same user: the rights of a folder
//! on the way may let another account put a socket there, or connect to
//! one. The token keeps out a process of this user that cannot read it,
//! such as an agent in a sandbox that cannot deny a connect to a socket.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, ErrorKind, Write as _};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use cap_std::fs::Dir;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::time::timeout;

use crate::app::{self, Access, AppState, Args, OPENED_CODE_LIFE, OpenCode, PRINTED_CODE_LIFE};
use crate::config::make_private;
use crate::error::io_message;
use crate::token::{new_token, read_token, refused_because, same_secret, token_path};
use crate::workspace::{fd_path, in_git_or_mdame};

/// The longest request line, newline included. A canonical path takes 4 KiB
/// at most, and 24 KiB once escaped in JSON.
pub const LINE_LIMIT: usize = 64 * 1024;
/// A client that sends nothing must not hold a task for good.
const SERVER_WAIT: Duration = Duration::from_secs(2);
/// A mdame stopped with Ctrl+Z accepts a connection but never answers: a
/// command must not wait for it long.
const CLIENT_WAIT: Duration = Duration::from_secs(1);
/// The room in `sun_path` of `sockaddr_un`, with its final NUL.
const SOCKET_PATH_ROOM: usize = if cfg!(target_os = "macos") { 104 } else { 108 };

#[derive(Serialize, Deserialize)]
struct Request {
    path: String,
    /// Whether the command prints the URL rather than open a browser on it:
    /// a person may open a printed URL minutes later. A request with none
    /// opens the URL.
    #[serde(default)]
    print: bool,
    /// The token of the state folder: a request without it gets no code.
    #[serde(default)]
    token: String,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reply {
    /// Opens the path in that mdame, through a one-use code.
    Url(String),
    Refused(String),
}

/// What the running mdames answer to a command.
#[derive(Debug, PartialEq)]
pub enum Found {
    /// The URL of the first mdame that serves the path.
    Url(String),
    /// None serves the path, and one or more refused the token: they hold
    /// another token, and one of them may serve the path.
    TokenRefused,
    /// None serves the path.
    Unserved,
}

/// The folder of the sockets in the state folder, one per running mdame.
const INSTANCES: &str = "instances";

/// The refusal of a request without the current token. It names no secret,
/// as the 403 of the HTTP requests. The command tells it from the other
/// refusals by this text.
const WRONG_TOKEN: &str = "missing or wrong token";

/// Whether the command asks for no server of its own: a port, an address
/// or `--read-only` each need a new mdame.
pub fn may_hand_off(args: &Args) -> bool {
    args.port.is_none() && args.host.is_none() && !args.read_only
}

/// Opens the path of `args` in a running mdame that serves it, if the
/// command may hand off. `Ok(true)` if one did. With `--reuse`, no mdame
/// that serves it is an error, and so is a token file that the command
/// cannot read or refuses: no mdame takes a request without the token.
/// A missing token file is not such an error: the command still asks.
pub async fn hand_off(args: &Args, state_dir: &Path) -> Result<bool, String> {
    if !may_hand_off(args) {
        return Ok(false);
    }
    let path = args
        .path
        .canonicalize()
        .map_err(|error| format!("{}: {}", args.path.display(), io_message(&error)))?;
    let print = args.no_open || !app::can_show_browser();
    let file = token_path(state_dir);
    let token = match read_token(&file) {
        Ok(token) => Some(token),
        // The user may delete the file to revoke the token, so a mdame may
        // run with no file. Each mdame refuses the empty token: `--reuse`
        // then asks to restart it, rather than say that none runs.
        Err(error) if error.kind() == ErrorKind::NotFound => {
            tracing::debug!("{}: {}", file.display(), io_message(&error));
            None
        }
        Err(error) if !args.reuse => {
            // The start that comes next warns about the same file.
            tracing::debug!("no handoff: {}: {}", file.display(), io_message(&error));
            return Ok(false);
        }
        Err(error) => return Err(unusable_token(&path, &file, &error)),
    };
    let sent = token.as_deref().unwrap_or_default();
    match find(state_dir, &path, sent, print).await {
        Found::Url(url) => {
            show(&url, &path, print, args.no_open);
            Ok(true)
        }
        _ if !args.reuse => Ok(false),
        Found::TokenRefused => Err(format!(
            "if a mdame serves {}, restart it first: a running mdame refused \
             the token, which changed after that mdame started",
            place(&path)
        )),
        // A sandbox may put an empty folder in place of the state folder,
        // which the command cannot tell from a state folder where no mdame
        // ran.
        Found::Unserved if token.is_none() => Err(format!(
            "open {} in mdame yourself, or start mdame {}: this command found \
             no token and no mdame to ask, maybe because a sandbox hides the \
             state folder {}",
            path.display(),
            if path.is_dir() {
                "in it"
            } else {
                "in a folder that holds it"
            },
            state_dir.display()
        )),
        Found::Unserved => Err(format!(
            "start mdame in {} first: no running mdame serves it",
            place(&path)
        )),
    }
}

/// The error of `--reuse` for a token `file` that the command cannot open,
/// or that a check refuses. It does not ask to let the command read the
/// file: a command that reads it gives its caller, such as an agent, a code
/// in the URL that it prints, and the code gives the token. Nor does it ask
/// to delete a refused file: a start warns about that file already, and a
/// sandbox may put a file such as `/dev/null` in place of a good one, whose
/// deletion would lock every browser out.
fn unusable_token(path: &Path, file: &Path, error: &io::Error) -> String {
    let (path, file) = (path.display(), file.display());
    if let Some(why) = refused_because(error) {
        return format!(
            "open {path} in mdame yourself: this command cannot use the token file {file}: {why}"
        );
    }
    format!(
        "open {path} in mdame yourself: this command cannot read the token, \
         which a running mdame needs and which a sandboxed agent must not \
         get: {file}: {}",
        io_message(error)
    )
}

/// Where a mdame serves `path`, a canonical path, for a message.
fn place(path: &Path) -> String {
    if path.is_dir() {
        path.display().to_string()
    } else {
        format!("a folder that holds {}", path.display())
    }
}

/// Opens the browser on `url`, as a first start does, or prints it if
/// `print`. Not println: a closed stdout must not stop the command with a
/// panic.
fn show(url: &str, path: &Path, print: bool, no_open: bool) {
    let mut out = io::stdout();
    if !print && app::open_browser(url) {
        let (origin, path) = (origin(url), path.display());
        let _ = writeln!(out, "mdame on {origin} opened {path}");
        return;
    }
    let _ = writeln!(out, "mdame on {url}");
    if print && !no_open {
        tracing::info!("no display: open the URL above in a browser");
    }
}

/// `http://127.0.0.1:4891` of `http://127.0.0.1:4891/view/a.md?c=…`.
fn origin(url: &str) -> &str {
    url.match_indices('/')
        .nth(2)
        .map_or(url, |(slash, _)| &url[..slash])
}

/// Asks each running mdame for a URL that opens `path`: the first that
/// serves it answers. `token` is the token of the state folder, which each
/// mdame checks. `print` says that the command prints the URL.
pub async fn find(state_dir: &Path, path: &Path, token: &str, print: bool) -> Found {
    let Some(path) = path.to_str() else {
        tracing::debug!("no handoff: the path is not UTF-8");
        return Found::Unserved;
    };
    let mut found = Found::Unserved;
    for (port, socket) in sockets(&state_dir.join(INSTANCES)) {
        let shown = socket.display();
        match ask(&socket, path, token, print).await {
            Ok(Reply::Url(url)) if is_url_of(port, &url) => return Found::Url(url),
            Ok(Reply::Url(url)) => tracing::debug!("{shown}: not a URL of that mdame: {url}"),
            Ok(Reply::Refused(reason)) => {
                tracing::debug!("{shown}: {reason}");
                if reason == WRONG_TOKEN {
                    found = Found::TokenRefused;
                }
            }
            // It may belong to a live process of another user: it stays.
            Err(error) if error.kind() == ErrorKind::PermissionDenied => {
                tracing::warn!("{shown}: skipped: {}", io_message(&error));
            }
            // A refused connect may be a socket left by a crash or a Ctrl+C,
            // which the next mdame on that port replaces. The command removes
            // nothing: a mdame may be about to listen on it, and a link may
            // put another file under that name.
            Err(error) => tracing::debug!("{shown}: skipped: {}", io_message(&error)),
        }
    }
    found
}

/// Whether `url` is a page of the mdame on `port`. A page on another port
/// of loopback would get the token's cookie: a browser sends a cookie to
/// each port of its host.
fn is_url_of(port: u16, url: &str) -> bool {
    ["127.0.0.1", "[::1]", "localhost"]
        .iter()
        .any(|host| url.starts_with(&format!("http://{host}:{port}/")))
}

/// The sockets of `dir`, with their ports, by port. Only sockets: a link
/// on the way may lead `dir` to a folder of the user's files.
fn sockets(dir: &Path) -> Vec<(u16, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut sockets: Vec<(u16, PathBuf)> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            if !entry.file_type().ok()?.is_socket() {
                return None;
            }
            let name = entry.file_name();
            let port = name.to_str()?.strip_suffix(".sock")?.parse().ok()?;
            let path = dir.join(name);
            fits(&path).then_some((port, path))
        })
        .collect();
    sockets.sort();
    sockets
}

fn fits(socket: &Path) -> bool {
    let fits = socket.as_os_str().len() < SOCKET_PATH_ROOM;
    if !fits {
        tracing::debug!(
            "no handoff: the path is too long for a socket: {}",
            socket.display()
        );
    }
    fits
}

/// Sends one request to the mdame of `socket`. A process of another user
/// there gets nothing, neither the path nor the token, and its answer is
/// never read.
pub async fn ask(socket: &Path, path: &str, token: &str, print: bool) -> io::Result<Reply> {
    timeout(CLIENT_WAIT, async {
        let mut stream = UnixStream::connect(socket).await?;
        same_user(our_uid(), peer_uid(&stream), overflow_uid())
            .map_err(|reason| io::Error::new(ErrorKind::PermissionDenied, reason))?;
        let request = Request {
            path: path.into(),
            print,
            token: token.into(),
        };
        stream.write_all(&json_line(&request)).await?;
        let line = read_line(&mut stream).await?;
        Ok(serde_json::from_slice(&line)?)
    })
    .await?
}

/// Listens on `<state folder>/instances/<port>.sock`, for the commands
/// that hand a path to this mdame. Gives the path of the socket.
pub fn listen(state_dir: &Path, app: Arc<AppState>) -> Option<PathBuf> {
    match bind(state_dir, app.addr.port()) {
        Ok(Some((listener, socket))) => {
            tokio::spawn(accept(listener, app));
            Some(socket)
        }
        Ok(None) => None,
        Err(reason) => {
            tracing::warn!("other mdame commands cannot open their files here: {reason}");
            None
        }
    }
}

/// `Ok(None)` if the path of the socket is too long.
fn bind(state_dir: &Path, port: u16) -> Result<Option<(UnixListener, PathBuf)>, String> {
    let failed =
        |path: &Path, error: io::Error| format!("{}: {}", path.display(), io_message(&error));
    let instances = state_dir.join(INSTANCES);
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&instances)
        .map_err(|error| failed(&instances, error))?;
    // The check of the user of each connection keeps other users out.
    // Private folders also hide the ports from them. The folders may be
    // older than this mdame, and open to a group.
    for dir in [state_dir, instances.as_path()] {
        if let Err(reason) = make_private(dir) {
            tracing::warn!("handoff: {reason}");
        }
    }
    let socket = instances.join(format!("{port}.sock"));
    if !fits(&socket) {
        return Ok(None);
    }
    // The bind of the TCP port proves that no other mdame holds that port
    // on this address, so a socket of the same name is stale. A mdame on
    // the same port of the other loopback address loses its socket here:
    // a known limit. Another file makes the bind fail.
    if fs::symlink_metadata(&socket).is_ok_and(|metadata| metadata.file_type().is_socket())
        && let Err(error) = fs::remove_file(&socket)
        && error.kind() != ErrorKind::NotFound
    {
        return Err(failed(&socket, error));
    }
    let listener = UnixListener::bind(&socket).map_err(|error| failed(&socket, error))?;
    // A connect needs the right to write in the socket, which a umask of
    // 002 or 000 gives to a group or to others.
    if let Err(error) = fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)) {
        tracing::warn!("handoff: {}", failed(&socket, error));
    }
    Ok(Some((listener, socket)))
}

async fn accept(listener: UnixListener, app: Arc<AppState>) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                tokio::spawn(answer(stream, app.clone()));
            }
            Err(error) => {
                tracing::debug!("handoff: {}", io_message(&error));
                // Such as too many open files: a retry at once fails again.
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    }
}

async fn answer(mut stream: UnixStream, app: Arc<AppState>) {
    // The folder and the socket keep other users out, unless their rights
    // changed. Root gets past them in any case.
    if let Err(reason) = same_user(our_uid(), peer_uid(&stream), overflow_uid()) {
        tracing::warn!("handoff: closed a connection with no answer: {reason}");
        return;
    }
    let reply = match timeout(SERVER_WAIT, read_line(&mut stream)).await {
        Ok(Ok(line)) => reply(app, &line).await,
        Ok(Err(error)) => Reply::Refused(io_message(&error)),
        Err(_) => Reply::Refused(format!("no request within {} s", SERVER_WAIT.as_secs())),
    };
    // A client that went away needs no answer.
    let _ = timeout(SERVER_WAIT, stream.write_all(&json_line(&reply))).await;
}

fn our_uid() -> u32 {
    rustix::process::getuid().as_raw()
}

/// The uid that Linux gives, in a user namespace, for each uid that the
/// namespace does not map: `getuid` and `SO_PEERCRED` alike. macOS has no
/// such uid.
fn overflow_uid() -> Option<u32> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let uid = fs::read_to_string("/proc/sys/kernel/overflowuid")
        .ok()
        .and_then(|uid| uid.trim().parse().ok());
    Some(uid.unwrap_or(65534))
}

/// The uid of the process at the other end of `stream`, as the kernel saw
/// it at the connect or the listen of that process: the process cannot
/// choose it.
fn peer_uid(stream: &UnixStream) -> io::Result<u32> {
    stream.peer_cred().map(|cred| cred.uid())
}

/// Whether the process at the other end of a socket, of uid `peer`, may
/// take part in a handoff with this process, of uid `ours`: only if it runs
/// as the same user. A process of another user could otherwise send the
/// browser to a page of its own, or get a code that opens this mdame.
/// The `overflow` uid stands for any user that the namespace does not map,
/// so it names no user, on either side.
fn same_user(ours: u32, peer: io::Result<u32>, overflow: Option<u32>) -> Result<(), String> {
    let unmapped = |uid| {
        format!(
            "the overflow uid {uid}, which stands for any user that this user \
             namespace does not map"
        )
    };
    match peer {
        _ if overflow == Some(ours) => Err(format!(
            "the user of this process is unknown: it runs as {}",
            unmapped(ours)
        )),
        Ok(peer) if overflow == Some(peer) => Err(format!(
            "the user of its process is unknown: it runs as {}",
            unmapped(peer)
        )),
        Ok(peer) if peer == ours => Ok(()),
        Ok(peer) => Err(format!(
            "its process runs as the uid {peer}, not as this user, uid {ours}"
        )),
        Err(error) => Err(format!(
            "the user of its process is unknown: {}",
            io_message(&error)
        )),
    }
}

/// `value` as one line of JSON.
fn json_line(value: &impl Serialize) -> Vec<u8> {
    let mut line = serde_json::to_vec(value).expect("a request or a reply is strings");
    line.push(b'\n');
    line
}

/// One line, up to `LINE_LIMIT` bytes. A longer line is an error that
/// says so.
async fn read_line(read: impl AsyncRead + Unpin) -> io::Result<Vec<u8>> {
    let mut line = Vec::new();
    let limit = LINE_LIMIT as u64 + 1;
    BufReader::new(read.take(limit))
        .read_until(b'\n', &mut line)
        .await?;
    if line.len() > LINE_LIMIT {
        let kib = LINE_LIMIT / 1024;
        let reason = format!("the line is over {kib} KiB");
        return Err(io::Error::new(ErrorKind::InvalidData, reason));
    }
    Ok(line)
}

async fn reply(app: Arc<AppState>, line: &[u8]) -> Reply {
    let Request { path, print, token } = match serde_json::from_slice(line) {
        Ok(request) => request,
        Err(error) => return Reply::Refused(format!("not a request: {error}")),
    };
    let lock = || app.access.lock().unwrap_or_else(PoisonError::into_inner);
    // Before the path: a request without the token learns nothing, not
    // even which paths this mdame serves.
    if !is_token(&lock(), &token) {
        return wrong_token();
    }
    let life = if print {
        PRINTED_CODE_LIFE
    } else {
        OPENED_CODE_LIFE
    };
    let served = app.clone();
    let resolved = tokio::task::spawn_blocking(move || resolve(&served.workspace.dir, &path)).await;
    let (page, shown) = match resolved {
        Ok(Ok(resolved)) => resolved,
        Ok(Err(reason)) => return Reply::Refused(reason),
        Err(error) => return Reply::Refused(error.to_string()),
    };
    let Ok(code) = new_token() else {
        return Reply::Refused("the OS gave no random bytes".into());
    };
    {
        let mut access = lock();
        // A theft may have replaced the token while the path resolved.
        if !is_token(&access, &token) {
            return wrong_token();
        }
        // An unused code past its life lets nothing in, so it goes. A used
        // code stays until a second use, which finds a theft: each handoff
        // whose URL a browser opens still adds a code for the life of the
        // process.
        let codes = &mut access.open_codes;
        codes.retain(|code| code.used || code.is_live());
        codes.push(OpenCode::new(code.clone(), life));
    }
    tracing::info!("opened {shown} for another mdame command");
    Reply::Url(app::code_url(app.addr, &page, &code))
}

/// Whether `token` is the token of `access`, compared as the guard of the
/// HTTP requests does. A `None` token turns the check off, as there.
fn is_token(access: &Access, token: &str) -> bool {
    access
        .token
        .as_deref()
        .is_none_or(|current| same_secret(token, current))
}

fn wrong_token() -> Reply {
    tracing::debug!("handoff: refused: {WRONG_TOKEN}");
    Reply::Refused(WRONG_TOKEN.into())
}

/// The page that shows the path that a client asked for, and the name of
/// that path for the log. `dir` is the root that this mdame serves.
fn resolve(dir: &Dir, asked: &str) -> Result<(String, String), String> {
    let root = root_now(dir)
        .map_err(|error| format!("the folder of this mdame: {}", io_message(&error)))?;
    let path =
        fs::canonicalize(asked).map_err(|error| format!("{asked}: {}", io_message(&error)))?;
    let is_file = fs::metadata(&path).is_ok_and(|metadata| metadata.is_file());
    let page = page(&root, &path, is_file)?;
    let shown = match path.strip_prefix(&root) {
        Ok(relative) if !relative.as_os_str().is_empty() => relative,
        _ => &root,
    };
    Ok((page, shown.display().to_string()))
}

/// Where the root is now: the path of the start may now lead to another
/// folder, and the files that mdame serves are those of `dir`. A deleted
/// root gives `NotFound`.
fn root_now(dir: &Dir) -> io::Result<PathBuf> {
    let root = fd_path(dir)?;
    // macOS names a deleted file by its old path, which a new folder may
    // have now. Not every file system gives a deleted folder a link count
    // of 0.
    let (now, served) = (rustix::fs::stat(&root)?, rustix::fs::fstat(dir)?);
    if (now.st_dev, now.st_ino) != (served.st_dev, served.st_ino) {
        return Err(io::Error::new(ErrorKind::NotFound, "deleted"));
    }
    Ok(root)
}

/// The page that shows `path`, a canonical path: the root folder, or a file
/// in it. A subfolder makes a workspace of its own.
fn page(root: &Path, path: &Path, is_file: bool) -> Result<String, String> {
    if path == root {
        return Ok(String::new());
    }
    let relative = path
        .strip_prefix(root)
        .map_err(|_| "outside the folder of this mdame".to_owned())?;
    if !is_file {
        return Err("not a file: a subfolder makes a workspace of its own".into());
    }
    if in_git_or_mdame(relative) {
        return Err("mdame does not open a file in .git or .mdame".into());
    }
    let relative = relative.to_str().ok_or("the path is not UTF-8")?;
    Ok(format!("view/{}", encode_path(relative)))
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

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn args(line: &[&str]) -> Args {
        Args::try_parse_from([&["mdame"], line].concat()).unwrap()
    }

    #[test]
    fn only_a_command_that_asks_for_no_server_of_its_own_hands_off() {
        let cases: [(&[&str], bool); 9] = [
            (&[], true),
            (&["docs/plan.md"], true),
            (&["--no-open", "-v"], true),
            (&["--reuse", "a.md"], true),
            (&["-p", "5000"], false),
            // The default port, given: the command asks for that port.
            (&["-p", "4891"], false),
            (&["-H", "127.0.0.1"], false),
            (&["--host", "0.0.0.0"], false),
            (&["--read-only"], false),
        ];
        for (line, expected) in cases {
            assert_eq!(may_hand_off(&args(line)), expected, "{line:?}");
        }
    }

    #[test]
    fn reuse_conflicts_with_the_flags_of_a_new_server() {
        for flag in [&["-p", "5000"][..], &["-H", "::1"], &["--read-only"]] {
            let line = [&["mdame", "--reuse"], flag].concat();
            assert!(Args::try_parse_from(&line).is_err(), "{flag:?}");
        }
    }

    #[test]
    fn a_path_is_percent_encoded_but_its_slashes() {
        let cases = [
            ("a.md", "a.md"),
            ("docs/plan-2_v1~.md", "docs/plan-2_v1~.md"),
            ("a b#c?.md", "a%20b%23c%3F.md"),
            ("é/100%.md", "%C3%A9/100%25.md"),
            ("x&t=1+y.md", "x%26t%3D1%2By.md"),
        ];
        for (path, expected) in cases {
            assert_eq!(encode_path(path), expected, "{path}");
        }
    }

    #[test]
    fn a_mdame_serves_its_root_and_the_files_in_it() {
        let root = Path::new("/ws");
        let cases = [
            ("/ws", false, Ok("")),
            ("/ws/a.md", true, Ok("view/a.md")),
            ("/ws/docs/a b.md", true, Ok("view/docs/a%20b.md")),
            ("/ws/.claude/plan.md", true, Ok("view/.claude/plan.md")),
            ("/ws/docs", false, Err("not a file")),
            ("/ws/.git/config", true, Err(".git")),
            ("/ws/.MDAME/history/a.md", true, Err(".git")),
            ("/wsx/a.md", true, Err("outside")),
            ("/a.md", true, Err("outside")),
        ];
        for (path, is_file, expected) in cases {
            let got = page(root, Path::new(path), is_file);
            match (got, expected) {
                (Ok(page), Ok(expected)) => assert_eq!(page, expected, "{path}"),
                (Err(reason), Err(part)) => assert!(reason.contains(part), "{path}: {reason}"),
                (got, _) => panic!("{path}: {got:?}"),
            }
        }
    }

    #[test]
    fn the_origin_is_the_url_up_to_its_path() {
        let url = "http://127.0.0.1:4891/view/a.md?c=x";
        assert_eq!(origin(url), "http://127.0.0.1:4891");
        assert_eq!(origin("http://[::1]:4891/?c=x"), "http://[::1]:4891");
    }

    #[test]
    fn a_reply_is_one_json_object() {
        let url = Reply::Url("http://127.0.0.1:4891/?c=x".into());
        let json = serde_json::to_string(&url).unwrap();
        assert_eq!(json, r#"{"url":"http://127.0.0.1:4891/?c=x"}"#);
        let refused = serde_json::to_string(&Reply::Refused("no".into())).unwrap();
        assert_eq!(refused, r#"{"refused":"no"}"#);
    }

    #[test]
    fn only_a_process_of_the_same_user_takes_part_in_a_handoff() {
        for overflow in [None, Some(65534)] {
            assert_eq!(same_user(1000, Ok(1000), overflow), Ok(()));
            // Root too: the handoff is between the processes of one user.
            for peer in [0, 1001] {
                let reason = same_user(1000, Ok(peer), overflow).unwrap_err();
                assert!(reason.contains(&format!("uid {peer},")), "{reason}");
            }
            let error = io::Error::other("no credentials");
            let unknown = same_user(1000, Err(error), overflow);
            assert!(unknown.unwrap_err().contains("no credentials"));
        }
        // macOS has no overflow uid: 65534 is the uid of nobody.
        assert_eq!(same_user(65534, Ok(65534), None), Ok(()));
    }

    /// In a user namespace, the kernel gives the overflow uid for each uid
    /// that the namespace does not map: two such processes may be of two
    /// users.
    #[test]
    fn the_overflow_uid_counts_as_an_unknown_user() {
        let cases = [(65534, 65534), (1000, 65534), (65534, 1000)];
        for (ours, peer) in cases {
            let reason = same_user(ours, Ok(peer), Some(65534)).unwrap_err();
            assert!(reason.contains("overflow uid 65534"), "{reason}");
        }
        let reason = same_user(4242, Ok(4242), Some(4242)).unwrap_err();
        assert!(reason.contains("overflow uid 4242"), "{reason}");
    }

    #[test]
    fn a_socket_path_must_fit_in_sockaddr_un() {
        assert!(fits(Path::new(
            "/home/me/.local/state/mdame/instances/4891.sock"
        )));
        let long = format!("/{}/4891.sock", "a".repeat(100));
        assert!(!fits(Path::new(&long)));
    }
}
