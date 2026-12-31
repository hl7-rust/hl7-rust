[index](../index.md) → §5 Error handling

# §5 Error handling

## 5.1 Two different kinds of failure

- **XML-level failure** — the input is not well-formed XML. This is
  `hl7_core::v3::Error`, entirely `hl7-core`'s own concern, and `Message::parse`
  forwards it unchanged.
- **Serde-level failure** — the *Serde* input does not match the shape in
  [§2](../02-wire-shapes/index.md): a required key is missing, an array
  was expected where a string appeared. This is reported through the
  format's own error type.

**No error quotes the input.** Serde's constructors for a wrong type, a wrong
value, or an unknown field quote what they found, and here that can be a
patient's name or birth date. Every type in this crate reports those three
with what was expected and the words "value withheld" or "name withheld"
instead, also where a format words these errors its own way, prints its errors
with the text escaped, or adds a position to them. That covers what
this crate deserializes. A container the caller chose, such as `Vec<Message>`,
still reports its own wrong type in Serde's words, and a format may add its own
context to any error.

Unlike `serde-hl7-v2`, whose `Message` re-parses ER7 on the way in, no
`Deserialize` here re-parses anything: every value is rebuilt field by
field from the wire, so an `hl7_core::v3::Error` never surfaces from a
`Deserialize` call.

## 5.2 Rule S8: unknown fields are ignored, not rejected

Every generated `visit_map` matches known keys and routes everything else
to `serde::de::IgnoredAny`. This extends `hl7-core`'s own tolerance (its spec
§5.2) into the Serde layer: a producer that has added a field this crate
does not yet know about should not break a consumer that only needs the
fields it already understands. `T::deserialize` always behaves as if
`#[serde(deny_unknown_fields)]` is absent; the opt-in alternative is
[§11](../11-strict-mode/index.md)'s `Strict<T>`.

## 5.3 Rule S9: a missing required field names itself

`missing_field("classCode")`, `missing_field("root")`, and so on — every
required key (S5) uses `serde::de::Error::missing_field`, which every
Serde format renders with the field's own name.

## 5.4 A duplicate key is also an error

A repeated known field, such as `"code"`, produces
`serde::de::Error::duplicate_field`. Both modes also reject a repeated
name in one `Element::attributes` map. Compare decoded names exactly,
including any prefix. Report a fixed error without quoting the name or
either value. This requires a format that passes both entries to Serde.
A map already collapsed by the caller cannot reveal the duplicate.

## 5.5 `NullFlavor` does not fail on a string

Rule S6: any string is a valid `NullFlavor`. Only a non-string is an
error. This is the one place this crate is *more* tolerant than a
derive-generated enum would be, deliberately, to match `hl7-core`.

## 5.6 No panics

No implementation in this crate panics on malformed *input* of either
kind. The pedantic clippy group and `#![warn(missing_docs)]`, both
required by the checks in [the index](../index.md#required-checks), are
the mechanical backstop.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven
International and their use of these trademarks does not constitute an
endorsement by HL7.
