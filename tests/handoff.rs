mod common;

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use axum::http::{StatusCode, header};
use clap::Parser;
use common::{HOST, send_to};
use mdame::app::{Access, AppState, Args, OPENED_CODE_LIFE, PRINTED_CODE_LIFE};
use mdame::handoff::{self, LINE_LIMIT, Reply};
use mdame::private_group::{group_name, is_private_group};
use mdame::server::router;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

/// A mdame on 127.0.0.1:4891 with the token "secret", whose workspace is
/// `<dir>/ws`, and whose state folder is `<dir>`. Gives the real path of
/// the folder of the sockets, `<dir>/instances`.
fn running(files: &[(&str, &[u8])]) -> (TempDir, Arc<AppState>, PathBuf) {
    let dir = common::tempdir();
    let state = Arc::new(AppState {
        access: Mutex::new(Access {
            token: Some("secret".into()),
            open_codes: Vec::new(),
        }),
        ..common::workspace(dir.path(), files)
    });
    let socket = handoff::listen(dir.path(), state.clone()).unwrap();
    let instances = dir.path().canonicalize().unwrap().join("instances");
    assert_eq!(socket, instances.join("4891.sock"));
    (dir, state, instances)
}

/// The URL that a command finds for `path`, with the state folder `dir`.
async fn find(dir: &TempDir, path: &Path) -> Option<String> {
    handoff::find(dir.path(), path, false).await.unwrap()
}

fn ws(dir: &TempDir, path: &str) -> PathBuf {
    dir.path().join("ws").join(path).canonicalize().unwrap()
}

async fn ask(instances: &Path, path: &Path) -> Reply {
    let socket = instances.join("4891.sock");
    handoff::ask(&socket, path.to_str().unwrap(), false)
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
    assert!(cookie.starts_with("mdame_token_4891=secret;"), "{cookie}");
}

/// A person may open a printed URL later, as the URL that a first start
/// prints: its code lives as long. A command from before the field `print`
/// sends none, and opens the URL.
#[tokio::test]
async fn a_printed_url_gets_a_code_of_the_life_of_a_printed_url() {
    let (dir, state, instances) = running(&[("a.md", b"")]);
    let path = ws(&dir, "a.md");
    let life = || state.access.lock().unwrap().open_codes.last().unwrap().life;
    let no_open = ["mdame", "--no-open", "--reuse", path.to_str().unwrap()];
    let no_open = Args::try_parse_from(no_open).unwrap();
    assert_eq!(handoff::hand_off(&no_open, dir.path()).await, Ok(true));
    assert_eq!(life(), PRINTED_CODE_LIFE);

    let mut stream = UnixStream::connect(instances.join("4891.sock"))
        .await
        .unwrap();
    let request = serde_json::json!({ "path": path });
    stream
        .write_all(format!("{request}\n").as_bytes())
        .await
        .unwrap();
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply).await.unwrap();
    let reply: Reply = serde_json::from_str(&reply).unwrap();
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

/// No mdame listens on a socket left by a crash or a Ctrl+C.
#[tokio::test]
async fn the_client_removes_a_stale_socket() {
    let (dir, _state, instances) = running(&[("a.md", b"")]);
    let stale = instances.join("4000.sock");
    drop(std::os::unix::net::UnixListener::bind(&stale).unwrap());

    let found = find(&dir, &ws(&dir, "a.md")).await;
    assert!(found.is_some());
    assert!(!stale.exists());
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
    let found = handoff::find(&state_dir, &ws(&dir, "a.md"), false).await;
    assert_eq!(found, Ok(None));
}

fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

/// Another account that can write in the state folder, or in `instances`,
/// could put a socket of its own there: each command would send it a path,
/// and open the URL that it answers.
#[tokio::test]
async fn a_folder_that_others_can_write_turns_the_handoff_off() {
    for (in_instances, mode) in [(false, 0o707), (false, 0o777), (true, 0o777)] {
        let (dir, state, instances) = running(&[("a.md", b"")]);
        let real = dir.path().canonicalize().unwrap();
        let folder = if in_instances { &instances } else { &real };
        chmod(folder, mode);

        let reason = handoff::find(dir.path(), &ws(&dir, "a.md"), false)
            .await
            .unwrap_err();
        let fix = format!("chmod 700 {}", folder.display());
        assert!(reason.contains(&fix), "{mode:o}: {reason}");
        assert_eq!(handoff::listen(dir.path(), state), None, "{mode:o}");
    }
}

#[tokio::test]
async fn a_link_in_place_of_a_folder_turns_the_handoff_off() {
    let (dir, state, instances) = running(&[("a.md", b"")]);
    let link = dir.path().join("link");
    symlink(dir.path(), &link).unwrap();
    let reason = handoff::find(&link, &ws(&dir, "a.md"), false)
        .await
        .unwrap_err();
    assert!(reason.contains("is a link"), "{reason}");
    assert_eq!(handoff::listen(&link, state.clone()), None);

    let moved = dir.path().join("moved");
    fs::rename(&instances, &moved).unwrap();
    symlink(&moved, &instances).unwrap();
    let reason = handoff::find(dir.path(), &ws(&dir, "a.md"), false)
        .await
        .unwrap_err();
    assert!(reason.contains("is a link"), "{reason}");
    assert_eq!(handoff::listen(dir.path(), state), None);
}

/// Another account that can write in a folder above the state folder could
/// swap the state folder for a link to a folder of its own, between the
/// check and the use. The sticky bit, as on /tmp, lets it remove only its
/// own files.
#[tokio::test]
async fn a_folder_above_that_others_can_write_turns_the_handoff_off() {
    let (dir, state, _instances) = running(&[("a.md", b"")]);
    let above = dir.path().join("above");
    let state_dir = above.join("mdame");
    fs::create_dir(&above).unwrap();
    chmod(&above, 0o755);
    assert!(handoff::listen(&state_dir, state.clone()).is_some());
    let path = ws(&dir, "a.md");
    let reuse = ["mdame", "--no-open", "--reuse", path.to_str().unwrap()];
    let reuse = Args::try_parse_from(reuse).unwrap();
    assert_eq!(handoff::hand_off(&reuse, &state_dir).await, Ok(true));

    chmod(&above, 0o777);
    let reason = handoff::find(&state_dir, &path, false).await.unwrap_err();
    let real = above.canonicalize().unwrap();
    let fix = format!("run chmod go-w {}", real.display());
    assert!(
        reason.contains("no sticky bit") && reason.contains(&fix),
        "{reason}"
    );
    let error = handoff::hand_off(&reuse, &state_dir).await.unwrap_err();
    assert!(error.contains(&fix), "{error}");
    assert_eq!(handoff::listen(&state_dir, state.clone()), None);

    chmod(&above, 0o1777);
    assert_eq!(handoff::hand_off(&reuse, &state_dir).await, Ok(true));
    assert!(handoff::listen(&state_dir, state).is_some());
}

/// With a umask of 002, as Debian and Ubuntu set for an account with a
/// user private group, `mkdir -p` makes folders that this group can write
/// in. Only the account is in such a group: the handoff stays on. Another
/// group turns it off, with a warning that names it.
#[tokio::test]
async fn a_folder_that_only_the_private_group_can_write_in_keeps_the_handoff() {
    for (above_mode, state_mode) in [(0o775, 0o700), (0o755, 0o770)] {
        let (dir, state, _instances) = running(&[("a.md", b"")]);
        let above = dir.path().canonicalize().unwrap().join("above");
        let state_dir = above.join("mdame");
        fs::create_dir_all(&state_dir).unwrap();
        chmod(&above, above_mode);
        chmod(&state_dir, state_mode);
        let gid = fs::metadata(&above).unwrap().gid();
        let path = ws(&dir, "a.md");
        let reuse = ["mdame", "--no-open", "--reuse", path.to_str().unwrap()];
        let reuse = Args::try_parse_from(reuse).unwrap();

        let listened = handoff::listen(&state_dir, state);
        let handed_off = handoff::hand_off(&reuse, &state_dir).await;
        if is_private_group(gid) {
            assert!(listened.is_some(), "{above_mode:o} {state_mode:o}");
            assert_eq!(handed_off, Ok(true), "{above_mode:o} {state_mode:o}");
        } else {
            assert_eq!(listened, None, "{above_mode:o} {state_mode:o}");
            let error = handed_off.unwrap_err();
            let group = format!("the group {} can write in ", group_name(gid));
            assert!(error.contains(&group), "{error}");
        }
    }
}

/// Without `--reuse`, the command starts a new mdame, which listens on no
/// socket either.
#[tokio::test]
async fn reuse_fails_with_the_reason() {
    let (dir, _state, _instances) = running(&[("a.md", b"")]);
    chmod(dir.path(), 0o777);
    let path = ws(&dir, "a.md");
    let path = path.to_str().unwrap();

    let reuse = Args::try_parse_from(["mdame", "--no-open", "--reuse", path]).unwrap();
    let error = handoff::hand_off(&reuse, dir.path()).await.unwrap_err();
    assert!(error.contains("chmod 700"), "{error}");
    let new = Args::try_parse_from(["mdame", "--no-open", path]).unwrap();
    assert_eq!(handoff::hand_off(&new, dir.path()).await, Ok(false));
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
        let found = handoff::find(dir.path(), dir.path(), false).await.unwrap();
        assert_eq!(found.as_deref(), opens.then_some(url), "{url}");
    }
}

/// With a umask of 002 or 000, an `instances` that others can enter would
/// let them connect to a socket and ask it for a one-use code. mdame makes
/// the folder 0700, and each socket 0600.
#[tokio::test]
async fn the_folder_of_the_sockets_and_each_socket_are_private() {
    let dir = common::tempdir();
    let state = Arc::new(common::workspace(dir.path(), &[("a.md", b"")]));
    let instances = dir.path().join("instances");
    fs::create_dir(&instances).unwrap();
    chmod(&instances, 0o755);
    let socket = handoff::listen(dir.path(), state).unwrap();
    let mode = |path: &Path| fs::symlink_metadata(path).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode(&instances), 0o700);
    assert_eq!(mode(&socket), 0o600);
}

/// A link on the way to the state folder, in a folder that the check does
/// not cover, may lead the name of `instances` to another folder between
/// the chmod and the check: the chmod must go to the real path that the
/// check gave. Here the link flips between two state folders.
#[tokio::test]
async fn a_link_that_flips_leaves_no_socket_in_a_folder_that_others_can_enter() {
    let dir = common::tempdir();
    let state = Arc::new(common::workspace(dir.path(), &[("a.md", b"")]));
    let root = dir.path().canonicalize().unwrap();
    let instances = ["one", "two"].map(|side| root.join(side).join("mdame/instances"));
    for folder in &instances {
        fs::create_dir_all(folder).unwrap();
    }
    let link = root.join("link");
    symlink(root.join("one"), &link).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let flips = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            for side in ["two", "one"].iter().cycle() {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let new = root.join("link.new");
                let _ = fs::remove_file(&new);
                symlink(root.join(side), &new).unwrap();
                fs::rename(&new, root.join("link")).unwrap();
            }
        })
    };
    let mut open = 0;
    for _ in 0..1000 {
        for folder in &instances {
            chmod(folder, 0o755);
        }
        if let Some(socket) = handoff::listen(&link.join("mdame"), state.clone()) {
            let mode = fs::symlink_metadata(socket.parent().unwrap())
                .unwrap()
                .permissions()
                .mode();
            open += usize::from(mode & 0o077 != 0);
        }
    }
    stop.store(true, Ordering::Relaxed);
    flips.join().unwrap();
    assert_eq!(open, 0);
}

/// The folder of the sockets goes under the real path that the check gave,
/// never under a name that a link leads elsewhere meanwhile. Here the link
/// flips between a state folder that passes the check and one that others
/// can write in.
#[tokio::test]
async fn a_link_that_flips_makes_no_folder_under_a_path_that_fails_the_check() {
    let dir = common::tempdir();
    let state = Arc::new(common::workspace(dir.path(), &[("a.md", b"")]));
    let root = dir.path().canonicalize().unwrap();
    let [good, open] = ["good", "open"].map(|side| root.join(side).join("mdame"));
    for folder in [&good, &open] {
        fs::create_dir_all(folder).unwrap();
    }
    chmod(&open, 0o777);
    let link = root.join("link");
    symlink(root.join("good"), &link).unwrap();
    let stop = Arc::new(AtomicBool::new(false));
    let flips = {
        let (stop, root) = (stop.clone(), root.clone());
        std::thread::spawn(move || {
            for side in ["open", "good"].iter().cycle() {
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let new = root.join("link.new");
                let _ = fs::remove_file(&new);
                symlink(root.join(side), &new).unwrap();
                fs::rename(&new, root.join("link")).unwrap();
            }
        })
    };
    let mut made = 0;
    for _ in 0..1000 {
        let _ = fs::remove_dir_all(good.join("instances"));
        handoff::listen(&link.join("mdame"), state.clone());
        if fs::remove_dir_all(open.join("instances")).is_ok() {
            made += 1;
        }
    }
    stop.store(true, Ordering::Relaxed);
    flips.join().unwrap();
    assert_eq!(
        made, 0,
        "instances/ made under the folder that fails the check"
    );
}
