//! Rebuilding the ER7 value tree from the parsed JSON [`Value`] tree.
//!
//! This is the inverse of the sibling `hl7-2-from-er7-into-json` crate's
//! `src/json.rs`. That crate names every key after either an HL7® v2.5 data
//! type (`"XPN.1"`) or a bare position (`"PID.5.1"`) — but in both cases,
//! the number after the key's *last* dot is always the 1-based position at
//! that level: field number under a segment, component number under a
//! field, subcomponent number under a component. That is the one fact this
//! module leans on, and it means reconstruction needs no HL7 v2.5
//! data-type dictionary at all — see `spec/index.md` §3 for the full rule
//! set this implements.
//!
//! The one shape JSON adds beyond XML: a key that occurred more than once
//! in the source message is a JSON array here rather than a repeated
//! sibling element (the forward crate's own spec §4.3), so every level
//! below reads "one or more occurrences of this key" through the private
//! `occurrences` helper instead of grouping same-named XML siblings.

use crate::Hl7Error;
use crate::escape::encode;
use crate::json::Value;
use er7::escape::Escape;
use er7::message::NULL;
use er7::{Component, Field, Message, Repetition, Segment, Separators, Subcomponent};
use std::collections::BTreeMap;

/// Reconstruct a full [`Message`] from a parsed JSON document: a
/// single-key object whose value holds the message's top-level segments
/// and groups (the forward crate's spec §4.7).
/// # Errors
///
/// [`Hl7Error`] when the document holds no segments, when the first is not
/// MSH, or when the header does not carry the delimiters the rest is
/// written in. A value where it has no place, such as a list where one value
/// belongs or a plain value where a segment belongs, returns
/// [`Hl7Error::MisplacedValue`]. Use [`crate::parse`] for a byte offset.
pub fn reconstruct(document: &Value) -> Result<Message, Hl7Error> {
    reconstruct_with(document, |_| Hl7Error::MisplacedValue)
}

/// Check the same flattened segments we build. Only the text caller has
/// the original source to locate a misplaced value.
pub(crate) fn reconstruct_with(
    document: &Value,
    misplaced_error: impl FnOnce(&Value) -> Hl7Error,
) -> Result<Message, Hl7Error> {
    let Value::Object(root_entries) = document else {
        return Err(Hl7Error::Empty);
    };
    let [(_, body)] = root_entries.as_slice() else {
        return Err(Hl7Error::Empty);
    };
    let Value::Object(body_entries) = body else {
        return Err(Hl7Error::Empty);
    };
    let mut flat = Vec::new();
    if let Err(value) = flatten_segments(body_entries, &mut flat) {
        return Err(misplaced_error(value));
    }
    let (header_name, header_value) = flat.first().ok_or(Hl7Error::Empty)?;
    if !is_header_name(header_name) {
        return Err(Hl7Error::MissingMsh);
    }
    let separators = header_separators(header_name, header_value)?;
    for &(name, segment) in &flat {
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
        if let Some(value) = misplaced_in_segment(segment) {
            return Err(misplaced_error(value));
        }
    }
    let mut budget = MAX_PADDING;
    let segments = flat
        .into_iter()
        .enumerate()
        .map(|(index, (name, value))| {
            build_segment(name, value, &separators, index == 0, &mut budget)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Message {
        separators,
        segments,
    })
}

/// Every occurrence a key's value represents: the items of a JSON array, or
/// the value itself as the sole occurrence (the forward crate's own spec
/// §4.3 — a key that occurred exactly once is never wrapped in a
/// one-element array).
fn occurrences(value: &Value) -> &[Value] {
    match value {
        Value::Array(items) => items,
        other => std::slice::from_ref(other),
    }
}

/// The first value standing where it has no place, if any: a segment or
/// group that is not an object (spec §3.1), a list inside a field's list of
/// repetitions, a list of several values at a component or subcomponent, or
/// an object below a subcomponent. Building would leave it out, write the
/// explicit null for it, or keep only its first value (spec §3.3). A null or
/// an empty list or object holds nothing to lose.
#[must_use]
pub fn misplaced(document: &Value) -> Option<&Value> {
    let mut flat = Vec::new();
    for (_, body) in entries(document) {
        if let Err(value) = flatten_segments(entries(body), &mut flat) {
            return Some(value);
        }
    }
    flat.into_iter()
        .find_map(|(_, segment)| misplaced_in_segment(segment))
}

fn misplaced_in_segment(segment: &Value) -> Option<&Value> {
    entries(segment)
        .iter()
        .flat_map(|(_, field)| occurrences(field))
        .find_map(|repetition| match repetition {
            Value::Object(components) => components
                .iter()
                .find_map(|(_, component)| misplaced_component(component)),
            leaf => misplaced_leaf(leaf),
        })
}

/// The members of an object; nothing for any other value.
fn entries(value: &Value) -> &[(String, Value)] {
    match value {
        Value::Object(entries) => entries,
        _ => &[],
    }
}

fn misplaced_component(value: &Value) -> Option<&Value> {
    match value {
        Value::Array(items) if items.len() > 1 => Some(value),
        _ => match first_occurrence(value) {
            Value::Object(subcomponents) => subcomponents.iter().find_map(|(_, sub)| match sub {
                Value::Array(items) if items.len() > 1 => Some(sub),
                _ => misplaced_leaf(first_occurrence(sub)),
            }),
            leaf => misplaced_leaf(leaf),
        },
    }
}

fn misplaced_leaf(value: &Value) -> Option<&Value> {
    match value {
        Value::Array(items) if !items.is_empty() => Some(value),
        Value::Object(entries) if !entries.is_empty() => Some(value),
        _ => None,
    }
}

/// Walk `entries`, collecting the segment occurrences in document order and
/// descending into (but not keeping) group entries.
///
/// An entry is a group, not a segment, exactly when its key contains a
/// `.` — real segment IDs never do, while every group key the sibling
/// crate emits is `{message-structure}.{group}` regardless of how deeply it
/// is nested (`hl7-2-from-er7-into-json` spec §4.7). This is why
/// reconstruction needs no message-structure grammar either: it flattens
/// every group away, which is exactly what that crate's own `--flat`
/// option produces.
///
/// # Errors
///
/// The first segment or group occurrence that is neither an object nor empty
/// (spec §3.1).
fn flatten_segments<'a>(
    entries: &'a [(String, Value)],
    out: &mut Vec<(&'a str, &'a Value)>,
) -> Result<(), &'a Value> {
    for (key, value) in entries {
        let group = key.contains('.');
        // An empty array under a segment key is the forward crate's segment
        // with no fields: one occurrence, not none.
        let found = match value {
            Value::Array(items) if items.is_empty() && !group => std::slice::from_ref(value),
            other => occurrences(other),
        };
        for occurrence in found {
            let holds_nothing = match occurrence {
                Value::Null => true,
                Value::Array(items) => items.is_empty(),
                _ => false,
            };
            match occurrence {
                Value::Object(kids) if group => flatten_segments(kids, out)?,
                _ if group && holds_nothing => {}
                Value::Object(_) => out.push((key, occurrence)),
                _ if holds_nothing => out.push((key, occurrence)),
                _ => return Err(occurrence),
            }
        }
    }
    Ok(())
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
fn header_separators(name: &str, segment: &Value) -> Result<Separators, Hl7Error> {
    let field_separator = field_text(name, segment, 1)
        .and_then(|text| text.parse::<char>().ok())
        .ok_or_else(|| {
            Hl7Error::BadMshHeader(format!(
                "{name}.1 must contain one field separator character"
            ))
        })?;
    let encoding = field_text(name, segment, 2).unwrap_or_default();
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

/// The decoded text of `segment`'s `.n` field, if present, a plain string,
/// and non-null.
fn field_text<'a>(name: &str, segment: &'a Value, n: usize) -> Option<&'a str> {
    let Value::Object(entries) = segment else {
        return None;
    };
    let target = format!("{name}.{n}");
    let value = entries.iter().find(|(k, _)| *k == target).map(|(_, v)| v)?;
    match value {
        Value::String(s) => Some(s),
        _ => None,
    }
}

fn build_segment(
    name: &str,
    value: &Value,
    separators: &Separators,
    is_opening_header: bool,
    budget: &mut usize,
) -> Result<Segment, Hl7Error> {
    let entries: &[(String, Value)] = match value {
        Value::Object(entries) => entries,
        _ => &[],
    };
    let mut fields = build_fields(entries, separators, budget)?;
    // A later header the sender wrote as a bare name has no fields to declare.
    if is_header_name(name) && (is_opening_header || !fields.is_empty()) {
        let declared = header_fields(name, value, separators)?;
        for (slot, delimiter) in declared.into_iter().enumerate() {
            match fields.get_mut(slot) {
                Some(field) => *field = delimiter,
                None => fields.push(delimiter),
            }
        }
    }
    Ok(Segment {
        name: name.to_string(),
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
fn header_fields(
    name: &str,
    segment: &Value,
    separators: &Separators,
) -> Result<[Field; 2], Hl7Error> {
    let field_separator = field_text(name, segment, 1).unwrap_or_default();
    let encoding = field_text(name, segment, 2).unwrap_or_default();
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

/// Every non-null field, 1-based, built from a segment object's entries:
/// key `{seg}.n` names field `n`, and its occurrences (`occurrences`, above)
/// are that field's repetitions, in order. A field number this segment
/// never mentions is absent (`Field::default()`), not empty — matching how
/// the forward crate omits a key entirely rather than emitting `null` for
/// an absent field.
fn build_fields(
    entries: &[(String, Value)],
    separators: &Separators,
    budget: &mut usize,
) -> Result<Vec<Field>, Hl7Error> {
    let indexed = index_entries(entries);
    pad_fields(&indexed, separators, budget)
}

/// The highest position this crate will honour, at any level.
///
/// Reconstruction is dense: position `n` costs `n` slots, because every
/// position below it has to exist for `n` to be the `n`th. A name is just
/// text, so `"PID.100000000"` — a hundred bytes of input — otherwise asks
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

fn pad_fields(
    indexed: &BTreeMap<usize, &Value>,
    separators: &Separators,
    budget: &mut usize,
) -> Result<Vec<Field>, Hl7Error> {
    let len = indexed.keys().max().copied().unwrap_or(0);
    reserve_padding(budget, len, indexed.len())?;
    (1..=len)
        .map(|n| match indexed.get(&n) {
            Some(value) => Ok(Field {
                repetitions: occurrences(value)
                    .iter()
                    .map(|occ| build_repetition(occ, separators, budget))
                    .collect::<Result<Vec<_>, _>>()?,
            }),
            None => Ok(Field::default()),
        })
        .collect()
}

/// Map each entry's key to the position encoded in its trailing `.N`,
/// keeping only the first entry for a given position — a duplicate key at
/// the same nominal position is malformed input the forward crate never
/// produces, and this crate degrades gracefully rather than failing on it
/// (`spec/index.md` §5).
fn index_entries(entries: &[(String, Value)]) -> BTreeMap<usize, &Value> {
    let mut map = BTreeMap::new();
    let mut next = 1usize;
    for (key, value) in entries {
        let index = trailing_index(key)
            .filter(|&i| (1..=MAX_POSITION).contains(&i))
            .unwrap_or(next);
        // RCA-EXC-2: explicit indices are at most MAX_POSITION. Beyond
        // that, only fallback entries advance the position, one per entry.
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: bounded by MAX_POSITION plus the slice length, proof above"
        )]
        let after = index + 1;
        next = next.max(after);
        map.entry(index).or_insert(value);
    }
    map
}

/// One field repetition, or one component: an object recurses one level
/// down (components under a repetition, subcomponents under a component),
/// a string is a leaf value, and `null` is the explicit HL7 null.
fn build_repetition(
    value: &Value,
    separators: &Separators,
    budget: &mut usize,
) -> Result<Repetition, Hl7Error> {
    match value {
        Value::Object(entries) => {
            let mut repetition = Repetition {
                components: build_components(entries, separators, budget)?,
            };
            // Keep the only child's null from becoming a null of its parent.
            if repetition.is_null() {
                reserve_padding(budget, 2, 1)?;
                repetition.components.push(Component::default());
            }
            Ok(repetition)
        }
        Value::Null => Ok(Repetition {
            components: vec![null_component(separators)],
        }),
        other => Ok(Repetition {
            components: vec![Component {
                subcomponents: vec![leaf_subcomponent(other, separators)],
            }],
        }),
    }
}

/// Every component of one field repetition, 1-based, positioned the same
/// way as [`build_fields`] positions fields — but a component number never
/// repeats within one repetition, so an array here (which should not arise
/// from this crate's intended input) is read as its first item; one with
/// more is refused by [`misplaced`].
fn build_components(
    entries: &[(String, Value)],
    separators: &Separators,
    budget: &mut usize,
) -> Result<Vec<Component>, Hl7Error> {
    let indexed = index_entries(entries);
    let len = indexed.keys().max().copied().unwrap_or(0);
    reserve_padding(budget, len, indexed.len())?;
    (1..=len)
        .map(|n| match indexed.get(&n) {
            Some(value) => build_component(first_occurrence(value), separators, budget),
            None => Ok(Component::default()),
        })
        .collect()
}

fn build_component(
    value: &Value,
    separators: &Separators,
    budget: &mut usize,
) -> Result<Component, Hl7Error> {
    match value {
        Value::Object(entries) => {
            let mut component = Component {
                subcomponents: build_subcomponents(entries, separators, budget)?,
            };
            // Keep the only child's null from becoming a null of its parent.
            if component.is_null() {
                reserve_padding(budget, 2, 1)?;
                component.subcomponents.push(Subcomponent::default());
            }
            Ok(component)
        }
        Value::Null => Ok(null_component(separators)),
        other => Ok(Component {
            subcomponents: vec![leaf_subcomponent(other, separators)],
        }),
    }
}

/// Every subcomponent of one component, 1-based, positioned the same way
/// as [`build_components`].
fn build_subcomponents(
    entries: &[(String, Value)],
    separators: &Separators,
    budget: &mut usize,
) -> Result<Vec<Subcomponent>, Hl7Error> {
    let indexed = index_entries(entries);
    let len = indexed.keys().max().copied().unwrap_or(0);
    reserve_padding(budget, len, indexed.len())?;
    Ok((1..=len)
        .map(|n| match indexed.get(&n) {
            Some(value) => build_subcomponent(first_occurrence(value), separators),
            None => Subcomponent::default(),
        })
        .collect())
}

/// A subcomponent is always a leaf; an object this deep is outside what the
/// forward crate ever emits. An empty one reads as the explicit null; one
/// that holds anything is refused by [`misplaced`].
fn build_subcomponent(value: &Value, separators: &Separators) -> Subcomponent {
    match value {
        Value::Object(_) | Value::Null => null(separators),
        other => leaf_subcomponent(other, separators),
    }
}

fn first_occurrence(value: &Value) -> &Value {
    match value {
        // An empty array here is malformed input this crate never produces
        // itself; falling back to the array value (which `build_component`
        // /`build_subcomponent` then read as the explicit null, via their
        // catch-all arm) keeps this infallible rather than panicking.
        Value::Array(items) => items.first().unwrap_or(value),
        other => other,
    }
}

fn null_component(separators: &Separators) -> Component {
    Component {
        subcomponents: vec![null(separators)],
    }
}

/// The explicit null, or an empty value where a quotation mark is itself a
/// delimiter: ER7 has no null there, and writing one would add fields.
fn null(separators: &Separators) -> Subcomponent {
    if separators.is_delimiter('"') {
        Subcomponent::default()
    } else {
        Subcomponent::new(NULL)
    }
}

/// A leaf subcomponent from a scalar JSON value: a string is re-escaped
/// (§`to_raw`); a number or boolean — never emitted by the forward crate,
/// but tolerated in hand-edited input — is written from its literal source
/// text.
fn leaf_subcomponent(value: &Value, separators: &Separators) -> Subcomponent {
    match value {
        Value::String(s) => Subcomponent::new(to_raw(s, separators)),
        Value::Number(raw) => Subcomponent::new(to_raw(raw, separators)),
        Value::Bool(b) => Subcomponent::new(if *b { "1" } else { "0" }),
        Value::Object(_) | Value::Array(_) | Value::Null => null(separators),
    }
}

/// The integer after `key`'s last `.`, e.g. `5` from `"PID.5"` or `1` from
/// `"XPN.1"`.
fn trailing_index(key: &str) -> Option<usize> {
    key.rsplit('.').next()?.parse().ok()
}

/// Handle the format's quotation marks before pairing escape characters.
pub(crate) fn to_raw(text: &str, separators: &Separators) -> String {
    if text == NULL {
        let mut out = String::new();
        // Two quotation marks in a JSON string are data. Written literally
        // as an ER7 leaf, they would instruct the reader to clear the value.
        Escape::Hex("2222").write_er7(&mut out, separators);
        return out;
    }
    encode(text, separators, |_| false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::parse_document;

    fn reconstruct_er7(json: &str) -> String {
        reconstruct(&parse_document(json).unwrap())
            .unwrap()
            .to_er7()
    }

    #[test]
    fn a_key_with_no_position_lands_right_after_the_one_before() {
        // `junk` names no position, so it takes the slot after PID.2.
        let json = r#"{"X": {"MSH": {"MSH.1": "|", "MSH.2": "^~\\&"},
            "PID": {"PID.2": "a", "junk": "b", "PID.5": "c"}}}"#;
        assert!(
            reconstruct_er7(json).ends_with("PID||a|b||c"),
            "{}",
            reconstruct_er7(json)
        );
    }

    #[test]
    fn re_escapes_a_bare_escape_character() {
        // `\E\` decodes to a lone `\` on the way in, and a lone `\` is an
        // unterminated escape sequence: writing it back raw produced ER7
        // whose next reader would swallow the rest of the value.
        let json = r#"{"X": {"MSH": {"MSH.1": "|", "MSH.2": "^~\\&"},
            "NTE": {"NTE.3": "a\\b"}}}"#;
        assert!(
            reconstruct_er7(json).ends_with(r"NTE|||a\E\b"),
            "got {:?}",
            reconstruct_er7(json)
        );
    }

    #[test]
    fn an_absurd_position_does_not_allocate_the_world() {
        // A hundred bytes of input asked for a hundred million fields
        // before MAX_POSITION capped it.
        let json = r#"{"X": {"MSH": {"MSH.1": "|", "MSH.2": "^~\\&"},
            "PID": {"PID.100000000": "x"}}}"#;
        let er7 = reconstruct_er7(json);
        assert!(er7.len() < 1000, "output ballooned to {} bytes", er7.len());
        assert!(er7.contains('x'), "got {er7:?}");
    }

    #[test]
    fn rebuilds_the_header_delimiters_literally() {
        let json = r#"{"ORM_O01": {"MSH": {"MSH.1": "|", "MSH.2": "^~\\&", "MSH.10": "1"}}}"#;
        let message = reconstruct(&parse_document(json).unwrap()).unwrap();
        assert_eq!(message.query("MSH-1").unwrap().as_deref(), Some("|"));
        assert_eq!(message.query("MSH-2").unwrap().as_deref(), Some(r"^~\&"));
        assert_eq!(message.query("MSH-10").unwrap().as_deref(), Some("1"));
    }

    #[test]
    fn pads_missing_field_and_component_positions() {
        let json = r#"{"X": {
            "MSH": {"MSH.1": "|", "MSH.2": "^~\\&"},
            "PID": {"PID.5": {"XPN.2": "FOUAZ"}}
        }}"#;
        let message = reconstruct(&parse_document(json).unwrap()).unwrap();
        assert_eq!(message.query("PID-5").unwrap().as_deref(), Some("^FOUAZ"));
        assert_eq!(message.query("PID-5.1").unwrap().as_deref(), Some(""));
        assert_eq!(message.query("PID-5.2").unwrap().as_deref(), Some("FOUAZ"));
    }

    #[test]
    fn explicit_null_round_trips_from_json_null() {
        let json = r#"{"X": {
            "MSH": {"MSH.1": "|", "MSH.2": "^~\\&"},
            "PID": {"PID.2": null}
        }}"#;
        let message = reconstruct(&parse_document(json).unwrap()).unwrap();
        assert!(message.segment("PID").unwrap().field(2).unwrap().is_null());
        assert!(reconstruct_er7(json).contains("PID||\"\""));
    }

    #[test]
    fn repeating_fields_come_from_a_json_array() {
        let json = r#"{"X": {
            "MSH": {"MSH.1": "|", "MSH.2": "^~\\&"},
            "PID": {"PID.3": [{"CX.1": "111"}, {"CX.1": "222"}]}
        }}"#;
        let message = reconstruct(&parse_document(json).unwrap()).unwrap();
        assert_eq!(message.query_all("PID-3.1").unwrap(), vec!["111", "222"]);
    }

    #[test]
    fn re_escapes_decoded_delimiters_and_keeps_other_sequences_literal() {
        let json = r#"{"X": {
            "MSH": {"MSH.1": "|", "MSH.2": "^~\\&"},
            "NTE": {"NTE.3": "A&B | C^D\\.br\\next"}
        }}"#;
        let er7 = reconstruct_er7(json);
        assert!(
            er7.ends_with(r"NTE|||A\T\B \F\ C\S\D\.br\next"),
            "got {er7:?}"
        );
    }

    #[test]
    fn flattens_group_entries_including_repeated_groups() {
        let json = r#"{"ORU_R01": {
            "MSH": {"MSH.1": "|", "MSH.2": "^~\\&"},
            "ORU_R01.OBSERVATION": [
                {"OBX": {"OBX.1": "1"}},
                {"OBX": {"OBX.1": "2"}}
            ]
        }}"#;
        let message = reconstruct(&parse_document(json).unwrap()).unwrap();
        assert_eq!(message.segments.len(), 3);
        assert_eq!(message.query_all("OBX-1").unwrap(), vec!["1", "2"]);
    }

    #[test]
    fn rejects_a_document_with_no_msh() {
        let root = parse_document(r#"{"X": {"PID": {"PID.1": "1"}}}"#).unwrap();
        assert!(matches!(reconstruct(&root), Err(Hl7Error::MissingMsh)));
    }

    #[test]
    fn malformed_shapes_degrade_or_report_the_document_boundary() {
        for document in [
            Value::Null,
            Value::Object(vec![("X".into(), Value::Null)]),
            Value::Object(vec![(
                "X".into(),
                Value::Object(vec![("X.GROUP".into(), Value::Null)]),
            )]),
        ] {
            assert!(matches!(reconstruct(&document), Err(Hl7Error::Empty)));
        }

        for json in [r#"{"X":{"MSH":{}}}"#, r#"{"X":{"MSH":{"MSH.1":false}}}"#] {
            let document = parse_document(json).unwrap();
            assert!(matches!(
                reconstruct(&document),
                Err(Hl7Error::BadMshHeader(_))
            ));
        }
    }

    #[test]
    fn fallback_shapes_cover_every_infallible_leaf_route() {
        let minimal = reconstruct_er7(r#"{"X":{"MSH":{"MSH.1":"|"}}}"#);
        assert_eq!(minimal, "MSH|");

        let null_segment =
            reconstruct_er7(r#"{"X":{"MSH":{"MSH.1":"|","MSH.2":"^~\\&"},"PID":null}}"#);
        assert!(null_segment.ends_with("\rPID"), "got {null_segment:?}");

        let json = r#"{"X":{
            "MSH":{"MSH.1":"|","MSH.2":"^~\\&"},
            "PID":{
                "PID.1":true,
                "PID.2":false,
                "PID.5":{
                    "XPN.1":null,
                    "XPN.2":{"FN.2":"x"},
                    "XPN.3":[],
                    "XPN.4":{"X.1":{}}
                }
            }
        }}"#;
        let message = reconstruct(&parse_document(json).unwrap()).unwrap();
        assert_eq!(message.query("PID-1").unwrap().as_deref(), Some("1"));
        assert_eq!(message.query("PID-2").unwrap().as_deref(), Some("0"));
        assert_eq!(message.query("PID-5.2").unwrap().as_deref(), Some("&x"));
        assert_eq!(message.query("PID-5.3").unwrap().as_deref(), Some(""));
        assert_eq!(message.query("PID-5.4.1").unwrap().as_deref(), Some(""));
    }

    #[test]
    fn rejects_delimiter_injection_in_values_segment_names_and_later_headers() {
        let injected = r#"{"X":{
            "MSH":{"MSH.1":"|","MSH.2":"^~\\&"},
            "NTE":{"NTE.3":"\\x\rOBX|1|NM|FAKE||999\\"},
            "OBX":{"OBX.5":"\\H\\ok\\N\\ \\.br|bad\\"}
        }}"#;
        let er7 = reconstruct_er7(injected);
        let reparsed = er7::parse(&er7).unwrap();
        assert_eq!(reparsed.segments.len(), 3, "no forged segment: {er7:?}");
        assert!(er7.contains(r"\H\ok\N\"), "{er7:?}");

        let bad_seg = r#"{"X":{"MSH":{"MSH.1":"|","MSH.2":"^~\\&"},"NTE\rOBX|1":{}}}"#;
        assert!(matches!(
            reconstruct(&parse_document(bad_seg).unwrap()),
            Err(Hl7Error::BadMshHeader(_))
        ));

        let second_header = r#"{"X":{
            "MSH":{"MSH.1":"|","MSH.2":"^~\\&"},
            "BHS":{"BHS.1":"|","BHS.2":"\rOBX|1|NM|FAKE||999"}
        }}"#;
        assert!(matches!(
            reconstruct(&parse_document(second_header).unwrap()),
            Err(Hl7Error::BadMshHeader(detail)) if detail.contains("BHS.2")
        ));
    }

    #[test]
    fn every_header_segment_keeps_its_delimiters_literally() {
        let with = |later: &str| {
            let json = format!(
                r#"{{"X":{{"FHS":{{"FHS.1":"|","FHS.2":"^~\\&"}},{later},"PID":{{"PID.1":"1"}}}}}}"#
            );
            reconstruct(&parse_document(&json).unwrap()).map(|message| {
                assert!(message.validate().is_ok(), "{later}");
                message.to_er7()
            })
        };
        for (later, expected) in [
            (
                r#""BHS":{"BHS.1":"|","BHS.2":"^~\\&","BHS.3":"LAB"}"#,
                r"BHS|^~\&|LAB",
            ),
            // Read under the opening header's delimiters, so just text here.
            (r#""MSH":{"MSH.1":"|","MSH.2":"$%*#"}"#, "MSH|$%*#"),
            (r#""BHS":{"BHS.1":"|"}"#, "BHS|"),
            (r#""BHS":[]"#, "BHS"),
        ] {
            let er7 = with(later).unwrap();
            assert_eq!(er7, format!("FHS|^~\\&\r{expected}\rPID|1"));
            assert_eq!(er7::parse(&er7).unwrap().to_er7(), er7);
        }
        for refused in [
            r##""BHS":{"BHS.1":"#","BHS.2":"^~\\&"}"##,
            r#""BHS":{"BHS.3":"LAB"}"#,
            r#""BHS":{"BHS.1":"|","BHS.2":"^~|"}"#,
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
        assert_eq!(to_raw(r"\X01\", &separators), r"\E\X01\E\");
        assert_eq!(to_raw(r"\X2222\", &separators), r"\E\X2222\E\");
        assert_eq!(to_raw("\"\"", &separators), r"\X2222\");
    }

    #[test]
    fn a_null_is_not_written_where_a_quotation_mark_is_a_delimiter() {
        let truncated =
            r#"{"X":{"MSH":{"MSH.1":"|","MSH.2":"^~\\&\""},"PID":{"PID.1":null,"PID.2":"x"}}}"#;
        assert_eq!(reconstruct_er7(truncated), "MSH|^~\\&\"\rPID||x");
        let json = r#"{"X":{"MSH":{"MSH.1":"|","MSH.2":"\"~\\&"},"PID":{"PID.1":null,"PID.2":{"CX.1":null,"CX.2":{"X.1":null,"X.2":[]}},"PID.3":"\"\""}}}"#;
        assert_eq!(reconstruct_er7(json), "MSH|\"~\\&\rPID||\"&|\\X2222\\");
    }

    #[test]
    fn a_long_message_is_not_refused_for_its_length() {
        // 1,002,000 values, more than the padding limit, with two gaps each.
        let segment = r#"{"OBX.1":"1","OBX.2":"NM","OBX.5":"7"}"#;
        let segments = vec![segment; 334_000].join(",");
        let json =
            format!(r#"{{"X":{{"MSH":{{"MSH.1":"|","MSH.2":"^~\\&"}},"OBX":[{segments}]}}}}"#);
        let message = reconstruct(&parse_document(&json).unwrap()).unwrap();
        assert_eq!(message.segments.len(), 334_001);
    }

    #[test]
    fn the_padding_limit_blocks_sparse_amplification() {
        let reps = vec![r#"{"PID.10000":"x"}"#; 101].join(",");
        let json = format!(r#"{{"X":{{"MSH":{{"MSH.1":"|","MSH.2":"^~\\&"}},"PID":[{reps}]}}}}"#);
        let err = reconstruct(&parse_document(&json).unwrap()).unwrap_err();
        assert!(matches!(err, Hl7Error::BadMshHeader(_)), "{err:?}");

        let comp_reps = vec![r#"{"XPN.10000":"x"}"#; 101].join(",");
        let nested = format!(
            r#"{{"X":{{"MSH":{{"MSH.1":"|","MSH.2":"^~\\&"}},"PID":{{"PID.5":[{comp_reps}]}}}}}}"#
        );
        let err = reconstruct(&parse_document(&nested).unwrap()).unwrap_err();
        assert!(matches!(err, Hl7Error::BadMshHeader(_)), "{err:?}");

        let sub_reps = vec![r#"{"XPN.1":{"FN.10000":"x"}}"#; 101].join(",");
        let sub_nested = format!(
            r#"{{"X":{{"MSH":{{"MSH.1":"|","MSH.2":"^~\\&"}},"PID":{{"PID.5":[{sub_reps}]}}}}}}"#
        );
        let err = reconstruct(&parse_document(&sub_nested).unwrap()).unwrap_err();
        assert!(matches!(err, Hl7Error::BadMshHeader(_)), "{err:?}");

        let dup_sep = r#"{"X":{"MSH":{"MSH.1":"|","MSH.2":"^^\\&"}}}"#;
        let err = reconstruct(&parse_document(dup_sep).unwrap()).unwrap_err();
        assert!(matches!(err, Hl7Error::BadMshHeader(_)), "{err:?}");
    }
}
