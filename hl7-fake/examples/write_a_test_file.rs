//! Write a file of synthetic messages for an interface to read: a mixed
//! feed of admissions, orders, and results, one message per line, as
//! `hl7 fake` writes them.
//!
//! ```sh
//! cargo run -p hl7-fake --example write_a_test_file -- test.hl7 1000 42
//! #                                                      FILE     COUNT SEED
//! ```
//!
//! With no FILE the messages go to standard output.
//!
//! HL7®, and FHIR® are the registered trademarks of Health Level Seven
//! International and their use of these trademarks does not constitute an
//! endorsement by HL7.

use hl7_fake::{Generator, Kind};
use std::io::{BufWriter, Write};

/// A day's traffic, roughly: mostly admissions and updates, some orders,
/// and the results that answer them. `Generator::messages` takes these in
/// turn, so the mix repeats every eight messages.
const MIX: [Kind; 8] = [
    Kind::AdtA01,
    Kind::AdtA04,
    Kind::AdtA08,
    Kind::AdtA08,
    Kind::OrmO01,
    Kind::OruR01,
    Kind::OrmO01,
    Kind::OruR01,
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut arguments = std::env::args().skip(1);
    let path = arguments.next();
    let count: usize = match arguments.next() {
        Some(text) => text.parse()?,
        None => 100,
    };
    let seed: u64 = match arguments.next() {
        Some(text) => text.parse()?,
        None => 0,
    };

    // Buffered, and written as each message is made, so a large count does
    // not have to fit in memory.
    let sink: Box<dyn Write> = match &path {
        Some(path) => Box::new(std::fs::File::create(path)?),
        None => Box::new(std::io::stdout().lock()),
    };
    let mut sink = BufWriter::new(sink);

    let mut generator = Generator::new(seed, hl7_core::v2::Version::V2_5);
    for message in generator.messages(&MIX).take(count) {
        // One message per line: ER7 inside, a newline between messages, which
        // is what `hl7_core::v2::split_messages` and `hl7 v2` read back.
        sink.write_all(message?.to_er7().as_bytes())?;
        sink.write_all(b"\n")?;
    }
    sink.flush()?;

    if let Some(path) = path {
        eprintln!("wrote {count} messages to {path} (seed {seed})");
    }
    Ok(())
}
