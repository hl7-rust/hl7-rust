//! What a terminal is shown: readable ER7, and nothing that controls it.
//!
//! HL7® ends a segment with a carriage return. A terminal obeys that by
//! going back to the start of the line, so each segment hides the one before
//! it and only the last can be read. Every subcommand that prints ER7 to a
//! terminal therefore puts each segment on its own line (spec §1). A file or
//! a pipe always gets the carriage returns.
//!
//! A message comes from someone else, and may hold characters that a terminal
//! obeys rather than shows. `line` and `text` escape them.

use std::io::IsTerminal;

/// The file `--output` names. `-` is standard output, as it is standard input
/// for the operand (spec §1).
pub(crate) fn named(output: Option<&str>) -> Option<&str> {
    output.filter(|path| *path != "-")
}

/// Whether output goes to a terminal: no `--output` file, and standard
/// output is one.
pub(crate) fn is_destination(output: Option<&str>) -> bool {
    named(output).is_none() && std::io::stdout().is_terminal()
}

/// Whether a terminal would act on `c` rather than show it: a control
/// character other than a tab, or one of the Unicode characters that reorder
/// the text around them, which can show a value as something it is not.
fn is_obeyed(c: char) -> bool {
    (c.is_control() && c != '\t') || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// `text` with every character that `escaped` picks written as Rust writes
/// it, such as `\n` or `\u{1b}`.
fn escape(text: &str, escaped: impl Fn(char) -> bool) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        if escaped(c) {
            shown.extend(c.escape_default());
        } else {
            shown.push(c);
        }
    }
    shown
}

/// One value or diagnostic, safe to show and on one line.
pub(crate) fn line(text: &str) -> String {
    escape(text, is_obeyed)
}

/// One queried value: safe to show on a terminal, and otherwise the value
/// itself, for the program that reads it.
pub(crate) fn value(text: &str, on_terminal: bool) -> String {
    if on_terminal {
        line(text)
    } else {
        text.to_string()
    }
}

/// Text of several lines, safe to show.
pub(crate) fn text(text: &str) -> String {
    escape(text, |c| is_obeyed(c) && c != '\n')
}

/// ER7 with one segment per line, and a blank line at the end.
/// `hl7_core::v2::split_messages` still reads it, so text copied out of a
/// terminal is usable.
fn lines(er7: &str) -> String {
    let lines = text(&er7.replace("\r\n", "\n").replace('\r', "\n"));
    format!("{}\n\n", lines.trim_end_matches('\n'))
}

/// One message as a subcommand that may print several writes it: readable
/// for a terminal, and otherwise its ER7 followed by a newline.
pub(crate) fn message(er7: &str, on_terminal: bool) -> String {
    if on_terminal {
        lines(er7)
    } else {
        format!("{er7}\n")
    }
}

/// A whole conversion's output: readable for a terminal, and otherwise
/// exactly what the converter made.
pub(crate) fn document(er7: String, on_terminal: bool) -> String {
    if on_terminal { lines(&er7) } else { er7 }
}

#[cfg(test)]
mod tests {
    use super::{document, is_destination, line, message, text, value};

    #[test]
    fn a_terminal_gets_one_segment_per_line() {
        let er7 = "MSH|^~\\&|HL7-FAKE\rPID|1\rPV1|1";
        assert_eq!(message(er7, false), format!("{er7}\n"));
        let shown = message(er7, true);
        assert_eq!(shown, "MSH|^~\\&|HL7-FAKE\nPID|1\nPV1|1\n\n");
        // Text copied out of a terminal still reads as the same messages.
        assert_eq!(hl7_core::v2::split_messages(&shown.repeat(3)).len(), 3);
    }

    #[test]
    fn every_terminator_reads_the_same_on_a_terminal() {
        for er7 in ["MSH|1\rPID|1", "MSH|1\r\nPID|1\r\n", "MSH|1\nPID|1\n"] {
            let shown = document(er7.to_string(), true);
            assert_eq!(shown, "MSH|1\nPID|1\n\n", "{er7:?}");
            assert_eq!(document(er7.to_string(), false), er7);
        }
    }

    #[test]
    fn characters_a_terminal_obeys_are_shown_escaped() {
        assert_eq!(line("a\x1b[2J\u{85}\r\n\tb"), "a\\u{1b}[2J\\u{85}\\r\\n\tb");
        for c in ['\u{202a}', '\u{202e}', '\u{2066}', '\u{2069}'] {
            assert_eq!(
                line(&format!("DOE{c}")),
                format!("DOE{}", c.escape_unicode())
            );
        }
        // Accents, and the marks right-to-left text needs, are left alone.
        for name in ["Zoë", "\u{200f}כהן\u{200e}"] {
            assert_eq!(line(name), name);
        }
        assert_eq!(text("one\ntwo\x07"), "one\ntwo\\u{7}");

        assert_eq!(value("\x07\n", true), "\\u{7}\\n");
        assert_eq!(value("\x07\n", false), "\x07\n");

        let er7 = "MSH|1\rPID|\x1b[31m";
        assert_eq!(message(er7, true), "MSH|1\nPID|\\u{1b}[31m\n\n");
        assert_eq!(message(er7, false), format!("{er7}\n"));
    }

    #[test]
    fn a_named_file_is_never_a_terminal() {
        assert!(!is_destination(Some("message.hl7")));
    }
}
