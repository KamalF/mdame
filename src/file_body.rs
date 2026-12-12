//! The body of a file that `/raw` sends as it reads it: a client that
//! reads slowly makes mdame hold a few chunks, not the whole file.

use std::io::{self, ErrorKind};
use std::pin::Pin;
use std::task::{Context, Poll, ready};

use axum::body::Bytes;
use hyper::body::{Body, Frame, SizeHint};
use tokio::io::{AsyncRead, ReadBuf};

const CHUNK: usize = 64 * 1024;

pub struct FileBody {
    file: tokio::fs::File,
    /// The bytes still to send. The headers gave the length of the file
    /// at its open: if the file grows, the rest stays unsent.
    left: u64,
    chunk: Box<[u8]>,
}

impl FileBody {
    pub fn new(file: std::fs::File, len: u64) -> Self {
        let chunk = len.min(CHUNK as u64) as usize;
        Self {
            file: tokio::fs::File::from_std(file),
            left: len,
            chunk: vec![0; chunk].into_boxed_slice(),
        }
    }
}

impl Body for FileBody {
    type Data = Bytes;
    type Error = io::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<io::Result<Frame<Bytes>>>> {
        let this = self.get_mut();
        if this.left == 0 {
            return Poll::Ready(None);
        }
        let want = this.left.min(this.chunk.len() as u64) as usize;
        let mut buf = ReadBuf::new(&mut this.chunk[..want]);
        ready!(Pin::new(&mut this.file).poll_read(cx, &mut buf))?;
        let read = buf.filled();
        if read.is_empty() {
            // Fewer bytes than the headers announced: an error makes hyper
            // close the connection, so the client sees a cut answer.
            return Poll::Ready(Some(Err(io::Error::new(
                ErrorKind::UnexpectedEof,
                "the file got shorter while mdame sent it",
            ))));
        }
        this.left -= read.len() as u64;
        Poll::Ready(Some(Ok(Frame::data(Bytes::copy_from_slice(read)))))
    }

    fn is_end_stream(&self) -> bool {
        self.left == 0
    }

    fn size_hint(&self) -> SizeHint {
        SizeHint::with_exact(self.left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use std::future::poll_fn;
    use std::io::Write;

    /// The frames of `body`, up to its end or its first error.
    async fn frames(mut body: FileBody) -> (Vec<Bytes>, Option<io::Error>) {
        let mut frames = Vec::new();
        while let Some(frame) = poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await {
            match frame {
                Ok(frame) => frames.push(frame.into_data().unwrap()),
                Err(error) => return (frames, Some(error)),
            }
        }
        (frames, None)
    }

    #[tokio::test]
    async fn sends_the_file_in_chunks() {
        let tmp = crate::workspace::tempdir();
        let path = tmp.path().join("a.bin");
        let content: Vec<u8> = (0..CHUNK * 2 + 5).map(|i| (i % 251) as u8).collect();
        std::fs::write(&path, &content).unwrap();

        let body = FileBody::new(File::open(&path).unwrap(), content.len() as u64);
        assert_eq!(body.size_hint().exact(), Some(content.len() as u64));
        let (frames, error) = frames(body).await;
        assert!(error.is_none());
        let sizes: Vec<usize> = frames.iter().map(Bytes::len).collect();
        assert_eq!(sizes, [CHUNK, CHUNK, 5]);
        assert!(frames.concat() == content);
    }

    #[tokio::test]
    async fn stops_at_the_length_of_the_open_file() {
        let tmp = crate::workspace::tempdir();
        let path = tmp.path().join("a.txt");
        std::fs::write(&path, "abc").unwrap();
        let body = FileBody::new(File::open(&path).unwrap(), 3);
        let mut file = File::options().append(true).open(&path).unwrap();
        file.write_all(b"def").unwrap();

        let (frames, error) = frames(body).await;
        assert!(error.is_none());
        assert_eq!(frames.concat(), b"abc");
    }

    #[tokio::test]
    async fn a_file_that_gets_shorter_ends_with_an_error() {
        let tmp = crate::workspace::tempdir();
        let path = tmp.path().join("a.txt");
        std::fs::write(&path, "abcdef").unwrap();
        let body = FileBody::new(File::open(&path).unwrap(), 6);
        File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_len(2)
            .unwrap();

        let (frames, error) = frames(body).await;
        assert_eq!(frames.concat(), b"ab");
        assert_eq!(error.unwrap().kind(), ErrorKind::UnexpectedEof);
    }
}
