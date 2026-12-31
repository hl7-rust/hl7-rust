//! Convert HL7® v2.5 messages from the HL7 v2.xml XML representation
//! (`urn:hl7-org:v2xml`) back to ER7 (pipe-delimited) encoding.
//!
//! This is the inverse of the sibling
//! [`hl7-2-from-er7-into-xml`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-xml)
//! crate. That crate names every XML element after either an HL7 v2.5 data
//! type or a bare position, but in both cases the number after an element
//! name's *last* dot is always the 1-based position at that level — field
//! under a segment, component under a field, subcomponent under a
//! component. Reconstruction leans on that one fact rather than an HL7
//! v2.5 data-type dictionary, so this crate carries none; see
//! `spec/index.md` for the exact rules and their limits.
//!
//! ```
//! let xml = r#"<ORM_O01 xmlns="urn:hl7-org:v2xml">
//!   <MSH>
//!     <MSH.1>|</MSH.1>
//!     <MSH.2>^~\&amp;</MSH.2>
//!     <MSH.9><MSG.1>ORM</MSG.1><MSG.2>O01</MSG.2></MSH.9>
//!   </MSH>
//!   <ORM_O01.PATIENT>
//!     <PID><PID.5><XPN.1><FN.1>TEST</FN.1></XPN.1><XPN.2>FOUAZ</XPN.2></PID.5></PID>
//!   </ORM_O01.PATIENT>
//! </ORM_O01>"#;
//! let er7 = hl7_2_from_xml_into_er7::convert(xml).unwrap();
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
// XML literals keep their `r#"..."#` delimiters even where no `"` currently
// forces them: these are documents, and adding a quoted attribute to one
// should not also mean changing its delimiter.
// Only the unit tests carry such literals, so only their build expects it.
#![cfg_attr(
    test,
    expect(
        clippy::needless_raw_string_hashes,
        reason = "the XML fixtures keep one raw-string delimiter, as above"
    )
)]

#[cfg_attr(
    escape_link_as_text,
    path = "../../hl7-2-from-json-into-er7/src/escape.rs"
)]
mod escape;
pub mod reconstruct;
/// The XML reader this crate is built on, re-exported so callers can name
/// [`xml::Element`] without adding their own dependency.
///
/// Until 0.5.0 this was a module inside this crate, with a `Node` type of
/// its own. It is now the standalone `hl7-2-xml-lite-helper` crate, which
/// reads the same subset; the type is [`xml::Element`], its children are
/// `children` rather than `kids`, and its text is a `String` that is empty
/// rather than an `Option` that is `None`.
pub use hl7_2_xml_lite_helper as xml;

/// The ER7 encoding layer this crate writes onto, re-exported so callers
/// can name [`er7::Message`], [`er7::Separators`], and
/// [`er7::RenderOptions`] without adding their own dependency.
pub use er7;

use std::fmt;

/// Errors that can occur while turning v2.xml into an [`er7::Message`].
///
/// As with the forward crate, this is deliberately narrow: below the
/// header, no shape of input is rejected — an element with an unparseable
/// position, an unexpected type, or a segment this crate has never heard
/// of all reconstruct into *something* rather than failing (see
/// `spec/index.md` §5). Only a document with no usable `MSH`/`FHS`/`BHS`
/// header, or that is not well-formed XML at all, produces an `Err`.
#[derive(Debug)]
pub enum Hl7Error {
    /// The input is not well-formed XML.
    Xml(xml::Error),
    /// The document has no segments at all (an empty or absent root
    /// element).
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
            Hl7Error::Xml(e) => write!(f, "malformed XML: {e}"),
            Hl7Error::Empty => write!(f, "document contains no HL7 segments"),
            Hl7Error::MissingMsh => write!(f, "document does not start with an MSH segment"),
            Hl7Error::BadMshHeader(detail) => write!(f, "malformed MSH header: {detail}"),
        }
    }
}

impl std::error::Error for Hl7Error {}

impl From<xml::Error> for Hl7Error {
    fn from(error: xml::Error) -> Hl7Error {
        Hl7Error::Xml(error)
    }
}

/// Parse a v2.xml document into an [`er7::Message`], reconstructing its
/// full ER7 value tree — segments, fields, repetitions, components, and
/// subcomponents.
///
/// Prefer this over [`convert`] when the caller wants to query or edit the
/// message (via `er7`'s own API) rather than just its ER7 text.
/// # Errors
///
/// [`Hl7Error`] when the document cannot be read as XML, or when what it
/// contains is not an HL7 message: no segments, or a first segment that is
/// not MSH.
pub fn parse(xml_text: &str) -> Result<er7::Message, Hl7Error> {
    // One message per document (spec §5): reading only the first of several
    // would drop the rest without a word.
    let root = xml::parse_single(xml_text)?;
    if has_escape_element(&root) {
        return Err(Hl7Error::Xml(xml::Error::Malformed(
            "an <escape> element, which this crate cannot convert without losing text,".to_string(),
            escape_offset(xml_text),
        )));
    }
    // Build first: a document that fails for another reason keeps that error.
    let message = reconstruct::reconstruct(&root)?;
    if let Some((element, reason)) = reconstruct::dropped_text(&root) {
        return Err(Hl7Error::Xml(xml::Error::Malformed(
            format!("{reason}, which this crate cannot convert without losing text,"),
            element_offset(xml_text, &root, element),
        )));
    }
    Ok(message)
}

/// The element some v2.xml producers write for a formatting sequence:
/// `line 1<escape V=".br"/>line 2` (spec §5).
const ESCAPE: &str = "escape";

fn has_escape_element(element: &xml::Element) -> bool {
    element.local_name() == ESCAPE || element.children.iter().any(has_escape_element)
}

/// Every start tag in `xml_text`, in document order: where it starts, in bytes,
/// and its name as written. For error messages only.
fn start_tags(xml_text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut rest = xml_text;
    std::iter::from_fn(move || {
        while let Some((_, tail)) = rest.split_once('<') {
            // Markup inside these is text.
            let hidden = [("!--", "-->"), ("![CDATA[", "]]>"), ("?", "?>")]
                .iter()
                .find(|(open, _)| tail.starts_with(open));
            if let Some((_, close)) = hidden {
                rest = tail.split_once(close).map_or("", |(_, after)| after);
                continue;
            }
            rest = tail;
            // An end tag, or a `DOCTYPE`.
            if tail.starts_with(['/', '!']) {
                continue;
            }
            let name = tail
                .split(|c: char| c.is_whitespace() || c == '/' || c == '>')
                .next()
                .unwrap_or_default();
            // The tag starts at the `<`, one byte before `tail`.
            // The split proves both differences exist. As for a missing
            // tag below, use the end of the input if no offset is available.
            let at = xml_text
                .len()
                .checked_sub(tail.len())
                .and_then(|after| after.checked_sub(1))
                .unwrap_or(xml_text.len());
            return Some((at, name));
        }
        None
    })
}

/// Where the first `<escape>` tag starts, in bytes, in a document that has
/// one: for the error message only.
fn escape_offset(xml_text: &str) -> usize {
    start_tags(xml_text)
        .find(|(_, name)| name.rsplit(':').next() == Some(ESCAPE))
        .map_or(xml_text.len(), |(at, _)| at)
}

/// Where `target`, an element of `root`, starts in bytes: the `n`th element in
/// document order opens at the `n`th start tag.
fn element_offset(xml_text: &str, root: &xml::Element, target: &xml::Element) -> usize {
    let mut open = vec![root];
    let mut elements = std::iter::from_fn(|| {
        let element = open.pop()?;
        open.extend(element.children.iter().rev());
        Some(element)
    });
    elements
        .position(|element| std::ptr::eq(element, target))
        .and_then(|n| start_tags(xml_text).nth(n))
        .map_or(xml_text.len(), |(at, _)| at)
}

/// Convert one v2.xml document to ER7 text, with default rendering:
/// carriage-return segment terminators, and no trailing terminator.
/// # Errors
///
/// [`Hl7Error`] when the document cannot be read as XML, or when what it
/// contains is not an HL7 message: no segments, or a first segment that is
/// not MSH.
pub fn convert(xml_text: &str) -> Result<String, Hl7Error> {
    convert_with_options(xml_text, er7::RenderOptions::default())
}

/// Convert one v2.xml document to ER7 text, choosing the segment
/// terminator and whether the last segment gets one too — see
/// [`er7::RenderOptions`].
/// # Errors
///
/// [`Hl7Error`] when the document cannot be read as XML, or when what it
/// contains is not an HL7 message: no segments, or a first segment that is
/// not MSH.
pub fn convert_with_options(
    xml_text: &str,
    options: er7::RenderOptions,
) -> Result<String, Hl7Error> {
    Ok(parse(xml_text)?.to_er7_with(options))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_xml_errors_onto_this_crates_type() {
        assert!(matches!(convert("not xml"), Err(Hl7Error::Xml(_))));
    }

    #[test]
    fn an_escape_element_is_an_error_that_says_where() {
        assert_eq!(escape_offset("<escape/>"), 0);
        assert_eq!(escape_offset("é<escape/>"), 2);
        assert_eq!(escape_offset(""), 0);
        let head = r"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH><NTE>";
        for value in [
            r#"<NTE.3>line1<escape V=".br"/>line2</NTE.3>"#,
            r#"<NTE.3><!-- <escape/> --><![CDATA[<escape/>]]><?p <escape/> ?><escape V=".br"/></NTE.3>"#,
            r#"<NTE.3><v2:escape V="H"></v2:escape></NTE.3>"#,
            r#"<NTE.3><CE.1><CE.2>a<escape V="N"/></CE.2></CE.1></NTE.3>"#,
        ] {
            let document = format!("{head}{value}</NTE></X>");
            let tag = ["<escape V", "<v2:escape V"]
                .iter()
                .find_map(|tag| document.find(tag))
                .unwrap();
            let error = convert(&document).unwrap_err();
            assert!(
                matches!(&error, Hl7Error::Xml(xml::Error::Malformed(_, at)) if *at == tag),
                "{error} {tag}"
            );
        }
        // As text, or with another name, it is not one.
        let kept = format!("{head}<NTE.3><![CDATA[<escape/>]]></NTE.3></NTE></X>");
        assert!(convert(&kept).unwrap().ends_with("NTE|||<escape/>"));
        assert_eq!(escape_offset("<a><!-- <escape/>"), 17);
    }

    #[test]
    fn maps_missing_header_errors() {
        assert!(matches!(
            convert("<X><PID><PID.1>1</PID.1></PID></X>"),
            Err(Hl7Error::MissingMsh)
        ));
        assert!(matches!(convert("<X></X>"), Err(Hl7Error::Empty)));
    }

    #[test]
    fn every_error_has_context_and_xml_conversion_is_preserved() {
        let xml_error = xml::parse("<").unwrap_err();
        for (error, fragment) in [
            (Hl7Error::from(xml_error), "malformed XML"),
            (Hl7Error::Empty, "no HL7 segments"),
            (Hl7Error::MissingMsh, "does not start"),
            (
                Hl7Error::BadMshHeader("bad delimiters".into()),
                "bad delimiters",
            ),
        ] {
            assert!(error.to_string().contains(fragment), "{error}");
        }
    }
}
