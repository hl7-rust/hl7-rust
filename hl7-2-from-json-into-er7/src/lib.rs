//! Convert HL7® v2.5 messages from the typed JSON representation the
//! sibling `hl7-2-from-er7-into-json` crate produces back to ER7
//! (pipe-delimited) encoding.
//!
//! This is the inverse of that crate. It names every JSON key after either
//! an HL7 v2.5 data type or a bare position, but in both cases the number
//! after a key's *last* dot is always the 1-based position at that level —
//! field under a segment, component under a field, subcomponent under a
//! component. Reconstruction leans on that one fact rather than an HL7
//! v2.5 data-type dictionary, so this crate carries none; see
//! `spec/index.md` for the exact rules and their limits.
//!
//! ```
//! let json = r#"{
//!   "ORM_O01": {
//!     "MSH": { "MSH.1": "|", "MSH.2": "^~\\&", "MSH.9": {"MSG.1": "ORM", "MSG.2": "O01"} },
//!     "ORM_O01.PATIENT": {
//!       "PID": { "PID.5": { "XPN.1": {"FN.1": "TEST"}, "XPN.2": "FOUAZ" } }
//!     }
//!   }
//! }"#;
//! let er7 = hl7_2_from_json_into_er7::convert(json).unwrap();
//! assert!(er7.starts_with(r"MSH|^~\&|"));
//! assert!(er7.contains("PID|||||TEST^FOUAZ"));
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

mod escape;
pub mod json;
pub mod reconstruct;

/// The ER7 encoding layer this crate writes onto, re-exported so callers
/// can name [`er7::Message`], [`er7::Separators`], and
/// [`er7::RenderOptions`] without adding their own dependency.
pub use er7;

use std::fmt;

/// Errors that can occur while turning JSON into an [`er7::Message`].
///
/// Unknown segments, unnumbered keys and scalar coercions follow
/// `spec/index.md` §5. Misplaced values are rejected before building the
/// message, since leaving them out or replacing them with a null could delete
/// a value.
#[derive(Debug)]
pub enum Hl7Error {
    /// The JSON text is malformed or contains a misplaced value.
    Json(json::JsonError),
    /// A parsed tree contains a value where it has no place: a list or object
    /// where one value belongs, or a plain value or list where a segment or
    /// group belongs.
    /// The tree carries no source byte offsets.
    MisplacedValue,
    /// The document isn't shaped like a converted message: not a
    /// single-key object over an object of segments, or that object has no
    /// segment entries at all.
    Empty,
    /// The first segment is not `MSH`, `FHS`, or `BHS`.
    MissingMsh,
    /// The header segment's `.1`/`.2` fields don't declare a usable
    /// delimiter set.
    BadMshHeader(String),
}

impl fmt::Display for Hl7Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Hl7Error::Json(e) => write!(f, "malformed JSON: {e}"),
            Hl7Error::MisplacedValue => f.write_str(
                "a value where it has no place, such as a list where one value belongs \
                 or a plain value where a segment or group belongs",
            ),
            Hl7Error::Empty => write!(f, "document contains no HL7 segments"),
            Hl7Error::MissingMsh => write!(f, "document does not start with an MSH segment"),
            Hl7Error::BadMshHeader(detail) => write!(f, "malformed MSH header: {detail}"),
        }
    }
}

impl std::error::Error for Hl7Error {}

impl From<json::JsonError> for Hl7Error {
    fn from(error: json::JsonError) -> Hl7Error {
        Hl7Error::Json(error)
    }
}

/// Parse a converted-JSON document into an [`er7::Message`], reconstructing
/// its full ER7 value tree — segments, fields, repetitions, components,
/// and subcomponents.
///
/// Prefer this over [`convert`] when the caller wants to query or edit the
/// message (via `er7`'s own API) rather than just its ER7 text.
/// # Errors
///
/// [`Hl7Error`] when the text is not valid JSON, or when what it contains
/// is not an HL7 message: no segments, or a first segment that is not MSH.
/// Also when a list or object stands where one value belongs, such as
/// `"PID.10": [["a", "b"]]`: its values have no place in ER7 (spec §3.3).
/// Also when a segment or group is not an object, such as `"PID": "SMITH"`
/// (spec §3.1).
pub fn parse(json_text: &str) -> Result<er7::Message, Hl7Error> {
    let document = json::parse_document(json_text)?;
    reconstruct::reconstruct_with(&document, |value| {
        Hl7Error::Json(json::JsonError::Malformed(
            Hl7Error::MisplacedValue.to_string(),
            json::offset_of(json_text, &document, value),
        ))
    })
}

/// Convert one JSON document to ER7 text, with default rendering:
/// carriage-return segment terminators, and no trailing terminator.
/// # Errors
///
/// Returns the same errors as [`parse`].
pub fn convert(json_text: &str) -> Result<String, Hl7Error> {
    convert_with_options(json_text, er7::RenderOptions::default())
}

/// Convert one JSON document to ER7 text, choosing the segment terminator
/// and whether the last segment gets one too — see [`er7::RenderOptions`].
/// # Errors
///
/// Returns the same errors as [`parse`].
pub fn convert_with_options(
    json_text: &str,
    options: er7::RenderOptions,
) -> Result<String, Hl7Error> {
    Ok(parse(json_text)?.to_er7_with(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_json_errors_onto_this_crates_type() {
        assert!(matches!(convert("not json"), Err(Hl7Error::Json(_))));
        let parser_error = json::parse_document("not json").unwrap_err();
        for (error, fragment) in [
            (Hl7Error::from(parser_error), "malformed JSON"),
            (Hl7Error::Empty, "no HL7 segments"),
            (Hl7Error::MissingMsh, "does not start"),
            (Hl7Error::BadMshHeader("bad".into()), "bad"),
        ] {
            assert!(error.to_string().contains(fragment), "{error}");
        }
    }

    #[test]
    fn single_values_and_empty_containers_still_convert() {
        // Nothing is lost here: one value in a list, or no value at all.
        for (field, written) in [
            (r#"["a","b"]"#, "a~b"),
            (r#"{"XPN.1":["a"],"XPN.2":{"X.1":["b"]}}"#, "a^b"),
            (r#"{"XPN.1":[],"XPN.2":{"X.1":{}}}"#, r#"""^""&"#),
        ] {
            let text = format!(
                r#"{{"X":{{"MSH":{{"MSH.1":"|","MSH.2":"^~\\&"}},"PID":{{"PID.5":{field}}}}}}}"#
            );
            let er7 = convert(&text).unwrap();
            assert!(er7.ends_with(&format!("||||{written}")), "{field}: {er7}");
        }
    }

    #[test]
    fn maps_missing_header_errors() {
        assert!(matches!(
            convert(r#"{"X": {"PID": {"PID.1": "1"}}}"#),
            Err(Hl7Error::MissingMsh)
        ));
        assert!(matches!(convert(r#"{"X": {}}"#), Err(Hl7Error::Empty)));
        assert!(matches!(convert("{}"), Err(Hl7Error::Empty)));
    }
}
