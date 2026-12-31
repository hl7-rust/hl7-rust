//! Checking a message against the dictionary it claims to speak.
//!
//! The sibling conversion crates are explicitly not validators, and this
//! crate does not become one by accident: parsing stays fallback-first, and
//! [`crate::v2::Message::validate`] is a separate call that reports and never
//! refuses. What makes it worth having here is that schema mode already
//! requires the caller to state the shape of their messages — once that
//! shape exists, "does this message match it?" is a question with an
//! answer, and an ingest pipeline that wants the answer as a hard failure
//! can ask for it with [`crate::v2::Options::strict`].
//!
//! The two severities divide along whose problem it is:
//!
//! - [`Severity::Error`] — the message contradicts the dictionary it
//!   claims: a required segment is missing, the segments do not fit the
//!   structure, a numeric field holds letters. Strict mode rejects these.
//!   A format finding under a type the dictionary marks as unverified is a
//!   warning instead.
//! - [`Severity::Warning`] — the dictionary does not cover the message: an
//!   unknown segment, a field past the end of the table, a structure this
//!   crate has no grammar for. These are usually a local extension or a
//!   coverage gap, not a malformed message, so strict mode allows them.

use crate::v2::Message;
use crate::v2::dictionary::{Dictionary, Item, VARIABLE};
use er7::{Segment, Separators};
use std::collections::BTreeSet;
use std::fmt;

/// How much a diagnostic matters; see the module documentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// The message contradicts its dictionary. Strict mode rejects these.
    Error,
    /// The dictionary does not describe part of the message.
    Warning,
}

impl fmt::Display for Severity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
        })
    }
}

/// What kind of problem a diagnostic reports, for callers that route on it
/// rather than reading the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A header field a message cannot do without is empty.
    Header,
    /// The dictionary has no grammar for this message structure.
    StructureUnknown,
    /// The segments do not fit the structure's grammar.
    StructureMismatch,
    /// A segment the structure requires is absent.
    SegmentMissing,
    /// A malformed segment ID, or a segment the dictionary does not define.
    SegmentUnknown,
    /// A field beyond the end of the segment's definition.
    FieldUnknown,
    /// A component beyond the end of the data type's definition.
    ComponentUnknown,
    /// A value that does not match its data type's format.
    ValueFormat,
}

/// One finding: what, where, and how much it matters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    /// How much this matters.
    pub severity: Severity,
    /// What kind of problem this is.
    pub kind: Kind,
    /// Where it is, as an `er7` path — `OBX[2]-5[1].1` — or a segment name,
    /// or empty for a whole-message finding.
    pub path: String,
    /// What is wrong, in a sentence.
    pub detail: String,
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            write!(f, "{}: {}", self.severity, self.detail)
        } else {
            write!(f, "{}: {}: {}", self.severity, self.path, self.detail)
        }
    }
}

impl Kind {
    /// A fixed, kebab-case name for this kind, safe to log.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Kind::Header => "header",
            Kind::StructureUnknown => "structure-unknown",
            Kind::StructureMismatch => "structure-mismatch",
            Kind::SegmentMissing => "segment-missing",
            Kind::SegmentUnknown => "segment-unknown",
            Kind::FieldUnknown => "field-unknown",
            Kind::ComponentUnknown => "component-unknown",
            Kind::ValueFormat => "value-format",
        }
    }
}

impl Diagnostic {
    /// A one-line form that never contains text taken from the message.
    ///
    /// `"{severity} {kind} {path}"`: the severity, the fixed [`Kind::as_str`]
    /// name, and the numeric position. [`Diagnostic::detail`] is left out
    /// because `ValueFormat`, `StructureUnknown` and `SegmentUnknown` quote
    /// the message, and the MSH-12 `Header` warning quotes a version string. A `SegmentUnknown` path
    /// starts with the sender's segment name, so that name is replaced by `?`.
    /// Every other path names a location the dictionary defines.
    #[must_use]
    pub fn redacted(&self) -> String {
        format!(
            "{} {} {}",
            self.severity,
            self.kind.as_str(),
            self.redacted_path()
        )
        .trim_end()
        .to_string()
    }

    /// [`Diagnostic::path`] with any segment name taken from the message
    /// replaced by `?`: the part of [`Diagnostic::redacted`] that locates the
    /// finding.
    #[must_use]
    pub fn redacted_path(&self) -> String {
        match self.kind {
            Kind::SegmentUnknown => {
                // Split from the right: an arbitrary segment name can contain
                // `[` (for example from an unescaped line break in free text),
                // so only a trailing `[<digits>]` occurrence suffix is kept.
                self.path
                    .rsplit_once('[')
                    .and_then(|(_, rest)| rest.strip_suffix(']'))
                    .filter(|digits| {
                        !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
                    })
                    .map_or_else(|| "?".to_string(), |digits| format!("?[{digits}]"))
            }
            _ => self.path.clone(),
        }
    }

    fn error(kind: Kind, path: impl Into<String>, detail: impl Into<String>) -> Diagnostic {
        Diagnostic {
            severity: Severity::Error,
            kind,
            path: path.into(),
            detail: detail.into(),
        }
    }

    fn warning(kind: Kind, path: impl Into<String>, detail: impl Into<String>) -> Diagnostic {
        Diagnostic {
            severity: Severity::Warning,
            kind,
            path: path.into(),
            detail: detail.into(),
        }
    }
}

/// Check `message` against its dictionary. See [`crate::v2::Message::validate`].
#[must_use]
pub fn validate(message: &Message) -> Vec<Diagnostic> {
    let dictionary = message.dictionary();
    let mut found = Vec::new();
    header(message, &mut found);
    structure(message, dictionary, &mut found);
    let mut occurrences: std::collections::BTreeMap<&str, usize> =
        std::collections::BTreeMap::default();
    for segment in message.segments() {
        let count = occurrences.entry(segment.name.as_str()).or_default();
        // RCA-EXC-2: a count of the message's segments, so at most the
        // length of a slice, which is at most `isize::MAX`.
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: counts elements of a slice, proof above"
        )]
        let occurrence = *count + 1;
        *count = occurrence;
        check_segment(
            segment,
            occurrence,
            dictionary,
            message.separators(),
            &mut found,
        );
    }
    found
}

/// The header fields a receiver cannot route without.
fn header(message: &Message, found: &mut Vec<Diagnostic>) {
    for (query, path, what) in [
        ("MSH[1]-9.1", "MSH-9.1", "the message type"),
        ("MSH[1]-10", "MSH-10", "the message control ID"),
    ] {
        let empty = message
            .get(query)
            .ok()
            .flatten()
            .is_none_or(|value| value.trim().is_empty());
        if empty {
            found.push(Diagnostic::error(
                Kind::Header,
                path,
                format!("{path} ({what}) is empty"),
            ));
        }
    }
    let declared = message
        .get("MSH[1]-12.1")
        .ok()
        .flatten()
        .unwrap_or_default();
    if declared.trim().is_empty() {
        found.push(Diagnostic::warning(
            Kind::Header,
            "MSH-12",
            format!(
                "MSH-12 (version ID) is empty; reading the message as v{}",
                message.version()
            ),
        ));
    } else if crate::v2::Version::parse(declared.trim()).is_none() {
        found.push(Diagnostic::warning(
            Kind::Header,
            "MSH-12",
            format!(
                "MSH-12 declares version {declared:?}, which this crate has no dictionary for; \
                 reading the message as v{}",
                message.version()
            ),
        ));
    }
}

/// The message structure: is it known, and do the segments fit it?
fn structure(message: &Message, dictionary: &Dictionary, found: &mut Vec<Diagnostic>) {
    let id = message.structure_id();
    let Some(items) = dictionary.structure(&id) else {
        found.push(Diagnostic::warning(
            Kind::StructureUnknown,
            "MSH-9",
            format!(
                "dictionary {} has no grammar for message structure {id}; \
                 segments are read flat and their order is not checked",
                dictionary.name()
            ),
        ));
        return;
    };
    // Name the specific missing segments before falling back to the general
    // "does not fit": "MSA is missing" is actionable where "does not match
    // the ACK structure" is a puzzle.
    let mut missing = false;
    for item in items {
        if item.required() && !starts_present(item, message) {
            missing = true;
            found.push(Diagnostic::error(
                Kind::SegmentMissing,
                item.name(),
                match item {
                    Item::Segment { name, .. } => {
                        format!("structure {id} requires a {name} segment")
                    }
                    Item::Group { name, .. } => {
                        format!("structure {id} requires the {name} group")
                    }
                },
            ));
        }
    }
    if !missing && message.layout().is_none() {
        // Set aside what the dictionary cannot place: local Z-segments, and
        // segment IDs it does not define. Keep any that the grammar names, so
        // their position and repetition constraints still apply, and any
        // name that is not a segment ID, which is the sender's error.
        let mut named = BTreeSet::new();
        collect_segment_names(items, &mut named);
        let retained: Vec<&str> = message
            .segments()
            .map(|segment| segment.name.as_str())
            .filter(|name| {
                named.contains(name)
                    || !is_segment_id(name)
                    || (!is_z_segment(name) && dictionary.segment_fields(name).is_some())
            })
            .collect();
        let extensions = retained.len() < message.segments().count();
        if extensions && crate::v2::structure::group(items, &retained).is_some() {
            found.push(Diagnostic::warning(
                Kind::StructureMismatch,
                "",
                format!(
                    "the segments fit structure {id} after omitting those that are local \
                     (Z-segments) or that dictionary {} does not define; segments are read flat",
                    dictionary.name()
                ),
            ));
        } else if let Some((segment, group)) = missing_inside_a_group(items, &retained) {
            found.push(Diagnostic::error(
                Kind::SegmentMissing,
                segment.clone(),
                format!(
                    "structure {id} requires a {segment} segment in group {group}, and one is \
                     missing where the group needs it"
                ),
            ));
        } else {
            found.push(Diagnostic::error(
                Kind::StructureMismatch,
                "",
                format!(
                    "the segments do not fit structure {id}: an unexpected segment, or one out \
                     of order, or one repeated where the structure does not allow it"
                ),
            ));
        }
    }
}

/// The first required segment, in grammar order, whose absence from a group
/// is all that keeps `segments` from fitting `items`, with that group's name.
/// Found by matching again with that one segment made optional.
fn missing_inside_a_group(items: &[Item], segments: &[&str]) -> Option<(String, String)> {
    // Each step relaxes the next required segment inside a group, and the
    // sequence ends once all of them have been tried.
    (0_usize..)
        .map_while(|skip| {
            let mut relaxed = items.to_vec();
            let mut remaining = skip;
            let found = make_optional(&mut relaxed, &mut remaining, None)?;
            Some((found, relaxed))
        })
        .find(|(_, relaxed)| crate::v2::structure::group(relaxed, segments).is_some())
        .map(|(found, _)| found)
}

/// Make optional the required segment inside a group that comes after `skip`
/// others, returning its name and its group's.
fn make_optional(
    items: &mut [Item],
    skip: &mut usize,
    group: Option<&str>,
) -> Option<(String, String)> {
    for item in items {
        match item {
            Item::Segment { name, required, .. } => {
                let Some(group) = group else { continue };
                if !*required {
                    continue;
                }
                if let Some(fewer) = skip.checked_sub(1) {
                    *skip = fewer;
                    continue;
                }
                *required = false;
                return Some((name.clone(), group.to_string()));
            }
            Item::Group { name, items, .. } => {
                if let Some(found) = make_optional(items, skip, Some(name)) {
                    return Some(found);
                }
            }
        }
    }
    None
}

/// True when `name` is shaped like an HL7® v2 segment ID: an uppercase ASCII
/// letter, then two uppercase letters or digits. Anything else is damage, such
/// as free text after an unescaped line break.
fn is_segment_id(name: &str) -> bool {
    name.len() == 3
        && name.starts_with(|c: char| c.is_ascii_uppercase())
        && name
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

/// True when `name` is a Z-segment ID: a segment ID starting with `'Z'`.
fn is_z_segment(name: &str) -> bool {
    is_segment_id(name) && name.starts_with('Z')
}

/// Every segment name in a grammar, at any depth.
fn collect_segment_names<'a>(items: &'a [Item], names: &mut BTreeSet<&'a str>) {
    for item in items {
        match item {
            Item::Segment { name, .. } => {
                names.insert(name);
            }
            Item::Group { items, .. } => collect_segment_names(items, names),
        }
    }
}

/// Is any segment that could begin `item` present in the message at all?
fn starts_present(item: &Item, message: &Message) -> bool {
    message
        .segments()
        .any(|segment| item.can_start(&segment.name))
}

/// One segment's fields, components, and values.
// At the edge of the line-count lint: one walk over a segment's fields,
// repetitions, components and subcomponents, which splitting would make
// harder to follow rather than easier.
#[expect(clippy::too_many_lines, reason = "one walk over a segment, as above")]
fn check_segment(
    segment: &Segment,
    occurrence: usize,
    dictionary: &Dictionary,
    separators: &Separators,
    found: &mut Vec<Diagnostic>,
) {
    let base = format!("{}[{occurrence}]", segment.name);
    if !is_segment_id(&segment.name) {
        found.push(Diagnostic::error(
            Kind::SegmentUnknown,
            &base,
            "a segment ID must be an uppercase ASCII letter followed by two uppercase ASCII letters or digits",
        ));
        return;
    }
    let Some(fields) = dictionary.segment_fields(&segment.name) else {
        // A Z-segment is a local extension by definition — the standard
        // says nothing about it, so neither does this.
        if !is_z_segment(&segment.name) {
            found.push(Diagnostic::warning(
                Kind::SegmentUnknown,
                &base,
                format!(
                    "dictionary {} does not define segment {}",
                    dictionary.name(),
                    segment.name
                ),
            ));
        }
        return;
    };
    let variable = dictionary
        .variable_type(segment, separators)
        .map(str::to_string)
        .or_else(|| checkable_primitive(segment, separators));
    let null_allowed = !separators.is_delimiter('"');
    let defined = fields.len();
    let mut disputed = Vec::new();
    for (number, field) in (1_usize..).zip(&segment.fields) {
        if field.is_empty() {
            continue;
        }
        if number > defined {
            found.push(Diagnostic::warning(
                Kind::FieldUnknown,
                format!("{base}-{number}"),
                format!(
                    "{}-{number} is past the {defined} fields dictionary {} defines for {}",
                    segment.name,
                    dictionary.name(),
                    segment.name
                ),
            ));
            continue;
        }
        let data_type = match dictionary.field_type(&segment.name, number) {
            Some(VARIABLE) => variable.as_deref(),
            other => other,
        };
        let Some(data_type) = data_type else {
            continue;
        };
        if dictionary.is_unverified(&segment.name, number) {
            disputed.push(format!("{base}-{number}["));
        }
        for (repeat, repetition) in (1_usize..).zip(&field.repetitions) {
            if repetition.is_empty() || (null_allowed && repetition.is_null()) {
                continue;
            }
            let path = format!("{base}-{number}[{repeat}]");
            match dictionary.composite_components(data_type) {
                None => check_value(data_type, &repetition.to_text(separators), &path, found),
                Some(components) => {
                    for (number, (index, component)) in
                        (1_usize..).zip(repetition.components.iter().enumerate())
                    {
                        if component.is_empty() || (null_allowed && component.is_null()) {
                            continue;
                        }
                        let path = format!("{path}.{number}");
                        let Some(component_type) = components.get(index) else {
                            found.push(Diagnostic::warning(
                                Kind::ComponentUnknown,
                                &path,
                                format!(
                                    "component {number} is past the {} components dictionary {} \
                                     defines for {data_type}",
                                    components.len(),
                                    dictionary.name()
                                ),
                            ));
                            continue;
                        };
                        // HL7 nests composites one level: a component's own
                        // type may be composite, a subcomponent's is not.
                        match dictionary.composite_components(component_type) {
                            None => check_value(
                                component_type,
                                &component.to_text(separators),
                                &path,
                                found,
                            ),
                            Some(subtypes) => {
                                // `zip` with `subtypes` stops where the type does,
                                // so a subcomponent past its declaration is skipped.
                                for ((subcomponent, number), subtype) in
                                    component.subcomponents.iter().zip(1_usize..).zip(subtypes)
                                {
                                    // value() distinguishes a null from quotes used as delimiters.
                                    let text = subcomponent.value(separators);
                                    if text.is_empty() {
                                        continue;
                                    }
                                    check_value(subtype, &text, &format!("{path}.{number}"), found);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    soften_unverified(&disputed, found);
}

/// A value-format finding under a type the dictionary marks as unverified
/// says more about the dictionary than about the message, so it is a warning
/// (spec §8). `disputed` holds the path prefix of each such field.
fn soften_unverified(disputed: &[String], found: &mut [Diagnostic]) {
    if disputed.is_empty() {
        return;
    }
    for diagnostic in found {
        if diagnostic.kind == Kind::ValueFormat
            && disputed
                .iter()
                .any(|prefix| diagnostic.path.starts_with(prefix))
        {
            diagnostic.severity = Severity::Warning;
        }
    }
}

/// OBX-2 when it names a primitive whose format `check_value` can check.
///
/// `Dictionary::variable_type` only knows composites, so an `NM` result
/// would otherwise skip validation entirely (spec §4.4).
fn checkable_primitive(segment: &Segment, separators: &Separators) -> Option<String> {
    let named = segment.first_value(2, 1, separators)?;
    let upper = named.trim().to_ascii_uppercase();
    matches!(upper.as_str(), "SI" | "NM" | "DT" | "TM" | "DTM" | "TS").then_some(upper)
}

/// Does `text` look like a `data_type` value?
///
/// Only the types with a machine-checkable shape are checked. `ST`, `TX`,
/// `ID`, `IS` and the rest are constrained by HL7 tables and by length,
/// neither of which this crate models, so it says nothing about them rather
/// than guessing.
fn check_value(data_type: &str, text: &str, path: &str, found: &mut Vec<Diagnostic>) {
    let value = text.trim();
    if value.is_empty() {
        return;
    }
    let ok = match data_type {
        "SI" => value.bytes().all(|b| b.is_ascii_digit()),
        "NM" => is_number(value),
        "DT" => is_date(value),
        "TM" => is_time(value),
        // From v2.7 `TS` is withdrawn as a composite in favour of scalar `DTM`;
        // checking scalar `TS` here keeps all remaining `TS`-typed fields and
        // `DR` subcomponents validated as timestamps.
        "DTM" | "TS" => is_datetime(value),
        _ => return,
    };
    if !ok {
        found.push(Diagnostic::error(
            Kind::ValueFormat,
            path,
            format!("{value:?} is not a valid {data_type} value"),
        ));
    }
}

/// `NM`: an optional sign, digits, an optional fractional part.
fn is_number(value: &str) -> bool {
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
    let (whole, fraction) = match digits.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (digits, None),
    };
    !whole.is_empty()
        && whole.bytes().all(|b| b.is_ascii_digit())
        && fraction.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

/// `DT`: `YYYY`, `YYYYMM`, or `YYYYMMDD`, naming a real calendar date.
fn is_date(value: &str) -> bool {
    matches!(value.len(), 4 | 6 | 8)
        && value.bytes().all(|b| b.is_ascii_digit())
        && calendar_ok(value)
}

/// `TM`: `HH[MM[SS[.S[S[S[S]]]]]]` with an optional `+/-ZZZZ` offset.
/// A fraction needs the seconds it is a fraction of.
fn is_time(value: &str) -> bool {
    let (value, offset) = split_offset(value);
    if !offset {
        return false;
    }
    let (whole, fraction) = split_fraction(value);
    matches!(whole.len(), 2 | 4 | 6)
        && whole.bytes().all(|b| b.is_ascii_digit())
        && (fraction.is_none() || whole.len() == 6)
        && fraction_ok(fraction)
        && clock_ok(whole)
}

/// `DTM`: a date, then optionally a time, then optionally an offset. A
/// fraction needs the seconds it is a fraction of, so `2025.1` is not one.
fn is_datetime(value: &str) -> bool {
    let (value, offset) = split_offset(value);
    if !offset {
        return false;
    }
    let (whole, fraction) = split_fraction(value);
    matches!(whole.len(), 4 | 6 | 8 | 10 | 12 | 14)
        && whole.bytes().all(|b| b.is_ascii_digit())
        && (fraction.is_none() || whole.len() == 14)
        && fraction_ok(fraction)
        && {
            // The first eight digits are the date and the rest the time; a
            // value of eight digits or fewer is all date.
            let (date, time) = whole.split_at_checked(8).unwrap_or((whole, ""));
            calendar_ok(date) && clock_ok(time)
        }
}

fn split_fraction(value: &str) -> (&str, Option<&str>) {
    match value.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (value, None),
    }
}

fn fraction_ok(fraction: Option<&str>) -> bool {
    fraction.is_none_or(|f| (1..=4).contains(&f.len()) && f.bytes().all(|b| b.is_ascii_digit()))
}

/// Month 01-12 and a day that exists in that month, for the digits of a
/// `YYYY[MM[DD]]` prefix whose length is already known to be 4, 6 or 8.
fn calendar_ok(digits: &str) -> bool {
    let (Some(year), month) = (
        digits.get(0..4).and_then(digit_value),
        digits.get(4..6).map(digit_value),
    ) else {
        return false;
    };
    let month = match month {
        None => return true,
        Some(Some(month)) => month,
        Some(None) => return false,
    };
    let leap = year.checked_rem(4) == Some(0)
        && (year.checked_rem(100) != Some(0) || year.checked_rem(400) == Some(0));
    let longest = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    digits
        .get(6..8)
        .is_none_or(|day| digit_value(day).is_some_and(|day| (1..=longest).contains(&day)))
}

/// The value of a run of ASCII digits, with checked arithmetic, or `None` for
/// anything that is not one (or does not fit a `u32`).
fn digit_value(digits: &str) -> Option<u32> {
    digits.chars().try_fold(0_u32, |value, c| {
        value.checked_mul(10)?.checked_add(c.to_digit(10)?)
    })
}

/// Hour 00-23, minute 00-59, second 00-59, for `HH[MM[SS]]` digits.
fn clock_ok(digits: &str) -> bool {
    let mut rest = digits;
    for below in [24, 60, 60] {
        let Some((part, tail)) = rest.split_at_checked(2) else {
            return true;
        };
        if digit_value(part).is_none_or(|value| value >= below) {
            return false;
        }
        rest = tail;
    }
    true
}

/// Split a trailing `+ZZZZ` / `-ZZZZ` offset off a time, reporting whether
/// what was there (if anything) was well formed.
fn split_offset(value: &str) -> (&str, bool) {
    match value.rsplit_once(['+', '-']) {
        Some((time, offset)) if !time.is_empty() => (
            time,
            offset.len() == 4 && offset.bytes().all(|b| b.is_ascii_digit()) && clock_ok(offset),
        ),
        _ => (value, true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value_findings(dictionary: &str, text: &str) -> Vec<Diagnostic> {
        let dictionary = crate::v2::Dictionary::from_json(dictionary, "test").unwrap();
        let options = crate::v2::Options::new().with_dictionary(std::sync::Arc::new(dictionary));
        let message = crate::v2::parse_with_options(text, &options).unwrap();
        message
            .validate()
            .into_iter()
            .filter(|finding| finding.kind == Kind::ValueFormat)
            .collect()
    }

    const NUMBERS: &str = r#"{"types": {"PAIR": ["NM", "NM"], "NEST": ["PAIR"]},
        "segments": {"ZZZ": ["NM", "PAIR", "NEST"]}}"#;
    const ZHEAD: &str = "MSH|^~\\&|A||||20260101||ZZZ^Z01|1|P|2.5\r";

    #[test]
    fn an_explicit_null_is_not_checked_as_a_value_at_any_level() {
        // A field, a component and a subcomponent each written as `""`.
        for body in ["ZZZ|\"\"", "ZZZ||\"\"^5", "ZZZ|||1&\"\""] {
            let findings = value_findings(NUMBERS, &format!("{ZHEAD}{body}"));
            assert_eq!(findings, [], "{body}");
        }
        // When the escape character is a quote, these are three bad numbers.
        let quoted = ZHEAD.replace('\\', "\"");
        let findings = value_findings(NUMBERS, &format!("{quoted}ZZZ|\"\"|\"\"^5|1&\"\""));
        assert_eq!(findings.len(), 3, "{findings:?}");
        // ...while a real bad value at the same places is found.
        for body in ["ZZZ|x", "ZZZ||x^5", "ZZZ|||1&x"] {
            let findings = value_findings(NUMBERS, &format!("{ZHEAD}{body}"));
            assert_eq!(findings.len(), 1, "{body}: {findings:?}");
        }
        // An empty subcomponent is nothing to check either.
        assert_eq!(value_findings(NUMBERS, &format!("{ZHEAD}ZZZ|||1&")), []);
    }

    #[test]
    fn local_z_segments_are_a_warning_only_when_the_standard_segments_fit() {
        let head = "MSH|^~\\&|A||||20260101||ADT^A01^ADT_A01|1|P|2.5\r";
        let kinds = |body: &str| {
            let message = crate::v2::parse(&format!("{head}{body}")).unwrap();
            message
                .validate()
                .into_iter()
                .filter(|finding| finding.kind == Kind::StructureMismatch)
                .map(|finding| finding.severity)
                .collect::<Vec<_>>()
        };
        // In order, with a local segment: grouped flat, a warning.
        assert_eq!(kinds("EVN|A01\rPID|1\rPV1|1\rZXX|1"), [Severity::Warning]);
        // Out of order, with a local segment: still an error.
        assert_eq!(kinds("EVN|A01\rPV1|1\rPID|1\rZXX|1"), [Severity::Error]);
        // Out of order, no local segment: an error.
        assert_eq!(kinds("EVN|A01\rPV1|1\rPID|1"), [Severity::Error]);
        // In order and clean: nothing.
        assert_eq!(kinds("EVN|A01\rPID|1\rPV1|1"), []);
    }

    #[test]
    fn a_segment_the_dictionary_lacks_is_not_the_senders_error() {
        let severities = |text: &str| {
            diagnostics(text)
                .into_iter()
                .filter(|finding| finding.kind == Kind::StructureMismatch)
                .map(|finding| finding.severity)
                .collect::<Vec<_>>()
        };
        let order = "MSH|^~\\&|A||||20260101||ORM^O01^ORM_O01|1|P|2.5\rPID|1";
        // RXO is a valid choice in ORM_O01, but v2.5 here does not define it.
        assert_eq!(
            severities(&format!("{order}\rORC|NW|1\rRXO|1^A")),
            [Severity::Warning]
        );
        // Setting it aside does not excuse the segments that are defined.
        assert_eq!(
            severities(&format!("{order}\rRXO|1^A\rORC|NW|1\rPID|2")),
            [Severity::Error]
        );
        // A name that is not a segment ID is damage, not a coverage gap.
        for name in ["rxo", "1XO", "RXOX", "THE PATIENT"] {
            assert_eq!(
                severities(&format!("{order}\rORC|NW|1\r{name}|1")),
                [Severity::Error],
                "{name}"
            );
        }
        let result = "MSH|^~\\&|A||||20260101||ORU^R01^ORU_R01|1|P|2.8\rPID|1\rPRT|1";
        assert_eq!(
            severities(&format!("{result}\rOBR|1|||1^A")),
            [Severity::Warning]
        );
    }

    #[test]
    fn fractions_and_calendars_are_checked_exactly() {
        assert!(fraction_ok(None));
        assert!(fraction_ok(Some("1")) && fraction_ok(Some("1234")));
        assert!(!fraction_ok(Some("")) && !fraction_ok(Some("12345")));
        assert!(!fraction_ok(Some("1a")) && !fraction_ok(Some("a1")));
        assert!(calendar_ok("20250228") && !calendar_ok("20250229"));
        assert!(calendar_ok("20250430") && !calendar_ok("20250431"));
        assert!(calendar_ok("20250630") && !calendar_ok("20250631"));
        assert!(calendar_ok("20250930") && !calendar_ok("20250931"));
        assert!(calendar_ok("20251130") && !calendar_ok("20251131"));
        assert!(calendar_ok("20250131") && !calendar_ok("20250132"));
        assert!(!calendar_ok("20251301") && !calendar_ok("20250001"));
    }

    #[test]
    fn date_and_time_parts_that_are_not_digits_are_invalid() {
        // Callers check the shape first; these helpers still refuse rather
        // than compute a number from a non-digit.
        assert!(!calendar_ok("20x5"));
        assert!(!calendar_ok("2025x1"));
        assert!(!calendar_ok("202501x1"));
        assert!(!clock_ok("1x"));
        assert!(calendar_ok("2024"));
        assert!(calendar_ok("20240229"));
        assert!(!calendar_ok("20230229"));
        assert_eq!(digit_value("4294967296"), None);
    }

    fn diagnostics(text: &str) -> Vec<Diagnostic> {
        crate::v2::parse(text).unwrap().validate()
    }

    fn kinds(text: &str) -> Vec<Kind> {
        diagnostics(text).into_iter().map(|d| d.kind).collect()
    }

    const ACK: &str = "MSH|^~\\&|A||||20240101||ACK^A01|1|P|2.5\rMSA|AA|1";

    #[test]
    fn a_conforming_message_reports_nothing() {
        assert_eq!(diagnostics(ACK), []);
    }

    #[test]
    fn names_the_missing_required_segment() {
        let found = diagnostics("MSH|^~\\&|A||||20240101||ACK^A01|1|P|2.5");
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].kind, Kind::SegmentMissing);
        assert_eq!(found[0].severity, Severity::Error);
        assert!(found[0].detail.contains("MSA"), "{}", found[0]);
    }

    #[test]
    fn reports_segments_out_of_order_as_a_mismatch() {
        let found = diagnostics("MSH|^~\\&|A||||20240101||ACK^A01|1|P|2.5\rERR|x\rMSA|AA|1");
        assert!(
            found.iter().any(|d| d.kind == Kind::StructureMismatch),
            "{found:?}"
        );
    }

    #[test]
    fn segment_id_syntax_is_independent_of_the_grammar() {
        let strict = crate::v2::Options::new().strict();
        for kind in ["ACK^A01", "ZAA^Z01"] {
            for name in ["BADNAME", "XYZ", "ZXY"] {
                let text = format!("MSH|^~\\&|A||||20260101||{kind}|1|T|2.5\rMSA|AA|1\r{name}|1");
                let result = crate::v2::parse_with_options(&text, &strict);
                if name == "BADNAME" {
                    assert!(matches!(result, Err(crate::v2::Error::Invalid(errors))
                        if errors.iter().any(|d| d.redacted() == "error segment-unknown ?[1]")));
                } else {
                    assert!(result.is_ok(), "{kind} {name}");
                }
            }
        }
    }

    #[test]
    fn unknown_segments_and_fields_are_warnings_not_errors() {
        let found = diagnostics(&format!("{ACK}\rZPD|anything"));
        // A Z-segment is a local extension; nothing to say about it.
        assert_eq!(
            found
                .iter()
                .filter(|d| d.kind == Kind::SegmentUnknown)
                .count(),
            0
        );
        // But it does break the ACK structure, which is an error.
        assert!(found.iter().any(|d| d.kind == Kind::StructureMismatch));

        let found = diagnostics("MSH|^~\\&|A||||20240101||ACK^A01|1|P|2.5\rMSA|AA|1|||||||x");
        let past_end: Vec<&Diagnostic> = found
            .iter()
            .filter(|d| d.kind == Kind::FieldUnknown)
            .collect();
        assert_eq!(past_end.len(), 1, "{found:?}");
        assert_eq!(past_end[0].severity, Severity::Warning);
        assert_eq!(past_end[0].path, "MSA[1]-9");
    }

    #[test]
    fn empty_and_null_values_skip_format_and_component_checks() {
        // MSA-4 is numeric. A repetition made of empty components is
        // empty even though rendering it as text would produce "^".
        // MSA-6 has six components. Of the extras, only component nine has data.
        let found = diagnostics(&format!("{ACK}||1~^~\"\"||a^b^c^d^e^f^\"\"^^x"));
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].kind, Kind::ComponentUnknown);
        assert_eq!(found[0].path, "MSA[1]-6[1].9");
    }

    #[test]
    fn checks_the_formats_that_have_one() {
        let found = diagnostics("MSH|^~\\&|A||||NOT-A-DATE||ACK^A01|1|P|2.5\rMSA|AA|1||x");
        let formats: Vec<&Diagnostic> = found
            .iter()
            .filter(|d| d.kind == Kind::ValueFormat)
            .collect();
        // MSH-7 is a TS whose first component is a DTM, and MSA-4 is an NM.
        assert_eq!(formats.len(), 2, "{found:?}");
        assert!(formats.iter().all(|d| d.severity == Severity::Error));
        assert_eq!(formats[0].path, "MSH[1]-7[1].1");
        assert_eq!(formats[1].path, "MSA[1]-4[1]");
    }

    #[test]
    fn checks_obx_5_against_a_primitive_named_by_obx_2() {
        let message = |obx: &str| {
            diagnostics(&format!(
                "MSH|^~\\&|A||||20240101||ORU^R01|1|P|2.5\rOBX|1|{obx}"
            ))
        };
        let bad = message("NM|X^Y||NOT_NUMERIC");
        let bad: Vec<_> = bad.iter().filter(|d| d.kind == Kind::ValueFormat).collect();
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].path, "OBX[1]-5[1]");
        let bad = message("NM|X^Y||1~2~x");
        let bad: Vec<_> = bad.iter().filter(|d| d.kind == Kind::ValueFormat).collect();
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].path, "OBX[1]-5[3]");
        for fine in [
            "NM|X^Y||-1.5",
            "NM|X^Y||\"\"",
            "NM|X^Y|",
            "ZZ|X^Y||whatever",
            "ST|X^Y||text",
        ] {
            let found = message(fine);
            assert!(
                found.iter().all(|d| d.kind != Kind::ValueFormat),
                "{fine}: {found:?}"
            );
        }
    }

    #[test]
    fn rejects_impossible_dates_and_times_and_orphan_fractions() {
        for bad in [
            "20250230",
            "20250100x",
            "20251301",
            "20250001",
            "20250132",
            "20230229",
            "19000229",
            "2025.1",
            "202501.5",
            "20250101.5",
            "2025010124",
            "202501010960",
            "20250101093860",
            "20250101093851.5+0960",
            "20250101093851.5+2400",
        ] {
            assert!(!is_datetime(bad), "{bad}");
        }
        for good in [
            "20240229",
            "20000229",
            "202412",
            "2025",
            "20251231235959.9999-0500",
        ] {
            assert!(is_datetime(good), "{good}");
        }
        assert!(!is_date("20250230") && is_date("20240229") && !is_date("202513"));
        assert!(!is_time("2500") && !is_time("0960") && !is_time("0938.5"));
        assert!(is_time("235959.5") && is_time("00"));
    }

    #[test]
    fn redacted_diagnostics_never_carry_message_text() {
        let found = diagnostics(
            "MSH|^~\\&|A||||MARKERDATE||ZMARK^Q01|1|P|2.5\rZZQ|x\rQQMARKSEG|y\rPID|1||||MARKERNAME",
        );
        assert!(
            found.iter().any(|d| d.detail.contains("MARK")),
            "the unredacted detail should quote: {found:?}"
        );
        let kinds: Vec<Kind> = found.iter().map(|d| d.kind).collect();
        for kind in [
            Kind::ValueFormat,
            Kind::StructureUnknown,
            Kind::SegmentUnknown,
        ] {
            assert!(kinds.contains(&kind), "{kind:?} in {found:?}");
        }
        for diagnostic in &found {
            let line = diagnostic.redacted();
            assert!(!line.contains("MARK"), "{line}");
            assert!(!line.contains('\n'));
        }
        let unknown = found
            .iter()
            .find(|d| d.kind == Kind::SegmentUnknown)
            .unwrap();
        assert_eq!(unknown.redacted(), "error segment-unknown ?[1]");
        let whole = Diagnostic::error(Kind::StructureMismatch, "", "x");
        assert_eq!(whole.redacted(), "error structure-mismatch");
        assert_eq!(whole.to_string(), "error: x");
        let field = Diagnostic::error(Kind::ValueFormat, "PID[1]-7[1]", "invalid date");
        assert_eq!(field.to_string(), "error: PID[1]-7[1]: invalid date");
        let kinds = [
            Kind::Header,
            Kind::StructureUnknown,
            Kind::StructureMismatch,
            Kind::SegmentMissing,
            Kind::SegmentUnknown,
            Kind::FieldUnknown,
            Kind::ComponentUnknown,
            Kind::ValueFormat,
        ];
        let names: std::collections::BTreeSet<_> = kinds.iter().map(|k| k.as_str()).collect();
        assert_eq!(names.len(), kinds.len());
    }

    #[test]
    fn accepts_the_datetime_shapes_hl7_allows() {
        assert!(is_datetime("2024"));
        assert!(is_datetime("20240101"));
        assert!(is_datetime("20240101093851"));
        assert!(is_datetime("20240101093851.1234"));
        assert!(is_datetime("20240101093851+0100"));
        assert!(is_datetime("20240101093851.5-0500"));
        assert!(!is_datetime("2024010"));
        assert!(!is_datetime("2024-01-01"));
        assert!(!is_datetime("20240101093851+01"));
        assert!(is_time("0938"));
        assert!(is_time("093851.25+0100"));
        assert!(!is_time("9:38"));
        assert!(is_number("-7.25"));
        assert!(!is_number("7,25"));
        assert!(is_date("202401"));
        assert!(!is_date("20240"));
    }

    #[test]
    fn an_unknown_structure_is_a_warning_about_the_dictionary() {
        let found = diagnostics("MSH|^~\\&|A||||20240101||ZZZ^Z01|1|P|2.5");
        assert_eq!(
            kinds("MSH|^~\\&|A||||20240101||ZZZ^Z01|1|P|2.5"),
            [Kind::StructureUnknown]
        );
        assert_eq!(found[0].severity, Severity::Warning);
    }

    #[test]
    fn an_unmodelled_version_is_a_warning_and_the_message_still_reads() {
        let found = diagnostics("MSH|^~\\&|A||||20240101||ACK^A01|1|P|2.5.2\rMSA|AA|1");
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].kind, Kind::Header);
        assert!(found[0].detail.contains("2.5.1"), "{}", found[0]);
    }

    #[test]
    fn an_empty_control_id_is_an_error() {
        let found = diagnostics("MSH|^~\\&|A||||20240101||ACK^A01||P|2.5\rMSA|AA|1");
        assert_eq!(found[0].kind, Kind::Header);
        assert_eq!(found[0].severity, Severity::Error);
        assert_eq!(found[0].path, "MSH-10");
    }

    #[test]
    fn missing_header_values_unknown_segments_and_extra_components_are_reported() {
        // An empty MSH-12 is rejected at parse time, so it can only reach
        // validation by editing a parsed message by hand; do that here.
        let mut message = crate::v2::parse("MSH|^~\\&|A||||20240101|||1|P|2.5\rABC|x").unwrap();
        message.set("MSH-12", "").unwrap();
        let found = message.validate();
        assert!(
            found
                .iter()
                .any(|item| item.kind == Kind::Header && item.path == "MSH-9.1"),
            "{found:?}"
        );
        assert!(
            found
                .iter()
                .any(|item| item.kind == Kind::Header && item.path == "MSH-12"),
            "{found:?}"
        );
        assert!(
            found.iter().any(|item| item.kind == Kind::SegmentUnknown),
            "{found:?}"
        );

        let found =
            diagnostics("MSH|^~\\&|A||||20240101||ACK^A01|1|P|2.5\rMSA|AA|1||||a^b^c^d^e^f^g");
        assert!(
            found.iter().any(|item| item.kind == Kind::ComponentUnknown),
            "{found:?}"
        );
    }

    #[test]
    fn value_shape_helpers_cover_empty_and_offset_edges() {
        let mut found = Vec::new();
        check_value("NM", "", "X-1", &mut found);
        check_value("SI", "12", "X-1", &mut found);
        check_value("DT", "20240101", "X-1", &mut found);
        check_value("TM", "093000", "X-1", &mut found);
        check_value("OTHER", "anything", "X-1", &mut found);
        assert_eq!(found, []);

        for (kind, value) in [
            ("SI", "1.5"),
            ("DT", "2024-01"),
            ("TM", "0930+01"),
            ("DTM", "20240101+01"),
        ] {
            check_value(kind, value, "X-1", &mut found);
        }
        assert_eq!(found.len(), 4);
        assert_eq!(split_offset("0930+0100"), ("0930", true));
        assert_eq!(split_offset("0930-ABCD"), ("0930", false));
    }

    #[test]
    fn empty_and_null_nested_values_are_skipped() {
        let text = concat!(
            "MSH|^~\\&|A||||20240101||ADT^A01|1|P|2.5\r",
            "PID|1||~\"\"~123||^SMITH&\"\"&JOHN"
        );
        let found = diagnostics(text);
        assert!(!found.iter().any(|item| item.path.contains("PID-3[1]")));
        assert!(!found.iter().any(|item| item.path.contains("PID-3[2]")));
    }

    #[test]
    fn redacted_path_never_leaks_bracketed_segment_names() {
        let text = "MSH|^~\\&|A||||20240101||ACK^A01|1|P|2.5\rMSA|AA|1\rNOTE[SMITH, JOHN]|x";
        let found = diagnostics(text);
        let unknown = found
            .iter()
            .find(|item| item.kind == Kind::SegmentUnknown)
            .unwrap();
        assert_eq!(unknown.redacted_path(), "?[1]");
        assert!(
            !unknown.redacted().contains("SMITH"),
            "{}",
            unknown.redacted()
        );

        let manual = Diagnostic::warning(Kind::SegmentUnknown, "X[BAD]", "detail");
        assert_eq!(manual.redacted_path(), "?");
    }

    #[test]
    fn scalar_ts_fields_still_validate_as_timestamps_in_v27_through_v29() {
        for version in ["2.7", "2.8", "2.9"] {
            let text = format!(
                "MSH|^~\\&|A||||20260101||ADT^A01|1|P|{version}\rEVN|A01\rPID|1||||||NOT-A-DOB\rPV1|1"
            );
            let found = diagnostics(&text);
            assert!(
                found
                    .iter()
                    .any(|item| item.kind == Kind::ValueFormat && item.path == "PID[1]-7[1]"),
                "v{version}: {found:?}"
            );
        }
    }

    #[test]
    fn header_validation_pins_the_opening_msh_when_a_second_msh_is_present() {
        let text = concat!(
            "MSH|^~\\&|A||||20240101||||P|2.5\r",
            "MSH|^~\\&|B||||20240101||ACK^A01|CTRL2|P|2.5\r",
            "MSA|AA|CTRL2"
        );
        let found = diagnostics(text);
        assert!(
            found
                .iter()
                .any(|item| item.kind == Kind::Header && item.path == "MSH-9.1")
        );
        assert!(
            found
                .iter()
                .any(|item| item.kind == Kind::Header && item.path == "MSH-10")
        );
    }

    #[test]
    fn validates_trailing_decimal_lowercase_obx2_and_strict_z_segment_names() {
        assert!(!is_number("1."));
        assert!(!is_number("-0."));
        assert!(is_number("1.0"));

        let text = concat!(
            "MSH|^~\\&|A||||20240101||ORU^R01|1|P|2.5\r",
            "PID|1\r",
            "OBR|1\r",
            "OBX|1|nm|X||1.\r",
            "Z_CORRUPT_PHI|1"
        );
        let found = diagnostics(text);
        assert!(
            found
                .iter()
                .any(|item| item.kind == Kind::ValueFormat && item.path == "OBX[1]-5[1]"),
            "{found:?}"
        );
        assert!(
            found
                .iter()
                .any(|item| item.kind == Kind::SegmentUnknown && item.path == "Z_CORRUPT_PHI[1]"),
            "{found:?}"
        );
        assert!(
            found.iter().any(
                |item| item.kind == Kind::StructureMismatch && item.severity == Severity::Error
            ),
            "{found:?}"
        );
        assert_eq!(digit_value("9999999999999999"), None);
    }

    #[test]
    fn a_disputed_field_type_is_a_warning_not_a_rejection() {
        let text = "MSH|^~\\&|A||||2026||ZZZ^Z01|1|P|2.5\rPID|1\r\
                    PD1||||||||||||||||||||E5\rPV1|1|I\r\
                    PV2||||||||||||||||||||||||||||||||||||||||||||Y\r\
                    DG1|1|||||||||O\r\
                    PR1|1||||||||G\r\
                    SPM|1|||||||||||||||||||||E^Excellent^HL70490";
        let disputed = [
            "PD1[1]-20",
            "PV2[1]-44",
            "DG1[1]-10",
            "PR1[1]-9",
            "SPM[1]-22",
        ];
        let message = crate::v2::parse(text).unwrap();
        let findings: Vec<Diagnostic> = message
            .validate()
            .into_iter()
            .filter(|finding| finding.kind == Kind::ValueFormat)
            .collect();
        for path in disputed {
            assert!(
                findings
                    .iter()
                    .any(|finding| finding.path.starts_with(path)),
                "{path} is not reported: {findings:?}"
            );
        }
        for finding in &findings {
            assert_eq!(finding.severity, Severity::Warning, "{finding}");
        }
        let strict = crate::v2::Options::new().strict();
        crate::v2::parse_with_options(text, &strict).unwrap();
    }

    #[test]
    fn a_dialect_that_restates_a_disputed_field_is_taken_at_its_word() {
        let text = "MSH|^~\\&|A||||2026||ADT^A01|1|P|2.5\rDG1|1||||||||O";
        let severities = |dictionary: &str| -> Vec<(String, Severity)> {
            value_findings(dictionary, text)
                .into_iter()
                .map(|finding| (finding.path, finding.severity))
                .collect()
        };
        let at = |severity| vec![("DG1[1]-9[1]".to_string(), severity)];
        let inherited = r#"{"inherits": "2.5", "segments": {"DG1": {"9": "NM"}}}"#;
        assert_eq!(severities(inherited), at(Severity::Error));
        let disputed = r#"{"inherits": "2.5"}"#;
        let message = "MSH|^~\\&|A||||2026||ADT^A01|1|P|2.5\rDG1|1|||||||||O";
        assert_eq!(
            value_findings(disputed, message)[0].severity,
            Severity::Warning
        );
        let restated = r#"{"inherits": "2.5", "segments": {"DG1": {"10": "NM"}}}"#;
        assert_eq!(
            value_findings(restated, message)[0].severity,
            Severity::Error
        );
        let marked = r#"{"inherits": "2.5", "segments": {"DG1": {"9": "NM"}},
                         "unverified": ["DG1-9"]}"#;
        assert_eq!(severities(marked), at(Severity::Warning));
    }

    #[test]
    fn a_missing_segment_inside_a_group_is_reported_as_missing() {
        let header = "MSH|^~\\&|A||||2026||ORU^R01|1|P|2.5";
        for (body, name) in [
            ("PID|1\rOBX|1|ST|x||y", "OBR"),
            ("PID|1\rOBR|1\rOBX|1|ST|x||y\rORC|RE\rOBX|1|ST|x||y", "OBR"),
            ("PID|1\rOBX|1|ST|x||y\rZZZ|local", "OBR"),
            ("PID|1\rPV2|1\rOBR|1", "PV1"),
        ] {
            let message = crate::v2::parse(&format!("{header}\r{body}")).unwrap();
            let found: Vec<(Kind, String)> = message
                .validate()
                .into_iter()
                .filter(|finding| finding.severity == Severity::Error)
                .map(|finding| (finding.kind, finding.path))
                .collect();
            assert_eq!(found, [(Kind::SegmentMissing, name.to_string())], "{body}");
        }
    }

    #[test]
    fn a_segment_the_grammar_has_no_place_for_is_still_a_mismatch() {
        let message =
            crate::v2::parse("MSH|^~\\&|A||||2026||ORU^R01|1|P|2.5\rPID|1\rOBR|1\rEVN|A01")
                .unwrap();
        let findings = message.validate();
        assert!(
            findings.iter().any(|f| f.kind == Kind::StructureMismatch),
            "{findings:?}"
        );
        assert!(findings.iter().all(|f| f.kind != Kind::SegmentMissing));
    }
}
