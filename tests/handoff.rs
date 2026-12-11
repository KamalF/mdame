mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use axum::http::{StatusCode, header};
use clap::Parser;
use common::{HOST, send_to};
use mdame::app::{Access, AppState, Args, OPENED_CODE_LIFE, PRINTED_CODE_LIFE};
use mdame::handoff::{self, Found, LINE_LIMIT, Reply};
use mdame::server::router;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

/// The token of the mdame of `running`, in the token file of its state
/// folder too.
const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// Puts `TOKEN` in the token file of the state folder `dir`, as a start
/// does.
fn keep_token(dir: &Path) {
    let file = dir.join("token");
    fs::write(&file, TOKEN).unwrap();
    chmod(&file, 0o600);
}

/// A mdame on 127.0.0.1:4891 with the token `TOKEN`, whose workspace is
/// `<dir>/ws`, and whose state folder is `<dir>`. Gives the folder of the
/// sockets, `<dir>/instances`.
fn running(files: &[(&str, &[u8])]) -> (TempDir, Arc<AppState>, PathBuf) {
    let dir = common::tempdir();
    keep_token(dir.path());
    let state = Arc::new(AppState {
        access: Mutex::new(Access {
            token: Some(TOKEN.into()),
            open_codes: Vec::new(),
        }),
        ..common::workspace(dir.path(), files)
    });
    let socket = handoff::listen(dir.path(), state.clone()).unwrap();
    let instances = dir.path().join("instances");
    assert_eq!(socket, instances.join("4891.sock"));
    (dir, state, instances)
}

/// The URL that a command finds for `path`, with the state folder `dir`.
async fn find(dir: &TempDir, path: &Path) -> Option<String> {
    match handoff::find(dir.path(), path, TOKEN, false).await {
        Found::Url(url) => Some(url),
        _ => None,
    }
}

fn ws(dir: &TempDir, path: &str) -> PathBuf {
    dir.path().join("ws").join(path).canonicalize().unwrap()
}

async fn ask(instances: &Path, path: &Path) -> Reply {
    let socket = instances.join("4891.sock");
    handoff::ask(&socket, path.to_str().unwrap(), TOKEN, false)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_file_in_the_root_gets_a_url_whose_code_opens_it() {
    let (dir, state, _instances) = running(&[("docs/plan.md", b"# Plan\n")]);
    let url = find(&dir, &ws(&dir, "docs/plan.md")).await.unwrap();

    let uri = url.strip_prefix("http://127.0.0.1:4891").unwrap();
    let (page, code) = uri.split_once("?c=").unwrap();
    assert_eq!(page, "/view/docs/plan.md");
    {
        let access = state.access.lock().unwrap();
        let opened = access.open_codes.last().unwrap();
        assert_eq!(
            (opened.code.as_str(), opened.life),
            (code, OPENED_CODE_LIFE)
        );
    }
    let app = router(state.clone());
    let response = send_to(&app, uri, &[HOST]).await;
    assert_eq!(response.status(), StatusCode::TEMPORARY_REDIRECT);
    let location = &response.headers()[header::LOCATION];
    assert_eq!(location, "http://127.0.0.1:4891/view/docs/plan.md");
    let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    assert!(
        cookie.starts_with(&format!("mdame_token_4891={TOKEN};")),
        "{cookie}"
    );
}

/// A person may open a printed URL later, as the URL that a first start
/// prints: its code lives as long. A request with no `print` opens the URL.
#[tokio::test]
async fn a_printed_url_gets_a_code_of_the_life_of_a_printed_url() {
    let (dir, state, instances) = running(&[("a.md", b"")]);
    let path = ws(&dir, "a.md");
    let life = || state.access.lock().unwrap().open_codes.last().unwrap().life;
    let no_open = ["mdame", "--no-open", "--reuse", path.to_str().unwrap()];
    let no_open = Args::try_parse_from(no_open).unwrap();
    assert_eq!(handoff::hand_off(&no_open, dir.path()).await, Ok(true));
    assert_eq!(life(), PRINTED_CODE_LIFE);

    let request = serde_json::json!({ "path": path, "token": TOKEN });
    let reply = reply_to(&instances, request).await;
    assert!(matches!(reply, Reply::Url(_)), "{reply:?}");
    assert_eq!(life(), OPENED_CODE_LIFE);
}

#[tokio::test]
async fn the_root_gets_the_first_page() {
    let (dir, _state, instances) = running(&[("a.md", b"")]);
    let Reply::Url(url) = ask(&instances, &ws(&dir, "")).await else {
        panic!("refused");
    };
    assert!(url.starts_with("http://127.0.0.1:4891/?c="), "{url}");
}

#[tokio::test]
async fn a_subfolder_and_a_path_outside_are_refused() {
    let (dir, _state, instances) = running(&[("docs/a.md", b"")]);
    let outside = dir.path().join("secret.md").canonicalize().unwrap();
    for path in [ws(&dir, "docs"), outside] {
        let reply = ask(&instances, &path).await;
        assert!(matches!(reply, Reply::Refused(_)), "{path:?}: {reply:?}");
        assert_eq!(find(&dir, &path).await, None, "{path:?}");
    }
}

#[tokio::test]
async fn the_url_encodes_a_space_and_a_hash() {
    let (dir, _state, _instances) = running(&[("a b#1.md", b"")]);
    let url = find(&dir, &ws(&dir, "a b#1.md")).await.unwrap();
    assert!(url.contains("/view/a%20b%231.md?c="), "{url}");
}

/// The `--reuse` command for `path`, with the state folder `dir`.
async fn reuse(dir: &TempDir, path: &Path) -> Result<bool, String> {
    let reuse = ["mdame", "--no-open", "--reuse", path.to_str().unwrap()];
    let reuse = Args::try_parse_from(reuse).unwrap();
    handoff::hand_off(&reuse, dir.path()).await
}

/// mdame serves the folder that it opened, wherever it is now. A new
/// folder at the old path is not that folder: a URL there would show and
/// edit the files of the old one.
#[tokio::test]
async fn a_moved_root_serves_its_new_path_and_not_the_old_one() {
    let (dir, _state, instances) = running(&[("a.md", b"# OLD\n")]);
    fs::rename(dir.path().join("ws"), dir.path().join("ws.bak")).unwrap();
    fs::create_dir(dir.path().join("ws")).unwrap();
    fs::write(dir.path().join("ws/a.md"), "# NEW\n").unwrap();

    let new = ws(&dir, "a.md");
    let reply = ask(&instances, &new).await;
    assert!(matches!(reply, Reply::Refused(_)), "{reply:?}");
    assert!(reuse(&dir, &new).await.is_err());
    let moved = dir.path().join("ws.bak/a.md").canonicalize().unwrap();
    let url = find(&dir, &moved).await.unwrap();
    assert!(url.contains("/view/a.md?c="), "{url}");
}

/// A deleted root serves no path: the command starts a new mdame, or
/// `--reuse` fails, rather than open a tab that finds no file.
#[tokio::test]
async fn a_deleted_root_serves_no_path() {
    let (dir, _state, instances) = running(&[("a.md", b"# OLD\n")]);
    fs::remove_dir_all(dir.path().join("ws")).unwrap();
    fs::create_dir(dir.path().join("ws")).unwrap();
    fs::write(dir.path().join("ws/a.md"), "# NEW\n").unwrap();

    for path in [ws(&dir, "a.md"), ws(&dir, "")] {
        let reply = ask(&instances, &path).await;
        let Reply::Refused(reason) = reply else {
            panic!("{path:?}: {reply:?}");
        };
        assert!(reason.starts_with("the folder of this mdame"), "{reason}");
        assert!(reuse(&dir, &path).await.is_err(), "{path:?}");
    }
}

/// No mdame listens on a socket left by a crash or a Ctrl+C. The command
/// removes nothing: a link may lead `instances` to other files, and a mdame
/// that starts on that port may have made the socket a moment ago.
#[tokio::test]
async fn the_client_skips_a_stale_socket_and_removes_nothing() {
    let (dir, _state, instances) = running(&[("a.md", b"")]);
    let stale = instances.join("4000.sock");
    drop(std::os::unix::net::UnixListener::bind(&stale).unwrap());
    let file = instances.join("4001.sock");
    fs::write(&file, "").unwrap();

    let found = find(&dir, &ws(&dir, "a.md")).await;
    assert!(found.is_some());
    assert!(stale.exists());
    assert!(file.exists());
}

/// The bind of the TCP port proves that no other mdame holds that port on
/// its address: a socket of that port is stale, and the new mdame replaces
/// it.
#[tokio::test]
async fn a_mdame_replaces_the_stale_socket_of_its_port() {
    let dir = common::tempdir();
    let state = Arc::new(common::workspace(dir.path(), &[("a.md", b"")]));
    let instances = dir.path().join("instances");
    fs::create_dir(&instances).unwrap();
    drop(std::os::unix::net::UnixListener::bind(instances.join("4891.sock")).unwrap());

    assert!(handoff::listen(dir.path(), state).is_some());
    assert!(find(&dir, &ws(&dir, "a.md")).await.is_some());
}

#[tokio::test]
async fn a_line_over_the_limit_is_refused() {
    let (_dir, _state, instances) = running(&[]);
    let stream = UnixStream::connect(instances.join("4891.sock"))
        .await
        .unwrap();
    let (read, mut write) = stream.into_split();
    // The server answers before it reads the whole line, and may close
    // before this write ends.
    let writer = tokio::spawn(async move {
        let mut line = vec![b'a'; LINE_LIMIT];
        line.push(b'\n');
        let _ = write.write_all(&line).await;
        write
    });
    let mut reply = String::new();
    BufReader::new(read).read_line(&mut reply).await.unwrap();
    let reply: Reply = serde_json::from_str(&reply).unwrap();
    assert_eq!(reply, Reply::Refused("the line is over 64 KiB".into()));
    drop(writer.await);
}

/// The OS refuses a socket whose path does not fit in `sockaddr_un`.
#[tokio::test]
async fn a_socket_path_too_long_turns_the_handoff_off() {
    let dir = common::tempdir();
    let state = Arc::new(common::workspace(dir.path(), &[("a.md", b"")]));
    let state_dir = dir.path().join("a".repeat(100));
    assert_eq!(handoff::listen(&state_dir, state), None);
    let found = handoff::find(&state_dir, &ws(&dir, "a.md"), TOKEN, false).await;
    assert_eq!(found, Found::Unserved);
}

fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Each side checks the user of the process at the other end, not the
/// rights of the folders on the way: a folder above the state folder that
/// others can write in, as with a umask of 000, keeps the handoff. So does
/// a umask of 002, which makes folders that a group can write in.
#[tokio::test]
async fn the_rights_of_the_folders_above_keep_the_handoff() {
    for (above_mode, state_mode) in [(0o777, 0o700), (0o775, 0o700), (0o755, 0o770)] {
        let (dir, state, _instances) = running(&[("a.md", b"")]);
        let above = dir.path().join("above");
        let state_dir = above.join("mdame");
        fs::create_dir_all(&state_dir).unwrap();
        keep_token(&state_dir);
        chmod(&above, above_mode);
        chmod(&state_dir, state_mode);
        let path = ws(&dir, "a.md");
        let reuse = ["mdame", "--no-open", "--reuse", path.to_str().unwrap()];
        let reuse = Args::try_parse_from(reuse).unwrap();

        let modes = format!("{above_mode:o} {state_mode:o}");
        assert!(handoff::listen(&state_dir, state).is_some(), "{modes}");
        assert_eq!(
            handoff::hand_off(&reuse, &state_dir).await,
            Ok(true),
            "{modes}"
        );
    }
}

/// An agent that wants to show a file must not start a server that
/// outlives its command. Without `--reuse`, the command starts a new mdame.
#[tokio::test]
async fn reuse_fails_if_no_mdame_serves_the_path() {
    let (dir, _state, _instances) = running(&[("docs/a.md", b"")]);
    fs::write(dir.path().join("secret.md"), "").unwrap();
    let cases = [
        (ws(&dir, "docs"), "start mdame in /"),
        (
            dir.path().join("secret.md"),
            "start mdame in a folder that holds /",
        ),
    ];
    for (path, expected) in cases {
        let path = path.to_str().unwrap();
        let reuse = Args::try_parse_from(["mdame", "--no-open", "--reuse", path]).unwrap();
        let error = handoff::hand_off(&reuse, dir.path()).await.unwrap_err();
        assert!(error.starts_with(expected), "{error}");
        assert!(
            error.ends_with(" first: no running mdame serves it"),
            "{error}"
        );
        let new = Args::try_parse_from(["mdame", "--no-open", path]).unwrap();
        assert_eq!(handoff::hand_off(&new, dir.path()).await, Ok(false));
    }
}

/// A socket that answers `url` to one request.
fn answer_once(socket: &Path, url: &str) {
    let _ = fs::remove_file(socket);
    let listener = UnixListener::bind(socket).unwrap();
    let reply = serde_json::to_vec(&Reply::Url(url.into())).unwrap();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut line = String::new();
        BufReader::new(&mut stream)
            .read_line(&mut line)
            .await
            .unwrap();
        stream
            .write_all(&[&reply[..], b"\n"].concat())
            .await
            .unwrap();
    });
}

/// A URL to another port of loopback would get the cookie of the token:
/// browsers send a cookie to each port of its host.
#[tokio::test]
async fn only_a_url_on_the_port_of_the_socket_opens() {
    let dir = common::tempdir();
    fs::create_dir(dir.path().join("instances")).unwrap();
    chmod(&dir.path().join("instances"), 0o700);
    let socket = dir.path().join("instances/4000.sock");
    let cases = [
        ("http://127.0.0.1:4000/?c=x", true),
        ("http://[::1]:4000/view/a.md?c=x", true),
        ("http://localhost:4000/?c=x", true),
        ("http://127.0.0.1:9999/steal", false),
        ("http://127.0.0.1:40000/", false),
        ("http://127.0.0.1:4000", false),
        ("http://127.0.0.1:4000@example.com/", false),
        ("http://example.com:4000/", false),
        ("https://127.0.0.1:4000/", false),
    ];
    for (url, opens) in cases {
        answer_once(&socket, url);
        let found = handoff::find(dir.path(), dir.path(), TOKEN, false).await;
        let expected = match opens {
            true => Found::Url(url.into()),
            false => Found::Unserved,
        };
        assert_eq!(found, expected, "{url}");
    }
}

/// With a umask of 002 or 000, folders that others can enter would let
/// them list the ports, and connect to a socket, which closes at once.
/// mdame makes the state folder and `instances` 0700, and each socket 0600.
#[tokio::test]
async fn the_folders_of_the_sockets_and_each_socket_are_private() {
    let dir = common::tempdir();
    let state = Arc::new(common::workspace(dir.path(), &[("a.md", b"")]));
    let instances = dir.path().join("instances");
    fs::create_dir(&instances).unwrap();
    chmod(dir.path(), 0o775);
    chmod(&instances, 0o755);
    let socket = handoff::listen(dir.path(), state).unwrap();
    let mode = |path: &Path| fs::symlink_metadata(path).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode(dir.path()), 0o700);
    assert_eq!(mode(&instances), 0o700);
    assert_eq!(mode(&socket), 0o600);
}

/// The reply of the mdame of `instances` to the line of `request`.
async fn reply_to(instances: &Path, request: serde_json::Value) -> Reply {
    let mut stream = UnixStream::connect(instances.join("4891.sock"))
        .await
        .unwrap();
    stream
        .write_all(format!("{request}\n").as_bytes())
        .await
        .unwrap();
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply).await.unwrap();
    serde_json::from_str(&reply).unwrap()
}

/// A process of the same user that cannot read the token, such as an agent
/// in a sandbox that cannot deny a connect to a socket, must get no code:
/// the code stands for the token.
#[tokio::test]
async fn a_request_without_the_token_is_refused() {
    let (dir, state, instances) = running(&[("a.md", b"")]);
    let path = ws(&dir, "a.md");
    for request in [
        serde_json::json!({ "path": path }),
        serde_json::json!({ "path": path, "print": true }),
    ] {
        let reply = reply_to(&instances, request).await;
        assert_eq!(reply, Reply::Refused("missing or wrong token".into()));
    }
    assert!(state.access.lock().unwrap().open_codes.is_empty());
}

#[tokio::test]
async fn a_request_with_a_wrong_token_is_refused() {
    let (dir, state, instances) = running(&[("a.md", b"")]);
    let path = ws(&dir, "a.md");
    let wrong = [
        "",
        "secret",
        "0123456789abcdef0123456789abcdee",
        &TOKEN[1..],
    ];
    for token in wrong {
        let request = serde_json::json!({ "path": path, "token": token });
        let reply = reply_to(&instances, request).await;
        assert_eq!(
            reply,
            Reply::Refused("missing or wrong token".into()),
            "{token}"
        );
    }
    // A path outside the root learns nothing either: the token comes first.
    let outside = serde_json::json!({ "path": "/", "token": "x" });
    let reply = reply_to(&instances, outside).await;
    assert_eq!(reply, Reply::Refused("missing or wrong token".into()));
    assert!(state.access.lock().unwrap().open_codes.is_empty());
}

/// The token that a theft put in place of the old one, and not the old one.
#[tokio::test]
async fn a_request_with_the_current_token_gets_its_url() {
    let (dir, state, instances) = running(&[("a.md", b"")]);
    let path = ws(&dir, "a.md");
    let request = |token: &str| serde_json::json!({ "path": path, "token": token });
    let reply = reply_to(&instances, request(TOKEN)).await;
    let Reply::Url(url) = reply else {
        panic!("{reply:?}");
    };
    assert!(
        url.starts_with("http://127.0.0.1:4891/view/a.md?c="),
        "{url}"
    );

    let new = "fedcba9876543210fedcba9876543210";
    state.access.lock().unwrap().token = Some(new.into());
    let reply = reply_to(&instances, request(TOKEN)).await;
    assert_eq!(reply, Reply::Refused("missing or wrong token".into()));
    let reply = reply_to(&instances, request(new)).await;
    assert!(matches!(reply, Reply::Url(_)), "{reply:?}");
}

/// A command that cannot read the token file asks no mdame: a plain one
/// starts a new mdame, and `--reuse` fails. It asks the user to open the
/// path, and not to let the command read the file: a command that reads it
/// gives its caller a code. A file that the checks of a start refuse gets
/// their reason, without their advice to delete the file: the running
/// mdame gave it at its start, and a sandbox may put such a file in place
/// of a good one, such as `/dev/null`, which a FIFO stands for here.
#[tokio::test]
async fn the_client_that_cannot_read_the_token_file_does_not_hand_off() {
    let (dir, state, _instances) = running(&[("a.md", b"")]);
    let path = ws(&dir, "a.md");
    let path = path.to_str().unwrap();
    let command = |line: &[&str]| Args::try_parse_from([&["mdame"], line].concat()).unwrap();
    let (plain, reuse) = (
        command(&["--no-open", path]),
        command(&["--no-open", "--reuse", path]),
    );
    let token = dir.path().join("token");
    let shown = token.display();
    let fails = async |expected: &str| {
        assert_eq!(handoff::hand_off(&plain, dir.path()).await, Ok(false));
        let error = handoff::hand_off(&reuse, dir.path()).await.unwrap_err();
        assert!(error.starts_with(expected), "{error}");
    };
    let refused = |why: &str| {
        format!(
            "open {path} in mdame yourself: this command cannot use the token file {shown}: {why}"
        )
    };
    // The checks of a start refuse a token file that others can read, a
    // link and a file that is not a regular file.
    chmod(&token, 0o644);
    fails(&refused("others can read it")).await;
    let target = dir.path().join("target");
    fs::rename(&token, &target).unwrap();
    chmod(&target, 0o600);
    std::os::unix::fs::symlink(&target, &token).unwrap();
    fails(&refused("the token must be a file")).await;
    fs::remove_file(&token).unwrap();
    let made = std::process::Command::new("mkfifo").arg(&token).status();
    assert!(made.unwrap().success());
    chmod(&token, 0o600);
    fails(&refused("it is not a file")).await;
    fs::remove_file(&token).unwrap();
    fs::rename(&target, &token).unwrap();
    chmod(&token, 0o000);
    // Root opens it anyway.
    if fs::read(&token).is_err() {
        fails(&format!(
            "open {path} in mdame yourself: this command cannot read the token, \
             which a running mdame needs and which a sandboxed agent must not \
             get: {shown}: Permission denied"
        ))
        .await;
    }
    assert!(state.access.lock().unwrap().open_codes.is_empty());
}

/// Deleting the token file revokes the token, so a running mdame may have
/// no file. The command then asks each mdame with an empty token, which
/// each refuses: `--reuse` must not say that no mdame serves the path, and
/// a plain command starts a new mdame. With no mdame to ask, the command
/// cannot tell this state folder from one that a sandbox hides.
#[tokio::test]
async fn reuse_asks_to_restart_a_mdame_when_the_token_file_is_gone() {
    let (dir, state, instances) = running(&[("a.md", b"")]);
    let path = ws(&dir, "a.md");
    fs::remove_file(dir.path().join("token")).unwrap();
    let expected = format!(
        "if a mdame serves a folder that holds {}, restart it first: a running \
         mdame refused the token, which changed after that mdame started",
        path.display()
    );
    assert_eq!(reuse(&dir, &path).await, Err(expected));
    let plain = ["mdame", "--no-open", path.to_str().unwrap()];
    let plain = Args::try_parse_from(plain).unwrap();
    assert_eq!(handoff::hand_off(&plain, dir.path()).await, Ok(false));
    assert!(state.access.lock().unwrap().open_codes.is_empty());

    fs::remove_file(instances.join("4891.sock")).unwrap();
    let error = reuse(&dir, &path).await.unwrap_err();
    assert!(
        error.contains(": this command found no token and no mdame to ask, "),
        "{error}"
    );
}

/// Claude Code's sandbox on Linux puts an empty folder in place of a folder
/// that it denies, such as the state folder: the command finds no token and
/// no socket, as on a machine where no mdame ran. `--reuse` must not say
/// that no mdame runs, and asks first to open the path yourself. A plain
/// command starts a new mdame.
#[tokio::test]
async fn reuse_with_an_empty_state_folder_asks_to_open_the_path() {
    let (dir, _state, _instances) = running(&[("docs/a.md", b"")]);
    let empty = common::tempdir();
    let cases = [
        (ws(&dir, "docs/a.md"), "in a folder that holds it"),
        (ws(&dir, "docs"), "in it"),
    ];
    for (path, place) in cases {
        let expected = format!(
            "open {} in mdame yourself, or start mdame {place}: this command \
             found no token and no mdame to ask, maybe because a sandbox \
             hides the state folder {}",
            path.display(),
            empty.path().display()
        );
        assert_eq!(reuse(&empty, &path).await, Err(expected));
        let plain = ["mdame", "--no-open", path.to_str().unwrap()];
        let plain = Args::try_parse_from(plain).unwrap();
        assert_eq!(handoff::hand_off(&plain, empty.path()).await, Ok(false));
    }
}

/// A mdame refuses each request once the token file holds another token,
/// such as after a theft at another mdame, which wrote a new token there.
/// That mdame may serve the path: `--reuse` must not say that none does.
/// A mdame that serves the path still wins.
#[tokio::test]
async fn reuse_asks_to_restart_a_mdame_that_refused_the_token() {
    let (dir, _state, instances) = running(&[("a.md", b"")]);
    let path = ws(&dir, "a.md");
    fs::write(dir.path().join("token"), "fedcba9876543210fedcba9876543210").unwrap();
    let expected = format!(
        "if a mdame serves a folder that holds {}, restart it first: a running \
         mdame refused the token, which changed after that mdame started",
        path.display()
    );
    assert_eq!(reuse(&dir, &path).await, Err(expected));
    let plain = ["mdame", "--no-open", path.to_str().unwrap()];
    let plain = Args::try_parse_from(plain).unwrap();
    assert_eq!(handoff::hand_off(&plain, dir.path()).await, Ok(false));

    let url = "http://127.0.0.1:5000/view/a.md?c=x";
    answer_once(&instances.join("5000.sock"), url);
    assert_eq!(reuse(&dir, &path).await, Ok(true));
}
