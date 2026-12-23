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
        !separator.is_alphanumeric() && !separator.is_whitespace() && !separator.is_control(),
        "{separator:?} is not a separator"
    );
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
        for (offset, field) in parts.enumerate() {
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
