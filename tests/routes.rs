//! Rules that hold for every route of a kind. A new route adds a row here.

mod common;

use std::os::unix::fs::symlink;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use axum::http::{Method, StatusCode};
use common::{HOST, JSON, etag, send_body, status_and_json};
use mdame::app::AppState;
use serde_json::json;

const ROUTES: [(Method, &str); 19] = [
    (Method::GET, "/"),
    (Method::GET, "/view/a.md"),
    (Method::GET, "/edit/a.md"),
    (Method::GET, "/assets/main.js"),
    (Method::GET, "/themes/light.css"),
    (Method::GET, "/raw/a.md"),
    (Method::GET, "/api/state"),
    (Method::GET, "/api/tree"),
    (Method::GET, "/api/search?q=a"),
    (Method::GET, "/api/file?path=a.md"),
    (Method::PUT, "/api/file?path=a.md"),
    (Method::POST, "/api/file"),
    (Method::POST, "/api/image?path=a.png"),
    (Method::GET, "/api/source?path=a.md"),
    (Method::POST, "/api/render"),
    (Method::GET, "/api/history?path=a.md"),
    (Method::GET, "/api/history/view?path=a.md&id=1.md"),
    (Method::POST, "/api/history/restore"),
    (Method::GET, "/ws"),
];

/// Routes that take the path of an existing file, with `{}` where the path
/// goes.
const PATH_ROUTES: [(Method, &str); 6] = [
    (Method::GET, "/api/file?path={}"),
    (Method::GET, "/api/source?path={}"),
    (Method::PUT, "/api/file?path={}"),
    (Method::GET, "/raw/{}"),
    (Method::GET, "/api/history?path={}"),
    (Method::GET, "/api/history/view?path={}&id=1.md"),
];

fn workspace(dir: &Path) -> AppState {
    common::workspace(
        dir,
        &[("a.md", b"# A\n"), (".mdame/history/a.md/1.md", b"# 0\n")],
    )
}

#[tokio::test]
async fn every_route_refuses_a_foreign_origin() {
    let dir = common::tempdir();
    for (method, uri) in ROUTES {
        let origin = ("origin", "https://evil.example");
        let response = send_body(workspace(dir.path()), method, uri, &[HOST, origin], "{}").await;
        let status = response.status();
        assert_eq!(status, StatusCode::FORBIDDEN, "{uri}");
    }
}

#[tokio::test]
async fn routes_that_change_state_refuse_a_form() {
    // The body type of a plain HTML form.
    let form = ("content-type", "application/x-www-form-urlencoded");
    for (method, uri) in ROUTES
        .into_iter()
        .filter(|(method, _)| method != Method::GET)
    {
        let status = send_body(common::local(), method, uri, &[HOST, form], "path=/")
            .await
            .status();
        assert_eq!(status, StatusCode::BAD_REQUEST, "{uri}");
    }
}

#[tokio::test]
async fn path_routes_stay_in_the_workspace() {
    let dir = common::tempdir();
    workspace(dir.path());
    let secret = dir.path().join("secret.md");
    symlink(&secret, dir.path().join("ws/out.md")).unwrap();
    symlink("../secret.md", dir.path().join("ws/relative-out.md")).unwrap();
    symlink("a.md", dir.path().join("ws/link.md")).unwrap();
    let absolute = secret.to_str().unwrap().to_owned();
    let cases = [
        ("../secret.md", StatusCode::FORBIDDEN),
        (&absolute, StatusCode::FORBIDDEN),
        ("out.md", StatusCode::FORBIDDEN),
        ("relative-out.md", StatusCode::FORBIDDEN),
        ("link.md", StatusCode::OK),
    ];
    // A save that succeeds and writes, through the link too: other text,
    // from the version of `a.md`.
    let save = json!({ "content": "# B\n" }).to_string();
    let if_match = etag(b"# A\n");
    for (method, route) in PATH_ROUTES {
        for (path, expected) in &cases {
            let uri = route.replace("{}", &path.replace('/', "%2F"));
            let headers = [HOST, JSON, ("if-match", &if_match)];
            let response =
                send_body(workspace(dir.path()), method.clone(), &uri, &headers, &save).await;
            assert_eq!(response.status(), *expected, "{uri}");
            if *expected == StatusCode::FORBIDDEN {
                let (_, body) = status_and_json(response).await;
                assert_eq!(
                    body["error"]["message"], "path outside the workspace",
                    "{uri}"
                );
            }
        }
    }
}

/// A FIFO, under a name that the type check takes, gives an error at once:
/// an open of a FIFO waits for a writer, maybe for ever.
#[test]
fn path_routes_refuse_a_fifo_at_once() {
    let dir = common::tempdir();
    workspace(dir.path());
    let made = std::process::Command::new("mkfifo")
        .arg(dir.path().join("ws/fifo.md"))
        .status();
    assert!(made.unwrap().success());
    let save = json!({ "content": "# B\n" }).to_string();
    for (method, route) in PATH_ROUTES {
        let uri = route.replace("{}", "fifo.md");
        let state = workspace(dir.path());
        let (body, answer) = (save.clone(), uri.clone());
        let (sent, answered) = mpsc::channel();
        // A thread and a runtime of its own: a runtime that a test drops
        // waits for its blocking tasks, which a FIFO may never end.
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let headers = [HOST, JSON, ("if-match", "\"0\"")];
            let response = runtime.block_on(send_body(state, method, &answer, &headers, &body));
            let _ = sent.send(response.status());
        });
        let status = answered
            .recv_timeout(Duration::from_secs(5))
            .unwrap_or_else(|_| panic!("{uri} waits on the FIFO"));
        assert!(status.is_client_error(), "{uri}: {status}");
    }
}
