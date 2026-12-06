mod common;

use std::fs;
use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;
use mdame::app::AppState;
use mdame::serve::{LIMITS, Limits};
use mdame::watch::Event;
use tokio::net::{TcpSocket, TcpStream};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

type Client = WebSocketStream<MaybeTlsStream<TcpStream>>;

/// The `Arc` lets the test send events.
async fn served(state: AppState) -> (Arc<AppState>, String) {
    served_with(state, LIMITS).await
}

async fn served_with(state: AppState, limits: Limits) -> (Arc<AppState>, String) {
    let (state, addr) = common::served(state, limits).await;
    (state, format!("ws://{addr}/ws"))
}

async fn connect(url: &str) -> Client {
    tokio_tungstenite::connect_async(url).await.unwrap().0
}

async fn next_text(client: &mut Client) -> String {
    let message = timeout(Duration::from_secs(2), client.next()).await;
    match message.expect("a message within 2 s").unwrap().unwrap() {
        Message::Text(text) => text.to_string(),
        other => panic!("expected text, got {other:?}"),
    }
}

#[tokio::test]
async fn file_change_reaches_the_tab_with_a_relative_path() {
    let dir = common::tempdir();
    let (_state, url) = served(common::workspace(dir.path(), &[("docs/a.md", b"# A\n")])).await;
    let mut client = connect(&url).await;
    // On macOS, FSEvents can report the creation of the workspace's files
    // after the watch starts, as in `tests/watch.rs`.
    if cfg!(target_os = "macos") {
        let mut wait = Duration::from_secs(2);
        while let Ok(Some(_)) = timeout(wait, client.next()).await {
            wait = Duration::from_millis(500);
        }
    }

    fs::write(dir.path().join("ws/docs/a.md"), "# Changed\n").unwrap();
    let text = next_text(&mut client).await;
    let changed = r#"{"type":"changed","path":"docs/a.md"}"#;
    // For some seconds after the creation of a file, FSEvents keeps
    // reporting it.
    let created = r#"{"type":"created","path":"docs/a.md"}"#;
    assert!(
        text == changed || cfg!(target_os = "macos") && text == created,
        "got {text}"
    );
}

/// A socket that a stolen token opened must not keep getting events.
#[tokio::test]
async fn a_new_token_closes_the_sockets_of_the_old_one() {
    let (state, url) = served(common::local()).await;
    let mut client = connect(&url).await;

    state.access.lock().unwrap().token = Some("new".to_string());
    state.events.send(Event::Resync).unwrap();
    let message = timeout(Duration::from_secs(2), client.next()).await;
    let closed = match message.expect("an answer within 2 s") {
        None | Some(Err(_)) | Some(Ok(Message::Close(_))) => true,
        Some(Ok(_)) => false,
    };
    assert!(closed);
}

/// A tab keeps its socket open, idle, for as long as it shows the page.
#[tokio::test]
async fn the_header_timeout_does_not_close_a_socket() {
    let header_timeout = Duration::from_millis(100);
    let limits = Limits {
        header: header_timeout,
        ..LIMITS
    };
    let (state, url) = served_with(common::local(), limits).await;
    let mut client = connect(&url).await;

    tokio::time::sleep(4 * header_timeout).await;
    state.events.send(Event::Resync).unwrap();
    assert_eq!(next_text(&mut client).await, r#"{"type":"resync"}"#);
}

/// The write limit closes only a tab that reads nothing.
#[tokio::test]
async fn the_write_limit_does_not_close_a_socket_that_reads() {
    let write = Duration::from_millis(100);
    let limits = Limits { write, ..LIMITS };
    let (state, url) = served_with(common::local(), limits).await;
    let mut client = connect(&url).await;

    for _ in 0..3 {
        tokio::time::sleep(4 * write).await;
        state.events.send(Event::Resync).unwrap();
        assert_eq!(next_text(&mut client).await, r#"{"type":"resync"}"#);
    }
}

/// A tab that reads nothing, such as one of a stopped browser, must not
/// hold its socket and its task for good.
#[tokio::test]
async fn a_socket_that_reads_nothing_is_closed() {
    let write = Duration::from_millis(100);
    let limits = Limits { write, ..LIMITS };
    let (state, url) = served_with(common::local(), limits).await;
    let socket = TcpSocket::new_v4().unwrap();
    socket.set_recv_buffer_size(1).unwrap();
    let stream = socket.connect(state.addr).await.unwrap();
    let client = tokio_tungstenite::client_async(url, stream).await.unwrap();

    let changed = Event::Changed {
        path: "a".repeat(1000),
    };
    let closed = timeout(Duration::from_secs(2), async {
        while state.events.receiver_count() > 0 {
            for _ in 0..50 {
                let _ = state.events.send(changed.clone());
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await;
    closed.expect("the server closes the socket within 2 s");
    drop(client);
}

#[tokio::test]
async fn every_tab_gets_each_event() {
    let (state, url) = served(common::local()).await;
    let mut first = connect(&url).await;
    let mut second = connect(&url).await;

    state.events.send(Event::Resync).unwrap();
    for client in [&mut first, &mut second] {
        assert_eq!(next_text(client).await, r#"{"type":"resync"}"#);
    }
}

#[tokio::test]
async fn lagging_tab_gets_resync() {
    let (state, url) = served(common::local()).await;
    let mut client = connect(&url).await;

    // This test runs on one thread: the loop does not yield, so the
    // connection task cannot read until all events are sent.
    let changed = |i: usize| Event::Changed {
        path: format!("{i}.md"),
    };
    for i in 0..300 {
        state.events.send(changed(i)).unwrap();
    }
    assert_eq!(next_text(&mut client).await, r#"{"type":"resync"}"#);
    assert_eq!(
        next_text(&mut client).await,
        r#"{"type":"changed","path":"44.md"}"#
    );
}

#[tokio::test]
async fn closed_tab_unsubscribes() {
    let (state, url) = served(common::local()).await;
    let client = connect(&url).await;
    assert_eq!(state.events.receiver_count(), 1);

    drop(client);
    timeout(Duration::from_secs(2), async {
        while state.events.receiver_count() > 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the receiver is dropped");
}
