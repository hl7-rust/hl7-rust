// No `unsafe` anywhere in this crate, enforced rather than merely true:
// `forbid` cannot be lifted by an `allow` further down, so this is a
// property a reviewer can rely on without reading the sources. See
// SECURITY.md.
#![forbid(unsafe_code)]

use std::io::{Read, Write};
use std::process::ExitCode;

const USAGE: &str = "\
Convert typed HL7® JSON documents back to HL7 v2.5 ER7 (pipe-delimited).

Usage: hl7-2-from-json-into-er7 [OPTIONS] [FILE]

Arguments:
  [FILE]  Input file holding one converted-JSON document; \"-\" or omitted reads stdin

Options:
  -o, --output <FILE>        Write ER7 to FILE instead of stdout
  -t, --terminator <KIND>    Segment terminator to write: cr (default), lf, crlf
      --trailing-terminator  End the last segment with a terminator too
  -h, --help                 Print help
  -V, --version               Print version

HL7®, and FHIR® are the registered trademarks of Health Level Seven
International and their use of these trademarks does not constitute an
endorsement by HL7.";

fn main() -> ExitCode {
    let mut terminator = er7::Terminator::Cr;
    let mut trailing_terminator = false;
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
                    println!("hl7-2-from-json-into-er7 {}", env!("CARGO_PKG_VERSION"));
                    return ExitCode::SUCCESS;
                }
                "--trailing-terminator" => {
                    trailing_terminator = true;
                    continue;
                }
                "-t" | "--terminator" => match args.next().as_deref() {
                    Some("cr") => {
                        terminator = er7::Terminator::Cr;
                        continue;
                    }
                    Some("lf") => {
                        terminator = er7::Terminator::Lf;
                        continue;
                    }
                    Some("crlf") => {
                        terminator = er7::Terminator::CrLf;
                        continue;
                    }
                    Some(other) => return fail(&format!("unknown terminator: {other}")),
                    None => return fail("missing value for --terminator"),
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

    let options = er7::RenderOptions {
        terminator,
        trailing_terminator,
    };
    let er7_text = match hl7_2_from_json_into_er7::convert_with_options(&text, options) {
        Ok(er7_text) => er7_text,
        Err(e) => return fail(&e.to_string()),
    };

    match output {
        Some(path) => {
            if let Err(e) = std::fs::write(&path, er7_text) {
                return fail(&format!("writing {path}: {e}"));
            }
        }
        None => {
            if std::io::stdout().write_all(er7_text.as_bytes()).is_err() {
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}

fn fail(message: &str) -> ExitCode {
    eprintln!("hl7-2-from-json-into-er7: error: {message}");
    ExitCode::FAILURE
}
