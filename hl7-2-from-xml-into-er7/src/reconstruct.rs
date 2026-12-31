//! Rebuilding the ER7 value tree from the parsed XML [`Element`] tree.
//!
//! This is the inverse of the sibling `hl7-2-from-er7-into-xml` crate's
//! `src/xml.rs`. That crate names every element after either an HL7® v2.5
//! data type (`<XPN.1>`) or a bare position (`<PID.5.1>`) — but in both
//! cases, the number after the element name's *last* dot is always the
//! 1-based position at that level: field number under a segment, component
//! number under a field, subcomponent number under a component. That is
//! the one fact this module leans on, and it means reconstruction needs no
//! HL7 v2.5 data-type dictionary at all — see `spec/index.md` §3 for the
//! full rule set this implements.
//!
//! Every name this module reads is an element's *local* name: a document
//! that binds `urn:hl7-org:v2xml` to a prefix writes `<ns0:MSH>` and
//! `<ns0:MSH.1>` for the same elements the forward crate writes as `<MSH>`
//! and `<MSH.1>`, and which prefix — if any — a serializer chose says
//! nothing about the message. See `spec/index.md` §2.1.

use crate::Hl7Error;
use crate::escape::encode;
use crate::xml::Element;
use er7::escape::Escape;
use er7::{Component, Field, Message, Repetition, Segment, Separators, Subcomponent};
use std::collections::BTreeMap;

/// Reconstruct a full [`Message`] from a parsed v2.xml document's root
/// element.
///
/// The caller must exclude `<escape>` elements. The tree cannot preserve
/// their position within text, so reconstruction can silently lose the
/// surrounding value. Use [`crate::parse`] or [`crate::convert`] on XML
/// text to reject such elements with a byte offset.
///
/// # Errors
///
/// [`Hl7Error`] when the tree holds no segments, when the first is not MSH,
/// or when the header does not carry the delimiters the rest is written in.
pub fn reconstruct(root: &Element) -> Result<Message, Hl7Error> {
    let mut flat = Vec::new();
    flatten_segments(root, &mut flat);
    let header = flat.first().ok_or(Hl7Error::Empty)?;
    if !is_header_name(header.local_name()) {
        return Err(Hl7Error::MissingMsh);
    }
    let separators = header_separators(header)?;
    for node in &flat {
        let name = node.local_name();
        if name.is_empty()
            || name.contains([
                separators.field,
                separators.component,
                separators.repetition,
                separators.subcomponent,
                '\r',
                '\n',
            ])
        {
            return Err(Hl7Error::BadMshHeader(
                "segment name cannot be empty or contain ER7 delimiters".to_string(),
            ));
        }
    }
    let mut budget = MAX_PADDING;
    let segments = flat
        .into_iter()
        .enumerate()
        .map(|(index, node)| build_segment(node, &separators, index == 0, &mut budget))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Message {
        separators,
        segments,
    })
}

/// Walk `node`'s children, collecting the segment elements in document
/// order and descending into (but not keeping) group elements.
///
/// A child is a group, not a segment, exactly when its local name contains
/// a `.` — real segment IDs never do, while every group element the sibling
/// crate emits is named `{message-structure}.{group}` regardless of how
/// deeply it is nested (`hl7-2-from-er7-into-xml` spec §3.2). This is why
/// reconstruction needs no message-structure grammar either: it flattens
/// every group away, which is exactly what that crate's own `--flat` option
/// produces, and a flat segment sequence is all ER7 needs.
fn flatten_segments<'a>(node: &'a Element, out: &mut Vec<&'a Element>) {
    for kid in &node.children {
        if kid.local_name().contains('.') {
            flatten_segments(kid, out);
        } else {
            out.push(kid);
        }
    }
}

/// The first element found whose text building the message would drop, and why
/// (spec §5). Text of white space alone does not count.
pub(crate) fn dropped_text(root: &Element) -> Option<(&Element, &'static str)> {
    beside_elements(root)
        .map(|element| (element, "text beside child elements"))
        .or_else(|| dropped_in_group(root))
}

/// True when `node`, or anything under it, holds text.
fn holds_text(node: &Element) -> bool {
    !node.text.trim().is_empty() || node.children.iter().any(holds_text)
}

/// The first element, in document order, with both text and child elements.
fn beside_elements(node: &Element) -> Option<&Element> {
    if !node.children.is_empty() && !node.text.trim().is_empty() {
        return Some(node);
    }
    node.children.iter().find_map(beside_elements)
}

/// [`dropped_text`] for the segments and groups under `node`.
fn dropped_in_group(node: &Element) -> Option<(&Element, &'static str)> {
    node.children.iter().find_map(|kid| {
        if kid.children.is_empty() {
            holds_text(kid).then_some((kid, "a segment or group element that holds only text"))
        } else if kid.local_name().contains('.') {
            dropped_in_group(kid)
        } else {
            dropped_in_segment(kid)
        }
    })
}

/// [`dropped_text`] for one segment: a header's delimiter fields hold one value
/// each (§4.1); every other field repetition is read through.
fn dropped_in_segment(segment: &Element) -> Option<(&Element, &'static str)> {
    let header = is_header_name(segment.local_name());
    group_by_index(&segment.children)
        .into_iter()
        .find_map(|(position, (first, rest))| {
            let mut repetitions = std::iter::once(first).chain(rest);
            if header && position <= 2 {
                let name = format!("{}.{position}", segment.local_name());
                let read = segment.children.iter().find(|kid| kid.local_name() == name);
                repetitions
                    .find(|&node| {
                        let is_read = read.is_some_and(|read| std::ptr::eq(read, node));
                        holds_text(node) && (!is_read || !node.children.is_empty())
                    })
                    .map(|node| (node, "a second value for a header delimiter field"))
            } else {
                repetitions.find_map(dropped_in_repetition)
            }
        })
}

/// [`dropped_text`] for one field repetition: its components, and theirs.
fn dropped_in_repetition(repetition: &Element) -> Option<(&Element, &'static str)> {
    dropped_among(&repetition.children, |component| {
        dropped_among(&component.children, |subcomponent| {
            (!subcomponent.children.is_empty() && holds_text(subcomponent))
                .then_some((subcomponent, "a value below the subcomponent level"))
        })
    })
}

/// [`dropped_text`] for the components of a repetition, or the subcomponents of
/// a component: only the first element at a position is read, and `inside`
/// looks within it.
fn dropped_among<'a>(
    kids: &'a [Element],
    inside: impl Fn(&'a Element) -> Option<(&'a Element, &'static str)>,
) -> Option<(&'a Element, &'static str)> {
    group_by_index(kids)
        .into_values()
        .find_map(|(first, rest)| {
            rest.into_iter()
                .find(|&node| holds_text(node))
                .map(|node| (node, "a component or subcomponent that occurs twice"))
                .or_else(|| inside(first))
        })
}

/// True for the three segment names that declare a message's delimiters —
/// mirrors `er7`'s own (private) rule; see that crate's `spec/index.md`
/// §3.2.
fn is_header_name(name: &str) -> bool {
    matches!(name, "MSH" | "FHS" | "BHS")
}

/// Recover the delimiter set from a header segment's own `.1`/`.2` fields
/// by reassembling a synthetic header line and handing it to
/// [`er7::Separators::from_header`] — the same parsing `er7` applies to a
/// real ER7 header, reused rather than duplicated.
fn header_separators(header: &Element) -> Result<Separators, Hl7Error> {
    let name = header.local_name();
    let field_separator = field_text(header, 1)
        .and_then(|text| text.parse::<char>().ok())
        .ok_or_else(|| {
            Hl7Error::BadMshHeader(format!(
                "{name}.1 must contain one field separator character"
            ))
        })?;
    let encoding = field_text(header, 2).unwrap_or("");
    if encoding.contains([field_separator, '\r', '\n']) {
        return Err(Hl7Error::BadMshHeader(format!(
            "{name}.2 contains a field or segment separator"
        )));
    }
    // `Separators::from_header` reads the field separator as the character
    // right after the segment name, then the encoding characters up to the
    // next field separator — so appending the field separator again gives
    // it the terminator it expects, exactly as a real "MSH|^~\&|..." line
    // would.
    let synthetic = format!("{name}{field_separator}{encoding}{field_separator}");
    Separators::from_header(&synthetic).map_err(|e| Hl7Error::BadMshHeader(e.to_string()))
}

/// The decoded text of `segment`'s `.n` child, if present and non-null.
fn field_text(segment: &Element, n: usize) -> Option<&str> {
    let target = format!("{}.{n}", segment.local_name());
    segment
        .children
        .iter()
        .find(|kid| kid.local_name() == target)
        .and_then(leaf_text)
}

fn build_segment(
    node: &Element,
    separators: &Separators,
    is_opening_header: bool,
    budget: &mut usize,
) -> Result<Segment, Hl7Error> {
    let mut fields = build_fields(&node.children, separators, budget)?;
    // A later header the sender wrote as a bare name has no fields to declare.
    if is_header_name(node.local_name()) && (is_opening_header || !fields.is_empty()) {
        let declared = header_fields(node, separators)?;
        for (slot, delimiter) in declared.into_iter().enumerate() {
            match fields.get_mut(slot) {
                Some(field) => *field = delimiter,
                None => fields.push(delimiter),
            }
        }
    }
    Ok(Segment {
        name: node.local_name().to_owned(),
        fields,
    })
}

/// Fields 1 and 2 of a header segment, which declare delimiters and so are
/// stored literally rather than escaped (`er7` spec §3.4).
///
/// The generic field building cannot know that, so its guesses for these two
/// slots are replaced here. `er7` reads every header segment under the
/// *opening* header's delimiters, so a later one must declare the same field
/// separator, and its field 2 must stay one field on one line; anything else
/// would come back as other fields or segments, and is refused.
fn header_fields(header: &Element, separators: &Separators) -> Result<[Field; 2], Hl7Error> {
    let name = header.local_name();
    let field_separator = field_text(header, 1).unwrap_or_default();
    let encoding = field_text(header, 2).unwrap_or_default();
    if field_separator.parse() != Ok(separators.field) {
        return Err(Hl7Error::BadMshHeader(format!(
            "{name}.1 must be the field separator the message opened with"
        )));
    }
    if encoding.contains([separators.field, '\r', '\n']) {
        return Err(Hl7Error::BadMshHeader(format!(
            "{name}.2 contains a field or segment separator"
        )));
    }
    Ok([literal_field(field_separator), literal_field(encoding)])
}

/// A field holding one exact, unescaped string — used only for a header's
/// delimiter fields.
fn literal_field(raw: impl Into<String>) -> Field {
    Field {
        repetitions: vec![Repetition {
            components: vec![Component {
                subcomponents: vec![Subcomponent::new(raw)],
            }],
        }],
    }
}

/// Every non-null field, 1-based, built from a segment element's children:
/// element `{seg}.n` names field `n`, and repeated siblings sharing the
/// same `n` are that field's repetitions, in document order. A field
/// number this segment never mentions is absent (`Field::default()`), not
/// empty — matching how the forward crate omits a field entirely rather
/// than rendering an empty element for it.
fn build_fields(
    kids: &[Element],
    separators: &Separators,
    budget: &mut usize,
) -> Result<Vec<Field>, Hl7Error> {
    let groups = group_by_index(kids);
    pad(groups, budget, |(first, rest), budget| {
        Ok(Field {
            repetitions: std::iter::once(first)
                .chain(rest.iter().copied())
                .map(|node| build_repetition(node, separators, budget))
                .collect::<Result<Vec<_>, _>>()?,
        })
    })
}

/// One field repetition, or one component: a childless element with text
/// is a leaf value, a childless element with none is *empty* (§4.4), and an
/// element with children recurses one level down (components under a
/// repetition, subcomponents under a component).
fn build_repetition(
    node: &Element,
    separators: &Separators,
    budget: &mut usize,
) -> Result<Repetition, Hl7Error> {
    if !node.children.is_empty() {
        let mut repetition = Repetition {
            components: build_components(&node.children, separators, budget)?,
        };
        // Keep the only child's null from becoming a null of its parent.
        if repetition.is_null() {
            reserve_padding(budget, 2, 1)?;
            repetition.components.push(Component::default());
        }
        Ok(repetition)
    } else if let Some(text) = leaf_text(node) {
        Ok(Repetition {
            components: vec![Component {
                subcomponents: vec![Subcomponent::new(to_raw(text, separators))],
            }],
        })
    } else {
        Ok(Repetition::default())
    }
}

/// Every component of one field repetition, 1-based, positioned the same
/// way as [`build_fields`] positions fields — but a component number never
/// repeats within one repetition, so a duplicate keeps only its first
/// occurrence rather than becoming a list.
fn build_components(
    kids: &[Element],
    separators: &Separators,
    budget: &mut usize,
) -> Result<Vec<Component>, Hl7Error> {
    let groups = group_by_index(kids);
    pad(groups, budget, |(first, _), budget| {
        build_component(first, separators, budget)
    })
}

fn build_component(
    node: &Element,
    separators: &Separators,
    budget: &mut usize,
) -> Result<Component, Hl7Error> {
    if !node.children.is_empty() {
        let mut component = Component {
            subcomponents: build_subcomponents(&node.children, separators, budget)?,
        };
        // Keep the only child's null from becoming a null of its parent.
        if component.is_null() {
            reserve_padding(budget, 2, 1)?;
            component.subcomponents.push(Subcomponent::default());
        }
        Ok(component)
    } else if let Some(text) = leaf_text(node) {
        Ok(Component {
            subcomponents: vec![Subcomponent::new(to_raw(text, separators))],
        })
    } else {
        Ok(Component::default())
    }
}

/// Every subcomponent of one component, 1-based, positioned the same way
/// as [`build_components`].
fn build_subcomponents(
    kids: &[Element],
    separators: &Separators,
    budget: &mut usize,
) -> Result<Vec<Subcomponent>, Hl7Error> {
    let groups = group_by_index(kids);
    pad(groups, budget, |(first, _), _| {
        Ok(build_subcomponent(first, separators))
    })
}

/// A subcomponent is always a leaf; an element with children this deep is
/// outside what the forward crate ever emits, and reads as empty rather
/// than inventing a value for it.
fn build_subcomponent(node: &Element, separators: &Separators) -> Subcomponent {
    match leaf_text(node) {
        Some(text) => Subcomponent::new(to_raw(text, separators)),
        None => Subcomponent::default(),
    }
}

/// The text of a leaf, or `None`.
///
/// An element with children has none, however much text sits between them:
/// this crate neither emits nor expects mixed content, and reading a stray
/// character as a value would put it somewhere it does not belong.
/// [`crate::parse`] refuses such text before building (spec §5); building from
/// an element tree discards it.
fn leaf_text(node: &Element) -> Option<&str> {
    if node.children.is_empty() {
        node.text_opt()
    } else {
        None
    }
}

/// The highest position this crate will honour, at any level.
///
/// Reconstruction is dense: position `n` costs `n` slots, because every
/// position below it has to exist for `n` to be the `n`th. A name is just
/// text, so `<PID.100000000>` — a hundred bytes of input — otherwise asks
/// for a hundred million fields, and a larger number asks for more memory
/// than the machine has. Real segments run to tens of fields; this is far
/// above anything HL7 defines and far below anything that hurts. A position
/// past it is treated like a name with no position at all (below).
const MAX_POSITION: usize = 10_000;

/// How many empty slots one message's gaps may cost, across every field,
/// component, and subcomponent list. Only the empty slots count: a slot that
/// holds a value was paid for by the input, so a long message is never
/// refused for its length, while a short one cannot ask for much memory.
const MAX_PADDING: usize = 1_000_000;

/// Take the empty slots of a list of `len`, `occupied` of them with a value,
/// out of `budget`.
fn reserve_padding(budget: &mut usize, len: usize, occupied: usize) -> Result<(), Hl7Error> {
    *budget = len
        .checked_sub(occupied)
        .and_then(|gaps| budget.checked_sub(gaps))
        .ok_or_else(|| {
            Hl7Error::BadMshHeader(format!(
                "the gaps between positions need more than {MAX_PADDING} empty values"
            ))
        })?;
    Ok(())
}

/// Group `kids` by the integer after each name's last `.`, preserving
/// first-appearance order of occurrences within a group. A name with no
/// parseable trailing index — which should not arise from this crate's
/// intended input — is assigned the position right after the highest index
/// seen so far, so malformed input still lands somewhere instead of being
/// dropped (this crate never fails below the header; see `spec/index.md`
/// §5).
fn group_by_index(kids: &[Element]) -> BTreeMap<usize, (&Element, Vec<&Element>)> {
    let mut groups: BTreeMap<usize, (&Element, Vec<&Element>)> = BTreeMap::new();
    let mut next = 1usize;
    for kid in kids {
        let index = trailing_index(kid.local_name())
            .filter(|&i| (1..=MAX_POSITION).contains(&i))
            .unwrap_or(next);
        // RCA-EXC-2: explicit indices are at most MAX_POSITION. Beyond
        // that, only fallback elements advance the position, one per child.
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: bounded by MAX_POSITION plus the slice length, proof above"
        )]
        let after = index + 1;
        next = next.max(after);
        groups
            .entry(index)
            .and_modify(|(_, rest)| rest.push(kid))
            .or_insert_with(|| (kid, Vec::new()));
    }
    groups
}

/// Turn an index -> occurrences map into a dense, 1-based `Vec`, filling
/// any index the map skipped with `T::default()`.
fn pad<'a, T: Default>(
    groups: BTreeMap<usize, (&'a Element, Vec<&'a Element>)>,
    budget: &mut usize,
    mut build: impl FnMut((&'a Element, &[&'a Element]), &mut usize) -> Result<T, Hl7Error>,
) -> Result<Vec<T>, Hl7Error> {
    let len = groups.keys().max().copied().unwrap_or(0);
    reserve_padding(budget, len, groups.len())?;
    let mut by_index: BTreeMap<usize, T> = groups
        .into_iter()
        .map(|(index, (first, rest))| Ok((index, build((first, &rest), budget)?)))
        .collect::<Result<BTreeMap<_, _>, Hl7Error>>()?;
    Ok((1..=len)
        .map(|i| by_index.remove(&i).unwrap_or_default())
        .collect())
}

/// The integer after `name`'s last `.`, e.g. `5` from `"PID.5"` or `1` from
/// `"XPN.1"`.
fn trailing_index(name: &str) -> Option<usize> {
    name.rsplit('.').next()?.parse().ok()
}

/// Handle the format's quotation marks before pairing escape characters.
pub(crate) fn to_raw(text: &str, separators: &Separators) -> String {
    let mut quotes = String::new();
    Escape::Hex("2222").write_er7(&mut quotes, separators);
    if text == quotes || (text == er7::message::NULL && !separators.is_delimiter('"')) {
        // What the forward crate writes for data that is two quotation marks,
        // and for the explicit null (spec §3.3a). `escape` would encode the
        // null as the former. Where a quotation mark is itself a delimiter
        // there is no null, so the text can only be data.
        return text.to_string();
    }
    encode(text, separators, |decoded| {
        decoded.chars().all(is_forbidden_in_xml)
    })
}

/// XML 1.0 §2.2 forbids the C0 controls other than TAB, LF, and CR, and the
/// non-characters U+FFFE and U+FFFF. The forward crate spells these in hex.
fn is_forbidden_in_xml(c: char) -> bool {
    (c < ' ' && !matches!(c, '\t' | '\n' | '\r')) || matches!(c, '\u{fffe}' | '\u{ffff}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml::parse;

    fn reconstruct_er7(xml: &str) -> String {
        reconstruct(&parse(xml).unwrap()).unwrap().to_er7()
    }

    #[test]
    fn an_element_with_no_position_lands_right_after_the_one_before() {
        let xml = "<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\\&amp;</MSH.2></MSH>\
                   <PID><PID.2>a</PID.2><junk>b</junk><PID.5>c</PID.5></PID></X>";
        assert!(
            reconstruct_er7(xml).ends_with("PID||a|b||c"),
            "{}",
            reconstruct_er7(xml)
        );
    }

    #[test]
    fn rebuilds_the_header_delimiters_literally() {
        let xml = r#"<ORM_O01><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2><MSH.10>1</MSH.10></MSH></ORM_O01>"#;
        let message = reconstruct(&parse(xml).unwrap()).unwrap();
        assert_eq!(message.query("MSH-1").unwrap().as_deref(), Some("|"));
        assert_eq!(message.query("MSH-2").unwrap().as_deref(), Some(r"^~\&"));
        assert_eq!(message.query("MSH-10").unwrap().as_deref(), Some("1"));
        assert!(message.to_er7().starts_with(r"MSH|^~\&|"));
    }

    #[test]
    fn pads_missing_field_and_component_positions() {
        let xml = r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH>
            <PID><PID.5><XPN.2>FOUAZ</XPN.2></PID.5></PID></X>"#;
        let message = reconstruct(&parse(xml).unwrap()).unwrap();
        assert_eq!(message.query("PID-5").unwrap().as_deref(), Some("^FOUAZ"));
        assert_eq!(message.query("PID-5.1").unwrap().as_deref(), Some(""));
        assert_eq!(message.query("PID-5.2").unwrap().as_deref(), Some("FOUAZ"));
    }

    #[test]
    fn an_empty_element_is_empty_and_the_literal_quotes_are_the_null() {
        // The XML Encoding Rules: an empty element "is treated as not
        // existing", while `""` says the sender deleted the value. Reading
        // the first as the second turns a padded document into a message
        // full of deletion markers, so they must stay apart.
        let head = r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH>"#;
        let empty = format!("{head}<PID><PID.2/><PID.3></PID.3></PID></X>");
        let message = reconstruct(&parse(&empty).unwrap()).unwrap();
        let pid = message.segment("PID").unwrap();
        assert!(pid.field(2).unwrap().is_empty());
        assert!(!pid.field(2).unwrap().is_null());
        assert!(pid.field(3).unwrap().is_empty());
        // Both positions render as empty fields — separators with nothing
        // in them, which is what an ER7 sender writes for "not sent".
        assert_eq!(reconstruct_er7(&empty), "MSH|^~\\&\rPID|||");

        let null = format!(r#"{head}<PID><PID.2>""</PID.2></PID></X>"#);
        let message = reconstruct(&parse(&null).unwrap()).unwrap();
        assert!(message.segment("PID").unwrap().field(2).unwrap().is_null());
        assert!(reconstruct_er7(&null).contains("PID||\"\""));
    }

    #[test]
    fn an_empty_element_below_a_field_is_empty_too() {
        // Schema-shaped documents pad a value out to every component its
        // type declares; those are empty, not null.
        let xml = r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH>
            <PID><PID.3><CX.1>7</CX.1><CX.2/><CX.4><HD.1/><HD.2/></CX.4></PID.3></PID></X>"#;
        // The padding survives as empty components and subcomponents —
        // structure with no values in it, never the null `""`.
        let er7 = reconstruct_er7(xml);
        assert!(er7.ends_with("PID|||7^^^&"), "got {er7:?}");
        assert!(
            !er7.contains('"'),
            "padding must not become a null: {er7:?}"
        );
    }

    #[test]
    fn re_escapes_decoded_delimiters_and_keeps_other_sequences_literal() {
        let xml = r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH>
            <NTE><NTE.3>A&amp;B | C^D\.br\next</NTE.3></NTE></X>"#;
        let er7 = reconstruct_er7(xml);
        assert!(
            er7.ends_with(r"NTE|||A\T\B \F\ C\S\D\.br\next"),
            "got {er7:?}"
        );
    }

    #[test]
    fn re_escapes_a_bare_escape_character() {
        // `\E\` decodes to a lone `\` on the way in, and a lone `\` is an
        // unterminated escape sequence: writing it back raw produced ER7
        // whose next reader would swallow the rest of the value.
        let xml = r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH>
            <NTE><NTE.3>a\b</NTE.3></NTE></X>"#;
        assert!(reconstruct_er7(xml).ends_with(r"NTE|||a\E\b"));
    }

    #[test]
    fn an_absurd_position_does_not_allocate_the_world() {
        // A hundred bytes of input asked for a hundred million fields
        // before MAX_POSITION capped it; a larger number asked for more
        // memory than the machine has.
        let xml = r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH>
            <PID><PID.100000000>x</PID.100000000></PID></X>"#;
        let er7 = reconstruct_er7(xml);
        assert!(er7.len() < 1000, "output ballooned to {} bytes", er7.len());
        // The value still lands somewhere rather than being dropped.
        assert!(er7.contains('x'), "got {er7:?}");
    }

    #[test]
    fn flattens_group_elements() {
        let xml = r#"<ORM_O01><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH>
            <ORM_O01.PATIENT><PID><PID.1>1</PID.1></PID></ORM_O01.PATIENT></ORM_O01>"#;
        let message = reconstruct(&parse(xml).unwrap()).unwrap();
        assert_eq!(message.segments.len(), 2);
        assert_eq!(message.segments[1].name, "PID");
    }

    #[test]
    fn reads_prefixed_element_names_the_same_as_unprefixed_ones() {
        // The same document a serializer that binds the v2.xml namespace to
        // a prefix, rather than making it the default, would write.
        let xml = r#"<ns0:ORM_O01 xmlns:ns0="urn:hl7-org:v2xml">
            <ns0:MSH><ns0:MSH.1>|</ns0:MSH.1><ns0:MSH.2>^~\&amp;</ns0:MSH.2><ns0:MSH.10>1</ns0:MSH.10></ns0:MSH>
            <ns0:ORM_O01.PATIENT><ns0:PID><ns0:PID.5>
                <ns0:XPN.1><ns0:FN.1>TEST</ns0:FN.1></ns0:XPN.1><ns0:XPN.2>FOUAZ</ns0:XPN.2>
            </ns0:PID.5></ns0:PID></ns0:ORM_O01.PATIENT></ns0:ORM_O01>"#;
        let message = reconstruct(&parse(xml).unwrap()).unwrap();
        // The header is recognized, and the prefix is not part of a segment ID.
        assert_eq!(message.segments[0].name, "MSH");
        // The group element is still seen as a group, and flattened away.
        assert_eq!(message.segments.len(), 2);
        assert_eq!(message.segments[1].name, "PID");
        // Positions still come from the local name's trailing index, at
        // every level.
        assert_eq!(message.query("MSH-10").unwrap().as_deref(), Some("1"));
        assert_eq!(message.query("PID-5.1.1").unwrap().as_deref(), Some("TEST"));
        assert_eq!(message.query("PID-5.2").unwrap().as_deref(), Some("FOUAZ"));
        assert!(message.to_er7().starts_with(r"MSH|^~\&|"));
    }

    #[test]
    fn rejects_a_document_with_no_msh() {
        let root = parse("<X><PID><PID.1>1</PID.1></PID></X>").unwrap();
        assert!(matches!(reconstruct(&root), Err(Hl7Error::MissingMsh)));
    }

    #[test]
    fn malformed_or_short_headers_report_or_use_er7_defaults() {
        let missing_separator = parse("<X><MSH><MSH.2>^~\\&amp;</MSH.2></MSH></X>").unwrap();
        assert!(matches!(
            reconstruct(&missing_separator),
            Err(Hl7Error::BadMshHeader(detail)) if detail.contains("MSH.1")
        ));

        let short = parse("<X><MSH><MSH.1>|</MSH.1></MSH></X>").unwrap();
        let message = reconstruct(&short).unwrap();
        assert_eq!(message.segments[0].fields.len(), 2);
    }

    #[test]
    fn nesting_below_subcomponents_degrades_to_empty() {
        let xml = r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH>
            <ZED><ZED.1><ZED.1.1><ZED.1.1.1><TOO.DEEP>x</TOO.DEEP></ZED.1.1.1></ZED.1.1></ZED.1></ZED></X>"#;
        let message = reconstruct(&parse(xml).unwrap()).unwrap();
        assert_eq!(message.query("ZED-1.1.1").unwrap().as_deref(), Some(""));
    }

    #[test]
    fn rejects_delimiter_injection_in_values_segment_names_and_later_headers() {
        let injected = concat!(
            r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH>"#,
            r#"<NTE><NTE.3>\x&#13;OBX|1|NM|FAKE||999\</NTE.3></NTE>"#,
            r#"<OBX><OBX.5>\H\ok\N\ \.br|bad\</OBX.5></OBX></X>"#,
        );
        let er7 = reconstruct_er7(injected);
        assert_eq!(er7::parse(&er7).unwrap().segments.len(), 3, "{er7:?}");
        assert!(er7.contains(r"\H\ok\N\"), "{er7:?}");

        let bad_seg = r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH><PID|1/></X>"#;
        assert!(matches!(
            reconstruct(&parse(bad_seg).unwrap()),
            Err(Hl7Error::BadMshHeader(_))
        ));

        let second_header = concat!(
            r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH>"#,
            r#"<BHS><BHS.1>|</BHS.1><BHS.2>&#13;OBX|1|NM|FAKE||999</BHS.2></BHS></X>"#,
        );
        assert!(matches!(
            reconstruct(&parse(second_header).unwrap()),
            Err(Hl7Error::BadMshHeader(detail)) if detail.contains("BHS.2")
        ));
    }

    #[test]
    fn every_header_segment_keeps_its_delimiters_literally() {
        let with = |later: &str| {
            let xml = format!(
                "<X><FHS><FHS.1>|</FHS.1><FHS.2>^~\\&amp;</FHS.2></FHS>{later}<PID><PID.1>1</PID.1></PID></X>"
            );
            reconstruct(&parse(&xml).unwrap()).map(|message| {
                assert!(message.validate().is_ok(), "{later}");
                message.to_er7()
            })
        };
        for (later, expected) in [
            (
                r"<BHS><BHS.1>|</BHS.1><BHS.2>^~\&amp;</BHS.2><BHS.3>LAB</BHS.3></BHS>",
                r"BHS|^~\&|LAB",
            ),
            // Read under the opening header's delimiters, so just text here.
            ("<MSH><MSH.1>|</MSH.1><MSH.2>$%*#</MSH.2></MSH>", "MSH|$%*#"),
            ("<BHS><BHS.1>|</BHS.1></BHS>", "BHS|"),
            ("<BHS/>", "BHS"),
        ] {
            let er7 = with(later).unwrap();
            assert_eq!(er7, format!("FHS|^~\\&\r{expected}\rPID|1"));
            assert_eq!(er7::parse(&er7).unwrap().to_er7(), er7);
        }
        for refused in [
            r"<BHS><BHS.1>#</BHS.1><BHS.2>^~\&amp;</BHS.2></BHS>",
            "<BHS><BHS.3>LAB</BHS.3></BHS>",
            "<BHS><BHS.1>|</BHS.1><BHS.2>^~|</BHS.2></BHS>",
        ] {
            assert!(
                matches!(with(refused), Err(Hl7Error::BadMshHeader(_))),
                "{refused}"
            );
        }
    }

    #[test]
    fn hex_and_quote_markers_follow_the_source_format() {
        let separators = Separators::default();
        assert_eq!(to_raw(r"\X01\", &separators), r"\X01\");
        assert_eq!(to_raw(r"\X0141\", &separators), r"\E\X0141\E\");
        assert_eq!(to_raw(r"\X2222\", &separators), r"\X2222\");
        assert_eq!(to_raw("\"\"", &separators), "\"\"");
    }

    #[test]
    fn a_null_is_not_written_where_a_quotation_mark_is_a_delimiter() {
        let truncated = "<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\\&amp;\"</MSH.2></MSH>\
                         <PID><PID.1>\"\"</PID.1></PID></X>";
        assert_eq!(reconstruct_er7(truncated), "MSH|^~\\&\"\rPID|\\X2222\\");
        let xml = "<X><MSH><MSH.1>|</MSH.1><MSH.2>\"~\\&amp;</MSH.2></MSH>\
                   <PID><PID.1>\"\"</PID.1></PID></X>";
        assert_eq!(reconstruct_er7(xml), "MSH|\"~\\&\rPID|\\S\\\\S\\");
    }

    #[test]
    fn a_long_message_is_not_refused_for_its_length() {
        // 1,002,000 values, more than the padding limit, with two gaps each.
        let segments =
            "<OBX><OBX.1>1</OBX.1><OBX.2>NM</OBX.2><OBX.5>7</OBX.5></OBX>".repeat(334_000);
        let xml = format!(r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH>{segments}</X>"#);
        let message = reconstruct(&parse(&xml).unwrap()).unwrap();
        assert_eq!(message.segments.len(), 334_001);
    }

    #[test]
    fn the_padding_limit_blocks_sparse_amplification() {
        let segs = "<PID><PID.10000>x</PID.10000></PID>".repeat(101);
        let xml = format!(r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH>{segs}</X>"#);
        let err = reconstruct(&parse(&xml).unwrap()).unwrap_err();
        assert!(matches!(err, Hl7Error::BadMshHeader(_)), "{err:?}");

        let reps = "<PID.5><XPN.10000>x</XPN.10000></PID.5>".repeat(101);
        let nested = format!(
            r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH><PID>{reps}</PID></X>"#
        );
        let err = reconstruct(&parse(&nested).unwrap()).unwrap_err();
        assert!(matches!(err, Hl7Error::BadMshHeader(_)), "{err:?}");

        let sub_reps = "<PID.5><XPN.1><FN.10000>x</FN.10000></XPN.1></PID.5>".repeat(101);
        let sub_nested = format!(
            r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH><PID>{sub_reps}</PID></X>"#
        );
        let err = reconstruct(&parse(&sub_nested).unwrap()).unwrap_err();
        assert!(matches!(err, Hl7Error::BadMshHeader(_)), "{err:?}");

        let dup_sep = r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^^\&amp;</MSH.2></MSH></X>"#;
        let err = reconstruct(&parse(dup_sep).unwrap()).unwrap_err();
        assert!(matches!(err, Hl7Error::BadMshHeader(_)), "{err:?}");
    }
}
