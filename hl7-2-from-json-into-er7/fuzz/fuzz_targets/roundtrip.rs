//! ER7 -> JSON -> ER7, over the pair of crates that claims to be each
//! other's inverse.
//!
//! Equality with the original is deliberately *not* asserted: the forward
//! crate drops values that are present but blank (a blank repetition, a
//! trailing empty component), which is documented and not recoverable from
//! its output (spec §5). What must hold is weaker and still strong enough
//! to catch corruption:
//!
//! 1. Neither direction panics on anything `er7::parse` accepts.
//! 2. The result is a **fixed point**: a second trip through both crates
//!    changes nothing. Anything the pair drops, it drops on the first pass;
//!    a value that keeps changing is a value being mangled.
//! 3. Every value that is not blank reads the same afterwards, in the same
//!    order: a value mangled on the *first* trip can still be a fixed point.
//! 4. The explicit null and an empty value stay distinct — they instruct a
//!    receiver to do opposite things.

#![no_main]

use libfuzzer_sys::fuzz_target;

fn trip(er7_text: &str) -> Option<String> {
    let json = hl7_2_from_er7_into_json::convert_preserving_order(
        er7_text,
        hl7_2_from_er7_into_json::Options::default(),
    )
    .ok()??;
    hl7_2_from_json_into_er7::convert(&json).ok()
}

/// Whether the round trip is promised for this message: every segment has a
/// well-formed ID, and any later header declares the delimiters the message
/// opened with. Other input is converted, so that it cannot panic, and then
/// left uncompared (see the crate's spec, known limits of the round trip).
fn promised(message: &er7::Message) -> bool {
    let well_formed = |name: &str| {
        name.starts_with(|c: char| c.is_ascii_alphabetic())
            && name.chars().all(|c| c.is_ascii_alphanumeric())
    };
    let opening = message.segments.first().and_then(|s| s.fields.get(..2));
    message
        .segments
        .iter()
        .all(|s| well_formed(&s.name) && (!s.is_header() || s.fields.get(..2) == opening))
}

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    let Ok(message) = er7::parse(text) else {
        return;
    };
    // Spec §2.1 trims surrounding whitespace on every segment line, so a
    // whitespace field separator is ambiguous with line indentation.
    if message.separators.field.is_whitespace() {
        return;
    }
    let source = message.to_er7();
    let Some(once) = trip(&source) else {
        return;
    };
    if !promised(&message) {
        return;
    }
    let Some(twice) = trip(&once) else {
        panic!("a converted message no longer survives the round trip: {once:?}");
    };
    // Spec §2.1 trims trailing whitespace at line ends (not per field), so
    // dropping trailing empty fields on pass 1 can expose trailing whitespace
    // that pass 2 then trims. Once no segment line ends with whitespace, the
    // round trip must be a strict fixed point.
    if !once
        .split('\r')
        .any(|line| line.starts_with(char::is_whitespace) || line.ends_with(char::is_whitespace))
    {
        assert_eq!(once, twice, "the round trip is not a fixed point");
    }

    // The forward crate trims each segment, so white space at the ends is not
    // compared.
    let values = |text: &str| {
        er7::parse(text).map_or_else(
            |_| Vec::new(),
            |m| {
                m.segments
                    .iter()
                    .flat_map(|s| &s.fields)
                    .flat_map(|f| &f.repetitions)
                    .flat_map(|r| &r.components)
                    .flat_map(|c| &c.subcomponents)
                    .map(|s| s.value(&m.separators).trim().to_string())
                    .filter(|value| !value.is_empty())
                    .collect::<Vec<_>>()
            },
        )
    };
    // The source as the forward crate reads it (spec §2.1): each line
    // trimmed, except for white space the header declares as an encoding
    // character, and blank lines dropped.
    let separators = &message.separators;
    let normalize = |text: &str| {
        text.split('\r')
            .map(|line| {
                line.trim_start_matches(|c: char| c == '\u{feff}' || c.is_whitespace())
                    .trim_end_matches(|c: char| c.is_whitespace() && !separators.is_delimiter(c))
            })
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\r")
    };
    let normalized = normalize(&source);
    assert_eq!(
        values(&normalized),
        values(&once),
        "a value changed on the first trip: {source:?} -> {once:?}"
    );
    // The first result is read the same way: a blank repetition dropped on the
    // way can leave `"" ` at a line end, which is then the explicit null.
    assert_eq!(values(&normalize(&once)), values(&twice), "a value changed");

    // A null must never appear where the source had none: reading an empty
    // element as `""` turns a padded document into deletion instructions.
    let nulls = |text: &str| {
        er7::parse(text).map_or(0, |m| {
            m.segments
                .iter()
                .flat_map(|s| &s.fields)
                .flat_map(|f| &f.repetitions)
                .flat_map(|r| &r.components)
                .flat_map(|c| &c.subcomponents)
                .filter(|s| s.is_null())
                .count()
        })
    };
    assert!(
        nulls(&once) <= nulls(&normalized),
        "the round trip invented an explicit null: {source:?} -> {once:?}"
    );
});
