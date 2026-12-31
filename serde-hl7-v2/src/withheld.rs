//! Errors that say what was expected and never what was found.
//!
//! Serde's own constructors, and the formats that use them, quote the value
//! they could not use. In this crate that value can be a whole message, and a
//! Serde error is only a string, so its caller could not redact it (spec §5.1).

use serde::{Deserialize, Deserializer, de};

/// `error`, unless it is a report of a wrong type or value, which quotes the
/// input; then a report without it.
///
/// A format raises that report itself, before any visitor of this crate runs,
/// and an error type offers nothing but its text to recognize it by.
pub(crate) fn withhold<E: de::Error>(error: E, expected: &str) -> E {
    if quotes_a_value::<E>(&error.to_string()) {
        return E::custom(format_args!(
            "invalid type (value withheld), expected {expected}"
        ));
    }
    error
}

/// Whether `text` has the wording `E` gives a wrong type or a wrong value.
///
/// An error type may reword Serde's (`ron` does), so this makes one of each
/// about a marker and looks for the words around the marker. The markers are
/// plain letters, which an error type that escapes its text leaves as they
/// are. Whatever `E` puts around every message is set aside first, because it
/// can differ between two errors, as a position does.
fn quotes_a_value<E: de::Error>(text: &str) -> bool {
    const FOUND: &str = "qzFOUNDqz";
    const WANTED: &str = "qzWANTEDqz";
    const PLAIN: &str = "qzPLAINqz";
    let plain = E::custom(PLAIN).to_string();
    let (before, after) = plain.split_once(PLAIN).unwrap_or_default();
    let found = de::Unexpected::Other(FOUND);
    [
        E::invalid_type(found, &WANTED),
        E::invalid_value(found, &WANTED),
    ]
    .iter()
    .any(|sample| {
        let sample = sample.to_string();
        let words = sample.strip_prefix(before).unwrap_or(&sample);
        let words = words.strip_suffix(after).unwrap_or(words);
        // An error type that keeps no text quotes nothing.
        words.contains(FOUND) && {
            let mut rest = text;
            words
                .split(FOUND)
                .flat_map(|part| part.split(WANTED))
                .all(|words| {
                    rest.split_once(words).is_some_and(|(_, after)| {
                        rest = after;
                        true
                    })
                })
        }
    })
}

/// An unrecognized key, without the key: a misplaced value can be one.
pub(crate) fn unknown_field<E: de::Error>(known: &[&str]) -> E {
    E::custom(format_args!(
        "unknown field (name withheld), expected one of {}",
        known.join(", ")
    ))
}

/// A string whose wrong-type error does not quote what was there instead.
pub(crate) struct Text(pub(crate) String);

impl<'de> Deserialize<'de> for Text {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Text, D::Error> {
        String::deserialize(deserializer)
            .map(Text)
            .map_err(|error| withhold(error, "a string"))
    }
}

/// A boolean whose wrong-type error does not quote what was there instead.
#[derive(Clone, Copy)]
pub(crate) struct Flag(pub(crate) bool);

impl<'de> Deserialize<'de> for Flag {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Flag, D::Error> {
        bool::deserialize(deserializer)
            .map(Flag)
            .map_err(|error| withhold(error, "a boolean"))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Diagnostic, Message, Node, NodeKind, Strict, Version};
    use serde::de::{self, DeserializeOwned};

    /// The errors for `json` read from text and from a value tree, which
    /// report a wrong type in different places.
    fn errors<T: DeserializeOwned>(json: &str) -> [String; 2] {
        let value: serde_json::Value = serde_json::from_str(json).unwrap();
        [
            serde_json::from_str::<T>(json).err().unwrap().to_string(),
            serde_json::from_value::<T>(value)
                .err()
                .unwrap()
                .to_string(),
        ]
    }

    #[test]
    fn no_error_quotes_the_input() {
        let er7 = r#""MSH|^~\\&|A\rPID|1||19700101||SMITH^JOHN""#;
        let node = |field: &str, value: &str| {
            let mut fields = vec![
                ("name", r#""n""#),
                ("path", r#""p""#),
                ("kind", r#""Field""#),
                ("text", r#""t""#),
                ("null", "false"),
                ("children", "[]"),
            ];
            for slot in &mut fields {
                if slot.0 == field {
                    slot.1 = value;
                }
            }
            let fields: Vec<String> = fields
                .iter()
                .map(|(name, value)| format!(r#""{name}":{value}"#))
                .collect();
            format!("{{{}}}", fields.join(","))
        };
        let mut found = Vec::new();
        for value in [er7, "19700101", "-19700101", "19700101.5"] {
            found.extend(errors::<Message>(value));
            found.extend(errors::<Strict<Message>>(value));
            found.extend(errors::<Vec<Message>>(&format!("[{value}]")));
            found.extend(errors::<Message>(&format!(r#"{{"version":{value}}}"#)));
            found.extend(errors::<Version>(value));
            found.extend(errors::<NodeKind>(value));
            found.extend(errors::<Node>(value));
            found.extend(errors::<Diagnostic>(value));
            for field in ["kind", "null", "children"] {
                found.extend(errors::<Node>(&node(field, value)));
            }
            found.extend(errors::<Node>(&node("children", &format!("[{value}]"))));
        }
        found.extend(errors::<Message>(r#"{"er7":19700101}"#));
        found.extend(errors::<Node>(&node("text", "19700101")));
        for key in ["SMITH^JOHN", "MSH|^~|SMITH"] {
            let json = format!(r#"{{"{key}":1}}"#);
            found.extend(errors::<Strict<Message>>(&json));
            found.extend(errors::<Strict<Node>>(&json));
            found.extend(errors::<Strict<Diagnostic>>(&json));
        }
        for error in found {
            assert!(
                !error.contains("SMITH") && !error.contains("19700101"),
                "{error}"
            );
            assert!(error.contains("expected"), "{error}");
        }
    }

    #[test]
    fn other_errors_keep_their_own_words() {
        let error = serde_json::from_str::<Message>(r#"{"er7":"x"#).unwrap_err();
        assert!(error.is_eof(), "{error}");
        assert!(error.to_string().contains("EOF"), "{error}");
    }

    /// An error type with its own wording, as `ron` has.
    #[derive(Debug)]
    struct Reworded(String);

    impl std::fmt::Display for Reworded {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(&self.0)
        }
    }

    impl std::error::Error for Reworded {}

    impl de::Error for Reworded {
        fn custom<T: std::fmt::Display>(text: T) -> Reworded {
            Reworded(text.to_string())
        }

        fn invalid_type(found: de::Unexpected<'_>, wanted: &dyn de::Expected) -> Reworded {
            Reworded(format!("Expected {wanted} but found {found} instead"))
        }

        fn invalid_value(found: de::Unexpected<'_>, wanted: &dyn de::Expected) -> Reworded {
            Reworded(format!("{found} is not {wanted}"))
        }
    }

    #[test]
    fn a_format_with_its_own_wording_is_not_quoted_either() {
        fn refused<'de, T: serde::Deserialize<'de>>() -> String {
            let input = de::value::StrDeserializer::<Reworded>::new("SMITH");
            T::deserialize(input).err().unwrap().to_string()
        }
        for error in [
            refused::<Message>(),
            refused::<Strict<Message>>(),
            refused::<Node>(),
            refused::<Diagnostic>(),
        ] {
            assert!(error.contains("value withheld"), "{error}");
            assert!(!error.contains("SMITH"), "{error}");
        }
        let value: Reworded = de::Error::invalid_value(de::Unexpected::Str("SMITH"), &"x");
        assert_eq!(
            super::withhold(value, "y").to_string(),
            "invalid type (value withheld), expected y"
        );
        let kept: Reworded = de::Error::missing_field("root");
        assert_eq!(
            super::withhold(kept, "y").to_string(),
            "missing field `root`"
        );
    }

    /// An error type that displays itself through `Debug`, which escapes the
    /// text it holds, and records where the error was.
    #[derive(Debug)]
    enum Debugged {
        Semantic(
            #[expect(dead_code, reason = "read only through `Debug`")] Option<usize>,
            #[expect(dead_code, reason = "read only through `Debug`")] String,
        ),
    }

    impl std::fmt::Display for Debugged {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{self:?}")
        }
    }

    impl std::error::Error for Debugged {}

    impl de::Error for Debugged {
        fn custom<T: std::fmt::Display>(text: T) -> Debugged {
            Debugged::Semantic(None, text.to_string())
        }
    }

    #[test]
    fn a_format_that_escapes_its_text_is_not_quoted_either() {
        fn refused<'de, T: serde::Deserialize<'de>>() -> String {
            let number = de::value::I64Deserializer::<Debugged>::new(19_700_101);
            T::deserialize(number).err().unwrap().to_string()
        }
        for error in [
            refused::<Message>(),
            refused::<Strict<Message>>(),
            refused::<Node>(),
            refused::<Strict<Node>>(),
            refused::<Diagnostic>(),
            refused::<Version>(),
            refused::<NodeKind>(),
            refused::<crate::Severity>(),
            refused::<crate::DiagnosticKind>(),
        ] {
            assert!(error.contains("value withheld"), "{error}");
            assert!(!error.contains("19700101"), "{error}");
        }
        // The same report once the format has added a position to it.
        let placed = Debugged::Semantic(
            Some(7),
            "invalid type: integer `19700101`, expected a string".to_string(),
        );
        let withheld = super::withhold(placed, "y").to_string();
        assert!(!withheld.contains("19700101"), "{withheld}");
        // A report that quotes nothing keeps its own words.
        let kept: Debugged = de::Error::missing_field("root");
        assert!(
            super::withhold(kept, "y")
                .to_string()
                .contains("missing field `root`")
        );
    }
}
