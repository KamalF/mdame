#![allow(dead_code)] // Each test crate uses a part of these helpers.

use std::fs;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::response::Response;
use mdame::{
    app::{Access, AppState},
    config::Config,
    serve::{Limits, serve},
    server::router,
    watch::{self, EVENT_CAPACITY, Event},
    workspace::{Workspace, is_hidden},
};
use serde_json::Value;
use tokio::net::TcpListener;
use tokio::sync::broadcast;
use tower::ServiceExt;

pub async fn send(state: AppState, uri: &str, headers: &[(&str, &str)]) -> Response {
    send_body(state, Method::GET, uri, headers, "").await
}

pub async fn send_body(
    state: AppState,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> Response {
    let request = request(method, uri, headers, Body::from(body.to_owned()));
    router(Arc::new(state)).oneshot(request).await.unwrap()
}

pub async fn post_bytes(
    app: &Router,
    uri: &str,
    headers: &[(&str, &str)],
    body: Vec<u8>,
) -> Response {
    let request = request(Method::POST, uri, headers, Body::from(body));
    app.clone().oneshot(request).await.unwrap()
}

/// Sends to a router that keeps its state from one request to the next.
pub async fn send_to(app: &Router, uri: &str, headers: &[(&str, &str)]) -> Response {
    let request = request(Method::GET, uri, headers, Body::empty());
    app.clone().oneshot(request).await.unwrap()
}

fn request(method: Method, uri: &str, headers: &[(&str, &str)], body: Body) -> Request<Body> {
    let mut request = Request::builder().method(method).uri(uri);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    request.body(body).unwrap()
}

pub async fn status_and_json(response: Response) -> (StatusCode, Value) {
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

pub async fn text(response: Response) -> String {
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

pub async fn get_json(state: AppState, uri: &str) -> (StatusCode, Value) {
    status_and_json(send(state, uri, &[HOST]).await).await
}

/// A state on loopback, with no token.
pub fn on(workspace: Workspace, events: broadcast::Sender<Event>) -> AppState {
    AppState {
        addr: "127.0.0.1:4891".parse().unwrap(),
        workspace,
        access: Mutex::new(Access::default()),
        token_file: None,
        instance: None,
        config: Config::default(),
        // Missing: no user theme.
        themes_dir: Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-themes"),
        events,
        read_only: false,
    }
}

/// For tests that read no file: the workspace is an empty folder, shared by
/// the tests.
pub fn local() -> AppState {
    let empty = Path::new(env!("CARGO_TARGET_TMPDIR")).join("empty");
    fs::create_dir_all(&empty).unwrap();
    let events = broadcast::channel(EVENT_CAPACITY).0;
    on(Workspace::open(&empty).unwrap(), events)
}

pub const HOST: (&str, &str) = ("host", "127.0.0.1:4891");

pub const JSON: (&str, &str) = ("content-type", "application/json");

pub fn mkfifo(path: &Path) {
    let made = std::process::Command::new("mkfifo").arg(path).status();
    assert!(made.unwrap().success());
}

/// Serves `state` on a free port of loopback. The `Arc` lets a test
/// change the state or send events.
pub async fn served(state: AppState, limits: Limits) -> (Arc<AppState>, SocketAddr) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let state = Arc::new(AppState { addr, ..state });
    tokio::spawn(serve(listener, router(state.clone()), limits));
    (state, addr)
}

pub fn etag(content: &[u8]) -> String {
    format!("\"{}\"", mdame::document::version(content))
}

pub fn etag_of(response: &Response) -> &str {
    response.headers()["etag"].to_str().unwrap()
}

/// `tempfile::tempdir()` names its folders `.tmp…`, and in a hidden root,
/// the tree and the editor take markdown only.
pub fn tempdir() -> tempfile::TempDir {
    let dir = tempfile::Builder::new().prefix("mdame").tempdir().unwrap();
    // Its real path, as the rule sees it: TMPDIR may be a link.
    let real = dir.path().canonicalize().unwrap();
    assert!(
        !is_hidden(&real),
        "set TMPDIR outside hidden folders: {real:?}"
    );
    dir
}

/// A workspace in `dir/ws` holding `files`, with `secret.md` next to it,
/// outside the workspace.
pub fn workspace(dir: &Path, files: &[(&str, &[u8])]) -> AppState {
    let root = dir.join("ws");
    // A hidden root would turn each test of the editor's rules into a test
    // of the hidden rule.
    assert!(!is_hidden(&root), "make `dir` with tempdir(): {root:?}");
    for (path, content) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    fs::create_dir_all(&root).unwrap();
    fs::write(dir.join("secret.md"), "secret\n").unwrap();
    let events = broadcast::channel(EVENT_CAPACITY).0;
    on(Workspace::open(&root).unwrap(), events)
}

/// `workspace`, with live updates. Returns once its folders are watched.
pub fn watched(dir: &Path, files: &[(&str, &[u8])]) -> AppState {
    let state = workspace(dir, files);
    let mut events = state.events.subscribe();
    watch::start(&state.workspace.root, state.events.clone()).unwrap();
    while events.try_recv() != Ok(Event::Resync) {
        std::thread::sleep(Duration::from_millis(1));
    }
    state
}
