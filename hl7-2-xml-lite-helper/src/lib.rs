//! The small, dependency-free XML reader the `hl7-core` crates share.
//!
//! The name says what it is for. Nothing here is HL7®-specific, but the
//! crate is scoped to serve its five callers in this family —
//! `hl7-2-soap`, `hl7-2-from-xml-into-er7`,
//! `hl7-2-from-xsd-into-json-dictionary`, `hl7-core`, and `hl7-3-soap` — and
//! every trade-off below is chosen for the documents those read.
//!
//! It is not a general-purpose parser and does not try to be. It reads the
//! subset that carries meaning in a data document — elements, attributes,
//! text, and nesting — and skips the rest: comments, processing
//! instructions, a `DOCTYPE`, and the XML declaration. There is no
//! validation, no schema, no DTD, no namespace resolution, and no streaming.
//!
//! What it is for: reading a document produced by a system you are talking
//! to, where you know which elements you want and simply need them out. A
//! SOAP envelope, an XML Schema, an HL7 v2.xml message. For anything where
//! the document is untrusted, unbounded, or genuinely unknown, use a real
//! parser.
//!
//! ```
//! let root = hl7_2_xml_lite_helper::parse(
//!     r#"<order id="7"><item qty="2">widget</item></order>"#,
//! )?;
//! assert_eq!(root.attribute("id"), Some("7"));
//! let item = root.child("item").unwrap();
//! assert_eq!(item.attribute("qty"), Some("2"));
//! assert_eq!(item.text, "widget");
//! # Ok::<(), hl7_2_xml_lite_helper::Error>(())
//! ```
//!
//! # Trademarks
//!
//! HL7®, and FHIR® are the registered trademarks of Health Level Seven
//! International and their use of these trademarks does not constitute an
//! endorsement by HL7.
//!
//! # Namespace prefixes are ignored, not resolved
//!
//! Elements and attributes are matched on their **local name**, so
//! `soapenv:Body`, `soap:Body`, `SOAP-ENV:Body` and `Body` are the same
//! element. This is the single most important thing to understand about
//! this crate, and it is a deliberate trade: the prefix is chosen by
//! whoever serialized the document, and code that insists on one prefix
//! rejects valid documents from every other tool. A document that binds the
//! same prefix to two namespaces, or relies on the distinction between two
//! namespaces that happen to use the same local names, will be misread.
//! Reach for a namespace-aware parser there.
//!
//! See `spec/index.md` for the exact rules (source of truth).

// No `unsafe` anywhere in this crate, enforced rather than merely true:
// `forbid` cannot be lifted by an `allow` further down, so this is a
// property a reviewer can rely on without reading the sources. See
// SECURITY.md.
#![forbid(unsafe_code)]
#![warn(missing_docs, clippy::pedantic)]

use std::collections::BTreeMap;
use std::fmt;

/// One element: its name, attributes, text, and children.
///
/// An element has both `text` and `children` because some documents use
/// both, and dropping either would make this reader useless for one of the
/// documents it is meant to read. Whitespace-only text beside children is
/// dropped, because it is indentation rather than content (§3.3).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Element {
    /// The tag as written, prefix included (`soapenv:Body`).
    pub name: String,
    /// Attributes, keyed by name as written, in name order.
    pub attributes: BTreeMap<String, String>,
    /// Text content, entity-decoded.
    pub text: String,
    /// Child elements, in document order.
    pub children: Vec<Element>,
}

impl Element {
    /// The tag without its namespace prefix: `Body` for `soapenv:Body`.
    #[must_use]
    pub fn local_name(&self) -> &str {
        local_name(&self.name)
    }

    /// An attribute's value, by local name, preferring an exact unprefixed
    /// match before falling back to any prefixed attribute with the same local
    /// name.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&str> {
        if let Some(value) = self.attributes.get(name) {
            return Some(value.as_str());
        }
        self.attributes
            .iter()
            .find(|(key, _)| local_name(key) == name)
            .map(|(_, value)| value.as_str())
    }

    /// This element's text, or `None` when it has none.
    ///
    /// The distinction between empty and absent is the same one here; an
    /// element with no text and one with empty text are not distinguishable
    /// in XML without preserving the difference between `<a/>` and `<a></a>`,
    /// which no document this crate is for depends on.
    #[must_use]
    pub fn text_opt(&self) -> Option<&str> {
        Some(self.text.as_str()).filter(|text| !text.is_empty())
    }

    /// The first direct child with this local name.
    #[must_use]
    pub fn child<'a>(&'a self, name: &str) -> Option<&'a Element> {
        self.children
            .iter()
            .find(|child| child.local_name() == name)
    }

    /// Direct children with this local name.
    pub fn children_named<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Element> + 'a {
        self.children
            .iter()
            .filter(move |child| child.local_name() == name)
    }

    /// The first descendant with this local name, this element included, in
    /// document order.
    #[must_use]
    pub fn find<'a>(&'a self, name: &str) -> Option<&'a Element> {
        if self.local_name() == name {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.find(name))
    }

    /// Follow a chain of local names down from here and return the first
    /// non-blank text found at the end of it.
    ///
    /// Every element at each step is followed, not only the first: a
    /// repeating field puts several elements of the same name side by side,
    /// and the value wanted may be under any of them.
    ///
    /// ```
    /// let root = hl7_2_xml_lite_helper::parse(
    ///     "<PID><PID.3><CX.1>a</CX.1></PID.3><PID.3><CX.4>b</CX.4></PID.3></PID>",
    /// )?;
    /// assert_eq!(root.text_at(&["PID.3", "CX.4"]), Some("b"));
    /// # Ok::<(), hl7_2_xml_lite_helper::Error>(())
    /// ```
    #[must_use]
    pub fn text_at<'a>(&'a self, path: &[&str]) -> Option<&'a str> {
        let mut level: Vec<&Element> = vec![self];
        for step in path {
            let mut next: Vec<&Element> = Vec::new();
            for element in level {
                next.extend(
                    element
                        .children
                        .iter()
                        .filter(|child| child.local_name() == *step),
                );
            }
            if next.is_empty() {
                return None;
            }
            level = next;
        }
        level
            .into_iter()
            .map(|element| element.text.trim())
            .find(|text| !text.is_empty())
    }
}

/// The local part of a possibly-prefixed XML name.
#[must_use]
pub fn local_name(name: &str) -> &str {
    match name.split_once(':') {
        Some((_, local)) => local,
        None => name,
    }
}

/// Why a document could not be read.
///
/// No error quotes the document: a sender chooses its element names, so a name
/// can be message text (`<SMITH^JOHN>`). The byte offset says where to look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The document has no root element.
    NoRootElement,
    /// No longer returned, because it carried the element's name.
    #[deprecated(since = "0.2.4", note = "reported as `Malformed` with a byte offset")]
    Unclosed(String),
    /// No longer returned, because it carried the elements' names.
    #[deprecated(since = "0.2.4", note = "reported as `Malformed` with a byte offset")]
    Mismatched {
        /// The name the open tag gave.
        open: String,
        /// The name the close tag gave.
        close: String,
    },
    /// The input is not well-formed XML; carries a reason and a byte offset.
    Malformed(String, usize),
}

impl fmt::Display for Error {
    #[expect(deprecated, reason = "the old variants still have to be written")]
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoRootElement => write!(f, "no root element found"),
            Error::Unclosed(_) => write!(f, "{UNCLOSED}"),
            Error::Mismatched { .. } => write!(f, "{MISMATCHED}"),
            Error::Malformed(reason, at) => write!(f, "{reason} at byte {at}"),
        }
    }
}

impl std::error::Error for Error {}

const UNCLOSED: &str = "an element is never closed";
const MISMATCHED: &str = "a closing tag does not match the open element";

/// Parse a document and return its root element.
///
/// Anything before the root — the XML declaration, comments, a `DOCTYPE` —
/// is skipped, and anything after the root's closing tag is ignored, which
/// is how every reader treats a trailing newline.
///
/// # Errors
///
/// [`Error`] when the document is not well formed: no root element, an
/// element left open, a mismatched closing tag, or anything else, with the
/// byte offset where reading gave up. There is no recovery; see
/// `spec/index.md` §3.6.
pub fn parse(xml: &str) -> Result<Element, Error> {
    let mut cursor = Cursor::new(xml.strip_prefix('\u{feff}').unwrap_or(xml));
    cursor.skip_prolog()?;
    cursor.skip_whitespace();
    if cursor.at_end() {
        return Err(Error::NoRootElement);
    }
    cursor.parse_element()
}

/// Parse input that must hold exactly one document.
///
/// Like [`parse`], but only white space, comments, and processing
/// instructions may follow the root element. Use it where ignoring what
/// follows would lose data, such as two documents joined together.
///
/// # Errors
///
/// Whatever [`parse`] reports, and [`Error::Malformed`] for anything else
/// after the root element, including a second XML declaration.
pub fn parse_single(xml: &str) -> Result<Element, Error> {
    let mut cursor = Cursor::new(xml.strip_prefix('\u{feff}').unwrap_or(xml));
    cursor.skip_prolog()?;
    cursor.skip_whitespace();
    if cursor.at_end() {
        return Err(Error::NoRootElement);
    }
    let root = cursor.parse_element()?;
    cursor.skip_epilog()?;
    Ok(root)
}

/// Escape text for element content or an attribute value.
///
/// All five predefined entities, because a value may be quoted into either
/// position and this crate does not get to choose the reader at the far end.
/// A character XML 1.0 cannot carry at all, such as a form feed, becomes
/// U+FFFD, the replacement character.
#[must_use]
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            // XML 1.0 cannot carry these, not even as `&#...;`.
            '\0'..='\u{8}' | '\u{B}' | '\u{C}' | '\u{E}'..='\u{1F}' | '\u{FFFE}' | '\u{FFFF}' => {
                out.push(char::REPLACEMENT_CHARACTER);
            }
            c => out.push(c),
        }
    }
    out
}

/// How deeply elements may nest before reading gives up.
///
/// Reading keeps its place on the heap, but the tree it returns is walked by
/// recursion when it is dropped, cloned, or compared, and by most callers. So
/// nesting depth is still stack depth: without a limit a small document of
/// nothing but open tags aborts the process with a stack overflow, which a
/// library must never do to its caller. The documents
/// this crate is for nest a dozen levels at the outside — a v2.xml message
/// reaches subcomponents in six, a SOAP envelope in about the same — so
/// this is far above anything real and still far below the stack.
const MAX_DEPTH: usize = 256;

struct Cursor<'a> {
    text: &'a str,
    /// The unread part of `text`, always a suffix of it. Holding the suffix
    /// rather than a byte offset means reading never does offset arithmetic
    /// or slices at an index (RCA-LEN-2): every step is a `strip_prefix`,
    /// `split_once` or `split_at_checked` on what is left.
    rest: &'a str,
}

impl<'a> Cursor<'a> {
    fn new(text: &'a str) -> Cursor<'a> {
        Cursor { text, rest: text }
    }

    /// The byte offset of the unread part, for error messages.
    fn position(&self) -> usize {
        // `rest` is a suffix of `text`, so the difference is the bytes read.
        self.text.len().abs_diff(self.rest.len())
    }

    fn malformed(&self, what: &str) -> Error {
        Error::Malformed(what.into(), self.position())
    }

    fn at_end(&self) -> bool {
        self.rest.is_empty()
    }

    fn starts_with(&self, pattern: &str) -> bool {
        self.rest.starts_with(pattern)
    }

    /// Consume `prefix` if the unread text starts with it.
    fn eat(&mut self, prefix: &str) -> bool {
        match self.rest.strip_prefix(prefix) {
            Some(tail) => {
                self.rest = tail;
                true
            }
            None => false,
        }
    }

    /// Consume and return the unread text before the first character that
    /// matches `stop`, or `None` (consuming nothing) when none does.
    fn take_until(&mut self, stop: impl Fn(char) -> bool) -> Option<&'a str> {
        let index = self.rest.find(stop)?;
        // `find` returns a character boundary, so this split always succeeds.
        let (head, tail) = self.rest.split_at_checked(index)?;
        self.rest = tail;
        Some(head)
    }

    /// Consume up to and including `end`, returning what came before it.
    fn take_through(&mut self, end: &str) -> Result<&'a str, Error> {
        let (head, tail) = self
            .rest
            .split_once(end)
            .ok_or_else(|| self.malformed(&format!("unterminated {end:?}")))?;
        self.rest = tail;
        Ok(head)
    }

    fn skip_whitespace(&mut self) {
        self.rest = self.rest.trim_start();
    }

    fn skip_prolog(&mut self) -> Result<(), Error> {
        loop {
            self.skip_whitespace();
            if self.eat("<?") {
                self.take_through("?>")?;
            } else if self.eat("<!--") {
                self.take_through("-->")?;
            } else if self.eat("<!") {
                self.skip_declaration()?;
            } else {
                return Ok(());
            }
        }
    }

    /// Consume what may legally follow the root element, and nothing else.
    fn skip_epilog(&mut self) -> Result<(), Error> {
        loop {
            self.skip_whitespace();
            if self.at_end() {
                return Ok(());
            }
            if self.eat("<!--") {
                self.take_through("-->")?;
                continue;
            }
            let declaration = self
                .rest
                .strip_prefix("<?xml")
                .is_some_and(|tail| tail.starts_with(|c: char| c.is_whitespace() || c == '?'));
            if !declaration && self.eat("<?") {
                self.take_through("?>")?;
                continue;
            }
            return Err(self.malformed("content after the root element"));
        }
    }

    /// Skip a prolog declaration (`<!DOCTYPE ...>`), respecting quoted strings,
    /// comments, and `[ ... ]` internal subsets so `>` inside an entity literal
    /// or subset declaration cannot terminate the `DOCTYPE` early.
    fn skip_declaration(&mut self) -> Result<(), Error> {
        let mut subset_depth: usize = 0;
        while let Some(ch) = self.rest.chars().next() {
            if self.eat("<!--") {
                self.take_through("-->")?;
                continue;
            }
            // An apostrophe in one is text, not the start of a literal.
            if self.eat("<?") {
                self.take_through("?>")?;
                continue;
            }
            if let Some(quote) = ['"', '\''].into_iter().find(|&q| self.rest.starts_with(q)) {
                self.rest = self.rest.strip_prefix(quote).unwrap_or(self.rest);
                let (_, tail) = self
                    .rest
                    .split_once(quote)
                    .ok_or_else(|| self.malformed("unterminated \">\""))?;
                self.rest = tail;
                continue;
            }
            if self.eat("[") {
                if subset_depth >= MAX_DEPTH {
                    return Err(
                        self.malformed(&format!("declaration nested more than {MAX_DEPTH} deep"))
                    );
                }
                subset_depth = subset_depth.checked_add(1).unwrap_or(MAX_DEPTH);
                continue;
            }
            if self.eat("]") {
                subset_depth = subset_depth
                    .checked_sub(1)
                    .ok_or_else(|| self.malformed("unexpected ']' in declaration"))?;
                continue;
            }
            if subset_depth == 0 && self.eat(">") {
                return Ok(());
            }
            self.rest = self.rest.strip_prefix(ch).unwrap_or("");
        }
        Err(self.malformed("unterminated \">\""))
    }

    /// Read one element and everything in it.
    ///
    /// The open elements are held in a list rather than on the call stack, so
    /// that nesting costs the caller no stack (`spec/index.md` §3.7).
    fn parse_element(&mut self) -> Result<Element, Error> {
        let mut open: Vec<Element> = Vec::new();
        let (mut current, mut closed) = self.parse_start_tag(0)?;
        loop {
            if !closed
                && let Some((child, child_closed)) = self.parse_content(&mut current, open.len())?
            {
                open.push(std::mem::replace(&mut current, child));
                closed = child_closed;
                continue;
            }
            let Some(mut parent) = open.pop() else {
                return Ok(current);
            };
            parent.children.push(current);
            current = parent;
            closed = false;
        }
    }

    /// Read a start tag of an element with `depth` elements open around it.
    /// Returns the element, still empty, and whether the tag closed it.
    fn parse_start_tag(&mut self, depth: usize) -> Result<(Element, bool), Error> {
        if !self.starts_with("<") {
            return Err(self.malformed("expected '<'"));
        }
        if depth >= MAX_DEPTH {
            return Err(self.malformed(&format!("elements nested more than {MAX_DEPTH} deep")));
        }
        self.eat("<");
        let name = self.read_name()?;
        let (attributes, self_closing) = self.read_attributes()?;
        let element = Element {
            name,
            attributes,
            text: String::new(),
            children: Vec::new(),
        };
        Ok((element, self_closing))
    }

    /// An XML name: everything up to whitespace, `/`, or `>`.
    fn read_name(&mut self) -> Result<String, Error> {
        let name = self
            .take_until(|c| c.is_whitespace() || c == '/' || c == '>')
            .ok_or_else(|| self.malformed("unterminated tag"))?;
        if name.is_empty() || name.contains('<') {
            return Err(self.malformed("invalid element name"));
        }
        Ok(name.to_string())
    }

    /// Read `name="value"` pairs up to the tag's close. Returns the
    /// attributes and whether the tag was self-closing.
    fn read_attributes(&mut self) -> Result<(BTreeMap<String, String>, bool), Error> {
        let mut attributes = BTreeMap::new();
        loop {
            self.skip_whitespace();
            if self.eat("/>") {
                return Ok((attributes, true));
            }
            if self.eat(">") {
                return Ok((attributes, false));
            }
            if self.at_end() {
                return Err(self.malformed("unterminated tag"));
            }
            let name = self
                .take_until(|c| c.is_whitespace() || matches!(c, '=' | '<' | '>' | '/'))
                .ok_or_else(|| self.malformed("malformed attribute"))?;
            if name.is_empty() {
                return Err(self.malformed("empty attribute name"));
            }
            let name = name.to_string();
            self.skip_whitespace();
            if !self.eat("=") {
                return Err(self.malformed("attribute without a value"));
            }
            self.skip_whitespace();
            let (quote, quoted) = ['"', '\'']
                .into_iter()
                .find_map(|quote| self.rest.strip_prefix(quote).map(|tail| (quote, tail)))
                .ok_or_else(|| self.malformed("unquoted attribute value"))?;
            self.rest = quoted;
            let (raw, tail) = self
                .rest
                .split_once(quote)
                .ok_or_else(|| self.malformed("unterminated attribute"))?;
            self.rest = tail;
            attributes.insert(name, decode(raw));
        }
    }

    /// Read the content of `element`, which has `depth` elements open around
    /// it, up to its closing tag (`None`) or to its next child's start tag
    /// (the child, and whether that tag closed it).
    fn parse_content(
        &mut self,
        element: &mut Element,
        depth: usize,
    ) -> Result<Option<(Element, bool)>, Error> {
        loop {
            let before = self
                .take_until(|c| c == '<')
                .ok_or_else(|| self.malformed(UNCLOSED))?;
            if !before.is_empty() {
                element.text.push_str(&decode(before));
            }
            if self.eat("</") {
                let close_name = self.read_name()?;
                self.skip_whitespace();
                if !self.eat(">") {
                    return Err(self.malformed("unterminated close tag"));
                }
                if close_name != element.name {
                    return Err(self.malformed(MISMATCHED));
                }
                // Whitespace between child elements is layout, not content.
                if !element.children.is_empty() && element.text.trim().is_empty() {
                    element.text.clear();
                }
                return Ok(None);
            }
            if self.eat("<!--") {
                self.take_through("-->")?;
                continue;
            }
            if self.eat("<?") {
                self.take_through("?>")?;
                continue;
            }
            if self.eat("<![CDATA[") {
                let (data, tail) = self
                    .rest
                    .split_once("]]>")
                    .ok_or_else(|| self.malformed("unterminated CDATA"))?;
                self.rest = tail;
                element.text.push_str(data);
                continue;
            }
            // RCA-EXC-2: `depth` counts open elements, each of which passed
            // the `MAX_DEPTH` check, so it is below `MAX_DEPTH`.
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "RCA-EXC-2: depth is below MAX_DEPTH here, proof above"
            )]
            let child_depth = depth + 1;
            return self.parse_start_tag(child_depth).map(Some);
        }
    }
}

/// Decode the five predefined entities and numeric character references.
/// Anything unrecognized is kept literally rather than rejected.
fn decode(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after_ampersand)) = rest.split_once('&') {
        out.push_str(before);
        let Some((entity, tail)) = after_ampersand
            .find([';', '&'])
            .and_then(|pos| after_ampersand.split_at_checked(pos))
        else {
            out.push('&');
            out.push_str(after_ampersand);
            return out;
        };
        let Some(after) = tail.strip_prefix(';') else {
            // A stray `&` followed later by another `&`: emit the first
            // literally so a subsequent entity like `&lt;` still decodes.
            out.push('&');
            out.push_str(entity);
            rest = tail;
            continue;
        };
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity
                .strip_prefix('#')
                .and_then(|number| match number.strip_prefix(['x', 'X']) {
                    Some(hex) if !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit()) => {
                        u32::from_str_radix(hex, 16).ok()
                    }
                    None if !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()) => {
                        number.parse().ok()
                    }
                    _ => None,
                })
                .and_then(char::from_u32)
                .filter(|&c| is_xml_char(c)),
        };
        if let Some(c) = decoded {
            out.push(c);
        } else {
            out.push('&');
            out.push_str(entity);
            out.push(';');
        }
        rest = after;
    }
    out.push_str(rest);
    out
}

/// XML 1.0 Fifth Edition `Char` production: forbids NUL, other C0 controls
/// outside tab/LF/CR, and `U+FFFE`/`U+FFFF`.
fn is_xml_char(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\r' | '\u{20}'..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..='\u{10FFFF}'
    )
}

#[cfg(test)]
mod parse_single_tests {
    use super::*;

    #[test]
    fn takes_one_document_and_refuses_anything_after_it() {
        for ok in [
            "<a/>",
            "\u{feff}<?xml version=\"1.0\"?><a/>\n<!-- c --> <?app x?>\n",
            "<a/><?xml-stylesheet href=\"s\"?>",
        ] {
            assert_eq!(parse_single(ok).unwrap().name, "a", "{ok}");
        }
        for refused in [
            "<a/><b/>",
            "<a/>text",
            "<a/><?xml version=\"1.0\"?><a/>",
            "<a/><?xml?>",
        ] {
            assert!(
                matches!(parse_single(refused), Err(Error::Malformed(..))),
                "{refused}"
            );
        }
        for unterminated in ["<a/><!--", "<a/><?app"] {
            assert!(parse_single(unterminated).is_err(), "{unterminated}");
        }
        assert_eq!(parse_single("  "), Err(Error::NoRootElement));
        assert!(parse_single("<!--").is_err());
        assert!(parse_single("<a>").is_err());
    }
}

#[cfg(test)]
mod survivor_tests {
    use super::*;

    #[test]
    fn text_where_an_element_belongs_says_what_was_expected() {
        let error = parse("abc").unwrap_err();
        assert!(error.to_string().contains("expected '<'"), "{error}");
    }

    #[test]
    fn a_signed_hexadecimal_reference_is_not_a_character() {
        let root = parse("<a>&#x+41;|&#x41;</a>").unwrap();
        assert_eq!(root.text, "&#x+41;|A");
    }
}
