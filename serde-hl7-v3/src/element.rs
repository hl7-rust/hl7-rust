//! [`Element`]: one XML element, serialized as an object.

use std::collections::{BTreeMap, btree_map::Entry};

/// Read each name before the map can silently overwrite an earlier value.
/// Names are document data, so the diagnostic must never include the key.
struct Attributes(BTreeMap<String, String>);

impl From<Attributes> for BTreeMap<String, String> {
    fn from(attributes: Attributes) -> Self {
        attributes.0
    }
}

impl<'de> serde::Deserialize<'de> for Attributes {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct AttributeVisitor;

        impl<'de> serde::de::Visitor<'de> for AttributeVisitor {
            type Value = Attributes;

            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a map of attribute names to strings")
            }

            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Attributes, A::Error> {
                let mut attributes = BTreeMap::new();
                while let Some(name) = map.next_key::<String>()? {
                    let Entry::Vacant(entry) = attributes.entry(name) else {
                        return Err(serde::de::Error::custom(
                            "duplicate attribute (name withheld)",
                        ));
                    };
                    entry.insert(map.next_value()?);
                }
                Ok(Attributes(attributes))
            }
        }

        deserializer.deserialize_map(AttributeVisitor)
    }
}

object_wrapper! {
    /// A Serde-enabled [`hl7_core::v3::xml::Element`]: the raw XML tree `hl7-core`
    /// reads through, and keeps for the parts of a message it does not
    /// model — [`hl7_core::v3::Message::sender`], [`hl7_core::v3::Message::receiver`],
    /// and the domain payload under [`hl7_core::v3::ControlAct::domain`].
    ///
    /// Serializes as an object with four keys: `"name"` (the tag as
    /// written, prefix included), `"attributes"` (an object, keyed by
    /// unique attribute name, in name order), `"text"` (entity-decoded, `""` when
    /// none), and `"children"` (an array of elements, `[]` at a leaf).
    /// Only `"name"` is required on the way back in; the other three
    /// default to empty, so a hand-written fixture can say `{"name":
    /// "device"}` and mean exactly that.
    ///
    /// Example:
    ///
    /// ```
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// use serde_hl7_v3::Element;
    ///
    /// let element = Element(hl7_core::v3::xml::parse(r#"<id root="1.2.3" extension="7"/>"#)?);
    /// let json = serde_json::to_value(&element)?;
    /// assert_eq!(json["name"], "id");
    /// assert_eq!(json["attributes"]["root"], "1.2.3");
    /// assert_eq!(json["children"], serde_json::json!([]));
    ///
    /// let back: Element = serde_json::from_value(json)?;
    /// assert_eq!(back, element);
    /// assert_eq!(back.attribute("extension"), Some("7"));
    /// # Ok(())
    /// # }
    /// ```
    Element wraps hl7_core::v3::xml::Element,
    expecting "an Element object with \"name\" and, optionally, \"attributes\", \"text\", and \"children\"",
    derive [Eq, Default],
    fields {
        name: req String => "name",
        attributes: dflt Attributes => "attributes",
        text: dflt String => "text",
        children: vecw Element => "children",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Strict;

    const SAMPLE: &str = r#"<a x="1" y="2">hello<b/><c z="3">world</c></a>"#;

    fn sample() -> Element {
        Element(hl7_core::v3::xml::parse(SAMPLE).unwrap())
    }

    #[test]
    fn round_trips_a_tree() {
        let json = serde_json::to_string(&sample()).unwrap();
        let back: Element = serde_json::from_str(&json).unwrap();
        assert_eq!(back, sample());
    }

    #[test]
    fn serializes_four_keys_in_order() {
        let json = serde_json::to_string(&sample()).unwrap();
        assert!(
            json.starts_with(
                r#"{"name":"a","attributes":{"x":"1","y":"2"},"text":"hello","children":["#
            ),
            "{json}"
        );
    }

    #[test]
    fn only_name_is_required() {
        let back: Element = serde_json::from_str(r#"{"name":"device"}"#).unwrap();
        assert_eq!(back.name, "device");
        assert!(back.attributes.is_empty());
        assert_eq!(back.text, "");
        assert_eq!(back.children.len(), 0);
        let err = serde_json::from_str::<Element>(r#"{"text":"x"}"#).unwrap_err();
        assert!(err.to_string().contains("name"), "{err}");
    }

    #[test]
    fn attribute_names_are_unique_per_element() {
        let input = r#"{"name":"a","attributes":{"x":"1","p:x":"2"},"children":[{"name":"b","attributes":{"x":"3"}}]}"#;
        let tree = serde_json::from_str::<Strict<Element>>(input).unwrap().0;
        assert_eq!(tree.attributes["x"], "1");
        assert_eq!(tree.attributes["p:x"], "2");
        assert_eq!(tree.children[0].attributes["x"], "3");
    }

    #[test]
    fn attribute_errors_withhold_input() {
        // The format sees the visitor's description before error redaction.
        let error = serde_json::from_str::<Attributes>("false").err().unwrap();
        assert!(
            error
                .to_string()
                .contains("a map of attribute names to strings")
        );
        let duplicate = r#"{"name":"a","attributes":{"private":"first","priv\u0061te":"second"}}"#;
        for input in [
            duplicate.to_string(),
            format!(r#"{{"name":"outer","children":[{duplicate}]}}"#),
            r#"["a",{"private":"first","private":"second"},"",[]]"#.to_string(),
        ] {
            for error in [
                serde_json::from_str::<Element>(&input).unwrap_err(),
                serde_json::from_str::<Strict<Element>>(&input).unwrap_err(),
            ] {
                let message = error.to_string();
                assert!(message.contains("duplicate attribute"), "{message}");
                for text in ["private", "first", "second"] {
                    assert!(!message.contains(text), "{message}");
                }
            }
        }
        for input in [
            r#"{"name":"a","attributes":"private"}"#,
            r#"{"name":"a","attributes":{"x":123456}}"#,
        ] {
            let error = serde_json::from_str::<Element>(input)
                .unwrap_err()
                .to_string();
            assert!(
                !error.contains("private") && !error.contains("123456"),
                "{error}"
            );
        }
    }

    #[test]
    fn ignores_unknown_fields() {
        let back: Element = serde_json::from_str(r#"{"name":"a","extra":1}"#).unwrap();
        assert_eq!(back.name, "a");
    }

    #[test]
    fn strict_rejects_an_unknown_field_at_any_depth() {
        let top = r#"{"name":"a","extra":1}"#;
        let err = serde_json::from_str::<Strict<Element>>(top).unwrap_err();
        assert!(err.to_string().contains("unknown field"), "{err}");

        let nested = r#"{"name":"a","children":[{"name":"b","children":[{"name":"c","typo":1}]}]}"#;
        assert!(serde_json::from_str::<Element>(nested).is_ok());
        let err = serde_json::from_str::<Strict<Element>>(nested).unwrap_err();
        assert!(err.to_string().contains("unknown field"), "{err}");
    }

    #[test]
    fn deref_reaches_the_inner_api() {
        let element = sample();
        assert_eq!(element.attribute("x"), Some("1"));
        assert_eq!(element.child("c").unwrap().text, "world");
    }
}
