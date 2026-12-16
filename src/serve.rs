//! Serves the router over HTTP/1, as `axum::serve` does, with time limits
//! for the headers of each request and for each write, which
//! `axum::serve` cannot set.

use std::future::Future;
use std::io::{self, ErrorKind, IoSlice};
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use axum::Router;
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpListener;
use tokio::time::{Instant, Sleep, sleep};

/// The time limits of each connection. The tests make them short.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// A client must send the headers of a request within this time, from
    /// the start of its connection or from the end of the answer before.
    /// Otherwise mdame closes the connection: a client that sends its
    /// headers slowly, or keeps idle connections, must not hold every file
    /// descriptor.
    pub header: Duration,
    /// A write that sends no byte for this time closes the connection:
    /// hyper sets no limit on writes, and a client that never reads the
    /// answers would hold the connection, and a WebSocket, for good.
    pub write: Duration,
}

pub const LIMITS: Limits = Limits {
    header: Duration::from_secs(10),
    write: Duration::from_secs(30),
};

/// Serves until the process stops. A WebSocket leaves hyper's HTTP/1 state
/// once upgraded, so the header limit does not close it. The write limit
/// does, if the tab reads nothing for that time.
pub async fn serve(listener: TcpListener, router: Router, limits: Limits) {
    loop {
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(error) => {
                wait_after(&error).await;
                continue;
            }
        };
        // hyper writes the headers of a raw file, then its body. The OS would
        // hold the second write until the client's ACK of the first, which
        // comes some 40 ms later.
        let _ = stream.set_nodelay(true);
        let service = TowerToHyperService::new(router.clone());
        tokio::spawn(async move {
            let served = http1::Builder::new()
                .timer(TokioTimer::new())
                .header_read_timeout(limits.header)
                .serve_connection(TokioIo::new(WriteLimit::new(stream, limits.write)), service)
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

/// A connection whose writes fail with `TimedOut` once no byte goes out
/// for `limit`.
struct WriteLimit<T> {
    io: T,
    limit: Duration,
    /// Runs from the first write that waits, until a write sends a byte.
    stall: Pin<Box<Sleep>>,
    stalled: bool,
}

impl<T> WriteLimit<T> {
    fn new(io: T, limit: Duration) -> Self {
        Self {
            io,
            limit,
            stall: Box::pin(sleep(limit)),
            stalled: false,
        }
    }

    /// Passes on what a write gave, or fails it once it has waited for
    /// the limit.
    fn check<R>(
        &mut self,
        cx: &mut Context<'_>,
        polled: Poll<io::Result<R>>,
    ) -> Poll<io::Result<R>> {
        if polled.is_ready() {
            self.stalled = false;
            return polled;
        }
        if !self.stalled {
            self.stalled = true;
            self.stall.as_mut().reset(Instant::now() + self.limit);
        }
        match self.stall.as_mut().poll(cx) {
            Poll::Ready(()) => {
                let reason = format!("the client read nothing for {:?}", self.limit);
                Poll::Ready(Err(io::Error::new(ErrorKind::TimedOut, reason)))
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

impl<T: AsyncRead + Unpin> AsyncRead for WriteLimit<T> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().io).poll_read(cx, buf)
    }
}

impl<T: AsyncWrite + Unpin> AsyncWrite for WriteLimit<T> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let polled = Pin::new(&mut this.io).poll_write(cx, buf);
        this.check(cx, polled)
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let polled = Pin::new(&mut this.io).poll_write_vectored(cx, bufs);
        this.check(cx, polled)
    }

    fn is_write_vectored(&self) -> bool {
        self.io.is_write_vectored()
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let polled = Pin::new(&mut this.io).poll_flush(cx);
        this.check(cx, polled)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let polled = Pin::new(&mut this.io).poll_shutdown(cx);
        this.check(cx, polled)
    }
}
