//! Throw many synthetic messages at the code under test, and when one is
//! refused, say which seed and message reproduce it.
//!
//! The "interface" here is a stand-in: parse the ER7 back, check it against
//! the dictionary, and read the fields a downstream system would need. Swap
//! in your own parser, mapper, or MLLP client.
//!
//! ```sh
//! cargo run -p hl7-fake --example test_an_interface
//! cargo run -p hl7-fake --example test_an_interface -- 1000    # seeds to try
//! ```
//!
//! HL7®, and FHIR® are the registered trademarks of Health Level Seven
//! International and their use of these trademarks does not constitute an
//! endorsement by HL7.

use hl7_core::v2::Severity;
use hl7_fake::{Generator, Kind};

/// The code under test: what it does with one message's ER7, or why it
/// refused it.
fn interface(er7: &str) -> Result<(), String> {
    let message = hl7_core::v2::parse(er7).map_err(|error| format!("does not parse: {error}"))?;
    if let Some(problem) = message
        .validate()
        .into_iter()
        .find(|diagnostic| diagnostic.severity == Severity::Error)
    {
        // `redacted` keeps message text out of the report — a habit worth
        // keeping even with synthetic data.
        return Err(format!("does not validate: {}", problem.redacted()));
    }
    for path in ["MSH-10", "PID-3.1", "PID-5.1", "PID-7"] {
        if message
            .get(path)
            .map_err(|error| error.to_string())?
            .is_none()
        {
            return Err(format!("{path} is missing"));
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let seeds: u64 = match std::env::args().nth(1) {
        Some(text) => text.parse()?,
        None => 100,
    };
    let mut tried: u64 = 0;
    // Every release the generator supports, every kind, many seeds.
    for &version in hl7_core::v2::version::ALL {
        for seed in 0..seeds {
            let mut generator = Generator::new(seed, version);
            for kind in Kind::ALL {
                let message = generator.message(kind)?;
                tried = tried.checked_add(1).ok_or("too many messages to count")?;
                if let Err(reason) = interface(&message.to_er7()) {
                    // Everything needed to make the same message again.
                    eprintln!(
                        "refused {kind} for {version}: {reason}\n\
                         reproduce with Generator::new({seed}, Version::{version:?}), \
                         message {} — or: hl7 fake --seed {seed} -v {version} \
                         --type ADT^A01 --type ADT^A04 --type ADT^A08 --type ORM^O01 \
                         --type ORU^R01 --count {}",
                        generator.count(),
                        generator.count(),
                    );
                    std::process::exit(1);
                }
            }
        }
    }
    println!(
        "{tried} messages accepted across {} releases",
        hl7_core::v2::version::ALL.len()
    );
    Ok(())
}
