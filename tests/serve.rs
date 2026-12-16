mod common;

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use mdame::serve::Limits;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpSocket, TcpStream};
use tokio::time::timeout;

/// Short, so that the tests take well under a second.
const HEADER_TIMEOUT: Duration = Duration::from_millis(300);
const WRITE_TIMEOUT: Duration = Duration::from_millis(300);
const LIMITS: Limits = Limits {
    header: HEADER_TIMEOUT,
    write: WRITE_TIMEOUT,
};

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
    let (_, addr) = common::served(common::local(), LIMITS).await;
    let partial = format!("GET /api/state HTTP/1.1\r\nHost: {addr}\r\n");

    let (read, elapsed) = read_until_closed(addr, &partial).await;
    assert_eq!(read, "");
    assert!(elapsed >= HEADER_TIMEOUT, "closed after {elapsed:?}");
}

#[tokio::test]
async fn an_idle_connection_is_closed_after_its_answer() {
    let (_, addr) = common::served(common::local(), LIMITS).await;
    let request = format!("GET /api/state HTTP/1.1\r\nHost: {addr}\r\n\r\n");

    let (read, elapsed) = read_until_closed(addr, &request).await;
    assert!(read.starts_with("HTTP/1.1 200 OK\r\n"), "got {read}");
    assert!(elapsed >= HEADER_TIMEOUT, "closed after {elapsed:?}");
}

/// A client that sends requests and never reads the answers must not hold
/// the connection: hyper's header timer does not run while it writes.
#[tokio::test]
async fn a_client_that_reads_no_answer_is_closed() {
    let limits = Limits {
        header: Duration::from_secs(10),
        write: WRITE_TIMEOUT,
    };
    let (_, addr) = common::served(common::local(), limits).await;
    let socket = TcpSocket::new_v4().unwrap();
    // The answers fill a small window at once. The OS rounds it up.
    socket.set_recv_buffer_size(1).unwrap();
    let mut stream = socket.connect(addr).await.unwrap();
    let request = format!("GET / HTTP/1.1\r\nHost: {addr}\r\n\r\n");

    // Once the server's writes wait, it reads no more requests, and the
    // writes of this client wait too, until the server closes.
    let start = Instant::now();
    let pipelined = async { while stream.write_all(request.as_bytes()).await.is_ok() {} };
    let closed = timeout(Duration::from_secs(2), pipelined).await;
    closed.expect("the server closes the connection within 2 s");
    let elapsed = start.elapsed();
    assert!(elapsed >= WRITE_TIMEOUT, "closed after {elapsed:?}");
}

/// A raw file goes out in two writes, its headers and its body. The OS must
/// not hold the second one until the client's ACK of the first, which comes
/// some 40 ms later.
#[tokio::test]
async fn small_raw_files_come_one_after_the_other_without_a_pause() {
    let dir = common::tempdir();
    let state = common::workspace(dir.path(), &[("a.png", b"image")]);
    let (_, addr) = common::served(state, mdame::serve::LIMITS).await;
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let request = format!("GET /raw/a.png HTTP/1.1\r\nHost: {addr}\r\n\r\n");
    let start = Instant::now();
    for _ in 0..50 {
        stream.write_all(request.as_bytes()).await.unwrap();
        let mut answer = Vec::new();
        while !answer.ends_with(b"\r\n\r\nimage") {
            assert_ne!(stream.read_buf(&mut answer).await.unwrap(), 0);
        }
    }
    let elapsed = start.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "50 files took {elapsed:?}"
    );
}
