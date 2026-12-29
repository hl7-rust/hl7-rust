//! Receive MLLP frames with an application's own asynchronous reader.
//!
//! Run with cargo run -p hl7-2-mllp --no-default-features --example async_receive
#![forbid(unsafe_code)]

use hl7_2_mllp::{Error, Framer, Tolerance};
use std::future::pending;
use std::io::{self, Read};
use std::pin::pin;
use std::task::{Context, Poll, Waker};

/// Keep the framer with the connection. Supply a read that consumes no
/// bytes if cancelled while pending, e.g. async |buf| stream.read(buf).await.
async fn receive(
    framer: &mut Framer,
    mut read: impl AsyncFnMut(&mut [u8]) -> io::Result<usize>,
) -> io::Result<Option<Vec<u8>>> {
    let mut chunk = [0_u8; 8192];
    loop {
        // A previous read may already contain the entire next message.
        if let Some(frame) = framer.next_frame()? {
            return Ok(Some(frame));
        }
        let count = match read(&mut chunk).await {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            result => result?,
        };
        if count == 0 {
            return if framer.is_empty() {
                Ok(None)
            } else {
                Err(Error::Incomplete.into())
            };
        }
        // No await here. Commit the read before cancellation is possible.
        let bytes = chunk
            .get(..count)
            .ok_or_else(|| io::Error::other("invalid read count"))?;
        framer.push(bytes);
    }
}

// Only the demonstration needs to poll by hand. Its reader either returns
// immediately or waits forever, so one poll is enough to model cancellation.
fn poll_once<T>(future: impl Future<Output = T>) -> Poll<T> {
    pin!(future).poll(&mut Context::from_waker(Waker::noop()))
}

fn ready<T>(future: impl Future<Output = io::Result<T>>) -> io::Result<T> {
    match poll_once(future) {
        Poll::Ready(result) => result,
        Poll::Pending => Err(io::Error::other("unexpected extra read")),
    }
}

fn main() -> io::Result<()> {
    let mut framer = Framer::new().with_tolerance(Tolerance::strict());
    let mut first = &b"\x0bMSH|one\r\x1c"[..];
    let waiting = receive(&mut framer, async |buf| {
        if first.is_empty() {
            pending().await
        } else {
            first.read(buf)
        }
    });
    // Drop the pending receive between the end block and its CR.
    assert!(poll_once(waiting).is_pending());

    let mut rest = &b"\r\x0bMSH|two\x1c\r"[..];
    let one = ready(receive(&mut framer, async |buf| rest.read(buf)))?;
    assert_eq!(one.as_deref(), Some(b"MSH|one\r".as_slice()));
    // The second frame must be returned even if the next read would wait.
    let two = ready(receive(&mut framer, async |_| pending().await))?;
    assert_eq!(two.as_deref(), Some(b"MSH|two".as_slice()));
    assert_eq!(
        ready(receive(&mut framer, async |buf| rest.read(buf)))?,
        None
    );
    println!("Received two frames across a cancelled read and a clean close.");
    Ok(())
}

#[test]
fn cancellation_keeps_a_split_trailer_and_the_following_frame() -> io::Result<()> {
    main()
}

#[test]
fn eof_and_errors_do_not_deliver_partial_messages() {
    for mut input in [
        b"\x0bpartial".as_slice(),
        b"\x0bmissing CR\x1c",
        b"bad framing",
    ] {
        let mut framer = Framer::new().with_tolerance(Tolerance::strict());
        let result = ready(receive(&mut framer, async |buf| input.read(buf)));
        assert!(matches!(result, Err(e) if e.kind() == io::ErrorKind::InvalidData));
    }
    let mut framer = Framer::new();
    let result = ready(receive(&mut framer, async |_| {
        Err(io::ErrorKind::ConnectionReset.into())
    }));
    assert!(matches!(result, Err(e) if e.kind() == io::ErrorKind::ConnectionReset));

    let overread = ready(receive(&mut framer, async |_| Ok(usize::MAX)));
    assert!(matches!(overread, Err(e) if e.kind() == io::ErrorKind::Other));
}

#[test]
fn interrupted_reads_resume_without_losing_an_empty_frame() -> io::Result<()> {
    let mut framer = Framer::new().with_tolerance(Tolerance::strict());
    let mut reads = [Some(b"\x0b".as_slice()), None, Some(b"\x1c\r")].into_iter();
    let frame = ready(receive(&mut framer, async |buf| match reads.next() {
        Some(Some(mut bytes)) => bytes.read(buf),
        Some(None) => Err(io::ErrorKind::Interrupted.into()),
        None => Ok(0),
    }))?;
    assert_eq!(frame, Some(Vec::new()));
    Ok(())
}
