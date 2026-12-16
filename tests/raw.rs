mod common;

use std::fs;
use std::io::Write;
use std::path::Path;

use axum::http::{Method, StatusCode, header};
use axum::response::Response;
use common::{HOST, send, send_body};
use futures_util::StreamExt;
use mdame::app::AppState;
use mdame::serve::LIMITS;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

const SANDBOX: &str =
    "sandbox; default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'";

fn workspace(dir: &Path) -> AppState {
    common::workspace(
        dir,
        &[
            ("img/a b.png", &[0x89, b'P', b'N', b'G']),
            ("logo.SVG", b"<svg onload=\"alert(1)\"/>"),
            ("page.html", b"<script>alert(1)</script>"),
        ],
    )
}

async fn get_raw(state: AppState, path: &str) -> Response {
    send(state, &format!("/raw/{path}"), &[HOST]).await
}

async fn body(response: Response) -> Vec<u8> {
    axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap()
        .to_vec()
}

#[tokio::test]
async fn image_keeps_its_type_and_is_sandboxed() {
    let dir = common::tempdir();
    let response = get_raw(workspace(dir.path()), "img/a%20b.png").await;
    assert_eq!(response.status(), StatusCode::OK);
    let headers = response.headers();
    assert_eq!(headers[header::CONTENT_TYPE], "image/png");
    assert_eq!(headers[header::CONTENT_SECURITY_POLICY], SANDBOX);
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(body(response).await, [0x89, b'P', b'N', b'G']);
}

#[tokio::test]
async fn svg_is_sandboxed() {
    let dir = common::tempdir();
    let response = get_raw(workspace(dir.path()), "logo.SVG").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "image/svg+xml");
    assert_eq!(response.headers()[header::CONTENT_SECURITY_POLICY], SANDBOX);
}

#[tokio::test]
async fn html_is_plain_text_and_sandboxed() {
    let dir = common::tempdir();
    let response = get_raw(workspace(dir.path()), "page.html").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "text/plain; charset=utf-8"
    );
    assert_eq!(response.headers()[header::CONTENT_SECURITY_POLICY], SANDBOX);
}

#[tokio::test]
async fn missing_files_and_folders_are_not_found() {
    let dir = common::tempdir();
    for path in ["nothing.png", "img"] {
        let response = get_raw(workspace(dir.path()), path).await;
        assert_eq!(response.status(), StatusCode::NOT_FOUND, "{path}");
    }
}

/// Sparse: it takes no disk space.
fn sparse(dir: &Path, name: &str, size: u64) {
    let file = fs::File::create(dir.join("ws").join(name)).unwrap();
    file.set_len(size).unwrap();
}

#[tokio::test]
async fn file_comes_in_chunks_as_it_is_read() {
    let dir = common::tempdir();
    let state = workspace(dir.path());
    let content: Vec<u8> = (0..1_000_000u32).map(|i| (i % 251) as u8).collect();
    fs::write(dir.path().join("ws/notes.txt"), &content).unwrap();

    let response = get_raw(state, "notes.txt").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_LENGTH], "1000000");
    let chunks: Vec<_> = response.into_body().into_data_stream().collect().await;
    let chunks: Vec<_> = chunks.into_iter().map(Result::unwrap).collect();
    assert!(chunks.iter().all(|chunk| chunk.len() <= 64 * 1024));
    assert!(
        chunks.concat() == content,
        "the chunks differ from the file"
    );
}

#[tokio::test]
async fn a_file_that_grows_is_sent_up_to_its_length_at_the_open() {
    let dir = common::tempdir();
    let response = get_raw(workspace(dir.path()), "page.html").await;
    let path = dir.path().join("ws/page.html");
    let mut file = fs::File::options().append(true).open(path).unwrap();
    file.write_all(b"more").unwrap();
    assert_eq!(body(response).await, b"<script>alert(1)</script>");
}

/// The client must not take the part that it got for the whole file.
#[tokio::test]
async fn a_file_that_gets_shorter_closes_the_connection() {
    let dir = common::tempdir();
    let state = workspace(dir.path());
    // More than the buffers of the two sockets hold.
    sparse(dir.path(), "huge.bin", 64 * 1024 * 1024);
    let (_, addr) = common::served(state, LIMITS).await;
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let request = format!("GET /raw/huge.bin HTTP/1.1\r\nHost: {addr}\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = vec![0; 1024];
    stream.read_exact(&mut answer).await.unwrap();
    assert!(String::from_utf8_lossy(&answer).contains("content-length: 67108864\r\n"));

    sparse(dir.path(), "huge.bin", 0);
    let closed = async { while stream.read(&mut answer).await.is_ok_and(|read| read > 0) {} };
    // Before the header limit closes an idle connection.
    let limit = LIMITS.header / 2;
    tokio::time::timeout(limit, closed).await.unwrap();
}

#[tokio::test]
async fn head_gives_the_length_and_no_body() {
    let dir = common::tempdir();
    let state = workspace(dir.path());
    let size = 64 * 1024 * 1024 + 1;
    sparse(dir.path(), "huge.bin", size);

    let response = send_body(state, Method::HEAD, "/raw/huge.bin", &[HOST], "").await;
    assert_eq!(response.status(), StatusCode::OK);
    let headers = response.headers();
    assert_eq!(headers[header::CONTENT_LENGTH], size.to_string());
    assert_eq!(headers[header::CONTENT_TYPE], "text/plain; charset=utf-8");
    assert_eq!(headers[header::CONTENT_SECURITY_POLICY], SANDBOX);
    assert!(body(response).await.is_empty());
}
