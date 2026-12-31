//! Struct mode: compile-time types read off an XML element, instead of
//! walking [`crate::v3::rim`] types by hand.
//!
//! ```
//! # #[cfg(feature = "derive")] fn main() {
//! use hl7_core::v3::rim::Act;
//! use hl7_core::v3::FromElement;
//!
//! #[derive(FromElement, Default)]
//! struct Observation {
//!     #[element("classCode")] class_code: String,
//!     #[element(nested = "component")] component: Act, // Act's own FromElement
//!     #[element(raw)] raw: hl7_core::v3::xml::Element,
//! }
//!
//! let element = hl7_core::v3::xml::parse(
//!     r#"<observation classCode="OBS"><component classCode="ACT" moodCode="RQO"/></observation>"#,
//! )
//! .unwrap();
//! let observation = Observation::from_element(&element).unwrap();
//! assert_eq!(observation.class_code, "OBS");
//! assert_eq!(observation.component.mood_code, "RQO");
//! # }
//! # #[cfg(not(feature = "derive"))] fn main() {}
//! ```
//!
//! ## Absent is a default, malformed is an error
//!
//! `hl7-core`'s [`FromHl7`](https://docs.rs/hl7-core/latest/hl7_core::v2/trait.FromHl7.html)
//! fails on a field a v2 dictionary says is required. `hl7-core` has no
//! dictionary, so an *absent* attribute or child still reads as a default,
//! the same way [`crate::v3::rim`] and [`crate::v3::message`] read. A value that is
//! *present but malformed* (a number that is not a number, one out of the
//! type's range, a boolean that is not a boolean) is not replaced: it is
//! [`crate::v3::Error::InvalidValue`], naming the field.
//!
//! Text that holds markup, such as `<text>dose <b>not</b> given</text>`, is
//! treated the same way, because no string built from it would say what it
//! says; see [`element_text`].
//!
//! `<value nullFlavor="UNK"/>` has no `value` attribute, so a plain number
//! reads it as 0. Where a sender may mark a value unknown, use an `Option`,
//! which reads as `None`, and [`NullFlavor::of`](crate::v3::vocabulary::NullFlavor::of)
//! for the reason.

use crate::v3::Error;
use crate::v3::xml::Element;

/// The text of `element`, when one string can say what the document says.
///
/// An [`Element`] keeps its own text and its children apart, so it does not
/// say where each child stood among the words. A string built from either part
/// alone would be missing words, and joining them would put words in the wrong
/// order: `<text>dose <b>not</b> given</text>` has no faithful value here.
///
/// `Ok(None)` when the element has no text, including one whose children
/// carry none, such as `<text><reference value="#a"/></text>`.
///
/// # Errors
///
/// [`Error::InvalidValue`], naming the element and quoting nothing from it,
/// when the element has child elements and also has words, its own or theirs.
pub fn element_text(element: &Element) -> Result<Option<&str>, Error> {
    if element.children.is_empty() {
        return Ok(element.text_opt());
    }
    // Walked with a list rather than by recursion: the depth of a tree built
    // by hand is not limited.
    let mut pending = vec![element];
    while let Some(next) = pending.pop() {
        if !next.text.trim().is_empty() {
            return Err(Error::InvalidValue {
                name: element.local_name().to_string(),
                value: String::new(),
                expected: "text without markup",
            });
        }
        pending.extend(&next.children);
    }
    Ok(None)
}

/// A type that can be read out of an XML element — struct mode's entry
/// point. Implement it by hand, or derive it with `#[derive(FromElement)]`
/// (`hl7-3-derive`, behind this crate's `derive` feature) and one
/// `#[element(...)]` attribute per field:
///
/// | attribute | reads |
/// |---|---|
/// | `#[element("classCode")]` | the `classCode` attribute, via [`FromElementValue::from_attribute`] |
/// | `#[element(child = "id")]` | the `id` child's text, via [`FromElementValue::from_child_text`] |
/// | `#[element(nested = "code")]` | the `code` child, via the field type's own `FromElement` |
/// | `#[element(raw)]` | the whole element (field type must be [`Element`]) |
/// | none | `Default::default()` |
pub trait FromElement: Sized {
    /// Read `element` into `Self`. A missing attribute or child reads as a
    /// default; one that is present but malformed is
    /// [`Error::InvalidValue`].
    ///
    /// # Errors
    ///
    /// [`Error::InvalidValue`] when a present value is not the field's type.
    fn from_element(element: &Element) -> Result<Self, Error>;
}

/// A single field's value, read from an attribute or a child element's
/// text — the two atoms [`FromElement`] fields are built from.
///
/// Implemented for [`String`], [`bool`], and the integer and
/// floating-point types. A value that is absent reads as the type's
/// `Default`; one that is present but not this type's shape is an
/// [`Error::InvalidValue`] naming the field.
pub trait FromElementValue: Sized {
    /// Read from an attribute's value, or `None` when the attribute is
    /// absent. `name` is the attribute, for the error message.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidValue`] when the value is present but malformed.
    fn from_attribute(name: &str, value: Option<&str>) -> Result<Self, Error>;
    /// Read from a child element's text, or `None` when the child is
    /// absent or has no text. `name` is the child, for the error message.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidValue`] when the text is present but malformed.
    fn from_child_text(name: &str, text: Option<&str>) -> Result<Self, Error>;
}

impl FromElementValue for String {
    fn from_attribute(_name: &str, value: Option<&str>) -> Result<String, Error> {
        Ok(value.unwrap_or_default().to_string())
    }

    fn from_child_text(_name: &str, text: Option<&str>) -> Result<String, Error> {
        Ok(text.unwrap_or_default().to_string())
    }
}

impl FromElementValue for Option<String> {
    fn from_attribute(_name: &str, value: Option<&str>) -> Result<Option<String>, Error> {
        Ok(value.map(str::to_string))
    }

    fn from_child_text(_name: &str, text: Option<&str>) -> Result<Option<String>, Error> {
        Ok(text.map(str::to_string))
    }
}

/// Accepts the `xs:boolean` spellings `true`, `false`, `1` and `0` (after
/// trimming). Absent is `false`; a value that is present but none of those
/// is [`Error::InvalidValue`].
impl FromElementValue for bool {
    fn from_attribute(name: &str, value: Option<&str>) -> Result<bool, Error> {
        parse_bool(name, value)
    }

    fn from_child_text(name: &str, text: Option<&str>) -> Result<bool, Error> {
        parse_bool(name, text)
    }
}

impl FromElementValue for Option<bool> {
    fn from_attribute(name: &str, value: Option<&str>) -> Result<Option<bool>, Error> {
        value.map(|v| parse_bool(name, Some(v))).transpose()
    }

    fn from_child_text(name: &str, text: Option<&str>) -> Result<Option<bool>, Error> {
        text.map(|v| parse_bool(name, Some(v))).transpose()
    }
}

fn parse_bool(name: &str, value: Option<&str>) -> Result<bool, Error> {
    match value.map(str::trim) {
        Some("true" | "1") => Ok(true),
        // RCA-IN-3: absent only. hl7-core spec section 8.1: an absent field reads as the type's default.
        None | Some("false" | "0") => Ok(false),
        Some(other) => Err(Error::InvalidValue {
            name: name.to_string(),
            value: other.to_string(),
            expected: "a boolean (true, false, 1 or 0)",
        }),
    }
}

/// Numbers parse with their own `FromStr`. Absent is `0`; a value that is
/// present but unparseable or outside the type's range is
/// [`Error::InvalidValue`] naming the field, never a default or a clamp.
macro_rules! numbers {
    ($($type:ty),*) => {$(
        impl FromElementValue for $type {
            fn from_attribute(name: &str, value: Option<&str>) -> Result<$type, Error> {
                match value {
                    // RCA-IN-3: absent only. hl7-core spec section 8.1: an absent number reads as 0.
                    None => Ok(<$type as Default>::default()),
                    Some(text) => text.trim().parse().map_err(|_| Error::InvalidValue {
                        name: name.to_string(),
                        value: text.to_string(),
                        expected: stringify!($type),
                    }),
                }
            }

            fn from_child_text(name: &str, text: Option<&str>) -> Result<$type, Error> {
                <$type as FromElementValue>::from_attribute(name, text)
            }
        }

        impl FromElementValue for Option<$type> {
            fn from_attribute(name: &str, value: Option<&str>) -> Result<Option<$type>, Error> {
                value
                    .map(|text| <$type as FromElementValue>::from_attribute(name, Some(text)))
                    .transpose()
            }

            fn from_child_text(name: &str, text: Option<&str>) -> Result<Option<$type>, Error> {
                <Option<$type> as FromElementValue>::from_attribute(name, text)
            }
        }
    )*};
}

numbers!(
    i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize
);

/// Floating-point numbers must be finite (`RCA-FLT-2`, `RCA-FLT-4`): `NaN`
/// and infinities are rejected as [`Error::InvalidValue`].
macro_rules! floats {
    ($($type:ty),*) => {$(
        impl FromElementValue for $type {
            fn from_attribute(name: &str, value: Option<&str>) -> Result<$type, Error> {
                match value {
                    // RCA-IN-3: absent only. hl7-core spec section 8.1: an absent number reads as 0.
                    None => Ok(<$type as Default>::default()),
                    Some(text) => text
                        .trim()
                        .parse::<$type>()
                        .ok()
                        .filter(|parsed| parsed.is_finite())
                        .ok_or_else(|| Error::InvalidValue {
                            name: name.to_string(),
                            value: text.to_string(),
                            expected: stringify!($type),
                        }),
                }
            }

            fn from_child_text(name: &str, text: Option<&str>) -> Result<$type, Error> {
                <$type as FromElementValue>::from_attribute(name, text)
            }
        }

        impl FromElementValue for Option<$type> {
            fn from_attribute(name: &str, value: Option<&str>) -> Result<Option<$type>, Error> {
                value
                    .map(|text| <$type as FromElementValue>::from_attribute(name, Some(text)))
                    .transpose()
            }

            fn from_child_text(name: &str, text: Option<&str>) -> Result<Option<$type>, Error> {
                <Option<$type> as FromElementValue>::from_attribute(name, text)
            }
        }
    )*};
}

floats!(f32, f64);

/// Absent, or a code this crate doesn't recognize as one of its
/// [`crate::v3::vocabulary::NullFlavor`] variants, both read as `None` — the
/// same "not every code needs a named variant" choice
/// [`crate::v3::vocabulary::NullFlavor::Unrecognized`] makes, one level up.
/// Prefer `element.attribute("nullFlavor")` directly, or
/// [`crate::v3::vocabulary::NullFlavor::of`], when you need the code even for
/// values this type doesn't name.
impl FromElementValue for Option<crate::v3::vocabulary::NullFlavor> {
    fn from_attribute(
        _name: &str,
        value: Option<&str>,
    ) -> Result<Option<crate::v3::vocabulary::NullFlavor>, Error> {
        Ok(parse_known_null_flavor(value))
    }

    fn from_child_text(
        _name: &str,
        text: Option<&str>,
    ) -> Result<Option<crate::v3::vocabulary::NullFlavor>, Error> {
        Ok(parse_known_null_flavor(text))
    }
}

fn parse_known_null_flavor(value: Option<&str>) -> Option<crate::v3::vocabulary::NullFlavor> {
    match value.map(crate::v3::vocabulary::NullFlavor::parse) {
        Some(crate::v3::vocabulary::NullFlavor::Unrecognized(_)) | None => None,
        known => known,
    }
}

impl FromElement for crate::v3::vocabulary::Ivl {
    fn from_element(element: &Element) -> Result<Self, Error> {
        Ok(crate::v3::vocabulary::Ivl::from_element(element))
    }
}

impl FromElement for crate::v3::vocabulary::Pq {
    fn from_element(element: &Element) -> Result<Self, Error> {
        Ok(crate::v3::vocabulary::Pq::from_element(element))
    }
}

impl FromElement for crate::v3::vocabulary::Ed {
    fn from_element(element: &Element) -> Result<Self, Error> {
        element_text(element)?;
        Ok(crate::v3::vocabulary::Ed::from_element(element))
    }
}

impl FromElement for crate::v3::rim::Act {
    fn from_element(element: &Element) -> Result<Self, Error> {
        if let Some(text) = element.child("text") {
            element_text(text)?;
        }
        Ok(crate::v3::rim::Act::from_element(element))
    }
}

impl FromElement for crate::v3::rim::Entity {
    fn from_element(element: &Element) -> Result<Self, Error> {
        Ok(crate::v3::rim::Entity::from_element(element))
    }
}

impl FromElement for crate::v3::rim::Role {
    fn from_element(element: &Element) -> Result<Self, Error> {
        Ok(crate::v3::rim::Role::from_element(element))
    }
}

impl FromElement for crate::v3::rim::Participation {
    fn from_element(element: &Element) -> Result<Self, Error> {
        Ok(crate::v3::rim::Participation::from_element(element))
    }
}

impl FromElement for crate::v3::rim::ActRelationship {
    fn from_element(element: &Element) -> Result<Self, Error> {
        Ok(crate::v3::rim::ActRelationship::from_element(element))
    }
}

impl FromElement for crate::v3::rim::RoleLink {
    fn from_element(element: &Element) -> Result<Self, Error> {
        Ok(crate::v3::rim::RoleLink::from_element(element))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::v3::rim::Act;

    #[derive(Debug, Default)]
    struct Observation {
        class_code: String,
        mood_code: String,
        note: Option<String>,
        component: Act,
        raw: Element,
    }

    // The shape `#[derive(FromElement)]` generates, written out so the
    // trait is tested without the derive feature.
    impl FromElement for Observation {
        fn from_element(element: &Element) -> Result<Observation, Error> {
            Ok(Observation {
                class_code: FromElementValue::from_attribute(
                    "classCode",
                    element.attribute("classCode"),
                )?,
                mood_code: FromElementValue::from_attribute(
                    "moodCode",
                    element.attribute("moodCode"),
                )?,
                note: FromElementValue::from_child_text(
                    "note",
                    element.child("note").and_then(Element::text_opt),
                )?,
                component: element.child("component").map_or_default(Act::from_element),
                raw: element.clone(),
            })
        }
    }

    #[test]
    fn reads_attributes_child_text_and_nested_types() {
        let element = crate::v3::xml::parse(
            r#"<observation classCode="OBS" moodCode="EVN">
                 <note>elevated</note>
                 <component classCode="ACT" moodCode="EVN"/>
               </observation>"#,
        )
        .unwrap();
        let observation = Observation::from_element(&element).unwrap();
        assert_eq!(observation.class_code, "OBS");
        assert_eq!(observation.mood_code, "EVN");
        assert_eq!(observation.note.as_deref(), Some("elevated"));
        assert_eq!(observation.component.class_code, "ACT");
        assert_eq!(observation.raw.local_name(), "observation");
    }

    #[test]
    fn missing_attributes_and_children_degrade_to_defaults() {
        let element = crate::v3::xml::parse(r"<observation/>").unwrap();
        let observation = Observation::from_element(&element).unwrap();
        assert_eq!(observation.class_code, "");
        assert_eq!(observation.note, None);
        assert_eq!(observation.component, Act::default());
    }

    fn invalid(name: &str, value: &str, expected: &'static str) -> Error {
        Error::InvalidValue {
            name: name.to_string(),
            value: value.to_string(),
            expected,
        }
    }

    #[test]
    fn numbers_and_bool_reject_malformed_input_and_default_only_when_absent() {
        assert_eq!(u32::from_attribute("n", Some("7")), Ok(7));
        assert_eq!(u32::from_attribute("n", None), Ok(0));
        assert_eq!(u32::from_child_text("n", None), Ok(0));
        assert_eq!(
            u32::from_attribute("n", Some("not a number")),
            Err(invalid("n", "not a number", "u32"))
        );
        // First out-of-range input for each width is rejected, not wrapped, clamped or zeroed.
        assert_eq!(u8::from_attribute("n", Some("255")), Ok(255));
        assert_eq!(
            u8::from_attribute("n", Some("256")),
            Err(invalid("n", "256", "u8"))
        );
        assert_eq!(i8::from_child_text("n", Some("-128")), Ok(-128));
        assert_eq!(
            i8::from_child_text("n", Some("-129")),
            Err(invalid("n", "-129", "i8"))
        );
        assert_eq!(
            u8::from_child_text("n", Some("-1")),
            Err(invalid("n", "-1", "u8"))
        );
        assert_eq!(
            f64::from_attribute("n", Some("")),
            Err(invalid("n", "", "f64"))
        );
        assert_eq!(f64::from_attribute("n", None), Ok(0.0_f64));
        assert_eq!(f32::from_child_text("n", None), Ok(0.0_f32));
        for bad in ["NaN", "inf", "-inf", "Infinity", "1e999"] {
            assert_eq!(
                f64::from_attribute("n", Some(bad)),
                Err(invalid("n", bad, "f64"))
            );
            assert_eq!(
                f32::from_child_text("n", Some(bad)),
                Err(invalid("n", bad, "f32"))
            );
        }
        assert_eq!(bool::from_attribute("b", Some("true")), Ok(true));
        assert_eq!(bool::from_attribute("b", Some(" 1 ")), Ok(true));
        assert_eq!(bool::from_attribute("b", Some("0")), Ok(false));
        assert_eq!(bool::from_attribute("b", None), Ok(false));
        assert_eq!(
            bool::from_attribute("b", Some("yes")),
            Err(invalid("b", "yes", "a boolean (true, false, 1 or 0)"))
        );
    }

    #[test]
    fn from_element_names_the_malformed_field() {
        #[derive(Debug)]
        struct Counted {
            _count: u8,
        }
        impl FromElement for Counted {
            fn from_element(element: &Element) -> Result<Counted, Error> {
                Ok(Counted {
                    _count: FromElementValue::from_attribute("count", element.attribute("count"))?,
                })
            }
        }
        let element = crate::v3::xml::parse(r#"<x count="300"/>"#).unwrap();
        assert_eq!(
            Counted::from_element(&element).unwrap_err(),
            invalid("count", "300", "u8")
        );
    }

    #[test]
    fn every_scalar_implementation_reads_attributes_and_child_text() {
        use crate::v3::vocabulary::NullFlavor;

        macro_rules! assert_number {
            ($($type:ty),*) => {$({
                let seven: $type = "7".parse().unwrap();
                let eight: $type = "8".parse().unwrap();
                assert_eq!(<$type>::from_attribute("n", Some(" 7 ")), Ok(seven));
                assert_eq!(<$type>::from_child_text("n", Some(" 8 ")), Ok(eight));
                assert_eq!(Option::<$type>::from_attribute("n", None), Ok(None));
                assert_eq!(Option::<$type>::from_attribute("n", Some("7")), Ok(Some(seven)));
                assert_eq!(Option::<$type>::from_child_text("n", Some("8")), Ok(Some(eight)));
            })*};
        }
        assert_number!(
            i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize, f32, f64
        );
        assert_eq!(bool::from_child_text("n", Some("true")), Ok(true));
        assert_eq!(bool::from_child_text("n", Some("false")), Ok(false));
        assert_eq!(Option::<bool>::from_attribute("n", None), Ok(None));
        assert_eq!(
            Option::<bool>::from_attribute("n", Some("0")),
            Ok(Some(false))
        );
        assert_eq!(
            Option::<bool>::from_child_text("n", Some("1")),
            Ok(Some(true))
        );
        assert!(Option::<bool>::from_attribute("n", Some("yes")).is_err());
        assert_eq!(String::from_child_text("n", Some("text")).unwrap(), "text");
        assert_eq!(
            Option::<String>::from_attribute("n", Some("text"))
                .unwrap()
                .as_deref(),
            Some("text")
        );

        assert_eq!(
            Option::<NullFlavor>::from_attribute("n", Some("UNK")),
            Ok(Some(NullFlavor::Unknown))
        );
        assert_eq!(
            Option::<NullFlavor>::from_child_text("n", Some("NA")),
            Ok(Some(NullFlavor::NotApplicable))
        );
        assert_eq!(
            Option::<NullFlavor>::from_attribute("n", Some("MSK")),
            Ok(None)
        );
        assert_eq!(Option::<NullFlavor>::from_attribute("n", None), Ok(None));
    }

    #[test]
    fn nested_implementations_delegate_to_the_model_readers() {
        let element = crate::v3::xml::parse(
            r#"<value classCode="ACT" moodCode="EVN" typeCode="COMP"
                      value="12" unit="mg" mediaType="text/plain">body
                  <low value="1"/><high value="2"/>
               </value>"#,
        )
        .unwrap();

        assert_eq!(
            <crate::v3::vocabulary::Ivl as FromElement>::from_element(&element)
                .unwrap()
                .value
                .as_deref(),
            Some("12")
        );
        assert_eq!(
            <crate::v3::vocabulary::Pq as FromElement>::from_element(&element)
                .unwrap()
                .unit
                .as_deref(),
            Some("mg")
        );
        // Not `element`, whose words and child elements together have no one
        // string (spec §8.1).
        let prose = crate::v3::xml::parse("<value>body</value>").unwrap();
        assert_eq!(
            <crate::v3::vocabulary::Ed as FromElement>::from_element(&prose)
                .unwrap()
                .text
                .as_deref(),
            Some("body")
        );
        assert_eq!(
            <crate::v3::rim::Act as FromElement>::from_element(&element)
                .unwrap()
                .class_code,
            "ACT"
        );
        assert_eq!(
            <crate::v3::rim::Entity as FromElement>::from_element(&element)
                .unwrap()
                .class_code,
            "ACT"
        );
        assert_eq!(
            <crate::v3::rim::Role as FromElement>::from_element(&element)
                .unwrap()
                .class_code,
            "ACT"
        );
        assert_eq!(
            <crate::v3::rim::Participation as FromElement>::from_element(&element)
                .unwrap()
                .type_code,
            "COMP"
        );
        assert_eq!(
            <crate::v3::rim::ActRelationship as FromElement>::from_element(&element)
                .unwrap()
                .type_code,
            "COMP"
        );
        assert_eq!(
            <crate::v3::rim::RoleLink as FromElement>::from_element(&element)
                .unwrap()
                .type_code,
            "COMP"
        );
    }

    #[test]
    fn text_that_holds_markup_is_never_read_with_words_missing() {
        use crate::v3::rim::Entity;
        use crate::v3::vocabulary::Ed;
        for body in [
            "dose <b>not</b> given",
            "dose <br/>given",
            "<b>not given</b>",
            "<p><b>not given</b></p>",
        ] {
            let xml = format!(
                r#"<act classCode="ACT" moodCode="EVN"><text>{body}</text><name>{body}</name></act>"#
            );
            let element = crate::v3::xml::parse(&xml).unwrap();
            let text = element.child("text").unwrap();
            assert_eq!(Act::from_element(&element).text, None, "{body}");
            assert_eq!(Entity::from_element(&element).name, None, "{body}");
            assert_eq!(Ed::from_element(text).text, None, "{body}");
            assert!(element_text(text).is_err(), "{body}");
            for error in [
                <Act as FromElement>::from_element(&element).unwrap_err(),
                <Ed as FromElement>::from_element(text).unwrap_err(),
            ] {
                assert!(matches!(error, Error::InvalidValue { .. }));
                assert!(!error.to_string().contains("given"), "{error}");
            }
        }
    }

    #[test]
    fn markup_that_carries_no_words_is_not_an_error() {
        use crate::v3::vocabulary::Ed;
        for (body, expected) in [
            ("", None),
            ("plain", Some("plain")),
            (r##"<reference value="#a"/>"##, None),
            ("a<!-- c -->b", Some("ab")),
        ] {
            let element = crate::v3::xml::parse(&format!("<text>{body}</text>")).unwrap();
            assert_eq!(element_text(&element).unwrap(), expected, "{body}");
            let ed = <Ed as FromElement>::from_element(&element).unwrap();
            assert_eq!(ed.text.as_deref(), expected, "{body}");
        }
    }
}

#[cfg(test)]
mod child_bool_tests {
    use super::*;

    #[test]
    fn an_optional_boolean_child_reads_what_it_says() {
        let read = <Option<bool> as FromElementValue>::from_child_text;
        assert_eq!(read("x", Some("false")).unwrap(), Some(false));
        assert_eq!(read("x", None).unwrap(), None);
    }
}
