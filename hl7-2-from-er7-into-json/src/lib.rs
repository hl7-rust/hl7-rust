//! Convert HL7® v2.5 messages from ER7 (pipe-delimited) encoding to a typed
//! JSON representation.
//!
//! This is the JSON sibling of `hl7-2-from-er7-into-xml`: both read ER7
//! through the [`er7`] crate and use the same HL7 v2.5 data-type tables to
//! name output keys, but this one renders JSON instead of the official
//! v2.xml XML. See `spec/index.md` for the exact mapping rules (source of
//! truth).
//!
//! The ER7 encoding itself — parsing, delimiters, escape sequences — comes
//! from [`er7`]; the HL7 v2.5 data-type tables that name JSON keys and the
//! message-structure grammars that group segments are read from the [`hl7_core::v2`]
//! dictionary (a vendor dialect can be supplied through
//! [`convert_with_dictionary`]). This crate is the JSON renderer on top of
//! the two.
//!
//! ```
//! let er7 = "MSH|^~\\&|hphis||EPIC||20131011093851||ORM^O01|14AAACVDD|P|2.5\r\
//!            PID|1||241900||MEDIANO^FOUAZ\r\
//!            ORC|NW|ORD1";
//! let json = hl7_2_from_er7_into_json::convert(er7).unwrap();
//! assert!(json.contains("\"ORM_O01\""));
//! assert!(json.contains("\"XPN.1\""));
//! ```
//!
//! # Trademarks
//!
//! HL7®, and FHIR® are the registered trademarks of Health Level Seven
//! International and their use of these trademarks does not constitute an
//! endorsement by HL7.

// No `unsafe` anywhere in this crate, enforced rather than merely true:
// `forbid` cannot be lifted by an `allow` further down, so this is a
// property a reviewer can rely on without reading the sources. See
// SECURITY.md.
#![forbid(unsafe_code)]
#![warn(missing_docs, clippy::pedantic)]

pub mod json;
pub mod structure;

/// The ER7 encoding layer this crate is built on, re-exported so callers can
/// name [`er7::Message`], [`er7::Separators`], and the rest without adding
/// their own dependency.
///
/// Until version 0.2.0 this was a module inside this crate. It is now the
/// standalone `er7` crate, which owns the encoding and guarantees a
/// byte-for-byte round trip; the type names changed slightly in the move
/// (`Segment::id` is now `Segment::name`, `Repeat` is now
/// [`er7::Repetition`], and subcomponents are [`er7::Subcomponent`] values
/// that decode on demand rather than pre-decoded `String`s).
pub use er7;

use std::{collections::HashSet, fmt};

/// Errors that can occur while turning ER7 text into a [`er7::Message`]
/// or, in turn, into JSON.
///
/// Parsing is deliberately lenient below the MSH header: unknown segments,
/// unknown data types, and structure mismatches never produce an error,
/// they degrade to generic key names or a flat rendering (see the crate
/// docs and `spec/index.md`). A conversion can fail on an unusable MSH
/// header or an unreadable bundled dictionary.
///
/// This is a distinct type from [`er7::Error`] rather than a re-export,
/// because the `er7` crate can also report a malformed HL7 path — something
/// this crate never asks it for. Converting is automatic via `?`.
#[derive(Debug)]
pub enum Hl7Error {
    /// Input contained no segments.
    Empty,
    /// The first segment is not MSH.
    MissingMsh,
    /// The MSH header line is malformed.
    BadMshHeader(String),
    /// The bundled v2.5 dictionary [`convert`] and [`convert_with_options`]
    /// use did not load (see `hl7_core::v2::Version::dictionary`), which would
    /// mean `hl7-core` shipped a malformed file.
    Dictionary(hl7_core::v2::Error),
}

impl fmt::Display for Hl7Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Hl7Error::Empty => write!(f, "input contains no HL7 segments"),
            Hl7Error::MissingMsh => write!(f, "message does not start with an MSH segment"),
            Hl7Error::BadMshHeader(detail) => write!(f, "malformed MSH header: {detail}"),
            Hl7Error::Dictionary(error) => write!(f, "bundled dictionary: {error}"),
        }
    }
}

impl std::error::Error for Hl7Error {}

impl From<er7::Error> for Hl7Error {
    /// Map an `er7` parse failure onto this crate's narrower error type.
    ///
    /// `er7::Error::BadPath` cannot arise here: it comes from the path-query
    /// API, and this crate reads the message through its own accessors. It
    /// is mapped to [`Hl7Error::BadMshHeader`] so the detail survives rather
    /// than being swallowed by a panic that could never fire.
    fn from(error: er7::Error) -> Hl7Error {
        match error {
            er7::Error::Empty => Hl7Error::Empty,
            er7::Error::MissingHeader(_) => Hl7Error::MissingMsh,
            er7::Error::BadHeader(detail) | er7::Error::BadPath(detail) => {
                Hl7Error::BadMshHeader(detail)
            }
        }
    }
}

/// Options controlling how a message is converted; see [`convert_with_options`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    /// Always emit segments flat under the root object, never grouped into
    /// message-structure groups such as `ORM_O01.PATIENT`.
    pub flat: bool,
    /// Emit compact (single-line, no insignificant whitespace) JSON instead
    /// of the default two-space-indented pretty printing.
    pub compact: bool,
}

/// Convert one ER7 message to JSON with default options.
/// # Errors
///
/// [`Hl7Error`] when the input has no usable MSH header: no segments at
/// all, a first segment that is not MSH, or a header whose delimiters
/// cannot be read. [`Hl7Error::Dictionary`] if the bundled v2.5
/// dictionary cannot be loaded.
pub fn convert(er7_text: &str) -> Result<String, Hl7Error> {
    convert_with_options(er7_text, Options::default())
}

/// Convert one ER7 message to JSON, using the bundled HL7 v2.5 dictionary.
///
/// v2.5 is used whatever MSH-12 says, which is what this crate has always
/// done; pass a dictionary to [`convert_with_dictionary`] to convert against
/// another release or a vendor dialect.
/// # Errors
///
/// [`Hl7Error`] when the input has no usable MSH header: no segments at
/// all, a first segment that is not MSH, or a header whose delimiters
/// cannot be read. [`Hl7Error::Dictionary`] if the bundled v2.5
/// dictionary cannot be loaded.
pub fn convert_with_options(er7_text: &str, options: Options) -> Result<String, Hl7Error> {
    let dictionary = hl7_core::v2::Version::V2_5
        .dictionary()
        .map_err(Hl7Error::Dictionary)?;
    convert_with_dictionary(er7_text, &dictionary, options)
}

/// Convert one ER7 message to JSON against a given dictionary.
///
/// The dictionary supplies the segment field data types, composite
/// component types, message-structure grammars, and trigger-event aliases
/// — so a dictionary built from a vendor's own schemas or dialect file
/// produces that dialect's JSON keys and groups.
///
/// ```
/// let dictionary = hl7_core::v2::Version::V2_5.dictionary()?;
/// let json = hl7_2_from_er7_into_json::convert_with_dictionary(
///     "MSH|^~\\&|APP||||1||ACK|1|P|2.5\rMSA|AA|1",
///     &dictionary,
///     Default::default(),
/// )?;
/// assert!(json.contains("\"ACK\""));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
/// # Errors
///
/// [`Hl7Error`] when the input has no usable MSH header: no segments at
/// all, a first segment that is not MSH, or a header whose delimiters
/// cannot be read. Everything below the header degrades rather than
/// failing.
pub fn convert_with_dictionary(
    er7_text: &str,
    dictionary: &hl7_core::v2::Dictionary,
    options: Options,
) -> Result<String, Hl7Error> {
    let (root_name, nodes) = message_nodes(er7_text, dictionary, options.flat)?;
    Ok(render(root_name, &nodes, options))
}

/// [`convert_with_options`], but only when the JSON keeps every segment in its
/// original order: `None` otherwise. It answers
/// [`preserves_segment_order`] and converts while parsing the message once.
/// # Errors
///
/// The same [`Hl7Error`] as [`convert_with_options`].
pub fn convert_preserving_order(
    er7_text: &str,
    options: Options,
) -> Result<Option<String>, Hl7Error> {
    let dictionary = hl7_core::v2::Version::V2_5
        .dictionary()
        .map_err(Hl7Error::Dictionary)?;
    convert_preserving_order_with_dictionary(er7_text, &dictionary, options)
}

/// [`convert_preserving_order`], using `dictionary` instead of the bundled
/// HL7 v2.5 tables.
/// # Errors
///
/// The same [`Hl7Error`] as [`convert_with_dictionary`].
pub fn convert_preserving_order_with_dictionary(
    er7_text: &str,
    dictionary: &hl7_core::v2::Dictionary,
    options: Options,
) -> Result<Option<String>, Hl7Error> {
    let (root_name, nodes) = message_nodes(er7_text, dictionary, options.flat)?;
    Ok(segment_order_is_preserved(&nodes).then(|| render(root_name, &nodes, options)))
}

fn render(root_name: String, nodes: &[json::Node], options: Options) -> String {
    let root = json::Value::Object(vec![(root_name, json::nodes_to_object(nodes))]);
    if options.compact {
        json::render_compact(&root)
    } else {
        json::render_pretty(&root)
    }
}

/// Whether converting `er7_text` with `options` keeps every segment in its
/// original order, so that a consumer (or the reverse converter) can rebuild
/// the same sequence from the JSON.
///
/// JSON objects collapse same-named siblings into one array at the position
/// of the first. Order is lost when a segment or group key reappears after
/// a different key in the same object. For example, grouping keeps notes
/// in their respective ORU observation groups, but an ADT patient role and
/// visit role can both render under the same root-level `ROL` key.
///
/// # Errors
///
/// The same [`Hl7Error`] as [`convert_with_options`].
pub fn preserves_segment_order(er7_text: &str, options: Options) -> Result<bool, Hl7Error> {
    let dictionary = hl7_core::v2::Version::V2_5
        .dictionary()
        .map_err(Hl7Error::Dictionary)?;
    preserves_segment_order_with_dictionary(er7_text, &dictionary, options)
}

/// [`preserves_segment_order`], using `dictionary` instead of the bundled
/// HL7 v2.5 tables.
/// # Errors
///
/// The same [`Hl7Error`] as [`convert_with_dictionary`].
pub fn preserves_segment_order_with_dictionary(
    er7_text: &str,
    dictionary: &hl7_core::v2::Dictionary,
    options: Options,
) -> Result<bool, Hl7Error> {
    let (_, nodes) = message_nodes(er7_text, dictionary, options.flat)?;
    Ok(segment_order_is_preserved(&nodes))
}

/// Build the segment and group layout used by both rendering and order checks.
fn message_nodes(
    er7_text: &str,
    dictionary: &hl7_core::v2::Dictionary,
    flat: bool,
) -> Result<(String, Vec<json::Node>), Hl7Error> {
    let message = er7::parse(&normalize(er7_text))?;
    let root_name = root_name(&message, dictionary);
    let separators = &message.separators;
    let seg_nodes: Vec<(String, json::Node)> = message
        .segments
        .iter()
        .map(|s| {
            (
                s.name.clone(),
                json::segment_to_node(s, separators, dictionary),
            )
        })
        .collect();
    let grouped = if flat {
        None
    } else {
        dictionary
            .structure(&root_name)
            .and_then(|items| structure::group_segments(&root_name, items, &seg_nodes))
    };
    let nodes = grouped.unwrap_or_else(|| seg_nodes.into_iter().map(|(_, n)| n).collect());
    Ok((root_name, nodes))
}

fn segment_order_is_preserved(nodes: &[json::Node]) -> bool {
    let mut seen = HashSet::new();
    let mut previous = None;
    for node in nodes {
        let key = node.name.as_str();
        if previous != Some(key) && !seen.insert(key) {
            return false;
        }
        previous = Some(key);
        // Only group keys contain a dot at this level (§4.2). Fields below
        // a segment cannot affect its position.
        if key.contains('.') && !segment_order_is_preserved(&node.kids) {
            return false;
        }
    }
    true
}

/// Drop a byte-order mark and white space at the start of a line.
fn trim_leading(line: &str) -> &str {
    line.trim_start_matches(|c: char| c == '\u{feff}' || c.is_whitespace())
}

/// Drop white space at the end of a line, but not a declared encoding
/// character: trimming one could cut an escape sequence in half. A trailing
/// field separator only ends a blank field, so it may go.
fn trim_trailing<'a>(line: &'a str, declared: Option<&er7::Separators>) -> &'a str {
    line.trim_end_matches(|c: char| {
        c.is_whitespace() && !declared.is_some_and(|d| c != d.field && d.is_delimiter(c))
    })
}

/// Trim one segment line without cutting into a header segment's field 1 or
/// field 2, which declare the delimiters.
fn trim_segment<'a>(line: &'a str, declared: Option<&er7::Separators>) -> &'a str {
    let line = trim_leading(line);
    let Some(rest) = line
        .strip_prefix("MSH")
        .or_else(|| line.strip_prefix("FHS"))
        .or_else(|| line.strip_prefix("BHS"))
    else {
        return trim_trailing(line, declared);
    };
    let mut chars = rest.chars();
    let Some(sep) = chars.next() else {
        return trim_trailing(line, declared);
    };
    let after_sep = chars.as_str();
    let Some((encoding, _)) = after_sep.split_once(sep) else {
        // The whole rest of the line is field 2, unless it is too long or
        // otherwise unusable as written.
        return if er7::Separators::from_header(line).is_ok() {
            line
        } else {
            line.trim_end()
        };
    };
    let trimmed = trim_trailing(line, declared);
    let header_end = 3usize
        .checked_add(sep.len_utf8())
        .and_then(|n| n.checked_add(encoding.len()))
        .unwrap_or(line.len());
    if trimmed.len() < header_end {
        line.get(..header_end).unwrap_or(line)
    } else {
        trimmed
    }
}

/// Tidy input into the shape `spec/index.md` §2.1 describes, before handing
/// it to the `er7` parser: split on either terminator, trim each line, drop
/// blank ones, and rejoin with `\r`.
///
/// `er7` deliberately trims nothing, because it guarantees that a message it
/// parses can be written back byte for byte and it cannot know whether a
/// trailing space is data (`er7` spec §4.1). This crate makes no such
/// promise — it renders JSON, where stray whitespace around a segment is
/// noise, and where an indented first line would otherwise turn a readable
/// message into a `MissingMsh` error. So the trimming this crate has always
/// documented happens here instead.
fn normalize(text: &str) -> String {
    let lines = || text.split(['\r', '\n']);
    // The opening header declares the delimiters for the whole message.
    let declared = lines()
        .map(trim_leading)
        .find(|line| !line.is_empty())
        .and_then(|line| er7::Separators::from_header(line).ok());
    lines()
        .map(|line| trim_segment(line, declared.as_ref()))
        .filter(|line| !line.is_empty())
        .collect::<Vec<&str>>()
        .join("\r")
}

/// Split concatenated or batched input into one string per message, each
/// tidied as §2.1 describes. A new message starts at each `MSH`; the batch
/// segments (`FHS`, `BHS`, `BTS`, `FTS`) are left out. A fragment with no
/// header stays separate, so that [`convert`] can report it.
#[must_use]
pub fn split_messages(text: &str) -> Vec<String> {
    // Each message declares its own delimiters, so the ends of its lines are
    // trimmed after the split.
    let lines = text
        .split(['\r', '\n'])
        .map(trim_leading)
        .filter(|line| !line.is_empty())
        .collect::<Vec<&str>>()
        .join("\r");
    er7::split_messages(&lines)
        .into_iter()
        .map(normalize)
        .collect()
}

/// Derive the message structure ID (and root object key) from MSH-9:
/// MSH-9.3 when present, otherwise the structure the dictionary says carries
/// this message code and trigger event.
fn root_name(message: &er7::Message, dictionary: &hl7_core::v2::Dictionary) -> String {
    if let Some(structure_id) = message.message_structure() {
        return structure_id;
    }
    dictionary.structure_id(
        &message.message_code().unwrap_or_default(),
        &message.trigger_event().unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_each_occurrence_of_a_repeating_group() {
        let mut group = json::Node::group("X.GROUP");
        group.kids = vec![json::Node::group("AAA"), json::Node::group("BBB")];
        let mut second = group.clone();
        second.kids.push(json::Node::group("AAA"));
        assert!(!segment_order_is_preserved(&[group, second]));
    }

    #[test]
    fn normalizes_before_parsing() {
        // The crate's own §2.1: any terminator, trimmed lines, no blanks.
        assert_eq!(normalize("MSH|A\r\n\r\n  PID|1  \n"), "MSH|A\rPID|1");
        assert_eq!(normalize("\u{feff}MSH|A"), "MSH|A");
        // Header delimiter declarations (field 1 and field 2) survive trailing
        // whitespace trimming so whitespace encoding characters round-trip.
        assert_eq!(normalize("FHS\0\u{c}"), "FHS\0\u{c}");
        assert_eq!(normalize("MSH|^~\\ "), "MSH|^~\\ ");
        assert_eq!(normalize("MSH  "), "MSH ");
        assert_eq!(normalize("MSH|^~\\&|APP  "), "MSH|^~\\&|APP");
        // Which means an indented message still converts, where the `er7`
        // parser alone would report a missing header.
        assert!(convert("  MSH|^~\\&|APP||||1||ACK|1|P|2.5\r  MSA|AA|1").is_ok());
    }

    #[test]
    fn maps_er7_errors_onto_this_crates_type() {
        assert!(matches!(convert(""), Err(Hl7Error::Empty)));
        assert!(matches!(convert("PID|1"), Err(Hl7Error::MissingMsh)));
        let error = convert("MSH").unwrap_err();
        assert!(matches!(&error, Hl7Error::BadMshHeader(detail) if !detail.is_empty()));
        for (error, fragment) in [
            (Hl7Error::Empty, "no HL7 segments"),
            (Hl7Error::MissingMsh, "does not start"),
            (Hl7Error::BadMshHeader("bad".into()), "bad"),
            (
                Hl7Error::Dictionary(hl7_core::v2::Error::MissingMsh),
                "bundled dictionary",
            ),
        ] {
            assert!(error.to_string().contains(fragment), "{error}");
        }
    }

    #[test]
    fn root_name_covers_empty_aliased_and_code_only_headers() {
        let dictionary = hl7_core::v2::Version::V2_5.dictionary().unwrap();
        for (header, expected) in [
            ("MSH|^~\\&|A||||1||||1|P|2.5", "HL7Message"),
            ("MSH|^~\\&|A||||1||ADT^A08|1|P|2.5", "ADT_A01"),
            ("MSH|^~\\&|A||||1||ZZZ|1|P|2.5", "ZZZ"),
        ] {
            let message = er7::parse(header).unwrap();
            assert_eq!(root_name(&message, &dictionary), expected);
        }
    }
}
