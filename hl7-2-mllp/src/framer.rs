//! Accumulating frames from a byte stream.
//!
//! TCP delivers bytes, not messages. A read may return half a frame, three
//! frames, or two frames and half of a fourth, and the same message split
//! differently on the next connection. A [`Framer`] is the small amount of
//! state that turns that back into whole messages: push whatever arrived,
//! pull whatever is complete, keep the remainder for next time.

use crate::{CARRIAGE_RETURN, DEFAULT_LIMIT, END_BLOCK, Error, START_BLOCK};

/// How much malformed framing to accept.
///
/// Strict is the default and the right choice: a receiver that quietly
/// accepts a frame with no end block cannot tell a complete message from a
/// truncated one, and in this domain that difference is a patient record.
/// Lenient exists because specific senders are specifically wrong, and
/// forgiving two named sins beats abandoning framing altogether.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tolerance {
    /// `<VT>` payload `<FS><CR>`, exactly, with nothing between frames.
    Strict,
    /// Also accept `<FS>` without its `<CR>`, and discard bytes that arrive
    /// between frames instead of reporting them.
    ///
    /// Nothing else is forgiven: a frame with no start block, or with a
    /// `<VT>` inside it, is still an error, because in both cases the
    /// receiver genuinely cannot tell what the sender meant.
    Lenient,
}

impl Tolerance {
    /// The strict reading, unless the `noncompliance` feature is on.
    ///
    /// The feature changes the *default* rather than adding a capability:
    /// [`Tolerance::Lenient`] is always available to a caller who asks for
    /// it explicitly, and turning the feature on is how a caller says
    /// "everything on this deployment talks to that one sender".
    #[must_use]
    pub fn default_tolerance() -> Tolerance {
        #[cfg(feature = "noncompliance")]
        return Tolerance::Lenient;
        #[cfg(not(feature = "noncompliance"))]
        return Tolerance::Strict;
    }

    /// The strict reading, whatever the features say.
    #[must_use]
    pub fn strict() -> Tolerance {
        Tolerance::Strict
    }

    /// The lenient reading, whatever the features say.
    #[must_use]
    pub fn lenient() -> Tolerance {
        Tolerance::Lenient
    }

    /// Whether `<FS>` alone ends a frame.
    #[must_use]
    pub fn allows_missing_carriage_return(self) -> bool {
        self == Tolerance::Lenient
    }

    /// Whether bytes outside a frame are discarded rather than reported.
    #[must_use]
    pub fn allows_leading_bytes(self) -> bool {
        self == Tolerance::Lenient
    }
}

impl Default for Tolerance {
    fn default() -> Tolerance {
        Tolerance::default_tolerance()
    }
}

/// Turns a stream of bytes into whole MLLP frames.
///
/// ```
/// use hl7_2_mllp::Framer;
///
/// let mut framer = Framer::new();
/// // Two messages, arriving in three reads that respect no frame boundary.
/// framer.push(b"\x0bMSH|one\x1c\r\x0bMSH|t");
/// framer.push(b"w");
/// framer.push(b"o\x1c\r");
///
/// assert_eq!(framer.next_frame()?.unwrap(), b"MSH|one");
/// assert_eq!(framer.next_frame()?.unwrap(), b"MSH|two");
/// assert_eq!(framer.next_frame()?, None);   // nothing more yet
/// # Ok::<(), hl7_2_mllp::Error>(())
/// ```
#[derive(Clone)]
pub struct Framer {
    buffer: Vec<u8>,
    offset: usize,
    discarded: usize,
    /// How many bytes after the unread start block are known to hold neither
    /// `<VT>` nor `<FS>`, so a frame arriving in many reads is examined once
    /// rather than from its start on every call (spec §4.4).
    scanned: usize,
    /// A lenient frame ended at `<FS>` with nothing after it yet, so a
    /// `<CR>` arriving next still belongs to that frame.
    carriage_return_due: bool,
    limit: usize,
    tolerance: Tolerance,
}

/// The buffer holds message bytes, so `Debug` writes how many there are and
/// none of them (spec §6.3).
impl std::fmt::Debug for Framer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Framer")
            .field("buffered", &self.buffered())
            .field("limit", &self.limit)
            .field("tolerance", &self.tolerance)
            .finish_non_exhaustive()
    }
}

impl Framer {
    /// A framer with the default limit ([`DEFAULT_LIMIT`]) and the default
    /// tolerance (strict, unless the `noncompliance` feature is on).
    #[must_use]
    pub fn new() -> Framer {
        Framer {
            buffer: Vec::new(),
            offset: 0,
            discarded: 0,
            scanned: 0,
            carriage_return_due: false,
            limit: DEFAULT_LIMIT,
            tolerance: Tolerance::default(),
        }
    }

    /// A framer that rejects an incomplete frame, a complete frame, or
    /// consecutive leniently discarded leading bytes exceeding `limit`. Set it
    /// to the largest message the interface can legitimately send; the point
    /// is to bound what a peer can make this process allocate.
    #[must_use]
    pub fn with_limit(mut self, limit: usize) -> Framer {
        self.limit = limit;
        self
    }

    /// A framer at a chosen [`Tolerance`], whatever the crate features say.
    #[must_use]
    pub fn with_tolerance(mut self, tolerance: Tolerance) -> Framer {
        self.tolerance = tolerance;
        self
    }

    /// How much malformed framing this framer accepts.
    #[must_use]
    pub fn tolerance(&self) -> Tolerance {
        self.tolerance
    }

    /// The unconsumed slice of the internal buffer.
    fn unread(&self) -> &[u8] {
        self.buffer.get(self.offset..).unwrap_or(&[])
    }

    /// Advance the read cursor by `count` bytes, clearing the buffer once empty.
    fn advance(&mut self, count: usize) {
        self.scanned = 0;
        let next = self.offset.checked_add(count).unwrap_or(self.buffer.len());
        if next >= self.buffer.len() {
            self.buffer.clear();
            self.offset = 0;
        } else {
            self.offset = next;
        }
    }

    /// How many bytes are held, waiting for the rest of a frame.
    #[must_use]
    pub fn buffered(&self) -> usize {
        self.unread().len()
    }

    /// Whether there are no unread bytes. At EOF, drain complete frames
    /// first. A false result then means the peer closed mid-frame.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.unread().is_empty()
    }

    /// Discard whatever is buffered, after an error or a reconnect.
    pub fn reset(&mut self) {
        self.buffer = Vec::new();
        self.offset = 0;
        self.discarded = 0;
        self.scanned = 0;
        self.carriage_return_due = false;
    }

    /// Add bytes as they arrive.
    pub fn push(&mut self, bytes: &[u8]) {
        if self.offset > 0 && self.unread().len() <= self.offset {
            self.buffer.drain(..self.offset);
            self.offset = 0;
        }
        self.buffer.extend_from_slice(bytes);
    }

    /// Take the next complete frame's payload, or `None` if one has not
    /// finished arriving.
    ///
    /// `None` means "read more and call again", and is the normal state of
    /// affairs mid-message; an error means the bytes are not MLLP and the
    /// connection cannot be trusted to resynchronize, so the usual response
    /// is to log it, [`Framer::reset`], and close.
    /// # Errors
    ///
    /// [`Error`] when the stream cannot be framed: bytes before a start
    /// block, a start block inside a frame, or more than the configured
    /// limit buffered without an end block. Framing cannot be resynchronised
    /// after any of these, so the connection is the caller's to close.
    pub fn next_frame(&mut self) -> Result<Option<Vec<u8>>, Error> {
        if self.carriage_return_due
            && let Some(&first) = self.unread().first()
        {
            self.carriage_return_due = false;
            if first == CARRIAGE_RETURN {
                self.advance(1);
            }
        }
        let unread = self.unread();
        let Some(start) = unread.iter().position(|&byte| byte == START_BLOCK) else {
            // No frame has begun. Everything buffered is outside a frame.
            if unread.is_empty() {
                return Ok(None);
            }
            if self.tolerance.allows_leading_bytes() {
                let count = unread.len();
                self.buffer.clear();
                self.offset = 0;
                self.discard_leading(count)?;
                return Ok(None);
            }
            return Err(self.fail(Error::LeadingBytes(unread.len())));
        };
        if start > 0 {
            if !self.tolerance.allows_leading_bytes() {
                return Err(self.fail(Error::LeadingBytes(start)));
            }
            self.discard_leading(start)?;
            self.advance(start);
        }
        self.discarded = 0;

        // The frame runs from the start block to the first end block after
        // it. A second start block before that means the sender began a
        // frame without finishing the last one.
        // The unread slice now starts with the start block; `body` is what
        // follows. Splitting and slice patterns, not offsets, find the parts
        // (RCA-LEN-2).
        let unread = self.unread();
        let body = unread.split_first().map_or(&[][..], |(_, body)| body);
        // Whichever block comes first decides, so one search finds both, and
        // it starts where the last call stopped.
        let Some((payload, trailer)) = body
            .get(self.scanned..)
            .and_then(|new| {
                new.iter()
                    .position(|&byte| byte == END_BLOCK || byte == START_BLOCK)
            })
            .and_then(|found| found.checked_add(self.scanned))
            .and_then(|end| body.split_at_checked(end))
        else {
            self.scanned = body.len();
            self.check_limit()?;
            return Ok(None);
        };
        if trailer.first() == Some(&START_BLOCK) {
            return Err(self.fail(Error::EmbeddedStartBlock));
        }

        // `trailer` starts with `<FS>`; its `<CR>` follows.
        match trailer {
            [_, CARRIAGE_RETURN, rest @ ..] => {
                let consumed = unread.len().abs_diff(rest.len());
                // A lenient frame is complete at `<FS>`, so its `<CR>` is
                // never counted: the same bytes must give the same answer
                // however the reads split them.
                let counted = if self.tolerance.allows_missing_carriage_return() {
                    // hl7-2-mllp/spec/index.md §4.3: `<VT>..<FS><CR>` is at least 3 bytes; `0` is the floor.
                    #[expect(
                        clippy::manual_saturating_arithmetic,
                        reason = "RCA-INT-4: checked_sub with declared fallback rather than saturating_sub"
                    )]
                    let len = consumed.checked_sub(1).unwrap_or(0);
                    len
                } else {
                    consumed
                };
                if counted > self.limit {
                    return Err(self.fail(Error::TooLarge {
                        buffered: counted,
                        limit: self.limit,
                    }));
                }
                let payload = payload.to_vec();
                self.advance(consumed);
                Ok(Some(payload))
            }
            [_, rest @ ..] if self.tolerance.allows_missing_carriage_return() => {
                let due = rest.is_empty();
                let consumed = unread.len().abs_diff(rest.len());
                if consumed > self.limit {
                    return Err(self.fail(Error::TooLarge {
                        buffered: consumed,
                        limit: self.limit,
                    }));
                }
                let payload = payload.to_vec();
                self.carriage_return_due = due;
                self.advance(consumed);
                Ok(Some(payload))
            }
            [_, _, ..] => Err(self.fail(Error::NoCarriageReturn)),
            // Strict mode: the end block arrived but its carriage return has not yet.
            _ => {
                self.scanned = payload.len();
                self.check_limit()?;
                Ok(None)
            }
        }
    }

    fn discard_leading(&mut self, count: usize) -> Result<(), Error> {
        let Some(total) = self
            .discarded
            .checked_add(count)
            .filter(|&total| total <= self.limit)
        else {
            let buffered = self.discarded.checked_add(count).unwrap_or(count);
            return Err(self.fail(Error::TooLarge {
                buffered,
                limit: self.limit,
            }));
        };
        self.discarded = total;
        Ok(())
    }

    /// Every frame that has finished arriving, in order.
    ///
    /// Convenient when a read is expected to carry several messages. Call
    /// [`Framer::next_frame`] in a loop instead if you need frames pulled
    /// before a later framing error to survive that error.
    /// # Errors
    ///
    /// The same conditions as [`Framer::next_frame`]; frames already pulled
    /// before the error are lost with it.
    pub fn frames(&mut self) -> Result<Vec<Vec<u8>>, Error> {
        let mut frames = Vec::new();
        while let Some(frame) = self.next_frame()? {
            frames.push(frame);
        }
        Ok(frames)
    }

    /// Fail, discarding the buffer: once framing is lost there is no
    /// dependable way to find the next boundary, and guessing would be
    /// worse than reporting.
    fn fail(&mut self, error: Error) -> Error {
        self.reset();
        error
    }

    fn check_limit(&mut self) -> Result<(), Error> {
        let buffered = self.unread().len();
        if buffered > self.limit {
            let error = Error::TooLarge {
                buffered,
                limit: self.limit,
            };
            return Err(self.fail(error));
        }
        Ok(())
    }
}

impl Default for Framer {
    fn default() -> Framer {
        Framer::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strict() -> Framer {
        Framer::new().with_tolerance(Tolerance::Strict)
    }

    #[test]
    fn reassembles_a_frame_split_across_reads() {
        let mut framer = strict();
        for chunk in [&b"\x0bMSH|"[..], b"^~\\&|LAB", b"\x1c\r"] {
            framer.push(chunk);
        }
        assert_eq!(framer.next_frame().unwrap().unwrap(), b"MSH|^~\\&|LAB");
        assert_eq!(framer.next_frame().unwrap(), None);
        assert!(framer.is_empty());
    }

    #[test]
    fn debug_output_holds_no_payload_bytes() {
        let mut framer = strict();
        framer.push(b"\x0bMARK");
        for written in [format!("{framer:?}"), format!("{framer:#?}")] {
            let written: String = written.split_whitespace().collect();
            assert!(written.contains("buffered:5"), "{written}");
            assert!(!written.contains("MARK"), "{written}");
            assert!(!written.contains("77,65,82,75"), "{written}");
        }
    }

    #[test]
    fn splits_several_frames_from_one_read() {
        let mut framer = strict();
        framer.push(b"\x0bone\x1c\r\x0btwo\x1c\r\x0bthree\x1c\r");
        let pulled = framer.frames().unwrap();
        assert_eq!(
            pulled,
            [b"one".to_vec(), b"two".to_vec(), b"three".to_vec()]
        );
        assert!(framer.is_empty());
    }

    #[test]
    fn holds_a_partial_frame_without_reporting_it_as_an_error() {
        let mut framer = strict();
        framer.push(b"\x0bMSH|");
        assert_eq!(framer.next_frame().unwrap(), None, "not an error, a wait");
        assert_eq!(framer.buffered(), 5);
        // Even the trailer can be split.
        framer.push(b"\x1c");
        assert_eq!(framer.next_frame().unwrap(), None);
        framer.push(b"\r");
        assert_eq!(framer.next_frame().unwrap().unwrap(), b"MSH|");
    }

    #[test]
    fn keeps_the_second_frame_while_yielding_the_first() {
        let mut framer = strict();
        framer.push(b"\x0bone\x1c\r\x0btw");
        assert_eq!(framer.next_frame().unwrap().unwrap(), b"one");
        assert_eq!(framer.next_frame().unwrap(), None);
        framer.push(b"o\x1c\r");
        assert_eq!(framer.next_frame().unwrap().unwrap(), b"two");
    }

    #[test]
    fn strict_mode_reports_what_lenient_mode_forgives() {
        let mut framer = strict();
        framer.push(b"garbage\x0bMSH|\x1c\r");
        assert_eq!(framer.next_frame(), Err(Error::LeadingBytes(7)));

        let mut framer = strict();
        framer.push(b"garbage");
        assert_eq!(framer.next_frame(), Err(Error::LeadingBytes(7)));

        let mut framer = strict();
        framer.push(b"\x0bMSH|\x1cX");
        assert_eq!(framer.next_frame(), Err(Error::NoCarriageReturn));

        let mut framer = Framer::new().with_tolerance(Tolerance::Lenient);
        framer.push(b"garbage\x0bMSH|\x1cX");
        assert_eq!(framer.next_frame().unwrap().unwrap(), b"MSH|");

        // Lenient mode yields immediately on `<FS>` even when no trailing byte
        // has arrived yet, and discards a late `<CR>` before the next frame.
        let mut framer = Framer::new().with_tolerance(Tolerance::Lenient);
        framer.push(b"\x0bMSH|\x1c");
        assert_eq!(framer.next_frame().unwrap().unwrap(), b"MSH|");
        assert!(framer.is_empty());
        framer.push(b"\r\x0bMSH|2\x1c");
        assert_eq!(framer.next_frame().unwrap().unwrap(), b"MSH|2");

        let mut framer = Framer::new().with_tolerance(Tolerance::Lenient);
        framer.push(b"garbage");
        assert_eq!(framer.next_frame().unwrap(), None);
        assert!(framer.is_empty());
    }

    #[test]
    fn configuration_accessors_report_the_selected_values() {
        let framer = Framer::default().with_tolerance(Tolerance::Lenient);
        assert_eq!(framer.tolerance(), Tolerance::Lenient);
        let framer = Framer::default().with_tolerance(Tolerance::Strict);
        assert_eq!(framer.tolerance(), Tolerance::Strict);
        assert_eq!(Tolerance::default(), Tolerance::default_tolerance());
    }

    #[test]
    fn a_second_start_block_is_an_unfinished_frame_not_a_payload() {
        let mut framer = strict();
        framer.push(b"\x0bfirst\x0bsecond\x1c\r");
        assert_eq!(framer.next_frame(), Err(Error::EmbeddedStartBlock));
        // Even before any end block arrives, since no valid frame can
        // contain one.
        let mut framer = strict();
        framer.push(b"\x0bfirst\x0bsecond");
        assert_eq!(framer.next_frame(), Err(Error::EmbeddedStartBlock));
    }

    #[test]
    fn a_peer_that_never_ends_a_frame_cannot_exhaust_memory() {
        let mut framer = Framer::new().with_limit(64);
        framer.push(b"\x0b");
        framer.push(&[b'x'; 100]);
        assert_eq!(
            framer.next_frame(),
            Err(Error::TooLarge {
                buffered: 101,
                limit: 64
            })
        );
        // And the buffer is released, not held onto after the failure.
        assert!(framer.is_empty());
    }

    #[test]
    fn the_limit_is_inclusive_and_the_default_is_sixteen_mebibytes() {
        assert_eq!(crate::DEFAULT_LIMIT, 16_777_216);
        // Exactly at the limit is fine (the start block counts); one more
        // byte is not.
        let mut framer = Framer::new().with_limit(64);
        framer.push(b"\x0b");
        framer.push(&[b'x'; 63]);
        assert_eq!(framer.buffered(), 64);
        assert_eq!(framer.next_frame(), Ok(None));
        framer.push(b"x");
        assert_eq!(
            framer.next_frame(),
            Err(Error::TooLarge {
                buffered: 65,
                limit: 64
            })
        );
    }

    #[test]
    fn strict_and_lenient_are_what_they_say_whatever_the_features() {
        assert_eq!(Tolerance::strict(), Tolerance::Strict);
        assert_eq!(Tolerance::lenient(), Tolerance::Lenient);
        assert!(!Tolerance::strict().allows_leading_bytes());
        assert!(Tolerance::lenient().allows_leading_bytes());
    }

    #[test]
    fn an_empty_payload_is_a_frame() {
        let mut framer = strict();
        framer.push(b"\x0b\x1c\r");
        assert_eq!(framer.next_frame().unwrap().unwrap(), b"");
    }

    #[test]
    fn a_reset_discards_a_half_read_message() {
        let mut framer = strict();
        framer.push(b"\x0bhalf");
        assert!(!framer.is_empty());
        framer.reset();
        assert!(framer.is_empty());
        assert_eq!(framer.next_frame().unwrap(), None);
    }

    #[test]
    fn limit_applies_to_complete_frames_and_lenient_discarded_bytes() {
        let mut framer = strict().with_limit(8);
        framer.push(b"\x0b1234567\x1c\r"); // 10 bytes > limit 8
        assert_eq!(
            framer.next_frame(),
            Err(Error::TooLarge {
                buffered: 10,
                limit: 8,
            })
        );

        let mut lenient = Framer::new()
            .with_tolerance(Tolerance::Lenient)
            .with_limit(8);
        lenient.push(b"\x0b1234567\x1c"); // 9 bytes > limit 8
        assert_eq!(
            lenient.next_frame(),
            Err(Error::TooLarge {
                buffered: 9,
                limit: 8,
            })
        );

        // Consecutive leading garbage in lenient mode is bounded by limit.
        lenient.push(b"12345");
        assert_eq!(lenient.next_frame(), Ok(None));
        lenient.push(b"6789");
        assert_eq!(
            lenient.next_frame(),
            Err(Error::TooLarge {
                buffered: 9,
                limit: 8,
            })
        );

        // Leading garbage before a start block also respects the limit.
        lenient.push(b"123456789\x0bA\x1c\r");
        assert_eq!(
            lenient.next_frame(),
            Err(Error::TooLarge {
                buffered: 9,
                limit: 8,
            })
        );

        // Strict mode waiting on CR after FS still checks the limit, and `frames()` propagates errors.
        framer.push(b"\x0b12345678\x1c");
        assert!(matches!(framer.frames(), Err(Error::TooLarge { .. })));
    }
}

#[cfg(test)]
mod split_tests {
    use super::*;

    /// Feed `stream` in two pieces and report the payloads, or the failure.
    fn run(limit: usize, stream: &[u8], split: usize) -> Result<Vec<Vec<u8>>, ()> {
        let mut framer = Framer::new()
            .with_limit(limit)
            .with_tolerance(Tolerance::lenient());
        let (head, tail) = stream.split_at_checked(split).ok_or(())?;
        let mut payloads = Vec::new();
        for piece in [head, tail] {
            framer.push(piece);
            while let Some(payload) = framer.next_frame().map_err(drop)? {
                payloads.push(payload);
            }
        }
        Ok(payloads)
    }

    #[test]
    fn the_lenient_limit_does_not_depend_on_how_reads_split() {
        // Each frame is four bytes up to and including `<FS>`.
        let stream = b"\x0bAB\x1c\r\x0bCD\x1c\r";
        for limit in [3, 4, 5] {
            let whole = run(limit, stream, 0);
            assert_eq!(whole.is_ok(), limit >= 4, "limit {limit}");
            for split in 0..=stream.len() {
                assert_eq!(
                    run(limit, stream, split),
                    whole,
                    "limit {limit} split {split}"
                );
            }
        }
    }

    #[test]
    fn a_missing_carriage_return_does_not_swallow_the_next_byte() {
        let stream = b"\x0bAB\x1c\x0bCD\x1c";
        for split in 0..=stream.len() {
            assert_eq!(
                run(4, stream, split),
                Ok(vec![b"AB".to_vec(), b"CD".to_vec()])
            );
        }
    }
}

#[cfg(test)]
mod compaction_tests {
    use super::*;

    #[test]
    fn push_drops_consumed_bytes_once_they_outweigh_what_is_left() {
        let mut framer = Framer::new();
        // Consumed 4, unread 8: not worth moving yet.
        framer.push(b"\x0bA\x1c\r\x0bBCDEFGH");
        assert!(framer.next_frame().unwrap().is_some());
        framer.push(b"I");
        assert_eq!((framer.offset, framer.buffer.len()), (4, 13));

        framer.reset();
        // Consumed 6, unread 1: moved.
        framer.push(b"\x0bABC\x1c\r\x0b");
        assert!(framer.next_frame().unwrap().is_some());
        framer.push(b"D");
        assert_eq!((framer.offset, framer.buffer.len()), (0, 2));
    }
}

#[cfg(test)]
mod scan_tests {
    use super::*;

    /// Everything a caller can see from feeding `stream` in `size`-byte reads.
    fn observe(stream: &[u8], size: usize, tolerance: Tolerance) -> (Vec<Vec<u8>>, Option<Error>) {
        let mut framer = Framer::new().with_tolerance(tolerance);
        let mut payloads = Vec::new();
        for piece in stream.chunks(size) {
            framer.push(piece);
            loop {
                match framer.next_frame() {
                    Ok(Some(payload)) => payloads.push(payload),
                    Ok(None) => break,
                    Err(error) => return (payloads, Some(error)),
                }
            }
        }
        (payloads, None)
    }

    #[test]
    fn the_size_of_the_reads_never_changes_the_frames() {
        let streams: [&[u8]; 5] = [
            b"\x0bone\x1c\r\x0b\x1c\r\x0bthree\x1c\r",
            b"\x0bone\x1c\r\x0btw\x0bo\x1c\r",
            b"\x0bone\x1c\r\x0btwo\x1cX",
            b"\x0bone\x1c\r\x0btwo",
            b"\x0b\x0b",
        ];
        for stream in streams {
            for tolerance in [Tolerance::Strict, Tolerance::Lenient] {
                let whole = observe(stream, stream.len(), tolerance);
                for size in 1..stream.len() {
                    let (payloads, error) = observe(stream, size, tolerance);
                    assert_eq!(payloads, whole.0, "{stream:?} by {size}");
                    assert_eq!(
                        error.as_ref().map(std::mem::discriminant),
                        whole.1.as_ref().map(std::mem::discriminant),
                        "{stream:?} by {size}"
                    );
                }
            }
        }
    }

    #[test]
    fn bytes_already_examined_are_not_examined_again() {
        let mut framer = Framer::new().with_tolerance(Tolerance::Strict);
        framer.push(b"\x0bABC");
        assert_eq!(framer.next_frame(), Ok(None));
        assert_eq!(framer.scanned, 3);
        framer.push(b"DE\x1c");
        assert_eq!(framer.next_frame(), Ok(None));
        // It waits at the end block for the carriage return.
        assert_eq!(framer.scanned, 5);
        framer.push(b"\r\x0bF");
        assert_eq!(framer.next_frame(), Ok(Some(b"ABCDE".to_vec())));
        assert_eq!(framer.scanned, 0);
        assert_eq!(framer.next_frame(), Ok(None));
        assert_eq!(framer.scanned, 1);
        framer.reset();
        assert_eq!(framer.scanned, 0);
    }
}
