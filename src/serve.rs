//! Serves the router over HTTP/1, as `axum::serve` does, with a time limit
//! for the headers of each request, which `axum::serve` cannot set.

use std::io::{self, ErrorKind};
use std::time::Duration;

use axum::Router;
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use tokio::net::TcpListener;

/// A client must send the headers of a request within this time, from the
/// start of its connection or from the end of the answer before. Otherwise
/// mdame closes the connection: a client that sends its headers slowly, or
/// keeps idle connections, must not hold every file descriptor.
pub const HEADER_TIMEOUT: Duration = Duration::from_secs(10);

/// Serves until the process stops. A WebSocket leaves hyper's HTTP/1 state
/// once upgraded, so the time limit does not close it.
pub async fn serve(listener: TcpListener, router: Router, header_timeout: Duration) {
    loop {
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(error) => {
                wait_after(&error).await;
                continue;
            }
        };
        let service = TowerToHyperService::new(router.clone());
        tokio::spawn(async move {
            let served = http1::Builder::new()
                .timer(TokioTimer::new())
                .header_read_timeout(header_timeout)
                .serve_connection(TokioIo::new(stream), service)
                .with_upgrades()
                .await;
            if let Err(error) = served {
                tracing::debug!("connection closed: {error}");
            }
        });
    }
}

/// Out of file descriptors, `accept` fails until a connection closes: a
/// pause, as in `axum::serve`, keeps the loop from spinning meanwhile. A
/// client that left before its accept costs no pause.
async fn wait_after(error: &io::Error) {
    let client_left = matches!(
        error.kind(),
        ErrorKind::ConnectionRefused | ErrorKind::ConnectionAborted | ErrorKind::ConnectionReset
    );
    if !client_left {
        tracing::error!("accept error: {error}");
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}
