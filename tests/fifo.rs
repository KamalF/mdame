//! A file swapped for a FIFO after the check of its path must not block a
//! thread: a plain open of a FIFO waits for a writer, maybe for ever.

mod common;

use std::fs;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use mdame::document;
use mdame::tree;
use mdame::workspace::Workspace;

const TEXT: &str = "# A\n";

const ROUNDS: usize = 2000;

/// Each round of the walk starts threads, and costs more.
const WALKS: usize = 200;

/// Runs `open` `rounds` times on a workspace that holds `a.md`, while
/// another thread swaps the file at `path` for a FIFO and back, as fast as
/// it can. Fails if the rounds take over 30 s: a thread waits on the FIFO.
fn race(path: &str, rounds: usize, open: impl Fn(&Workspace) + Send + 'static) {
    let dir = common::tempdir();
    let root = dir.path().join("ws");
    let swapped = root.join(path);
    fs::create_dir_all(swapped.parent().unwrap()).unwrap();
    fs::write(root.join("a.md"), TEXT).unwrap();
    fs::write(&swapped, TEXT).unwrap();
    // Hard links of these two, renamed over the path: it always exists.
    let (file, fifo) = (dir.path().join("file"), dir.path().join("fifo"));
    fs::write(&file, TEXT).unwrap();
    common::mkfifo(&fifo);
    let workspace = Workspace::open(&root).unwrap();

    let stop = Arc::new(AtomicBool::new(false));
    let swapper = thread::spawn({
        let stop = stop.clone();
        let next = root.join("next");
        move || {
            while !stop.load(Ordering::Relaxed) {
                for source in [&fifo, &file] {
                    fs::hard_link(source, &next).unwrap();
                    fs::rename(&next, &swapped).unwrap();
                }
            }
        }
    });
    let (done, ended) = mpsc::channel();
    // Not joined: a thread that waits on the FIFO never ends.
    thread::spawn(move || {
        for _ in 0..rounds {
            open(&workspace);
        }
        let _ = done.send(());
    });
    let ended = ended.recv_timeout(Duration::from_secs(30));
    stop.store(true, Ordering::Relaxed);
    swapper.join().unwrap();
    assert!(ended.is_ok(), "an open of {path} waits on the FIFO");
}

#[test]
fn the_view_never_waits_on_a_fifo() {
    race("a.md", ROUNDS, |workspace| {
        let _ = document::view(&workspace.dir, "a.md");
    });
}

/// The save opens the file to read and write: on Linux, that open never
/// waits, but the read after it would.
#[test]
fn the_save_never_waits_on_a_fifo() {
    let version = document::version(TEXT.as_bytes());
    race("a.md", ROUNDS, move |workspace| {
        // The same text: the save writes nothing, and makes no snapshot.
        let history = || Err(io::Error::other("no snapshot"));
        let _ = document::save(&workspace.dir, history, 20, "a.md", TEXT, &version);
    });
}

#[test]
fn a_revision_never_waits_on_a_fifo() {
    race(".mdame/history/a.md/1000.md", ROUNDS, |workspace| {
        let _ = document::revision(&workspace.dir, "a.md", "1000.md");
    });
}

/// The walk holds the lock that each walk takes: one that waits would stop
/// the tree and the live updates.
#[test]
fn the_walk_never_waits_on_a_fifo() {
    race(".gitignore", WALKS, |workspace| {
        tree::build(workspace);
    });
}
