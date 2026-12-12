//! `--read-only`: the routes that write, the preview and the revisions of
//! the editor answer 403, and change nothing.

mod common;

use std::fs;
use std::path::Path;

use axum::http::{Method, StatusCode};
use common::{HOST, JSON, etag, get_json, send_body, status_and_json};
use mdame::app::AppState;
use mdame::document::RENDER_LIMIT;
use serde_json::json;

fn read_only(dir: &Path) -> AppState {
    let files: &[(&str, &[u8])] = &[("a.md", b"# A\n"), (".mdame/history/a.md/1.md", b"# 0\n")];
    AppState {
        read_only: true,
        ..common::workspace(dir, files)
    }
}

#[tokio::test]
async fn the_state_says_whether_mdame_is_read_only() {
    let dir = common::tempdir();
    let (_, body) = get_json(read_only(dir.path()), "/api/state").await;
    assert_eq!(body["read_only"], true);

    let (_, body) = get_json(common::local(), "/api/state").await;
    assert_eq!(body["read_only"], false);
}

#[tokio::test]
async fn each_route_that_writes_refuses_and_writes_nothing() {
    let dir = common::tempdir();
    let save = json!({ "content": "# B\n" }).to_string();
    let if_match = etag(b"# A\n");
    let cases = [
        (Method::PUT, "/api/file?path=a.md", JSON, save),
        (
            Method::POST,
            "/api/file",
            JSON,
            json!({ "path": "b.md" }).to_string(),
        ),
        (
            Method::POST,
            "/api/image?path=c.png",
            ("content-type", "image/png"),
            "png".to_owned(),
        ),
        (
            Method::POST,
            "/api/history/restore",
            JSON,
            json!({ "path": "a.md", "id": "1.md" }).to_string(),
        ),
    ];
    for (method, uri, content_type, body) in cases {
        let headers = [HOST, content_type, ("if-match", &if_match)];
        let response = send_body(read_only(dir.path()), method, uri, &headers, &body).await;
        let (status, error) = status_and_json(response).await;

        assert_eq!(status, StatusCode::FORBIDDEN, "{uri}");
        assert_eq!(
            error["error"]["message"],
            "mdame is read-only: restart it without --read-only to change files",
            "{uri}"
        );
        assert_eq!(
            fs::read(dir.path().join("ws/a.md")).unwrap(),
            b"# A\n",
            "{uri}"
        );
        assert!(!dir.path().join("ws/b.md").exists(), "{uri}");
        assert!(!dir.path().join("ws/c.png").exists(), "{uri}");
    }
}

/// A read-only page loads no editor, so it never asks for a preview. The
/// route renders text that the client sends, and a crafted text keeps a
/// core busy for hours.
#[tokio::test]
async fn the_preview_of_the_editor_is_refused() {
    let dir = common::tempdir();
    let preview = json!({ "path": "a.md", "content": "# B\n" }).to_string();
    let response = send_body(
        read_only(dir.path()),
        Method::POST,
        "/api/render",
        &[HOST, JSON],
        &preview,
    )
    .await;
    let (status, error) = status_and_json(response).await;

    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        error["error"]["message"],
        "mdame is read-only: restart it without --read-only to change files"
    );
}

/// Only the revisions panel of the editor asks for them, and a read-only
/// page loads no editor.
#[tokio::test]
async fn the_revisions_of_the_editor_are_refused() {
    let dir = common::tempdir();
    for uri in [
        "/api/history?path=a.md",
        "/api/history/view?path=a.md&id=1.md",
    ] {
        let response = send_body(read_only(dir.path()), Method::GET, uri, &[HOST], "").await;
        let (status, error) = status_and_json(response).await;

        assert_eq!(status, StatusCode::FORBIDDEN, "{uri}");
        assert_eq!(
            error["error"]["message"],
            "mdame is read-only: restart it without --read-only to change files",
            "{uri}"
        );
    }
}

/// The view asks for `/api/source` too: it finds where its file moved by
/// the text of the file.
#[tokio::test]
async fn the_routes_that_read_still_answer() {
    let dir = common::tempdir();
    let cases = ["/api/file?path=a.md", "/api/source?path=a.md", "/raw/a.md"];
    for uri in cases {
        let response = send_body(read_only(dir.path()), Method::GET, uri, &[HOST], "").await;
        assert_eq!(response.status(), StatusCode::OK, "{uri}");
    }
}

/// The view asks for `/api/source` only to compare a moved file with its
/// `source`, which is 1 MB at most. An answer of up to 8 MB, which JSON
/// can make 6 times longer, would let a client that reads slowly make
/// mdame hold it for each request.
#[tokio::test]
async fn the_source_of_a_file_over_1_mb_is_refused() {
    let dir = common::tempdir();
    let limit = RENDER_LIMIT as usize;
    let (fits, over) = (vec![b'a'; limit], vec![b'a'; limit + 1]);
    let files: &[(&str, &[u8])] = &[("fits.md", &fits), ("over.md", &over)];
    let editable = common::workspace(dir.path(), files);
    let read_only = || AppState {
        read_only: true,
        ..common::workspace(dir.path(), files)
    };

    let (status, _) = get_json(read_only(), "/api/source?path=fits.md").await;
    assert_eq!(status, StatusCode::OK);
    let (status, error) = get_json(read_only(), "/api/source?path=over.md").await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(error["error"]["code"], "too_large");
    let (status, _) = get_json(editable, "/api/source?path=over.md").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn no_file_is_editable() {
    let dir = common::tempdir();
    let (_, file) = get_json(read_only(dir.path()), "/api/file?path=a.md").await;
    assert_eq!(file["editable"], false);
}
