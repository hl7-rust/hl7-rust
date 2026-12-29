//! Pair escape characters in partially decoded text for both reverse converters.
//! The JSON crate owns this file. The XML crate links it into its own package.

use er7::Separators;
use er7::escape::{Escape, decode_hex, escape};

/// Re-escape literal delimiters and retain sequences left by the forward
/// converter. The caller decides which decoded hex values must stay encoded.
pub(crate) fn encode(text: &str, separators: &Separators, keep_hex: fn(&str) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut parts = text.split(separators.escape);
    out.push_str(&escape(parts.next().unwrap_or(""), separators));
    // What follows each escape character, up to the next one.
    let runs: Vec<&str> = parts.collect();
    let mut readings = runs.iter().zip(read(&runs, separators, keep_hex));
    while let Some((run, reading)) = readings.next() {
        match reading {
            Reading::Character => {
                Escape::EscapeCharacter.write_er7(&mut out, separators);
                out.push_str(&escape(run, separators));
                continue;
            }
            Reading::Unknown => {
                Escape::EscapeCharacter.write_er7(&mut out, separators);
                out.push_str(&escape(run, separators));
                Escape::EscapeCharacter.write_er7(&mut out, separators);
            }
            Reading::Standard | Reading::Loose => {
                out.push(separators.escape);
                out.push_str(run);
                out.push(separators.escape);
            }
        }
        // The closing escape character is written; what follows it is data.
        let after = readings.next().map_or("", |(after, _)| *after);
        out.push_str(&escape(after, separators));
    }
    out
}

/// How one escape character in decoded text is read, together with the run of
/// text after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reading {
    /// It opens a sequence HL7® defines (v2.5 chapter 2, §2.7): copied.
    Standard,
    /// It opens a sequence of a kind HL7 defines whose body is not one HL7
    /// describes, such as `\Zlocal\`: copied.
    Loose,
    /// It opens a sequence of no known kind. Both its escape characters are
    /// written as data, so input text cannot invent a sequence.
    Unknown,
    /// It is a character of the value: written as `\E\`.
    Character,
}

/// Decide how to read each escape character, given the `runs` after them.
///
/// The text does not say: `\E\` decodes to the same character that opens and
/// closes the sequences left as written. Of all the ways to pair them up, this
/// takes the one with the most standard sequences, then the most of any other
/// kind, then the one that pairs from the left, as an ER7 reader does. So
/// neither a stray escape character nor a word that merely looks like a
/// sequence can break a standard one next to it.
fn read(runs: &[&str], separators: &Separators, keep_hex: fn(&str) -> bool) -> Vec<Reading> {
    let more = |count: usize| count.checked_add(1).unwrap_or(count);
    // The best (standard, other) counts from the next escape character on,
    // and from the one after it.
    let (mut next, mut after) = ((0, 0), (0, 0));
    let mut readings = Vec::with_capacity(runs.len());
    for (from_end, run) in runs.iter().rev().enumerate() {
        // The last escape character has none after it to close a sequence.
        let reading = if from_end == 0 {
            Reading::Character
        } else {
            sequence(run, separators, keep_hex)
        };
        let paired = match reading {
            Reading::Standard => Some((more(after.0), after.1)),
            Reading::Loose | Reading::Unknown => Some((after.0, more(after.1))),
            Reading::Character => None,
        };
        let (reading, best) = match paired {
            Some(paired) if paired >= next => (reading, paired),
            _ => (Reading::Character, next),
        };
        readings.push(reading);
        (next, after) = (best, next);
    }
    readings.reverse();
    readings
}

/// A delimiter or line break cannot be part of a sequence. Valid hex is
/// normally decoded by the forward converter. XML leaves some bytes in hex.
fn sequence(body: &str, separators: &Separators, keep_hex: fn(&str) -> bool) -> Reading {
    if body.contains(|c| is_structural(c, separators)) || body.contains(['\r', '\n']) {
        return Reading::Character;
    }
    let hex = |digits: &str, lengths: &[usize]| {
        lengths.contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_hexdigit())
    };
    let mut rest = body.chars();
    let standard = match (rest.next(), rest.as_str()) {
        (Some('H' | 'N'), "") => true,
        (Some('F' | 'S' | 'T' | 'R' | 'E'), "") => return Reading::Character,
        (Some('X'), digits) => match decode_hex(digits) {
            Some(decoded) if keep_hex(&decoded) => true,
            Some(_) => return Reading::Character,
            None => false,
        },
        (Some('C'), digits) => hex(digits, &[4]),
        (Some('M'), digits) => hex(digits, &[4, 6]),
        (Some('Z'), digits) => decode_hex(digits).is_some(),
        (Some('.'), command) => matches!(
            command
                .trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | ' '))
                .to_ascii_lowercase()
                .as_str(),
            "br" | "ce" | "fi" | "in" | "nf" | "sk" | "sp" | "ti"
        ),
        _ => return Reading::Unknown,
    };
    if standard {
        Reading::Standard
    } else {
        Reading::Loose
    }
}

/// Whether `c` is one of the delimiters that divide a segment into values.
pub(crate) fn is_structural(c: char, separators: &Separators) -> bool {
    [
        separators.field,
        separators.component,
        separators.repetition,
        separators.subcomponent,
    ]
    .contains(&c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reconstruct::to_raw;

    #[test]
    fn a_stray_escape_character_never_swallows_the_sequence_after_it() {
        let separators = Separators::default();
        for (text, raw) in [
            (r"5\10\.br\next", r"5\E\10\.br\next"),
            (r"C:\temp \H\bold\N\", r"C:\E\temp \H\bold\N\"),
            (r"lit \X41\ end", r"lit \E\X41\E\ end"),
            (r"\X20\", r"\E\X20\E\"),
            (r"odd \X4\ end", r"odd \X4\ end"),
            (r"\E\", r"\E\E\E\"),
            (r"\\\", r"\E\\E\\E\"),
            // A word that looks like a sequence yields to a real one.
            (r"5\Cells\.br\next", r"5\E\Cells\.br\next"),
            (r"\X-ray normal\.br\next", r"\E\X-ray normal\.br\next"),
            (r"a\.5 mg\.br\next", r"a\E\.5 mg\.br\next"),
            (r"a\Zinc\.sp 2\b", r"a\E\Zinc\.sp 2\b"),
            (r"a\Mild\M1b2C\b", r"a\E\Mild\M1b2C\b"),
            (r"a\Mild\M1b2C3d\b", r"a\E\Mild\M1b2C3d\b"),
            (r"a\Mild\M1b2C3\b", r"a\Mild\M1b2C3\E\b"),
            (r"a\Cold\C2842\b", r"a\E\Cold\C2842\b"),
            (r"a\Cold\C28\b", r"a\Cold\C28\E\b"),
            (r"a\Cold\C28zz\b", r"a\Cold\C28zz\E\b"),
            (r"a\Zinc\Z01\b", r"a\E\Zinc\Z01\b"),
            // A sequence of no known kind keeps its own closing character.
            (r"\Q\Mild pain\.br\next", r"\E\Q\E\Mild pain\.br\next"),
            (r"\Q\N\.br\next", r"\E\Q\E\N\.br\next"),
            (r"\Q\Zinc\H\bold\N\", r"\E\Q\E\Zinc\H\bold\N\"),
            // Alone, a loose sequence is still kept, whatever its body.
            (r"\Zlocal\ \.x\ \Cq\ \Mq\", r"\Zlocal\ \.x\ \Cq\ \Mq\"),
            // A decoded delimiter escape was never a sequence to keep.
            (r"\E\Zlocal\b", r"\E\E\Zlocal\b"),
            // Never one that holds a delimiter.
            (r"\.a|b\", r"\E\.a\F\b\E\"),
        ] {
            assert_eq!(to_raw(text, &separators), raw, "{text}");
        }
    }

    #[test]
    fn the_caller_selects_which_hex_sequences_to_retain() {
        let separators = Separators::default();
        let text = r"\X01\ and \X41\";
        assert_eq!(
            encode(text, &separators, |decoded| decoded == "\x01"),
            r"\X01\ and \E\X41\E\"
        );
    }

    #[test]
    fn a_selector_that_is_a_delimiter_cannot_divide_a_value() {
        for separators in [
            Separators {
                field: '.',
                ..Separators::default()
            },
            Separators {
                component: '.',
                ..Separators::default()
            },
        ] {
            let raw = to_raw(r"a\.br\b", &separators);
            assert!(!raw.contains('.'), "{raw}");
            assert_eq!(er7::escape::unescape(&raw, &separators), r"a\.br\b");
        }
    }

    #[test]
    fn decoding_the_raw_text_gives_the_text_back() {
        // Every string of up to six pieces drawn from the ones that can
        // interact: escape characters, sequence bodies, and delimiters.
        const PIECES: [&str; 8] = ["\\", "H", ".br", "X41", "Q", "E", "|", "\r"];
        let separators = Separators::default();
        let mut texts = vec![String::new()];
        let mut from = 0;
        for _ in 0_u8..6 {
            let to = texts.len();
            for index in from..to {
                for piece in PIECES {
                    texts.push(format!("{}{piece}", texts[index]));
                }
            }
            from = to;
        }
        for text in &texts {
            let raw = to_raw(text, &separators);
            assert_eq!(er7::escape::unescape(&raw, &separators), *text, "{raw}");
            assert!(!raw.contains(['|', '\r']), "{raw}");
        }
    }
}
