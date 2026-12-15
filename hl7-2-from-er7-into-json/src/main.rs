// No `unsafe` anywhere in this crate, enforced rather than merely true:
// `forbid` cannot be lifted by an `allow` further down, so this is a
// property a reviewer can rely on without reading the sources. See
// SECURITY.md.
#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::process::ExitCode;
use std::sync::Arc;

const USAGE: &str = "\
Convert HL7® v2.5 messages (pipe-delimited ER7) to JSON.

Usage: hl7-2-from-er7-into-json [OPTIONS] [FILE]

Arguments:
  [FILE]  Input file holding one or more ER7 messages; \"-\" or omitted reads stdin

Options:
  -o, --output <FILE>        Write JSON to FILE instead of stdout
      --flat                 Do not group segments into message-structure groups
      --dictionary <FILE>    Convert against this JSON dictionary instead of the
                             bundled HL7 v2.5 tables; build one from a directory
                             of XSDs with hl7-2-from-xsd-into-json-dictionary
      --require-order        Fail when the JSON cannot keep the segments in their original order
      --compact              Emit compact (single-line) JSON instead of pretty-printed
  -h, --help                 Print help
  -V, --version              Print version

HL7®, and FHIR® are the registered trademarks of Health Level Seven
International and their use of these trademarks does not constitute an
endorsement by HL7.";

fn main() -> ExitCode {
    let mut flat = false;
    let mut compact = false;
    let mut require_order = false;
    let mut dictionary_path: Option<String> = None;
    let mut input: Option<String> = None;
    let mut output: Option<String> = None;
    let mut end_of_options = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if !end_of_options {
            match arg.as_str() {
                "--" => {
                    end_of_options = true;
                    continue;
                }
                "-h" | "--help" => {
                    println!("{USAGE}");
                    return ExitCode::SUCCESS;
                }
                "-V" | "--version" => {
                    println!("hl7-2-from-er7-into-json {}", env!("CARGO_PKG_VERSION"));
                    return ExitCode::SUCCESS;
                }
                "--flat" => {
                    flat = true;
                    continue;
                }
                "--compact" => {
                    compact = true;
                    continue;
                }
                "--require-order" => {
                    require_order = true;
                    continue;
                }
                "--dictionary" => match args.next() {
                    Some(path) => {
                        dictionary_path = Some(path);
                        continue;
                    }
                    None => return fail("missing value for --dictionary"),
                },
                "-o" | "--output" => match args.next() {
                    Some(path) => {
                        output = Some(path);
                        continue;
                    }
                    None => return fail("missing value for --output"),
                },
                "-" => {}
                _ if arg.starts_with('-') => return fail(&format!("unknown option: {arg}")),
                _ => {}
            }
        }
        if input.is_some() {
            return fail("more than one input file given");
        }
        input = Some(arg);
    }

    let text = match input.as_deref() {
        None | Some("-") => {
            let mut buffer = String::new();
            if let Err(e) = std::io::stdin().read_to_string(&mut buffer) {
                return fail(&format!("reading stdin: {e}"));
            }
            buffer
        }
        Some(path) => match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => return fail(&format!("reading {path}: {e}")),
        },
    };

    let messages = hl7_2_from_er7_into_json::split_messages(&text);
    if messages.is_empty() {
        return fail("no HL7 message found in input");
    }
    let dictionary = match load_dictionary(dictionary_path.as_deref()) {
        Ok(dictionary) => dictionary,
        Err(reason) => return fail(&reason),
    };
    let options = hl7_2_from_er7_into_json::Options { flat, compact };
    let mut documents = Vec::with_capacity(messages.len());
    for (number, message) in (1_usize..).zip(messages.iter()) {
        let converted = if require_order {
            hl7_2_from_er7_into_json::convert_preserving_order_with_dictionary(
                message,
                &dictionary,
                options,
            )
        } else {
            hl7_2_from_er7_into_json::convert_with_dictionary(message, &dictionary, options)
                .map(Some)
        };
        match converted {
            Ok(Some(json)) => documents.push(json),
            Ok(None) => {
                return fail(&format!(
                    "message {number}: the JSON cannot keep its segments in their original order \
                 (a key repeats after another key in the same JSON object); \
                 keep the ER7 for replay, or drop --require-order"
                ));
            }
            Err(e) => return fail(&format!("message {number}: {e}")),
        }
    }
    let out_text = documents.join("\n");

    match output {
        Some(path) => {
            if let Err(e) = std::fs::write(&path, out_text) {
                return fail(&format!("writing {path}: {e}"));
            }
        }
        None => {
            if std::io::stdout().write_all(out_text.as_bytes()).is_err() {
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}

/// The dictionary to convert against: the file at `path`, or the bundled
/// v2.5 one. Every failure is the message the CLI prints.
fn load_dictionary(path: Option<&str>) -> Result<Arc<hl7_2::Dictionary>, String> {
    let Some(path) = path else {
        return hl7_2::Version::V2_5.dictionary().map_err(|e| e.to_string());
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("reading {path}: {e}"))?;
    hl7_2::Dictionary::from_json(&text, path)
        .map(Arc::new)
        .map_err(|e| format!("{path}: {e}"))
}

fn fail(message: &str) -> ExitCode {
    eprintln!("hl7-2-from-er7-into-json: error: {message}");
    ExitCode::FAILURE
}
