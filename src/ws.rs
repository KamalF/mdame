use std::sync::Arc;

use axum::Extension;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::Response;
use tokio::sync::broadcast::{Receiver, error::RecvError};

use crate::app::AppState;
use crate::server::Checked;
use crate::watch::Event;

/// The page sends no message, only control frames of 125 bytes at most:
/// a larger message closes the socket, so that a client cannot make mdame
/// hold the 64 MB that axum allows. It is the size of the read buffer too,
/// which each socket keeps while idle: tungstenite's 128 KiB made 2,000
/// idle sockets hold 268 MB.
const MESSAGE_LIMIT: usize = 4 * 1024;

/// The largest event, of about 51 KiB, and some pongs. That event is a
/// rename of two paths of 4,350 bytes, the longest that inotify reports
/// under a root, and JSON writes a control character in 6 bytes. A client
/// that sends pings and reads none of the pongs would otherwise make mdame
/// hold them all. Over the limit, tungstenite keeps only the last pong, and
/// an event that does not fit closes the socket. The buffer keeps the size
/// that the pongs gave it, so the limit bounds what an idle socket holds.
const WRITE_BUFFER_LIMIT: usize = 56 * 1024;

/// Subscribes before the upgrade, so that no event is lost while the
/// connection opens.
pub async fn handler(
    State(app): State<Arc<AppState>>,
    Extension(Checked { token }): Extension<Checked>,
    upgrade: WebSocketUpgrade,
) -> Response {
    let events = app.events.subscribe();
    upgrade
        .read_buffer_size(MESSAGE_LIMIT)
        // `forward` waits until each event is written, so there is nothing
        // to gather before a write.
        .write_buffer_size(0)
        .max_message_size(MESSAGE_LIMIT)
        .max_frame_size(MESSAGE_LIMIT)
        .max_write_buffer_size(WRITE_BUFFER_LIMIT)
        .on_upgrade(move |socket| forward(socket, events, app, token))
}

/// `token` is the one that the guard checked: after a theft replaced it,
/// the socket closes instead of sending the next event.
async fn forward(
    mut socket: WebSocket,
    mut events: Receiver<Event>,
    app: Arc<AppState>,
    token: Option<String>,
) {
    loop {
        tokio::select! {
            event = events.recv() => {
                let event = match event {
                    Ok(event) => event,
                    // Events were dropped for this tab: it must refetch.
                    Err(RecvError::Lagged(_)) => Event::Resync,
                    Err(RecvError::Closed) => return,
                };
                if !app.is_current(token.as_deref()) {
                    return;
                }
                let json = serde_json::to_string(&event).expect("events serialize");
                if socket.send(Message::text(json)).await.is_err() {
                    return;
                }
            }
            // The page sends nothing; reading notices a closed tab at once
            // instead of at the next event.
            message = socket.recv() => match message {
                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => {}
            },
        }
    }
}
