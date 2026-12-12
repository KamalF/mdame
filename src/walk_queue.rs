//! The walks that clients ask for, through `/api/tree` and `/api/search`.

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
static QUEUE: Queue = Queue::new(PLACES, WAIT);

/// A tab asks for one tree and one search at a time, and a few tabs share
/// a mdame.
const PLACES: usize = 16;

/// A walk that never ends, such as one blocked by a FIFO that the walker
/// opens, must not hold the waiting requests for good.
const WAIT: Duration = Duration::from_secs(10);

/// Runs `walk`, which walks the workspace, on a thread of the blocking
/// pool, once the walks of the requests before it have ended. Gives
/// `ApiError::Busy` instead when the queue is full or the wait too long.
pub async fn run<T: Send + 'static>(
    walk: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ApiError> {
    QUEUE.run(walk).await
}

struct Queue {
    turn: Semaphore,
    /// For the requests that wait for the turn. A request that finds none,
    /// or that waits past `wait`, gets 503.
    places: Semaphore,
    wait: Duration,
}

impl Queue {
    const fn new(places: usize, wait: Duration) -> Self {
        Queue {
            turn: Semaphore::const_new(1),
            places: Semaphore::const_new(places),
            wait,
        }
    }

    async fn run<T: Send + 'static>(
        &'static self,
        walk: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, ApiError> {
        // A request that hyper drops gives its place back.
        let place = self.places.try_acquire().map_err(|_| busy())?;
        let turn = tokio::time::timeout(self.wait, self.turn.acquire())
            .await
            .map_err(|_| busy())?
            .expect("the turn is never closed");
        drop(place);
        // Kept until the walk ends, even if hyper drops the request meanwhile.
        let walked = tokio::task::spawn_blocking(move || {
            let _turn = turn;
            walk()
        })
        .await?;
        Ok(walked)
    }
}

fn busy() -> ApiError {
    ApiError::Busy("try again in a moment: mdame is busy walking the folder for other requests")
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

    /// A walk that runs until the test sends to the sender that it returns.
    async fn long_walk(
        queue: &'static Queue,
    ) -> (
        std::sync::mpsc::Sender<()>,
        JoinHandle<Result<(), ApiError>>,
    ) {
        let (started, has_started) = tokio::sync::oneshot::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        let walk = tokio::spawn(queue.run(move || {
            started.send(()).unwrap();
            released.recv().unwrap();
        }));
        has_started.await.unwrap();
        (release, walk)
    }

    /// Requests that wait for their turn, each in a task of its own.
    async fn waiting(queue: &'static Queue, count: usize) -> Vec<JoinHandle<Result<(), ApiError>>> {
        let requests = (0..count).map(|_| tokio::spawn(queue.run(|| ()))).collect();
        // The tasks take their places on this thread, while this one sleeps.
        tokio::time::sleep(Duration::from_millis(50)).await;
        requests
    }

    fn assert_busy(answer: Result<(), ApiError>) {
        let error = answer.expect_err("the request gets no walk");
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
        let queue = Box::leak(Box::new(Queue::new(2, Duration::from_secs(60))));
        let (release, first) = long_walk(queue).await;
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
        let queue = Box::leak(Box::new(Queue::new(2, wait)));
        let (release, first) = long_walk(queue).await;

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
}
