//! The handoff: `mdame <path>`, where a running mdame serves that path,
//! opens a tab on that mdame instead of a second server.
//!
//! Each mdame on loopback listens on a Unix socket in the private state
//! folder, not on its TCP port: a request there would have to carry the
//! token, and a port that another program holds now would get it. Only the
//! same user can reach the folder, and only a mdame makes a socket there:
//! both sides check that no other account can write in it, or replace it
//! through a folder above.

use std::fmt::Write as _;
use std::fs;
use std::io::{self, ErrorKind, Write as _};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::time::timeout;

use crate::app::{self, AppState, Args, OPENED_CODE_LIFE, OpenCode, PRINTED_CODE_LIFE};
use crate::error::io_message;
use crate::safe_path::{make_private, private_folder, private_real_path};
use crate::token::new_token;
use crate::workspace::in_git_or_mdame;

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
    /// a person may open a printed URL minutes later. A command of an older
    /// build sends none, and opens the URL.
    #[serde(default)]
    print: bool,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Reply {
    /// Opens the path in that mdame, through a one-use code.
    Url(String),
    Refused(String),
}

/// The folder of the sockets in the state folder, one per running mdame.
const INSTANCES: &str = "instances";

/// Whether the command asks for no server of its own: a port, an address
/// or `--read-only` each need a new mdame.
pub fn may_hand_off(args: &Args) -> bool {
    args.port.is_none() && args.host.is_none() && !args.read_only
}

/// Opens the path of `args` in a running mdame that serves it, if the
/// command may hand off. `Ok(true)` if one did. With `--reuse`, no mdame
/// that serves it is an error.
pub async fn hand_off(args: &Args, state_dir: &Path) -> Result<bool, String> {
    if !may_hand_off(args) {
        return Ok(false);
    }
    let path = args
        .path
        .canonicalize()
        .map_err(|error| format!("{}: {}", args.path.display(), io_message(&error)))?;
    let print = args.no_open || !app::can_show_browser();
    match find(state_dir, &path, print).await {
        Ok(Some(url)) => {
            show(&url, &path, print, args.no_open);
            return Ok(true);
        }
        Ok(None) => {}
        Err(reason) if args.reuse => return Err(format!("no handoff: {reason}")),
        Err(reason) => {
            tracing::warn!("this command starts a new mdame: {reason}");
            return Ok(false);
        }
    }
    if !args.reuse {
        return Ok(false);
    }
    let place = if path.is_dir() {
        path.display().to_string()
    } else {
        format!("a folder that holds {}", path.display())
    };
    Err(format!(
        "start mdame in {place} first: no running mdame serves it"
    ))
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
/// serves it answers. `print` says that the command prints the URL.
pub async fn find(state_dir: &Path, path: &Path, print: bool) -> Result<Option<String>, String> {
    let Some(path) = path.to_str() else {
        tracing::debug!("no handoff: the path is not UTF-8");
        return Ok(None);
    };
    // Another account could otherwise put a socket of its own there, and
    // each command would send it a path, then open the URL that it answers.
    let Some(instances) = private_real_path(state_dir, INSTANCES)? else {
        return Ok(None);
    };
    for (port, socket) in sockets(&instances) {
        let shown = socket.display();
        match ask(&socket, path, print).await {
            Ok(Reply::Url(url)) if is_url_of(port, &url) => return Ok(Some(url)),
            Ok(Reply::Url(url)) => tracing::debug!("{shown}: not a URL of that mdame: {url}"),
            Ok(Reply::Refused(reason)) => tracing::debug!("{shown}: {reason}"),
            // No mdame listens there any more: it stopped without removing
            // the file, after a crash or a Ctrl+C.
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::ConnectionRefused | ErrorKind::NotFound
                ) =>
            {
                tracing::debug!("{shown}: removed: {}", io_message(&error));
                let _ = fs::remove_file(&socket);
            }
            Err(error) => tracing::debug!("{shown}: {}", io_message(&error)),
        }
    }
    Ok(None)
}

/// Whether `url` is a page of the mdame on `port`. A page on another port
/// of loopback would get the token's cookie: a browser sends a cookie to
/// each port of its host.
fn is_url_of(port: u16, url: &str) -> bool {
    ["127.0.0.1", "[::1]", "localhost"]
        .iter()
        .any(|host| url.starts_with(&format!("http://{host}:{port}/")))
}

/// The sockets of `dir`, with their ports, by port.
fn sockets(dir: &Path) -> Vec<(u16, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut sockets: Vec<(u16, PathBuf)> = entries
        .filter_map(|entry| {
            let name = entry.ok()?.file_name();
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

/// Sends one request to the mdame of `socket`.
pub async fn ask(socket: &Path, path: &str, print: bool) -> io::Result<Reply> {
    timeout(CLIENT_WAIT, async {
        let mut stream = UnixStream::connect(socket).await?;
        let request = Request {
            path: path.into(),
            print,
        };
        stream.write_all(&json_line(&request)).await?;
        let line = read_line(&mut stream).await?;
        Ok(serde_json::from_slice(&line)?)
    })
    .await?
}

/// Listens on `<state folder>/instances/<port>.sock`, for the commands
/// that hand a path to this mdame. Gives the real path of the socket.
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
    let real = private_folder(state_dir, Some(INSTANCES))?;
    // `instances/` may be older than this mdame, and open to a group.
    make_private(&real)?;
    let socket = real.join(format!("{port}.sock"));
    if !fits(&socket) {
        return Ok(None);
    }
    // The bind of the TCP port proves that no other mdame holds that port:
    // a file of the same name is stale.
    if let Err(error) = fs::remove_file(&socket)
        && error.kind() != ErrorKind::NotFound
    {
        return Err(failed(&socket, error));
    }
    let listener = UnixListener::bind(&socket).map_err(|error| failed(&socket, error))?;
    // A connect needs the right to write in the socket, which a umask of
    // 002 or 000 gives to a group or to others.
    fs::set_permissions(&socket, fs::Permissions::from_mode(0o600))
        .map_err(|error| failed(&socket, error))?;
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
    let reply = match timeout(SERVER_WAIT, read_line(&mut stream)).await {
        Ok(Ok(line)) => reply(&app, &line).await,
        Ok(Err(error)) => Reply::Refused(io_message(&error)),
        Err(_) => Reply::Refused(format!("no request within {} s", SERVER_WAIT.as_secs())),
    };
    // A client that went away needs no answer.
    let _ = timeout(SERVER_WAIT, stream.write_all(&json_line(&reply))).await;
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

async fn reply(app: &AppState, line: &[u8]) -> Reply {
    let request: Request = match serde_json::from_slice(line) {
        Ok(request) => request,
        Err(error) => return Reply::Refused(format!("not a request: {error}")),
    };
    let root = app.workspace.root.clone();
    let life = if request.print {
        PRINTED_CODE_LIFE
    } else {
        OPENED_CODE_LIFE
    };
    let resolved = tokio::task::spawn_blocking(move || resolve(&root, &request.path)).await;
    let (page, shown) = match resolved {
        Ok(Ok(resolved)) => resolved,
        Ok(Err(reason)) => return Reply::Refused(reason),
        Err(error) => return Reply::Refused(error.to_string()),
    };
    let Ok(code) = new_token() else {
        return Reply::Refused("the OS gave no random bytes".into());
    };
    {
        let mut access = app.access.lock().unwrap_or_else(PoisonError::into_inner);
        // An unused code past its life lets nothing in. Without this, each
        // handoff would add a code for good.
        let codes = &mut access.open_codes;
        codes.retain(|code| code.used || code.is_live());
        codes.push(OpenCode::new(code.clone(), life));
    }
    tracing::info!("opened {shown} for another mdame command");
    Reply::Url(app::code_url(app.addr, &page, &code))
}

/// The page that shows the path that a client asked for, and the name of
/// that path for the log.
fn resolve(root: &Path, asked: &str) -> Result<(String, String), String> {
    let path =
        fs::canonicalize(asked).map_err(|error| format!("{asked}: {}", io_message(&error)))?;
    let is_file = fs::metadata(&path).is_ok_and(|metadata| metadata.is_file());
    let page = page(root, &path, is_file)?;
    let shown = match path.strip_prefix(root) {
        Ok(relative) if !relative.as_os_str().is_empty() => relative,
        _ => root,
    };
    Ok((page, shown.display().to_string()))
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
    fn a_socket_path_must_fit_in_sockaddr_un() {
        assert!(fits(Path::new(
            "/home/me/.local/state/mdame/instances/4891.sock"
        )));
        let long = format!("/{}/4891.sock", "a".repeat(100));
        assert!(!fits(Path::new(&long)));
    }
}
