mod common;

use std::fs;
use std::net::SocketAddr;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use axum::http::{StatusCode, header};
use clap::Parser;
use common::{HOST, send_to};
use mdame::app::{Access, AppState, Args, OPENED_CODE_LIFE, PRINTED_CODE_LIFE};
use mdame::handoff::{self, Instance};
use mdame::server::router;
use tempfile::TempDir;

const ADDR: &str = "127.0.0.1:4891";

/// A mdame on `ADDR` with the token "secret", whose workspace is
/// `<dir>/ws`, and whose state folder is `<dir>`.
fn running(files: &[(&str, &[u8])]) -> (TempDir, Arc<AppState>) {
    let dir = common::tempdir();
    let state = common::workspace(dir.path(), files);
    let instance = Instance::new(dir.path(), state.addr, &state.workspace.dir).unwrap();
    let access = Mutex::new(Access {
        token: Some("secret".into()),
        open_codes: Vec::new(),
    });
    let state = AppState {
        instance: Some(instance),
        access,
        ..state
    };
    (dir, Arc::new(state))
}

fn ws(dir: &TempDir, path: &str) -> PathBuf {
    dir.path().join("ws").join(path).canonicalize().unwrap()
}

/// The page and the code of the URL that a command opens for `path`.
fn find(dir: &TempDir, path: &Path) -> Result<(String, String), String> {
    let (addr, url) = handoff::find(dir.path(), path, false)?;
    assert_eq!(addr, ADDR.parse::<SocketAddr>().unwrap());
    let uri = url.strip_prefix("http://127.0.0.1:4891").unwrap();
    let (page, code) = uri.split_once("?c=").unwrap();
    Ok((page.to_owned(), code.to_owned()))
}

/// The file of `code` for the mdame at `addr`.
fn code_file(dir: &TempDir, addr: &str, code: &str) -> PathBuf {
    dir.path().join(format!("instances/{addr}.{code}"))
}

fn args(line: &[&str], path: &Path) -> Args {
    let line = [&["mdame", "--no-open"], line, &[path.to_str().unwrap()]].concat();
    Args::try_parse_from(line).unwrap()
}

fn chmod(path: &Path, mode: u32) {
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
}

#[tokio::test]
async fn a_file_in_the_root_gets_a_url_that_opens_it_once() {
    let (dir, state) = running(&[("docs/plan.md", b"# Plan\n")]);
    let (page, code) = find(&dir, &ws(&dir, "docs/plan.md")).unwrap();
    assert_eq!(page, "/view/docs/plan.md");

    let app = router(state.clone());
    let uri = format!("{page}?c={code}");
    let response = send_to(&app, &uri, &[HOST]).await;
    assert_eq!(response.status(), StatusCode::TEMPORARY_REDIRECT);
    let location = &response.headers()[header::LOCATION];
    assert_eq!(location, "http://127.0.0.1:4891/view/docs/plan.md");
    let cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    assert!(cookie.starts_with("mdame_token_4891=secret;"), "{cookie}");

    // Something else had the code first: a theft. The codes that wait go
    // too: the thief may have seen them.
    let (_, waiting) = find(&dir, &ws(&dir, "docs/plan.md")).unwrap();
    let second = send_to(&app, &uri, &[HOST]).await;
    assert_eq!(second.status(), StatusCode::FORBIDDEN);
    let token = state.access.lock().unwrap().token.clone();
    assert_ne!(token.as_deref(), Some("secret"));
    let waiting = send_to(&app, &format!("/?c={waiting}"), &[HOST]).await;
    assert_eq!(waiting.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn only_a_code_that_a_command_left_for_this_mdame_opens_and_only_for_its_life() {
    let (dir, state) = running(&[("a.md", b"")]);
    let app = router(state);
    let left = |addr: &str, code: &str, end: SystemTime| {
        let path = code_file(&dir, addr, code);
        let file = fs::File::create(&path).unwrap();
        file.set_modified(end).unwrap();
        chmod(&path, 0o600);
    };
    let (soon, past) = (Duration::from_secs(60), Duration::from_secs(1));
    let [good, other, old, never, upper] = ["a", "b", "c", "d", "E"].map(|digit| digit.repeat(32));
    left(ADDR, &good, SystemTime::now() + soon);
    // Another mdame would not see that its code is used twice.
    left("127.0.0.1:4892", &other, SystemTime::now() + soon);
    left(ADDR, &old, SystemTime::now() - past);
    left(ADDR, "notes", SystemTime::now() + soon);
    // Where the disk ignores case, as on macOS, it would also open the file
    // of the code in lower case, and hide that the code is used twice.
    left(ADDR, &upper, SystemTime::now() + soon);
    for code in [&other, &old, &never, &upper, "", "notes", "../token"] {
        let response = send_to(&app, &format!("/?c={code}"), &[HOST]).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{code}");
    }
    let response = send_to(&app, &format!("/?c={good}"), &[HOST]).await;
    assert_eq!(response.status(), StatusCode::TEMPORARY_REDIRECT);
    assert!(!code_file(&dir, ADDR, &good).exists());
}

/// A person may open a printed URL later, as the URL that a first start
/// prints: its code lives as long.
#[test]
fn a_printed_url_gets_a_code_of_the_life_of_a_printed_url() {
    let (dir, _state) = running(&[("a.md", b"")]);
    for (print, life) in [(false, OPENED_CODE_LIFE), (true, PRINTED_CODE_LIFE)] {
        let before = SystemTime::now();
        let (_, url) = handoff::find(dir.path(), &ws(&dir, "a.md"), print).unwrap();
        let code = url.split_once("?c=").unwrap().1;
        let file = fs::metadata(code_file(&dir, ADDR, code)).unwrap();
        let left = file.modified().unwrap().duration_since(before).unwrap();
        assert!(left >= life && left < life + Duration::from_secs(5));
    }
}

#[test]
fn a_mdame_serves_its_root_and_the_files_in_it() {
    let files: &[(&str, &[u8])] = &[
        ("a b#1.md", b""),
        ("x&t=1+y%\té.md", b""),
        (".claude/plan.md", b""),
        (".git/config", b""),
        (".MDAME/history/a.md", b""),
    ];
    let (dir, _state) = running(files);
    let cases = [
        ("ws", Some("/")),
        ("ws/a b#1.md", Some("/view/a%20b%231.md")),
        (
            "ws/x&t=1+y%\té.md",
            Some("/view/x%26t%3D1%2By%25%09%C3%A9.md"),
        ),
        ("ws/.claude/plan.md", Some("/view/.claude/plan.md")),
        ("ws/.claude", None),
        ("ws/.git/config", None),
        ("ws/.MDAME/history/a.md", None),
        ("secret.md", None),
        ("", None),
    ];
    for (path, expected) in cases {
        let found = find(&dir, &dir.path().join(path).canonicalize().unwrap());
        assert_eq!(
            found.ok().map(|(page, _)| page).as_deref(),
            expected,
            "{path}"
        );
    }
}

/// mdame serves the folder that it opened, wherever it is now. A new
/// folder at the old path is not that folder: a URL there would show and
/// edit the files of the old one.
#[test]
fn a_moved_or_deleted_root_is_not_at_its_old_path() {
    let (dir, _state) = running(&[("a.md", b"# OLD\n")]);
    let new = || {
        fs::create_dir(dir.path().join("ws")).unwrap();
        fs::write(dir.path().join("ws/a.md"), "# NEW\n").unwrap();
        [ws(&dir, "a.md"), ws(&dir, "")].map(|path| find(&dir, &path).is_err())
    };
    fs::rename(dir.path().join("ws"), dir.path().join("ws.bak")).unwrap();
    assert_eq!(new(), [true, true]);
    let moved = dir.path().join("ws.bak/a.md").canonicalize().unwrap();
    assert_eq!(find(&dir, &moved).unwrap().0, "/view/a.md");

    fs::remove_dir_all(dir.path().join("ws.bak")).unwrap();
    fs::remove_dir_all(dir.path().join("ws")).unwrap();
    assert_eq!(new(), [true, true]);
}

/// A crash or a Ctrl+C leaves the file, without its lock. The next mdame
/// on that port replaces it, and drops the codes left for the old one.
#[test]
fn a_mdame_that_stopped_takes_no_path() {
    let (dir, state) = running(&[("a.md", b"")]);
    let path = ws(&dir, "a.md");
    let (_, code) = find(&dir, &path).unwrap();
    drop(state);
    assert!(dir.path().join("instances").join(ADDR).exists());
    assert!(find(&dir, &path).is_err());
    // A crash during the start.
    fs::write(code_file(&dir, ADDR, "new"), "").unwrap();

    let state = common::workspace(dir.path(), &[]);
    let _next = Instance::new(dir.path(), state.addr, &state.workspace.dir).unwrap();
    assert!(!code_file(&dir, ADDR, &code).exists());
    assert!(find(&dir, &path).is_ok());
}

/// Over NFS, the lock of a mdame on another machine counts here too.
#[test]
fn a_mdame_on_another_machine_takes_no_path() {
    let (dir, _state) = running(&[("a.md", b"")]);
    let file = dir.path().join("instances").join(ADDR);
    let mut root: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    root["machine"] = "another".into();
    fs::write(&file, root.to_string()).unwrap();
    assert!(find(&dir, &ws(&dir, "a.md")).is_err());
}

#[test]
fn the_folder_of_the_instances_is_private() {
    let (dir, _state) = running(&[("a.md", b"")]);
    let instances = dir.path().join("instances");
    let mode = |path: &Path| fs::symlink_metadata(path).unwrap().permissions().mode() & 0o7777;
    assert_eq!(mode(&instances), 0o700);
    assert_eq!(mode(&instances.join(ADDR)), 0o600);
    // Others could have written a file that they can read.
    chmod(&instances.join(ADDR), 0o644);
    assert!(find(&dir, &ws(&dir, "a.md")).is_err());
}

/// An agent that wants to show a file must not start a server that
/// outlives its command. Without `--reuse`, the command starts a new mdame.
#[test]
fn reuse_fails_if_no_mdame_takes_the_path() {
    let (dir, _state) = running(&[("docs/a.md", b"")]);
    let file = ws(&dir, "docs/a.md");
    assert_eq!(
        handoff::hand_off(&args(&["--reuse"], &file), dir.path()),
        Ok(true)
    );
    let fails = |path: &Path, expected: String| {
        let error = handoff::hand_off(&args(&["--reuse"], path), dir.path()).unwrap_err();
        assert!(error.starts_with(&expected), "{error}");
        assert_eq!(handoff::hand_off(&args(&[], path), dir.path()), Ok(false));
    };
    let docs = ws(&dir, "docs");
    fails(&docs, format!("start mdame in {} first", docs.display()));
    let outside = dir.path().join("secret.md").canonicalize().unwrap();
    let place = format!(
        "start mdame in a folder that holds {} first",
        outside.display()
    );
    fails(&outside, place);

    // A sandbox that denies writes.
    let instances = dir.path().join("instances");
    chmod(&instances, 0o500);
    // Root writes anyway.
    if fs::write(instances.join("test"), "").is_err() {
        let yourself = format!("open {} in mdame yourself: this command", file.display());
        fails(&file, yourself);
    }
    chmod(&instances, 0o700);
}

#[test]
fn only_a_command_that_asks_for_no_server_of_its_own_hands_off() {
    let cases: [(&[&str], bool); 8] = [
        (&[], true),
        (&["-v"], true),
        (&["--reuse"], true),
        (&["-p", "5000"], false),
        // The default port, given: the command asks for that port.
        (&["-p", "4891"], false),
        (&["-H", "127.0.0.1"], false),
        (&["--host", "0.0.0.0"], false),
        (&["--read-only"], false),
    ];
    for (line, expected) in cases {
        let args = args(line, Path::new("."));
        assert_eq!(handoff::may_hand_off(&args), expected, "{line:?}");
    }
    for flag in [&["-p", "5000"][..], &["-H", "::1"], &["--read-only"]] {
        let line = [&["mdame", "--reuse"], flag].concat();
        assert!(Args::try_parse_from(&line).is_err(), "{flag:?}");
    }
}

/// Another account could put a folder of its own in place of `instances`,
/// and read the codes there.
#[test]
fn a_start_closes_the_state_folder_to_other_accounts() {
    let dir = common::tempdir();
    let state = common::workspace(dir.path(), &[]);
    chmod(dir.path(), 0o777);
    let _instance = Instance::new(dir.path(), state.addr, &state.workspace.dir).unwrap();
    let mode = fs::metadata(dir.path()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}

/// Each code costs a file to open, before mdame knows the client.
#[tokio::test]
async fn only_the_first_code_of_a_request_is_looked_up() {
    let (dir, state) = running(&[("a.md", b"")]);
    let app = router(state);
    let (_, code) = find(&dir, &ws(&dir, "a.md")).unwrap();
    let never = "d".repeat(32);
    let response = send_to(&app, &format!("/?c={never}&c={code}"), &[HOST]).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert!(code_file(&dir, ADDR, &code).exists());
}
