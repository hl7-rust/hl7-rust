//! ER7 on a terminal.
//!
//! HL7® ends a segment with a carriage return. A terminal obeys that by
//! going back to the start of the line, so each segment hides the one before
//! it and only the last can be read. Every subcommand that prints ER7 to a
//! terminal therefore puts each segment on its own line (spec §1). A file or
//! a pipe always gets the carriage returns.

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

/// ER7 with one segment per line, and a blank line at the end.
/// `hl7_core::v2::split_messages` still reads it, so text copied out of a
/// terminal is usable.
fn lines(er7: &str) -> String {
    let lines = er7.replace("\r\n", "\n").replace('\r', "\n");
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
    use super::{document, is_destination, message};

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
    fn a_named_file_is_never_a_terminal() {
        assert!(!is_destination(Some("message.hl7")));
    }
}
