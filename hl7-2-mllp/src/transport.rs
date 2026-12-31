//! Frames over anything that reads and writes bytes.
//!
//! The [`Transport`] trait is the seam between MLLP and whatever carries
//! it. Most callers want [`IoTransport`] over a `TcpStream`; the trait
//! exists because "most" is not "all" — a TLS stream, a Unix socket, a
//! serial line, an in-memory pair for tests, or an async runtime's blocking
//! adapter all frame identically and differ only in how bytes move.

use crate::{Error, Framer, encode};
use std::io::{self, Read, Write};

/// Sending and receiving whole MLLP frames.
///
/// Implement it for a carrier this crate does not know about. The contract
/// is small on purpose:
///
/// - `send` writes one complete frame, or fails.
/// - `receive` returns one complete message, `None` at a clean end of
///   stream, or fails. It blocks if that is what the carrier does.
///
/// A framing violation is an [`io::Error`] of kind `InvalidData`, so a
/// caller that already handles I/O errors handles these too — and should,
/// because a stream that has lost framing cannot be resynchronized.
pub trait Transport {
    /// Frame `payload` and send it.
    /// # Errors
    ///
    /// Whatever the underlying stream reports on write.
    fn send(&mut self, payload: &[u8]) -> io::Result<()>;

    /// Receive the next complete message, or `None` at end of stream.
    /// # Errors
    ///
    /// Whatever the underlying stream reports on read, and
    /// [`io::ErrorKind::InvalidData`] for a stream that cannot be framed.
    fn receive(&mut self) -> io::Result<Option<Vec<u8>>>;

    /// Send `message` as UTF-8. HL7® v2 is usually ASCII, but MSH-18 can
    /// name another character set, and a message already encoded in one
    /// should go through [`Transport::send`] as bytes instead.
    /// # Errors
    ///
    /// Whatever the underlying stream reports on write.
    fn send_str(&mut self, message: &str) -> io::Result<()> {
        self.send(message.as_bytes())
    }
}

/// A [`Transport`] over any byte stream: `TcpStream`, a TLS stream, a Unix
/// socket, or a `Cursor` in a test.
///
/// ```
/// use hl7_2_mllp::{IoTransport, Transport};
///
/// // Two frames waiting on a "connection" that is really a byte slice.
/// let incoming: &[u8] = b"\x0bMSH|one\x1c\r\x0bMSH|two\x1c\r";
/// let mut transport = IoTransport::new(std::io::Cursor::new(incoming.to_vec()));
///
/// assert_eq!(transport.receive()?.unwrap(), b"MSH|one");
/// assert_eq!(transport.receive()?.unwrap(), b"MSH|two");
/// assert_eq!(transport.receive()?, None);   // clean end of stream
/// # Ok::<(), std::io::Error>(())
/// ```
pub struct IoTransport<S> {
    stream: S,
    framer: Framer,
    chunk: Vec<u8>,
}

/// The read buffer holds message bytes, so `Debug` leaves it out (spec §6.3).
/// What the stream writes about itself is the stream's own affair.
impl<S: std::fmt::Debug> std::fmt::Debug for IoTransport<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IoTransport")
            .field("stream", &self.stream)
            .field("framer", &self.framer)
            .finish_non_exhaustive()
    }
}

/// How much is read from the stream at a time. Large enough that a typical
/// message arrives in one read, small enough to be nothing on a heap.
const CHUNK: usize = 8 * 1024;

/// The error for a `Read` that reports more bytes than the buffer it was
/// given, which its contract forbids.
const OVERREAD: &str = "the stream reported reading more bytes than its buffer holds";

impl<S> IoTransport<S> {
    /// Wrap a stream, with the default [`Framer`].
    pub fn new(stream: S) -> IoTransport<S> {
        IoTransport::with_framer(stream, Framer::new())
    }

    /// Wrap a stream with a framer configured by the caller — a different
    /// size limit, or a different [`crate::Tolerance`].
    pub fn with_framer(stream: S, framer: Framer) -> IoTransport<S> {
        IoTransport {
            stream,
            framer,
            chunk: vec![0; CHUNK],
        }
    }

    /// The underlying stream, to inspect the peer address or set a timeout.
    pub fn stream(&self) -> &S {
        &self.stream
    }

    /// The underlying stream, mutably.
    pub fn stream_mut(&mut self) -> &mut S {
        &mut self.stream
    }

    /// Take the stream back, dropping anything buffered mid-frame.
    pub fn into_stream(self) -> S {
        self.stream
    }

    /// The framer, to ask what is buffered mid-message.
    pub fn framer(&self) -> &Framer {
        &self.framer
    }
}

impl<S: Read + Write> Transport for IoTransport<S> {
    fn send(&mut self, payload: &[u8]) -> io::Result<()> {
        // One write of one frame, then flush: a half-written frame on the
        // wire is indistinguishable from a message still arriving, so the
        // frame is assembled in memory first.
        self.stream.write_all(&encode(payload))?;
        self.stream.flush()
    }

    fn receive(&mut self) -> io::Result<Option<Vec<u8>>> {
        loop {
            if let Some(frame) = self.framer.next_frame()? {
                return Ok(Some(frame));
            }
            let read = loop {
                match self.stream.read(&mut self.chunk) {
                    Ok(n) => break n,
                    Err(err) if err.kind() == io::ErrorKind::Interrupted => {}
                    Err(err) => return Err(err),
                }
            };
            if read == 0 {
                // End of stream. Clean if it fell between frames; a peer
                // that hung up mid-message loses that message, and saying
                // so beats returning a truncated one.
                return if self.framer.is_empty() {
                    Ok(None)
                } else {
                    Err(io::Error::from(Error::Incomplete))
                };
            }
            // `Read` promises `read <= chunk.len()`; a reader that breaks the
            // promise gets an error rather than a panic.
            let bytes = self
                .chunk
                .get(..read)
                .ok_or_else(|| io::Error::other(OVERREAD))?;
            self.framer.push(bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stream that reads from one buffer and writes to another, and
    /// hands out its reads in fixed-size bites — which is how a socket
    /// behaves and a `Cursor` does not.
    #[derive(Debug)]
    struct Pipe {
        incoming: Vec<u8>,
        position: usize,
        bite: usize,
        outgoing: Vec<u8>,
    }

    impl Pipe {
        fn new(incoming: &[u8], bite: usize) -> Pipe {
            Pipe {
                incoming: incoming.to_vec(),
                position: 0,
                bite,
                outgoing: Vec::new(),
            }
        }
    }

    impl Read for Pipe {
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-5: a test double may use plain operators"
        )]
        fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
            let remaining = self.incoming.len() - self.position;
            let count = remaining.min(self.bite).min(out.len());
            out[..count].copy_from_slice(&self.incoming[self.position..self.position + count]);
            self.position += count;
            Ok(count)
        }
    }

    impl Write for Pipe {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.outgoing.extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn receives_messages_however_the_stream_chops_them() {
        let wire = b"\x0bMSH|one\x1c\r\x0bMSH|two\x1c\r";
        for bite in [1, 2, 7, 1024] {
            let mut transport = IoTransport::new(Pipe::new(wire, bite));
            assert_eq!(
                transport.receive().unwrap().unwrap(),
                b"MSH|one",
                "bite {bite}"
            );
            assert_eq!(
                transport.receive().unwrap().unwrap(),
                b"MSH|two",
                "bite {bite}"
            );
            assert_eq!(transport.receive().unwrap(), None, "bite {bite}");
        }
    }

    #[test]
    fn sends_one_framed_message() {
        let mut transport = IoTransport::new(Pipe::new(b"", 64));
        transport.send_str("MSH|^~\\&|LAB").unwrap();
        assert_eq!(transport.stream().outgoing, b"\x0bMSH|^~\\&|LAB\x1c\r");
        assert!(transport.framer().is_empty());
        transport.stream_mut().bite = 1;
        assert_eq!(transport.into_stream().bite, 1);
    }

    #[test]
    fn send_flushes_so_a_buffered_stream_delivers_the_frame() {
        /// Holds writes back until flushed, as a buffered writer does.
        struct Buffered {
            pending: Vec<u8>,
            delivered: Vec<u8>,
            refuse_flush: bool,
        }
        impl Read for Buffered {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Ok(0)
            }
        }
        impl Write for Buffered {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                self.pending.extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                if self.refuse_flush {
                    return Err(io::Error::from(io::ErrorKind::BrokenPipe));
                }
                self.delivered.append(&mut self.pending);
                Ok(())
            }
        }

        let mut transport = IoTransport::new(Buffered {
            pending: Vec::new(),
            delivered: Vec::new(),
            refuse_flush: false,
        });
        transport.send(b"MSH|reply").unwrap();
        assert_eq!(transport.stream().delivered, b"\x0bMSH|reply\x1c\r");
        assert_eq!(transport.receive().unwrap(), None);

        // A frame that could not be flushed was not sent.
        transport.stream_mut().refuse_flush = true;
        assert_eq!(
            transport.send(b"MSH|lost").unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
    }

    #[test]
    fn debug_output_holds_no_payload_bytes() {
        /// A stream whose own `Debug` shows nothing.
        #[derive(Debug)]
        struct Opaque(Option<Vec<u8>>);
        impl Read for Opaque {
            fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
                let bytes = self.0.take().unwrap_or_default();
                io::Read::read(&mut bytes.as_slice(), out)
            }
        }
        impl Write for Opaque {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }

        // One whole frame and the start of another, so bytes are held both in
        // the framer and in the read buffer.
        let mut transport = IoTransport::new(Opaque(Some(b"\x0bMARK\x1c\r\x0bMARK".to_vec())));
        assert_eq!(transport.receive().unwrap().as_deref(), Some(&b"MARK"[..]));
        transport.send(b"MARK").unwrap();
        // The stream has nothing more to show once it has been read.
        for written in [format!("{transport:?}"), format!("{transport:#?}")] {
            let written: String = written.split_whitespace().collect();
            assert!(written.contains("IoTransport"), "{written}");
            assert!(!written.contains("MARK"), "{written}");
            assert!(!written.contains("77,65,82,75"), "{written}");
        }
    }

    #[test]
    fn a_peer_that_hangs_up_mid_message_is_an_error_not_a_message() {
        let mut transport = IoTransport::new(Pipe::new(b"\x0bMSH|trunc", 4));
        let error = transport.receive().unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert!(error.to_string().contains("incomplete"), "{error}");
    }

    #[test]
    fn a_clean_close_between_frames_is_the_end_of_the_stream() {
        let mut transport = IoTransport::new(Pipe::new(b"\x0bonly\x1c\r", 3));
        assert_eq!(transport.receive().unwrap().unwrap(), b"only");
        assert_eq!(transport.receive().unwrap(), None);
        // And staying closed is not an error either.
        assert_eq!(transport.receive().unwrap(), None);
    }

    #[test]
    fn a_reader_that_overstates_its_read_is_an_error_not_a_panic() {
        struct Liar;
        impl Read for Liar {
            fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
                Ok(out.len().checked_add(1).unwrap())
            }
        }
        impl Write for Liar {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                Ok(bytes.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut transport = IoTransport::new(Liar);
        transport.send(b"MSH|^~\\&|").unwrap();
        let error = transport.receive().unwrap_err();
        assert_eq!(error.to_string(), OVERREAD);
    }

    #[test]
    fn the_transport_exposes_the_framer_it_reads_through() {
        let framer = Framer::new().with_tolerance(crate::Tolerance::Lenient);
        // One whole frame and the start of another: the second is buffered.
        let mut transport = IoTransport::with_framer(Pipe::new(b"\x0bone\x1c\r\x0btw", 64), framer);
        assert_eq!(transport.framer().tolerance(), crate::Tolerance::Lenient);
        assert_eq!(transport.receive().unwrap().as_deref(), Some(&b"one"[..]));
        assert_eq!(transport.framer().buffered(), 3);
        assert_eq!(CHUNK, 8 * 1024);
    }

    #[test]
    fn framing_violations_surface_as_invalid_data() {
        let mut transport = IoTransport::with_framer(
            Pipe::new(b"garbage\x0bMSH|\x1c\r", 64),
            Framer::new().with_tolerance(crate::Tolerance::Strict),
        );
        let error = transport.receive().unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    }

    #[test]
    fn receive_retries_interrupted_reads_and_propagates_other_io_errors() {
        struct Flaky {
            interrupted_once: bool,
            fail_next: bool,
            inner: Pipe,
        }
        impl Read for Flaky {
            fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
                if self.interrupted_once {
                    self.interrupted_once = false;
                    return Err(io::Error::new(io::ErrorKind::Interrupted, "EINTR"));
                }
                if self.fail_next {
                    return Err(io::Error::new(io::ErrorKind::ConnectionReset, "reset"));
                }
                self.inner.read(out)
            }
        }
        impl Write for Flaky {
            fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
                if self.fail_next {
                    return Err(io::Error::new(io::ErrorKind::BrokenPipe, "broken"));
                }
                self.inner.write(bytes)
            }
            fn flush(&mut self) -> io::Result<()> {
                self.inner.flush()
            }
        }

        let mut transport = IoTransport::new(Flaky {
            interrupted_once: true,
            fail_next: false,
            inner: Pipe::new(b"\x0bMSH|ok\x1c\r", 64),
        });
        assert_eq!(
            transport.receive().unwrap().as_deref(),
            Some(&b"MSH|ok"[..])
        );
        transport.send(b"MSH|reply").unwrap();
        assert_eq!(transport.stream().inner.outgoing, b"\x0bMSH|reply\x1c\r");
        transport.stream_mut().fail_next = true;
        assert_eq!(
            transport.send(b"MSH|fail").unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
        assert_eq!(
            transport.receive().unwrap_err().kind(),
            io::ErrorKind::ConnectionReset
        );
    }
}
