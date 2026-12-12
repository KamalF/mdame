//! The work that clients ask for and that mdame bounds: the walks of the
//! workspace, through `/api/tree` and `/api/search`, and the renders,
//! through `/api/file` and `/api/render`.

use crate::error::ApiError;
use std::time::Duration;
use tokio::sync::Semaphore;

/// The walks run one at a time (`tree::WALKING`). A request waits for its
/// turn here, with no thread, so that hyper can drop it when its client
/// leaves. Otherwise each request would hold a thread of tokio's blocking
/// pool while it waits for `WALKING`, and the reads of files share that
/// pool: 15,251 searches whose clients left after 50 ms held 511 threads,
/// and the next view of a file took 108 s. The watcher takes `WALKING`
/// only, so that it waits for one walk of a client at most.
///
/// hyper does not see every client leave: it stops reading a connection
/// whose request announces a body that it does not send, or that sends
/// bytes after the request in the same write. Such a request keeps its
/// place until its turn or the end of its wait: with no bound, 14,306 such
/// searches in 2 s held 14,114 descriptors, and the next tree took 150 s.
pub static WALKS: Queue = Queue::new(
    1,
    PLACES,
    WAIT,
    "try again in a moment: mdame is busy walking the folder for other requests",
);

/// A render runs to its end, even when hyper drops its request, and a
/// crafted file of 1 MB, such as a table of 500 columns, holds about
/// 425 MB for 3 s: with no bound, 8 views of it whose clients left after
/// 50 ms held 3.4 GB. Two turns, so that a long render leaves one to the
/// other views.
pub static RENDERS: Queue = Queue::new(
    2,
    PLACES,
    WAIT,
    "try again in a moment: mdame is busy rendering files for other requests",
);

/// In each queue. A tab has at most one tree and one search that wait for
/// a walk, and one view and one preview that wait for a render: a newer
/// tree, search or view aborts the request of the one before, and a tab
/// runs one preview at a time. A browser sends at most 6 requests at a
/// time to one host, shared by its tabs: 16 places hold the requests of
/// two browsers.
const PLACES: usize = 16;

/// Work that never ends, such as a walk blocked by a FIFO that the walker
/// opens, must not hold the waiting requests for good.
const WAIT: Duration = Duration::from_secs(10);

pub struct Queue {
    turns: Semaphore,
    /// For the requests that wait for a turn. A request that finds none,
    /// or that waits past `wait`, gets 503.
    places: Semaphore,
    wait: Duration,
    busy: &'static str,
}

impl Queue {
    const fn new(turns: usize, places: usize, wait: Duration, busy: &'static str) -> Self {
        Queue {
            turns: Semaphore::const_new(turns),
            places: Semaphore::const_new(places),
            wait,
            busy,
        }
    }

    /// Runs `work` on a thread of the blocking pool, once it has a turn.
    /// Gives `ApiError::Busy` instead when the queue is full or the wait too
    /// long.
    pub async fn run<T: Send + 'static>(
        &'static self,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, ApiError> {
        // A request that hyper drops gives its place back.
        let place = self.places.try_acquire().map_err(|_| self.busy())?;
        let turn = tokio::time::timeout(self.wait, self.turns.acquire())
            .await
            .map_err(|_| self.busy())?
            .expect("the turns are never closed");
        drop(place);
        // Kept until the work ends, even if hyper drops the request meanwhile.
        let done = tokio::task::spawn_blocking(move || {
            let _turn = turn;
            work()
        })
        .await?;
        Ok(done)
    }

    fn busy(&self) -> ApiError {
        ApiError::Busy(self.busy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::{self, WALKING};
    use axum::{http::StatusCode, response::IntoResponse};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, PoisonError};
    use std::time::Instant;
    use tokio::task::JoinHandle;

    /// hyper drops the future of a request whose client closed its
    /// connection. A walk that started anyway would hold a thread of the
    /// blocking pool while it waits for `WALKING`.
    #[tokio::test]
    async fn a_request_dropped_while_it_waits_never_walks() {
        let root = crate::workspace::tempdir();
        let (started, has_started) = tokio::sync::oneshot::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        // A long walk of another client.
        let first = tokio::spawn(WALKS.run(move || {
            let _walking = WALKING.lock().unwrap_or_else(PoisonError::into_inner);
            started.send(()).unwrap();
            released.recv().unwrap();
        }));
        has_started.await.unwrap();

        let walked = Arc::new(AtomicUsize::new(0));
        for _ in 0..8 {
            let (root, walked) = (root.path().to_owned(), walked.clone());
            let request = WALKS.run(move || {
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
        WALKS
            .run(move || tree::walk(&root, |_| Some(())))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(walked.load(Ordering::SeqCst), 0);
    }

    /// Work that runs until the test sends to the sender that it returns.
    async fn long_work(
        queue: &'static Queue,
    ) -> (
        std::sync::mpsc::Sender<()>,
        JoinHandle<Result<(), ApiError>>,
    ) {
        let (started, has_started) = tokio::sync::oneshot::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        let work = tokio::spawn(queue.run(move || {
            started.send(()).unwrap();
            released.recv().unwrap();
        }));
        has_started.await.unwrap();
        (release, work)
    }

    /// Requests that wait for their turn, each in a task of its own.
    async fn waiting(queue: &'static Queue, count: usize) -> Vec<JoinHandle<Result<(), ApiError>>> {
        let requests = (0..count).map(|_| tokio::spawn(queue.run(|| ()))).collect();
        // The tasks take their places on this thread, while this one sleeps.
        tokio::time::sleep(Duration::from_millis(50)).await;
        requests
    }

    fn assert_busy(answer: Result<(), ApiError>) {
        let error = answer.expect_err("the request gets no turn");
        assert!(matches!(error, ApiError::Busy(_)), "{error:?}");
        assert_eq!(
            error.into_response().status(),
            StatusCode::SERVICE_UNAVAILABLE
        );
    }

    /// hyper never drops some requests whose clients left: they must not
    /// pile up in the queue.
    #[tokio::test]
    async fn a_request_that_finds_the_queue_full_gets_busy_at_once() {
        let queue = Box::leak(Box::new(Queue::new(1, 2, Duration::from_secs(60), "busy")));
        let (release, first) = long_work(queue).await;
        let waiting = waiting(queue, 2).await;

        let answer = tokio::time::timeout(Duration::from_secs(5), queue.run(|| ())).await;
        assert_busy(answer.expect("a full queue answers at once"));

        release.send(()).unwrap();
        first.await.unwrap().unwrap();
        for request in waiting {
            request.await.unwrap().unwrap();
        }
    }

    /// A walk that never ends must not hold the waiting requests for good.
    #[tokio::test]
    async fn a_request_that_waits_past_the_limit_gets_busy() {
        let wait = Duration::from_millis(200);
        let queue = Box::leak(Box::new(Queue::new(1, 2, wait, "busy")));
        let (release, first) = long_work(queue).await;

        let asked = Instant::now();
        let answer = tokio::time::timeout(Duration::from_secs(5), queue.run(|| ())).await;
        assert_busy(answer.expect("the request waits for the limit only"));
        assert!(asked.elapsed() >= wait);
        // Its place is free again: the queue still holds 2 requests.
        let waiting = waiting(queue, 2).await;
        release.send(()).unwrap();
        first.await.unwrap().unwrap();
        for request in waiting {
            request.await.unwrap().unwrap();
        }
    }

    /// Each render of a crafted file can hold hundreds of megabytes.
    #[tokio::test]
    async fn the_renders_run_two_at_a_time() {
        let (release_first, first) = long_work(&RENDERS).await;
        let (release_second, second) = long_work(&RENDERS).await;
        let rendered = Arc::new(AtomicUsize::new(0));
        let third = tokio::spawn(RENDERS.run({
            let rendered = rendered.clone();
            move || rendered.fetch_add(1, Ordering::SeqCst)
        }));
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(rendered.load(Ordering::SeqCst), 0, "the third render waits");

        release_first.send(()).unwrap();
        first.await.unwrap().unwrap();
        third.await.unwrap().unwrap();
        assert_eq!(rendered.load(Ordering::SeqCst), 1);
        release_second.send(()).unwrap();
        second.await.unwrap().unwrap();
    }
}
