mod common;

use std::fs;
use std::path::Path;

use axum::http::{Method, StatusCode, header};
use axum::response::Response;
use common::{HOST, send, send_body};
use futures_util::StreamExt;
use mdame::app::AppState;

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

/// The body as it comes, chunk by chunk. `keep` says whether to keep the
/// bytes of each chunk, or only its size.
async fn chunks(response: Response, keep: bool) -> (Vec<usize>, Vec<u8>) {
    let mut stream = response.into_body().into_data_stream();
    let (mut sizes, mut bytes) = (Vec::new(), Vec::new());
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.unwrap();
        sizes.push(chunk.len());
        if keep {
            bytes.extend_from_slice(&chunk);
        }
    }
    (sizes, bytes)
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
    let (sizes, bytes) = chunks(response, true).await;
    assert!(sizes.iter().all(|&size| size <= 64 * 1024), "{sizes:?}");
    assert!(bytes == content, "the chunks differ from the file");
}

#[tokio::test]
async fn file_over_64_mb_is_sent_with_its_length() {
    let dir = common::tempdir();
    let state = workspace(dir.path());
    let size = 64 * 1024 * 1024 + 1;
    sparse(dir.path(), "huge.bin", size);

    let response = get_raw(state, "huge.bin").await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_LENGTH], size.to_string());
    let (sizes, _) = chunks(response, false).await;
    assert_eq!(sizes.iter().sum::<usize>() as u64, size);
    assert!(sizes.iter().all(|&size| size <= 64 * 1024));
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

#[tokio::test]
async fn fifo_is_not_opened() {
    let dir = common::tempdir();
    let state = workspace(dir.path());
    let fifo = dir.path().join("ws/pipe.png");
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success()
    );
    let response = get_raw(state, "pipe.png").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
