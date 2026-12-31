//! `hl7 v2`: read, query, check, and modify HL7® v2 messages (spec §2).
//!
//! The library's three modes are all reachable here — a tree for
//! exploring, a path query for extracting, a schema for a vendor dialect,
//! and validation for checking — because the first thing anyone does with
//! an unfamiliar HL7 message is look at it, and that should not require
//! writing a program.

use clap::ArgMatches;
use hl7_2_redact::{Policy, Unrecognised};
use hl7_core::v2::generic::Node;
use hl7_core::v2::{Dictionary, Message, Options, Severity, Version};
use std::io::{Read, Write};
use std::process::ExitCode;
use std::sync::Arc;

/// The options for reading, querying, checking, and modifying messages.
#[derive(Debug, clap::Args)]
pub(crate) struct Args {
    /// Print the message as an indented tree (the default output)
    #[arg(short = 't', long, help_heading = "Output (the first one given wins)")]
    tree: bool,
    /// Print the value(s) at PATH, one per line
    #[arg(
        short = 'q',
        long,
        value_name = "PATH",
        help_heading = "Output (the first one given wins)"
    )]
    query: Option<String>,
    /// Print validation diagnostics
    #[arg(short = 'c', long, help_heading = "Output (the first one given wins)")]
    check: bool,
    /// Print the message back as ER7
    #[arg(short = 'e', long, help_heading = "Output (the first one given wins)")]
    er7: bool,
    /// Set a value before printing; may be repeated
    #[arg(short = 's', long = "set", value_name = "PATH=VALUE", value_parser = parse_assignment)]
    set: Vec<(String, String)>,
    /// Set a value to the HL7 explicit null ""; may be repeated
    #[arg(short = 'n', long = "null", value_name = "PATH")]
    null: Vec<String>,
    /// Read as this HL7 release (2.1 ... 2.9) whatever MSH-12 says
    #[arg(short = 'v', long = "hl7-version", value_name = "VER", value_parser = parse_version)]
    hl7_version: Option<Version>,
    /// Read through this JSON dictionary (schema mode)
    #[arg(short = 'd', long, value_name = "FILE")]
    dictionary: Option<String>,
    /// Do not group segments into the message structure
    #[arg(short = 'f', long)]
    flat: bool,
    /// Show each node's path in tree output
    #[arg(short = 'p', long)]
    paths: bool,
    /// Fail on any validation error
    #[arg(short = 'S', long)]
    strict: bool,
    /// Show *** instead of patient data, in every output and error message;
    /// only the header's routing fields are kept
    #[arg(short = 'R', long)]
    redact: bool,
    /// Write to FILE instead of standard output
    #[arg(short = 'o', long, value_name = "FILE")]
    output: Option<String>,
    /// Input file; `-` or absent reads standard input
    #[arg(value_name = "FILE")]
    file: Option<String>,
}

/// `--set`'s `PATH=VALUE`, split at the first `=`.
fn parse_assignment(text: &str) -> Result<(String, String), String> {
    text.split_once('=')
        .map(|(path, value)| (path.to_string(), value.to_string()))
        .ok_or_else(|| format!("expected PATH=VALUE, got {text:?}"))
}

/// An HL7 release number, as `Version`'s `FromStr` reads it.
pub(crate) fn parse_version(text: &str) -> Result<Version, String> {
    text.parse().map_err(|error| format!("{error}"))
}

/// Which of the four outputs to print.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Output {
    /// `--tree`: the indented tree, the default.
    Tree,
    /// `--query PATH`: every value at the path, one per line.
    Query(String),
    /// `--check`: the validation diagnostics, or `ok`.
    Check,
    /// `--er7`: the message written back out.
    Er7,
}

/// One edit to apply before printing.
#[derive(Debug)]
enum Edit {
    /// `--set PATH=VALUE`: write VALUE as text, escaping delimiters.
    Set(String, String),
    /// `--null PATH`: write the HL7 explicit null `""`.
    Null(String),
}

/// The output the user asked for: whichever of the four came first on the
/// command line, or the tree.
fn chosen_output(arguments: &Args, matches: &ArgMatches) -> Output {
    let candidates = [
        ("tree", arguments.tree.then_some(Output::Tree)),
        ("query", arguments.query.clone().map(Output::Query)),
        ("check", arguments.check.then_some(Output::Check)),
        ("er7", arguments.er7.then_some(Output::Er7)),
    ];
    candidates
        .into_iter()
        .filter_map(|(id, output)| Some((matches.index_of(id)?, output?)))
        .min_by_key(|(index, _)| *index)
        .map_or(Output::Tree, |(_, output)| output)
}

/// `--set` and `--null`, merged back into command-line order.
fn ordered_edits(arguments: &Args, matches: &ArgMatches) -> Vec<Edit> {
    let sets = matches
        .indices_of("set")
        .into_iter()
        .flatten()
        .zip(&arguments.set)
        .map(|(index, (path, value))| (index, Edit::Set(path.clone(), value.clone())));
    let nulls = matches
        .indices_of("null")
        .into_iter()
        .flatten()
        .zip(&arguments.null)
        .map(|(index, path)| (index, Edit::Null(path.clone())));
    let mut edits: Vec<(usize, Edit)> = sets.chain(nulls).collect();
    edits.sort_by_key(|(index, _)| *index);
    edits.into_iter().map(|(_, edit)| edit).collect()
}

/// Run `hl7 v2`: read the input, then for each message parse, edit,
/// re-check for `--strict` or `--check`, and render; write everything at the end.
///
/// `matches` is the subcommand's own `ArgMatches`, which says where on the
/// command line each option appeared — what "the first output wins" and
/// "edits in command-line order" need, and the parsed `Args` cannot say.
///
/// Returns exit status 2 when `--check` found an error, 0 otherwise; a
/// failure is the message `main` prints, with status 1.
pub(crate) fn run(arguments: Args, matches: &ArgMatches) -> Result<ExitCode, String> {
    let output = chosen_output(&arguments, matches);
    let edits = ordered_edits(&arguments, matches);
    let mut options = Options::new();
    options.strict = arguments.strict;
    options.version = arguments.hl7_version;
    let redact = arguments.redact;
    let on_terminal = crate::terminal::is_destination(arguments.output.as_deref());

    if let Some(path) = &arguments.dictionary {
        let shown = crate::terminal::line(path);
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read dictionary {shown}: {error}"))?;
        let dictionary = Dictionary::from_json(&text, path)
            .map_err(|error| format!("cannot load dictionary {shown}: {error}"))?;
        options.dictionary = Some(Arc::new(dictionary));
    }

    let input = match arguments.file.as_deref() {
        Some(path) if path != "-" => std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", crate::terminal::line(path)))?,
        _ => {
            let mut text = String::new();
            std::io::stdin()
                .read_to_string(&mut text)
                .map_err(|error| format!("cannot read standard input: {error}"))?;
            text
        }
    };

    let mut text = String::new();
    let mut found_problems = false;
    let messages = hl7_core::v2::split_messages(&input);
    if messages.is_empty() {
        return Err("input contains no HL7 messages".to_string());
    }
    for (number, one) in (1_usize..).zip(&messages) {
        let mut message = hl7_core::v2::parse_with_options(one, &options).map_err(|error| {
            if redact {
                redacted_error(number, &error)
            } else {
                format!("message {number}: {error}")
            }
        })?;
        for edit in &edits {
            match edit {
                Edit::Set(path, value) => message.set(path, value),
                Edit::Null(path) => message.set_null(path),
            }
            .map_err(|error| format!("message {number}: {error}"))?;
        }
        // Resolve MSH-12 again before checking what the edits produced.
        if (options.strict || output == Output::Check) && !edits.is_empty() {
            message =
                hl7_core::v2::parse_with_options(&message.to_er7(), &options).map_err(|error| {
                    if redact {
                        redacted_error(number, &error)
                    } else {
                        format!("message {number}: {error}")
                    }
                })?;
        }
        // `--check` redacts its own lines, and shows no message.
        let masked = if redact && output != Output::Check {
            Some(mask(&message, &options).map_err(|error| format!("message {number}: {error}"))?)
        } else {
            None
        };
        // A blank line keeps successive trees apart; the line-per-value
        // and ER7 outputs are already self-delimiting, and a caller piping
        // them into another tool does not want blank lines in the stream.
        if number > 1 && output == Output::Tree {
            text.push('\n');
        }
        found_problems |= render(
            &message,
            masked.as_ref(),
            &output,
            &arguments,
            on_terminal,
            &mut text,
        )?;
    }

    match crate::terminal::named(arguments.output.as_deref()) {
        Some(path) => crate::output::write(path, &text)
            .map_err(|error| format!("cannot write {}: {error}", crate::terminal::line(path)))?,
        None => {
            let stdout = std::io::stdout();
            let mut stdout = stdout.lock();
            stdout
                .write_all(text.as_bytes())
                .and_then(|()| stdout.flush())
                .map_err(|error| format!("cannot write output: {error}"))?;
        }
    }
    if output == Output::Er7 && drops_envelope(&input, &messages) {
        warn_envelope_dropped();
    }
    Ok(if found_problems {
        ExitCode::from(2)
    } else {
        ExitCode::SUCCESS
    })
}

/// Say that the batch segments of the input are not in the output.
pub(crate) fn warn_envelope_dropped() {
    // Written like `main`'s errors, which also ignore a closed pipe.
    let _ = writeln!(
        std::io::stderr(),
        "hl7: warning: the batch segments (FHS, BHS, BTS, FTS) are not part of any \
         message and were left out"
    );
}

/// True when `input` has batch segments that none of `messages` has, which
/// writing the messages back out would lose.
pub(crate) fn drops_envelope(input: &str, messages: &[String]) -> bool {
    fn envelopes(text: &str) -> impl Iterator<Item = &str> {
        text.split(['\r', '\n'])
            .map(|line| line.trim_start_matches('\u{feff}').trim_start())
            .filter(|line| {
                ["FHS", "BHS", "BTS", "FTS"]
                    .iter()
                    .any(|name| line.starts_with(name))
            })
    }
    let sent = envelopes(input).count();
    sent != 0
        && sent
            > messages
                .iter()
                .flat_map(|message| envelopes(message))
                .count()
}

/// A parse error that carries no text from the message: a strict-mode
/// failure lists its diagnostics in redacted form, and any other error says
/// only that parsing failed.
fn redacted_error(number: usize, error: &hl7_core::v2::Error) -> String {
    match error {
        hl7_core::v2::Error::Invalid(diagnostics) => {
            let lines: Vec<String> = diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.severity == Severity::Error)
                .map(hl7_core::v2::Diagnostic::redacted)
                .collect();
            format!(
                "message {number}: message failed validation:\n  {}",
                lines.join("\n  ")
            )
        }
        _ => format!("message {number}: cannot parse (details withheld by --redact)"),
    }
}

/// What `--redact` shows in place of a hidden value.
const MASK: &str = "***";

/// `message` with everything but its routing fields masked, read again so that
/// the tree and queries work on the masked text and cannot reach the original.
/// A message that cannot be masked is an error that quotes none of it.
fn mask(message: &Message, options: &Options) -> Result<Message, String> {
    let er7 = message.to_er7();
    // MSH-1 and MSH-2 declare the delimiters. A mask made of one of them would
    // be read as empty fields; a letter cannot be a delimiter here.
    let mut header = er7.chars().skip(3);
    let separator = header.next();
    let mut delimiters = header.take_while(|c| Some(*c) != separator);
    let star = separator == Some('*') || delimiters.any(|c| c == '*');
    let masked = Policy::routing_metadata()
        .mask_with(if star { "XXX" } else { MASK })
        .on_unrecognised(Unrecognised::Refuse)
        .try_redact(&er7)
        .map_err(|refused| format!("cannot redact, so nothing is shown: {refused}"))?;
    // Masks are not valid values, so strict mode does not apply to them.
    let mut options = options.clone();
    options.strict = false;
    hl7_core::v2::parse_with_options(&masked, &options)
        .map_err(|_| "cannot redact, so nothing is shown: its header is not valid".to_string())
}

/// Append one message's output to `text`, reporting whether `--check`
/// found an error in it. `masked` is what `--redact` allows to be shown.
fn render(
    message: &Message,
    masked: Option<&Message>,
    output: &Output,
    arguments: &Args,
    on_terminal: bool,
    text: &mut String,
) -> Result<bool, String> {
    let shown = masked.unwrap_or(message);
    match output {
        Output::Tree => {
            let tree = shown.tree_with_options(!arguments.flat);
            write_node(&tree, "", arguments.paths, text);
            Ok(false)
        }
        Output::Er7 => {
            text.push_str(&crate::terminal::message(&shown.to_er7(), on_terminal));
            Ok(false)
        }
        Output::Query(path) => {
            let read = |message: &Message| {
                let values = message.get_all(path);
                values.map_err(|error| format!("{path}: {error}"))
            };
            let mut values = read(message)?;
            // A kept field reads the same from both. A hidden one is masked
            // whole, so what it holds is counted here, and never shown.
            if let Some(masked) = masked
                && read(masked)? != values
            {
                for value in values.iter_mut().filter(|value| !value.is_empty()) {
                    *value = MASK.to_string();
                }
            }
            for value in values {
                text.push_str(&crate::terminal::value(&value, on_terminal));
                text.push('\n');
            }
            Ok(false)
        }
        Output::Check => {
            let diagnostics = message.validate();
            let failed = diagnostics
                .iter()
                .any(|diagnostic| diagnostic.severity == Severity::Error);
            if diagnostics.is_empty() {
                text.push_str("ok\n");
            }
            for diagnostic in diagnostics {
                let line = if arguments.redact {
                    diagnostic.redacted()
                } else {
                    diagnostic.to_string()
                };
                text.push_str(&crate::terminal::line(&line));
                text.push('\n');
            }
            Ok(failed)
        }
    }
}

/// One node and everything under it, two spaces per level.
/// `indent` is the text before this node's name; each level of children
/// adds two spaces to it, so no depth is counted. The tree is for reading, so
/// whatever the message holds is made safe to show, wherever it goes.
fn write_node(node: &Node, indent: &str, show_paths: bool, text: &mut String) {
    text.push_str(indent);
    text.push_str(&crate::terminal::line(node.name()));
    if node.is_leaf() {
        text.push_str(" = ");
        let value = if node.is_null() { "\"\"" } else { node.text() };
        text.push_str(&crate::terminal::line(value));
    }
    if show_paths && !node.path().is_empty() {
        text.push_str("  [");
        text.push_str(&crate::terminal::line(node.path()));
        text.push(']');
    }
    text.push('\n');
    let child_indent = format!("{indent}  ");
    for child in node.children() {
        write_node(child, &child_indent, show_paths, text);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn retained_envelope_lines_do_not_trigger_a_warning() {
        let message = "MSH|^~\\&|APP\rBTS|1";
        let retained = [message.to_string()];
        assert!(!super::drops_envelope(message, &retained));
        assert!(super::drops_envelope(
            &format!("BHS|^~\\&\r{message}"),
            &retained
        ));
    }
}
