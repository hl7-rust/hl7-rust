//! The framer is total, and how reads split a stream does not change what it
//! delivers (spec §4).
//!
//! The first three bytes choose the limit, the tolerance, and the split.

#![no_main]

use hl7_2_mllp::{Framer, Tolerance, decode_with};
use libfuzzer_sys::fuzz_target;

/// The payloads delivered, and whether the stream then failed.
fn run(limit: usize, tolerance: Tolerance, pieces: &[&[u8]]) -> (Vec<Vec<u8>>, bool) {
    let mut framer = Framer::new().with_limit(limit).with_tolerance(tolerance);
    let mut payloads = Vec::new();
    for piece in pieces {
        framer.push(piece);
        loop {
            match framer.next_frame() {
                Ok(Some(payload)) => payloads.push(payload),
                Ok(None) => break,
                Err(_) => return (payloads, true),
            }
        }
    }
    (payloads, false)
}

fuzz_target!(|data: &[u8]| {
    let [limit, tolerance, split, stream @ ..] = data else {
        return;
    };
    let limit = usize::from(*limit);
    let tolerance = if tolerance % 2 == 0 {
        Tolerance::strict()
    } else {
        Tolerance::lenient()
    };
    let split = usize::from(*split).min(stream.len());
    let (head, tail) = stream.split_at(split);
    assert_eq!(
        run(limit, tolerance, &[stream]),
        run(limit, tolerance, &[head, tail])
    );
    let bytes: Vec<&[u8]> = stream.chunks(1).collect();
    assert_eq!(
        run(limit, tolerance, &[stream]),
        run(limit, tolerance, &bytes)
    );
    let _ = decode_with(stream, tolerance);
});
