//! What may appear in a redacted message, written separately from the crate.
//!
//! This reads only the output, plus the input's first line, so a mistake in how
//! the crate reads a message is not repeated here. The property tests and the
//! fuzz target share it.

use hl7_2_redact::{is_standard_segment_name, redact};

const MASK: &str = "***";
const KEPT: [usize; 9] = [2, 3, 4, 5, 6, 7, 9, 11, 12];

fn is_header(name: &str) -> bool {
    matches!(name, "MSH" | "BHS" | "FHS")
}

/// Whether a field ends in a segment name after something that can end a line.
fn ends_in_a_segment_name(field: &str) -> bool {
    field.char_indices().rev().nth(2).is_some_and(|(at, _)| {
        let (before, name) = field.split_at(at);
        is_standard_segment_name(name)
            && (before.ends_with(char::is_whitespace)
                || ["\\", "\\r", "\\n"].iter().any(|end| before.ends_with(end)))
    })
}

/// Panic if a kept `MSH-7`, `MSH-9`, `MSH-11` or `MSH-12` holds more than its
/// type allows, which is how a neighbor's value would show.
fn check_fixed_forms(line: &str, separator: char) {
    let fields: Vec<&str> = line.split(separator).collect();
    let Some(component) = fields.get(1).and_then(|encoding| encoding.chars().next()) else {
        return;
    };
    // `MSH-n` is part `n - 1` of the line.
    for (part, longest, allowed) in [
        (6, 24, "0123456789.+-"),
        (10, 1, "PDT"),
        (11, 5, "0123456789."),
    ] {
        let Some(&field) = fields.get(part) else {
            continue;
        };
        if matches!(field, "" | "\"\"" | MASK) {
            continue;
        }
        let first = field.split(component).next().unwrap_or_default();
        assert!(
            first.chars().count() <= longest && first.chars().all(|c| allowed.contains(c)),
            "kept MSH-{} in the wrong form: {field:?}",
            part + 1
        );
    }
    if let Some(&field) = fields.get(8)
        && !matches!(field, "" | "\"\"" | MASK)
    {
        assert!(
            field.split(component).all(|code| code.len() <= 7
                && code
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')),
            "kept MSH-9 in the wrong form: {field:?}"
        );
    }
}

/// Panic if `output` is not something the default policy may write for `input`.
pub fn check(input: &str, output: &str) {
    if input.trim().is_empty() {
        assert_eq!(output, input);
        return;
    }
    if output == MASK {
        return;
    }
    let head: Vec<char> = output.chars().take(4).collect();
    let name: String = head.iter().take(3).collect();
    let separator = *head.get(3).expect("a header has a separator");
    assert!(is_header(&name), "the first line is not a header");
    assert!(
        !separator.is_alphanumeric()
            && !separator.is_whitespace()
            && !separator.is_control()
            && !"^~\\&".contains(separator),
        "{separator:?} is not a separator"
    );
    for line in output.split('\r') {
        assert!(
            !line
                .chars()
                .any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')),
            "kept a control character or line separator"
        );
    }
    if separator == '*' {
        // The mask holds the separator, so fields cannot be counted.
        return;
    }

    let encoding = |line: &str| line.split(separator).nth(1).map(str::to_owned);
    let first_line = input
        .split(['\r', '\n'])
        .find(|line| !line.is_empty())
        .expect("not blank");
    let batch = name != "MSH";

    assert!(
        separator == '|' || !first_line.contains('|'),
        "read a header with another separator, and a `|` in it"
    );
    let declared = encoding(first_line).expect("a header has a second field");
    if declared != MASK {
        let mut characters: Vec<char> = declared.chars().collect();
        characters.sort_unstable();
        characters.dedup();
        assert_eq!(characters.len(), declared.chars().count(), "declared twice");
    }
    let third = first_line.split(separator).nth(2).unwrap_or_default();
    assert!(
        matches!(third, "" | "\"\"" | MASK)
            || third
                .chars()
                .any(|c| c.is_alphanumeric() || c.is_whitespace() || c.is_control()),
        "read a header whose third field is punctuation"
    );

    for (index, line) in output.split('\r').enumerate() {
        let mut parts = line.split(separator);
        let name = parts.next().expect("split gives at least one part");
        assert!(
            name == MASK || is_standard_segment_name(name),
            "kept a name that is not a segment's"
        );
        let trusted =
            name == "MSH" && (index == 0 || (batch && encoding(line) == encoding(first_line)));
        let start = if is_header(name) { 2 } else { 1 };
        if name == "MSH" && separator != '*' {
            check_fixed_forms(line, separator);
        }
        let mut ran_on = false;
        for (offset, field) in parts.enumerate() {
            assert!(
                !ran_on || field.is_empty() || field == MASK,
                "kept a field after one that runs into another line"
            );
            ran_on |= ends_in_a_segment_name(field);
            assert!(
                field.is_empty() || field == MASK || (trusted && KEPT.contains(&(start + offset))),
                "kept field {} of line {index}",
                start + offset
            );
        }
    }

    if !batch {
        assert_eq!(redact(output), output, "a second pass changed the result");
    }
}
