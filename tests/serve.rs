mod common;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mdame::app::AppState;
use mdame::serve::serve;
use mdame::server::router;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::timeout;

/// Short, so that the tests take well under a second.
const HEADER_TIMEOUT: Duration = Duration::from_millis(300);

async fn served(state: AppState) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let state = Arc::new(AppState { addr, ..state });
    tokio::spawn(serve(listener, router(state), HEADER_TIMEOUT));
    addr
}

/// Sends `request`, then reads until the server closes the connection.
/// Returns what it read, and the time from the connection to the close.
async fn read_until_closed(addr: SocketAddr, request: &str) -> (String, Duration) {
    let start = Instant::now();
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut read = Vec::new();
    let closed = timeout(Duration::from_secs(2), stream.read_to_end(&mut read)).await;
    // A reset counts as a close too.
    let _ = closed.expect("the server closes the connection within 2 s");
    (String::from_utf8_lossy(&read).into_owned(), start.elapsed())
}

/// A client that sends its headers slowly must not hold a file descriptor
/// for ever.
#[tokio::test]
async fn a_request_with_no_end_of_headers_is_closed() {
    let addr = served(common::local()).await;
    let partial = format!("GET /api/state HTTP/1.1\r\nHost: {addr}\r\n");

    let (read, elapsed) = read_until_closed(addr, &partial).await;
    assert_eq!(read, "");
    assert!(elapsed >= HEADER_TIMEOUT, "closed after {elapsed:?}");
}

#[tokio::test]
async fn an_idle_connection_is_closed_after_its_answer() {
    let addr = served(common::local()).await;
    let request = format!("GET /api/state HTTP/1.1\r\nHost: {addr}\r\n\r\n");

    let (read, elapsed) = read_until_closed(addr, &request).await;
    assert!(read.starts_with("HTTP/1.1 200 OK\r\n"), "got {read}");
    assert!(elapsed >= HEADER_TIMEOUT, "closed after {elapsed:?}");
}
