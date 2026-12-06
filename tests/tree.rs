mod common;

use std::path::Path;

use axum::http::StatusCode;
use common::get_json;

#[tokio::test]
async fn tree_of_the_open_workspace() {
    let dir = common::tempdir();
    let state = common::workspace(dir.path(), &[("docs/a.md", b"")]);

    let (status, body) = get_json(state, "/api/tree").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["kind"], "dir");
    let docs = &body["children"][0];
    assert_eq!(docs["path"], "docs");
    assert_eq!(docs["children"][0]["path"], "docs/a.md");
    assert_eq!(docs["children"][0]["kind"], "file");
    assert_eq!(docs["children"][0]["family"], "markdown");
    assert_eq!(docs.get("family"), None);
    assert_eq!(docs["children"][0].get("children"), None);
}

/// Makes `path` an ignore file that the walk refuses: one over 16 KiB.
fn over_16_kib(path: &Path) {
    let file = std::fs::File::create(path).unwrap();
    file.set_len(16 * 1024 + 1).unwrap();
}

/// The page names the ignore file that emptied the tree, as the terminal
/// does: a FIFO would block the walker, and a file over 16 KiB could cost
/// gigabytes.
#[tokio::test]
async fn the_root_names_the_ignore_file_that_emptied_the_tree() {
    let dir = common::tempdir();
    let state = common::workspace(dir.path(), &[("a.md", b"")]);
    let root = dir.path().join("ws");
    common::mkfifo(&root.join(".gitignore"));
    let (status, body) = get_json(state, "/api/tree").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body.get("children"), None);
    let gitignore = root.canonicalize().unwrap().join(".gitignore");
    let expected = format!("{} is not a regular file", gitignore.display());
    assert_eq!(body["refused"], expected.as_str());

    let dir = common::tempdir();
    let state = common::workspace(dir.path(), &[("a.md", b"")]);
    over_16_kib(&dir.path().join("ws/.ignore"));
    let (_, body) = get_json(state, "/api/tree").await;
    let ignore = dir.path().canonicalize().unwrap().join("ws/.ignore");
    let expected = format!("{} is over 16 KiB", ignore.display());
    assert_eq!(body["refused"], expected.as_str());
}

/// A refused subfolder leaves the rest of the tree: the root has no reason.
#[tokio::test]
async fn a_refused_subfolder_gives_no_reason() {
    let dir = common::tempdir();
    let state = common::workspace(dir.path(), &[("a.md", b""), ("sub/b.md", b"")]);
    over_16_kib(&dir.path().join("ws/sub/.gitignore"));
    let (_, body) = get_json(state, "/api/tree").await;
    assert_eq!(body["children"][0]["path"], "a.md");
    assert_eq!(body["children"].as_array().unwrap().len(), 1);
    assert_eq!(body.get("refused"), None);
}
