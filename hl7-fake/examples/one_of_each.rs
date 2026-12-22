//! Print one message of every kind, one segment per line, to read what the
//! generator makes.
//!
//! ```sh
//! cargo run -p hl7-fake --example one_of_each
//! cargo run -p hl7-fake --example one_of_each -- 42      # another seed
//! ```
//!
//! HL7®, and FHIR® are the registered trademarks of Health Level Seven
//! International and their use of these trademarks does not constitute an
//! endorsement by HL7.

use hl7_fake::{Generator, Kind};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The seed is the first argument, or 0: the same seed prints the same
    // messages every time.
    let seed = match std::env::args().nth(1) {
        Some(text) => text.parse()?,
        None => 0,
    };
    let mut generator = Generator::new(seed, hl7_core::v2::Version::V2_5);
    for kind in Kind::ALL {
        let message = generator.message(kind)?;
        println!("# {kind} (seed {seed}, message {})", generator.count());
        // ER7 separates segments with a carriage return, which a terminal
        // overprints; a newline per segment is easier to read.
        for segment in message.to_er7().split('\r') {
            println!("{segment}");
        }
        println!();
    }
    Ok(())
}
