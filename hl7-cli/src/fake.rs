//! `hl7 fake`: synthetic test messages (spec §3), made by `hl7-fake`.
//!
//! A thin layer: clap reads the options, `hl7_fake::Generator` makes the
//! messages, and this module only writes them. Everything about what a
//! message holds — test traffic, made-up names, validity under every
//! release — is `hl7-fake`'s contract, not this one's.
//!
//! ```sh
//! hl7 fake --type ORM^O01 --type ORU^R01 --count 1000 --seed 42 -o feed.hl7
//! ```

use hl7_core::v2::Version;
use hl7_fake::{Generator, Kind};
use std::io::Write;
use std::process::ExitCode;

/// `hl7 fake`'s arguments.
#[derive(Debug, clap::Args)]
pub(crate) struct Args {
    /// Message type: ADT^A01, ADT^A04, ADT^A08, ORM^O01, or ORU^R01 (or with
    /// _ for ^); repeat it to take several in turn. Without it, all five are
    /// taken in turn
    #[arg(long = "type", value_name = "TYPE", value_parser = parse_kind, default_values_t = Kind::ALL)]
    types: Vec<Kind>,
    /// How many messages to write
    #[arg(long, value_name = "N", default_value_t = 1, value_parser = clap::value_parser!(u64).range(1..))]
    count: u64,
    /// Seed for the generator: the same seed gives the same messages
    #[arg(long, value_name = "SEED", default_value_t = 0)]
    seed: u64,
    /// Write messages for this HL7® release (2.1 ... 2.9)
    #[arg(short = 'v', long = "hl7-version", value_name = "VER", default_value = "2.5", value_parser = crate::v2::parse_version)]
    hl7_version: Version,
    /// Write to FILE instead of standard output
    #[arg(short = 'o', long, value_name = "FILE")]
    output: Option<String>,
}

/// A message type, as `Kind`'s `FromStr` reads it.
fn parse_kind(text: &str) -> Result<Kind, String> {
    text.parse().map_err(|error| format!("{error}"))
}

/// Run `hl7 fake`: write `count` messages, each as soon as it is made.
pub(crate) fn run(arguments: &Args) -> Result<ExitCode, String> {
    let on_terminal = crate::terminal::is_destination(arguments.output.as_deref());
    let sink: Box<dyn Write> = match crate::terminal::named(arguments.output.as_deref()) {
        Some(path) => Box::new(
            std::fs::File::create(path).map_err(|error| format!("cannot write {path}: {error}"))?,
        ),
        None => Box::new(std::io::stdout().lock()),
    };
    // Buffered, and each message written as soon as it is made, so
    // `--count 1000000` needs no more memory than `--count 1`.
    let mut sink = std::io::BufWriter::new(sink);
    let mut generator = Generator::new(arguments.seed, arguments.hl7_version);
    // The --type values in turn, as `Generator::messages` takes them: the
    // same seed and the same --type list, in the same order, give the same
    // file. clap's default means the list is never empty.
    let messages = generator.messages(&arguments.types);
    // `zip` asks the range first, so no message is made past --count.
    for (number, message) in (1..=arguments.count).zip(messages) {
        let message = message.map_err(|error| format!("message {number}: {error}"))?;
        // Either layout is what `hl7 v2`, the converters, and
        // `hl7_core::v2::split_messages` read back as a batch.
        sink.write_all(crate::terminal::message(&message.to_er7(), on_terminal).as_bytes())
            .map_err(|error| format!("cannot write output: {error}"))?;
    }
    sink.flush()
        .map_err(|error| format!("cannot write output: {error}"))?;
    Ok(ExitCode::SUCCESS)
}
