//! `hl7`: the command line for the HL7®-for-Rust crates.
//!
//! One binary, three subcommands — `hl7 v2` reads, queries, checks, and
//! modifies messages through `hl7-core`; `hl7 fake` writes synthetic test
//! messages through `hl7-fake`; `hl7 convert` runs the five conversion
//! crates. The underlying message libraries have no command line and no argument
//! parser, so depending on one of them never compiles `clap`. The contract
//! is `spec/index.md`.
//!
//! ```sh
//! hl7 v2 message.hl7                          # the message as a tree
//! hl7 v2 -q PID-5.1 message.hl7               # one value
//! hl7 fake --count 100 --seed 42 | hl7 v2 --check
//! hl7 convert er7-to-json message.hl7
//! ```
//!
//! The binary calls [`run`]; so can a program that depends on `hl7` with its
//! `cli` feature.
//!
//! # How it is put together
//!
//! - [`run`] builds the clap command (`command`), adds each level's
//!   `--help` examples, parses, and hands the subcommand's arguments to its
//!   module's `run`.
//! - Each module's `run` returns `Ok(ExitCode)` or `Err(message)`; [`run`] prints
//!   the message as `hl7: error: …` and returns status 1. Usage errors never reach a
//!   `run`: clap prints them and exits 2 itself.
//! - `v2` is given its `ArgMatches` as well as its parsed arguments,
//!   because the order options appeared in decides its output and edits.
//! - No module reads a config file or the environment, so the same command
//!   line always does the same thing (spec §1), except `hl7 fake` without
//!   `--seed`, which makes new messages each time (spec §3).
//!
//! HL7®, and FHIR® are the registered trademarks of Health Level Seven
//! International and their use of these trademarks does not constitute an
//! endorsement by HL7.

// No `unsafe` anywhere in this crate, enforced rather than merely true:
// `forbid` cannot be lifted by an `allow` further down, so this is a
// property a reviewer can rely on without reading the sources. See
// SECURITY.md.
#![forbid(unsafe_code)]
// Every item documented, public and private alike: the crate's items are the
// command's contract with its spec.
#![warn(missing_docs, clippy::missing_docs_in_private_items)]

mod convert;
mod fake;
mod output;
mod terminal;
mod v2;

use clap::{CommandFactory, FromArgMatches};
use std::io::Write;
use std::process::ExitCode;

/// Printed after the subcommand list by `--help`.
pub(crate) const AFTER_HELP: &str = "\
Exit status is 0 on success; 1 when reading, parsing, converting, or
writing fails; and 2 on a usage error, or when `hl7 v2 --check` (without
--strict) finds an error.

HL7®, and FHIR® are the registered trademarks of Health Level Seven
International and their use of these trademarks does not constitute an
endorsement by HL7.";

/// `hl7 --help`'s examples: one line per subcommand, the tour.
const TOP_EXAMPLES: &str = "  hl7 v2 message.hl7                          Print a message as a tree
  hl7 v2 --check batch.hl7                    Validate every message in a batch
  hl7 fake --count 100 --seed 42              Write 100 synthetic test messages
  hl7 convert er7-to-json message.hl7         Convert ER7 to JSON
  hl7 <subcommand> --help                     Every option, with examples";

/// `hl7 v2 --help`'s examples.
const V2_EXAMPLES: &str =
    "  hl7 v2 message.hl7                          Print the message as a tree
  hl7 v2 --paths message.hl7                  ... with the path that reads each value
  hl7 v2 -q PID-5.1 message.hl7               Print one value: the family name
  hl7 v2 -q OBX-5 results.hl7                 Every observation value, one per line
  hl7 v2 -q MSH-10 batch.hl7                  Each message's control ID
  hl7 v2 --check batch.hl7                    Validate; exit status 2 if any error
  hl7 v2 --check --redact batch.hl7           ... printing no message text
  hl7 v2 --redact message.hl7                 Show the shape, with *** for patient data
  hl7 v2 --strict -e message.hl7              Refuse an invalid message, else echo it
  hl7 v2 -s PID-8=F -n PID-13 -e msg.hl7      Edit, then write the ER7 back out
  hl7 v2 -v 2.4 message.hl7                   Read as release 2.4, whatever MSH-12 says
  hl7 v2 -d vendor.json -f message.hl7        Read through a vendor dictionary, flat
  cat feed.hl7 | hl7 v2 -q PID-3.1            Read standard input";

/// `hl7 fake --help`'s examples.
const FAKE_EXAMPLES: &str =
    "  hl7 fake                                    One ADT^A01, new each time
  hl7 fake --count 1000 > feed.hl7            A thousand, of every type
  hl7 fake --count 1000 --seed 42 > feed.hl7  The same thousand every time
  hl7 fake --type ADT^A01 --count 10          Admissions only
  hl7 fake --type ORM^O01 --type ORU^R01 --count 10
                                              Orders and results, in turn
  hl7 fake --type oru_r01 -v 2.3              Results for release 2.3 (_ for ^)
  hl7 fake --count 100 | hl7 v2 --check       Fake, then validate
  hl7 fake --count 5 | hl7 convert er7-to-json --compact
                                              Fake, then convert";

/// `hl7 convert --help`'s examples.
const CONVERT_EXAMPLES: &str = "  hl7 convert er7-to-json message.hl7         ER7 to JSON
  hl7 convert er7-to-xml message.hl7          ER7 to v2.xml
  hl7 convert json-to-er7 message.json        JSON back to ER7
  hl7 convert xml-to-er7 message.xml          v2.xml back to ER7
  hl7 convert xsd-to-dictionary schemas/      A site's XSDs into a dictionary";

/// `hl7 convert er7-to-json --help`'s examples.
const ER7_TO_JSON_EXAMPLES: &str =
    "  hl7 convert er7-to-json message.hl7         Pretty-printed JSON
  hl7 convert er7-to-json --compact m.hl7     One line per message
  hl7 convert er7-to-json --flat message.hl7  No message-structure groups
  hl7 convert er7-to-json --require-order m.hl7
                                              Fail rather than reorder segments
  hl7 convert er7-to-json -d site.json m.hl7  Against a site's own dictionary";

/// `hl7 convert er7-to-xml --help`'s examples.
const ER7_TO_XML_EXAMPLES: &str =
    "  hl7 convert er7-to-xml message.hl7          v2.xml, grouped by structure
  hl7 convert er7-to-xml --flat message.hl7   No message-structure groups
  hl7 convert er7-to-xml -d site.json --schema-shape m.hl7
                                              Shaped by a dictionary built from XSDs
  hl7 convert er7-to-xml -o m.xml m.hl7       Write to a file";

/// `hl7 convert json-to-er7 --help`'s and `xml-to-er7 --help`'s examples.
const TO_ER7_EXAMPLES: &str =
    "  hl7 convert json-to-er7 message.json        ER7, segments ending in CR
  hl7 convert xml-to-er7 -t lf message.xml    One segment per line, for reading
  hl7 convert xml-to-er7 --trailing-terminator -o m.hl7 message.xml
                                              End the last segment too, into a file
  hl7 convert er7-to-json m.hl7 | hl7 convert json-to-er7
                                              A round trip";

/// `hl7 convert xsd-to-dictionary --help`'s examples.
const XSD_EXAMPLES: &str = "  hl7 convert xsd-to-dictionary schemas/ -o site.json
                                              Every structure the directory has
  hl7 convert xsd-to-dictionary --inherits 2.5 --name \"Acme ADT\" schemas/
                                              A delta over the bundled 2.5 tables
  hl7 convert xsd-to-dictionary --structure ADT_A01 --alias ADT_A28=ADT_A05 schemas/
                                              One structure, plus an alias
  hl7 v2 -d site.json message.hl7             Then read through it";

/// The command, with each level's examples added to its `--help` (not to
/// `-h`, which stays short) ahead of the exit status and trademark text.
fn command() -> clap::Command {
    let long = |examples: &str| format!("Examples:\n{examples}\n\n{AFTER_HELP}");
    Cli::command()
        .after_long_help(long(TOP_EXAMPLES))
        .mut_subcommand("v2", |v2| v2.after_long_help(long(V2_EXAMPLES)))
        .mut_subcommand("fake", |fake| fake.after_long_help(long(FAKE_EXAMPLES)))
        .mut_subcommand("convert", |convert| {
            convert
                .after_long_help(long(CONVERT_EXAMPLES))
                .mut_subcommand("er7-to-json", |c| {
                    c.after_long_help(long(ER7_TO_JSON_EXAMPLES))
                })
                .mut_subcommand("er7-to-xml", |c| {
                    c.after_long_help(long(ER7_TO_XML_EXAMPLES))
                })
                .mut_subcommand("json-to-er7", |c| c.after_long_help(long(TO_ER7_EXAMPLES)))
                .mut_subcommand("xml-to-er7", |c| c.after_long_help(long(TO_ER7_EXAMPLES)))
                .mut_subcommand("xsd-to-dictionary", |c| {
                    c.after_long_help(long(XSD_EXAMPLES))
                })
        })
}

/// A usage error quotes the arguments, such as a file name, so it is built
/// again from them with control characters escaped (spec §1). For `--help`
/// and `--version`, this changes nothing.
fn with_escaped_arguments(error: clap::Error) -> clap::Error {
    let escaped = std::env::args_os().map(|argument| terminal::line(&argument.to_string_lossy()));
    command()
        .try_get_matches_from(escaped)
        .err()
        .unwrap_or(error)
}

/// `hl7`'s arguments.
#[derive(Debug, clap::Parser)]
#[command(
    name = "hl7",
    version,
    about = "hl7 — read, check, modify, convert, and fake HL7® v2 messages",
    after_help = AFTER_HELP,
    propagate_version = true,
    subcommand_required = true,
    arg_required_else_help = true
)]
struct Cli {
    /// What to do.
    #[command(subcommand)]
    command: Command,
}

/// The subcommands.
#[derive(Debug, clap::Subcommand)]
enum Command {
    /// Read, query, check, and modify HL7 v2 messages
    #[command(
        args_override_self = true,
        long_about = "Read, query, check, and modify HL7 v2 messages.\n\n\
            Reads FILE, or standard input when FILE is absent or `-`. Input \
            may hold one message, several, or an HL7 batch file; each message \
            is handled separately.",
        after_help = AFTER_HELP
    )]
    V2(v2::Args),
    /// Write synthetic test messages as ER7
    #[command(after_help = AFTER_HELP)]
    Fake(fake::Args),
    /// Convert between ER7, JSON, and v2.xml, or XSDs into a dictionary
    #[command(subcommand, after_help = AFTER_HELP)]
    Convert(convert::Command),
}

/// Runs the `hl7` command on this process's arguments, and returns its exit
/// status. With no arguments, prints what `--help` prints and returns
/// success. Usage errors, `--help`, and `--version` exit the process.
pub fn run() -> ExitCode {
    if std::env::args_os().len() <= 1 {
        // A closed pipe is no reason to fail: nothing else was asked for.
        let _ = command().print_long_help();
        return ExitCode::SUCCESS;
    }

    // Usage errors, `--help`, and `--version` exit through clap, with its
    // own exit statuses (spec §1).
    let matches = command()
        .try_get_matches()
        .unwrap_or_else(|error| with_escaped_arguments(error).exit());
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());
    let result = match cli.command {
        Command::V2(arguments) => match matches.subcommand_matches("v2") {
            Some(v2_matches) => v2::run(arguments, v2_matches),
            None => Err("internal error: no v2 arguments".to_string()),
        },
        Command::Fake(arguments) => fake::run(&arguments),
        Command::Convert(command) => convert::run(command),
    };
    match result {
        Ok(code) => code,
        Err(message) => {
            // Not `eprintln!`, which panics when standard error is a closed pipe.
            // The message can quote what was read, so it is made safe to show.
            let message = terminal::text(&message);
            let _ = writeln!(std::io::stderr(), "hl7: error: {message}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `hl7` command line in `text`, split into arguments. A comment
    /// starts at `#`, or in `--help` at a run of spaces; a pipeline gives
    /// one command for each `hl7` in it; redirections are dropped.
    fn commands(text: &str) -> Vec<Vec<String>> {
        text.lines()
            .map(|line| line.trim_start().split(" #").next().unwrap_or_default())
            .map(|line| line.split("  ").next().unwrap_or_default())
            .flat_map(|line| line.split(" | "))
            .map(|command| command.split(" > ").next().unwrap_or_default().trim())
            .filter(|command| command.starts_with("hl7 ") && !command.contains('<'))
            .map(words)
            .collect()
    }

    /// A command line's words, as a shell splits them: quotes group.
    fn words(command: &str) -> Vec<String> {
        let mut words = vec![String::new()];
        let mut quote = None;
        for character in command.chars() {
            match (quote, character) {
                (Some(open), _) if open == character => quote = None,
                (None, '\'' | '"') => quote = Some(character),
                (None, ' ') => words.push(String::new()),
                _ => words.last_mut().unwrap().push(character),
            }
        }
        words
    }

    #[test]
    fn every_documented_command_is_accepted() {
        let help = [
            TOP_EXAMPLES,
            V2_EXAMPLES,
            FAKE_EXAMPLES,
            CONVERT_EXAMPLES,
            ER7_TO_JSON_EXAMPLES,
            ER7_TO_XML_EXAMPLES,
            TO_ER7_EXAMPLES,
            XSD_EXAMPLES,
        ];
        let documents = [include_str!("../EXAMPLES.md"), include_str!("../README.md")];
        for text in help.iter().chain(&documents) {
            let commands = commands(text);
            assert!(!commands.is_empty(), "no command found in {text}");
            for words in commands {
                // $RANDOM stands for any number.
                let words = words.iter().map(|word| word.replace("$RANDOM", "7"));
                let line: Vec<String> = words.collect();
                let result = command().try_get_matches_from(&line);
                assert!(result.is_ok(), "{line:?}: {}", result.unwrap_err());
            }
        }
    }
}
