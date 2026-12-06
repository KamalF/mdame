mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use axum::http::{StatusCode, header};
use common::{HOST, send_to};
use mdame::app::{Access, AppState, OPENED_CODE_LIFE};
use mdame::handoff::{self, LINE_LIMIT, Reply};
use mdame::server::router;
use tempfile::TempDir;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

/// A mdame on 127.0.0.1:4891 with the token "secret", whose workspace is
/// `<dir>/ws`, listening in `<dir>/instances`.
fn running(files: &[(&str, &[u8])]) -> (TempDir, Arc<AppState>, PathBuf) {
    let dir = common::tempdir();
    let state = Arc::new(AppState {
        access: Mutex::new(Access {
            token: Some("secret".into()),
            open_codes: Vec::new(),
        }),
        ..common::workspace(dir.path(), files)
    });
    let instances = dir.path().join("instances");
    let socket = handoff::listen(&instances, state.clone()).unwrap();
    assert_eq!(socket, instances.join("4891.sock"));
    (dir, state, instances)
}

fn ws(dir: &TempDir, path: &str) -> PathBuf {
    dir.path().join("ws").join(path).canonicalize().unwrap()
}

async fn ask(instances: &Path, path: &Path) -> Reply {
    let socket = instances.join("4891.sock");
    handoff::ask(&socket, path.to_str().unwrap()).await.unwrap()
}

#[tokio::test]
async fn a_file_in_the_root_gets_a_url_whose_code_opens_it() {
    let (dir, state, instances) = running(&[("docs/plan.md", b"# Plan\n")]);
    let url = handoff::find(&instances, &ws(&dir, "docs/plan.md"))
        .await
        .unwrap();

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
        assert_eq!(handoff::find(&instances, &path).await, None, "{path:?}");
    }
}

#[tokio::test]
async fn the_url_encodes_a_space_and_a_hash() {
    let (dir, _state, instances) = running(&[("a b#1.md", b"")]);
    let url = handoff::find(&instances, &ws(&dir, "a b#1.md"))
        .await
        .unwrap();
    assert!(url.contains("/view/a%20b%231.md?c="), "{url}");
}

/// No mdame listens on a socket left by a crash or a Ctrl+C.
#[tokio::test]
async fn the_client_removes_a_stale_socket() {
    let (dir, _state, instances) = running(&[("a.md", b"")]);
    let stale = instances.join("4000.sock");
    drop(std::os::unix::net::UnixListener::bind(&stale).unwrap());

    let found = handoff::find(&instances, &ws(&dir, "a.md")).await;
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
    let instances = dir.path().join("a".repeat(110));
    assert_eq!(handoff::listen(&instances, state), None);
    assert_eq!(handoff::find(&instances, &ws(&dir, "a.md")).await, None);
}
