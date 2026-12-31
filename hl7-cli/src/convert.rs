//! `hl7 convert`: the five conversion crates (spec §4).

use std::io::{Read, Write};
use std::process::ExitCode;
use std::sync::Arc;

/// The conversions.
#[derive(Debug, clap::Subcommand)]
pub(crate) enum Command {
    /// Convert HL7® v2.5 messages (pipe-delimited ER7) to JSON
    #[command(after_help = crate::AFTER_HELP)]
    Er7ToJson(Er7ToJson),
    /// Convert HL7 v2.5 messages (pipe-delimited ER7) to HL7 v2.xml
    #[command(after_help = crate::AFTER_HELP)]
    Er7ToXml(Er7ToXml),
    /// Convert a typed HL7 JSON document back to HL7 v2.5 ER7
    #[command(after_help = crate::AFTER_HELP)]
    JsonToEr7(ToEr7),
    /// Convert an HL7 v2.xml document back to HL7 v2.5 ER7
    #[command(after_help = crate::AFTER_HELP)]
    XmlToEr7(ToEr7),
    /// Convert HL7 v2.xml XML Schema files into the JSON dictionary hl7-core reads
    #[command(after_help = crate::AFTER_HELP)]
    XsdToDictionary(XsdToDictionary),
}

/// `hl7 convert er7-to-json`'s arguments.
#[derive(Debug, clap::Args)]
pub(crate) struct Er7ToJson {
    /// Input file holding one or more ER7 messages; "-" or omitted reads stdin
    #[arg(value_name = "FILE")]
    input: Option<String>,
    /// Write JSON to FILE instead of stdout
    #[arg(short = 'o', long, value_name = "FILE")]
    output: Option<String>,
    /// Do not group segments into message-structure groups
    #[arg(long)]
    flat: bool,
    /// Convert against this JSON dictionary instead of the bundled HL7 v2.5
    /// tables; build one from a directory of XSDs with
    /// `hl7 convert xsd-to-dictionary`
    #[arg(short = 'd', long, value_name = "FILE")]
    dictionary: Option<String>,
    /// Fail when the JSON cannot keep the segments in their original order
    #[arg(long)]
    require_order: bool,
    /// Emit compact (single-line) JSON instead of pretty-printed
    #[arg(long)]
    compact: bool,
}

/// `hl7 convert er7-to-xml`'s arguments.
#[derive(Debug, clap::Args)]
pub(crate) struct Er7ToXml {
    /// Input file holding one or more ER7 messages; "-" or omitted reads stdin
    #[arg(value_name = "FILE")]
    input: Option<String>,
    /// Write XML to FILE instead of stdout
    #[arg(short = 'o', long, value_name = "FILE")]
    output: Option<String>,
    /// Do not group segments into message-structure groups
    #[arg(long)]
    flat: bool,
    /// Convert against this JSON dictionary instead of the bundled HL7 v2.5
    /// tables; build one from a directory of XSDs with
    /// `hl7 convert xsd-to-dictionary`
    #[arg(short = 'd', long, value_name = "FILE")]
    dictionary: Option<String>,
    /// Let the dictionary decide the document's shape: write required
    /// fields even when empty, keep the repetition separator in fields that
    /// cannot repeat, and write no field the dictionary does not declare.
    /// Intended for a dictionary generated from XSDs.
    #[arg(long)]
    schema_shape: bool,
}

/// `hl7 convert json-to-er7`'s and `xml-to-er7`'s arguments.
#[derive(Debug, clap::Args)]
pub(crate) struct ToEr7 {
    /// Input file holding one document; "-" or omitted reads stdin
    #[arg(value_name = "FILE")]
    input: Option<String>,
    /// Write ER7 to FILE instead of stdout
    #[arg(short = 'o', long, value_name = "FILE")]
    output: Option<String>,
    /// Segment terminator to write
    #[arg(
        short = 't',
        long,
        value_name = "KIND",
        value_enum,
        default_value = "cr"
    )]
    terminator: TerminatorKind,
    /// End the last segment with a terminator too
    #[arg(long)]
    trailing_terminator: bool,
}

/// `--terminator`'s values.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub(crate) enum TerminatorKind {
    /// A bare carriage return, the default and the only terminator HL7
    /// permits on the wire
    Cr,
    /// A line feed
    Lf,
    /// A carriage return and a line feed
    Crlf,
}

impl ToEr7 {
    /// The render options the flags ask for.
    fn render_options(&self) -> er7::RenderOptions {
        er7::RenderOptions {
            terminator: match self.terminator {
                TerminatorKind::Cr => er7::Terminator::Cr,
                TerminatorKind::Lf => er7::Terminator::Lf,
                TerminatorKind::Crlf => er7::Terminator::CrLf,
            },
            trailing_terminator: self.trailing_terminator,
        }
    }
}

/// `hl7 convert xsd-to-dictionary`'s arguments.
#[derive(Debug, clap::Args)]
pub(crate) struct XsdToDictionary {
    /// Directory holding <prefix>_types.xsd (or datatypes.xsd),
    /// <prefix>_fields.xsd, <prefix>_segments.xsd, and one schema per message
    /// structure
    #[arg(value_name = "DIRECTORY")]
    directory: String,
    /// Write JSON to FILE instead of stdout
    #[arg(short = 'o', long, value_name = "FILE")]
    output: Option<String>,
    /// What this dictionary describes, for its description
    #[arg(long, value_name = "NAME")]
    name: Option<String>,
    /// Override the release the base-file prefix implies
    #[arg(long = "version-id", value_name = "VERSION")]
    version_id: Option<String>,
    /// Layer this document over a bundled release, e.g. 2.5
    #[arg(long, value_name = "RELEASE", value_parser = parse_release)]
    inherits: Option<String>,
    /// A message type carried by another structure; repeatable, e.g.
    /// --alias ADT_A28=ADT_A05
    #[arg(long = "alias", value_name = "CODE_TRIGGER=ID", value_parser = parse_alias)]
    aliases: Vec<(String, String)>,
    /// Convert only this structure; repeatable, default is every structure
    /// schema present
    #[arg(long = "structure", value_name = "ID")]
    structures: Vec<String>,
}

/// `--inherits`'s release: one a dictionary can be layered over, so that the
/// dictionary written can be loaded.
fn parse_release(text: &str) -> Result<String, String> {
    crate::v2::parse_version(text).map(|_| text.to_string())
}

/// `--alias`'s `CODE_TRIGGER=STRUCTURE`, both sides non-empty.
fn parse_alias(text: &str) -> Result<(String, String), String> {
    match text.split_once('=') {
        Some((from, to)) if !from.is_empty() && !to.is_empty() => {
            Ok((from.to_string(), to.to_string()))
        }
        _ => Err(format!("expected CODE_TRIGGER=STRUCTURE, got {text:?}")),
    }
}

/// Run one conversion.
pub(crate) fn run(command: Command) -> Result<ExitCode, String> {
    match command {
        Command::Er7ToJson(arguments) => er7_to_json(&arguments),
        Command::Er7ToXml(arguments) => er7_to_xml(&arguments),
        Command::JsonToEr7(arguments) => {
            let text = read_input(arguments.input.as_deref())?;
            let er7_text =
                hl7_2_from_json_into_er7::convert_with_options(&text, arguments.render_options())
                    .map_err(|error| error.to_string())?;
            write_er7(arguments.output.as_deref(), er7_text)
        }
        Command::XmlToEr7(arguments) => {
            let text = read_input(arguments.input.as_deref())?;
            let er7_text =
                hl7_2_from_xml_into_er7::convert_with_options(&text, arguments.render_options())
                    .map_err(|error| error.to_string())?;
            write_er7(arguments.output.as_deref(), er7_text)
        }
        Command::XsdToDictionary(arguments) => xsd_to_dictionary(arguments),
    }
}

/// `hl7 convert er7-to-json`: split the input into messages, convert each
/// against the chosen dictionary, and join the documents with `\n` (spec
/// §4.1). With `--require-order`, a message whose JSON would reorder its
/// segments fails the run before anything is written.
fn er7_to_json(arguments: &Er7ToJson) -> Result<ExitCode, String> {
    let text = read_input(arguments.input.as_deref())?;
    let messages = hl7_2_from_er7_into_json::split_messages(&text);
    if messages.is_empty() {
        return Err("no HL7 message found in input".to_string());
    }
    let dictionary = load_dictionary(arguments.dictionary.as_deref())?;
    let options = hl7_2_from_er7_into_json::Options {
        flat: arguments.flat,
        compact: arguments.compact,
    };
    let mut documents = Vec::with_capacity(messages.len());
    for (number, message) in (1_usize..).zip(messages.iter()) {
        let converted = if arguments.require_order {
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
                return Err(format!(
                    "message {number}: the JSON cannot keep its segments in their original order \
                     (a key repeats after another key in the same JSON object); \
                     keep the ER7 for replay, or drop --require-order"
                ));
            }
            Err(error) => return Err(format!("message {number}: {error}")),
        }
    }
    write_documents(arguments.output.as_deref(), &text, &messages, &documents)
}

/// `hl7 convert er7-to-xml`: split the input into messages, convert each
/// against the chosen dictionary, and join the documents (spec §4.2).
fn er7_to_xml(arguments: &Er7ToXml) -> Result<ExitCode, String> {
    let text = read_input(arguments.input.as_deref())?;
    let messages = hl7_2_from_er7_into_xml::split_messages(&text);
    if messages.is_empty() {
        return Err("no HL7 message found in input".to_string());
    }
    let dictionary = load_dictionary(arguments.dictionary.as_deref())?;
    let options = hl7_2_from_er7_into_xml::Options {
        flat: arguments.flat,
        schema_shape: arguments.schema_shape,
    };
    let mut documents = Vec::with_capacity(messages.len());
    for (number, message) in (1_usize..).zip(&messages) {
        let xml = hl7_2_from_er7_into_xml::convert_with_dictionary(message, &dictionary, options)
            .map_err(|error| format!("message {number}: {error}"))?;
        documents.push(xml);
    }
    write_documents(arguments.output.as_deref(), &text, &messages, &documents)
}

/// Write one document for each of the `messages` read from `input`, and warn
/// when `input` also had batch segments, which no document holds (spec §4).
fn write_documents(
    path: Option<&str>,
    input: &str,
    messages: &[String],
    documents: &[String],
) -> Result<ExitCode, String> {
    let code = write_output(path, &documents.join("\n"))?;
    if crate::v2::drops_envelope(input, messages) {
        crate::v2::warn_envelope_dropped();
    }
    Ok(code)
}

/// `hl7 convert xsd-to-dictionary`: read the schema directory into a
/// dictionary document and write it as JSON (spec §4.4). Nothing is written
/// when conversion fails.
fn xsd_to_dictionary(arguments: XsdToDictionary) -> Result<ExitCode, String> {
    let mut options = hl7_2_from_xsd_into_json_dictionary::Options {
        name: arguments.name,
        version: arguments.version_id,
        inherits: arguments.inherits,
        structures: arguments.structures,
        ..Default::default()
    };
    options.aliases.extend(arguments.aliases);
    let document = hl7_2_from_xsd_into_json_dictionary::convert_directory(
        arguments.directory.as_ref(),
        &options,
    )
    .map_err(|error| error.to_string())?;
    write_output(arguments.output.as_deref(), &document.to_json())
}

/// The dictionary to convert against: the file at `path`, or the bundled
/// v2.5 one. Every failure is the message the CLI prints.
fn load_dictionary(path: Option<&str>) -> Result<Arc<hl7_core::v2::Dictionary>, String> {
    let Some(path) = path else {
        let bundled = hl7_core::v2::Version::V2_5;
        return bundled.dictionary().map_err(|e| e.to_string());
    };
    let shown = crate::terminal::line(path);
    let text = std::fs::read_to_string(path).map_err(|e| format!("reading {shown}: {e}"))?;
    hl7_core::v2::Dictionary::from_json(&text, path)
        .map(Arc::new)
        .map_err(|e| format!("{shown}: {e}"))
}

/// The input: the named file, or standard input for none or `-`.
fn read_input(path: Option<&str>) -> Result<String, String> {
    match path {
        None | Some("-") => {
            let mut buffer = String::new();
            std::io::stdin()
                .read_to_string(&mut buffer)
                .map_err(|e| format!("reading stdin: {e}"))?;
            Ok(buffer)
        }
        Some(path) => std::fs::read_to_string(path)
            .map_err(|e| format!("reading {}: {e}", crate::terminal::line(path))),
    }
}

/// Write a converted message: as it is to a file or a pipe, and one segment
/// per line to a terminal (spec §1).
fn write_er7(path: Option<&str>, er7: String) -> Result<ExitCode, String> {
    let on_terminal = crate::terminal::is_destination(path);
    write_output(path, &crate::terminal::document(er7, on_terminal))
}

/// Write `text` to the named file, or to standard output, made safe to show
/// when that is a terminal (spec §1).
fn write_output(path: Option<&str>, text: &str) -> Result<ExitCode, String> {
    let shown = crate::terminal::is_destination(path).then(|| crate::terminal::text(text));
    let text = shown.as_deref().unwrap_or(text);
    match crate::terminal::named(path) {
        Some(path) => crate::output::write(path, text)
            .map_err(|e| format!("writing {}: {e}", crate::terminal::line(path)))?,
        None => {
            let mut stdout = std::io::stdout().lock();
            stdout
                .write_all(text.as_bytes())
                .and_then(|()| stdout.flush())
                .map_err(|e| format!("writing stdout: {e}"))?;
        }
    }
    Ok(ExitCode::SUCCESS)
}
