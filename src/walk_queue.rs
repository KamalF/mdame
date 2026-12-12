//! The walks that clients ask for, through `/api/tree` and `/api/search`.

use tokio::sync::Semaphore;
use tokio::task::JoinError;

/// The walks run one at a time (`tree::WALKING`). A request waits for its
/// turn here, with no thread, so that hyper can drop it when its client
/// leaves. Otherwise each request would hold a thread of tokio's blocking
/// pool while it waits for `WALKING`, and the reads of files share that
/// pool: 15,251 searches whose clients left after 50 ms held 511 threads,
/// and the next view of a file took 108 s. The watcher takes `WALKING`
/// only, so that it waits for one walk of a client at most.
static TURN: Semaphore = Semaphore::const_new(1);

/// Runs `walk`, which walks the workspace, on a thread of the blocking
/// pool, once the walks of the requests before it have ended.
pub async fn run<T: Send + 'static>(
    walk: impl FnOnce() -> T + Send + 'static,
) -> Result<T, JoinError> {
    let turn = TURN.acquire().await.expect("TURN is never closed");
    // Kept until the walk ends, even if hyper drops the request meanwhile.
    tokio::task::spawn_blocking(move || {
        let _turn = turn;
        walk()
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::{self, WALKING};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, PoisonError};
    use std::time::Duration;

    /// hyper drops the future of a request whose client closed its
    /// connection. A walk that started anyway would hold a thread of the
    /// blocking pool while it waits for `WALKING`.
    #[tokio::test]
    async fn a_request_dropped_while_it_waits_never_walks() {
        let root = crate::workspace::tempdir();
        let (started, has_started) = tokio::sync::oneshot::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        // A long walk of another client.
        let first = tokio::spawn(run(move || {
            let _walking = WALKING.lock().unwrap_or_else(PoisonError::into_inner);
            started.send(()).unwrap();
            released.recv().unwrap();
        }));
        has_started.await.unwrap();

        let walked = Arc::new(AtomicUsize::new(0));
        for _ in 0..8 {
            let (root, walked) = (root.path().to_owned(), walked.clone());
            let request = run(move || {
                tree::walk(&root, |_| Some(())).unwrap();
                walked.fetch_add(1, Ordering::SeqCst);
            });
            let left = tokio::time::timeout(Duration::from_millis(20), request).await;
            assert!(left.is_err(), "the request waits for the first walk");
        }
        release.send(()).unwrap();
        first.await.unwrap().unwrap();
        // A later request walks after any walk that still waits.
        let root = root.path().to_owned();
        run(move || tree::walk(&root, |_| Some(())))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(walked.load(Ordering::SeqCst), 0);
    }
}
