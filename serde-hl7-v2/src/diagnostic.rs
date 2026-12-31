//! [`Diagnostic`]: one validation finding, serialized as an object.

use std::fmt;
use std::ops::{Deref, DerefMut};

use serde::de::{self, MapAccess, SeqAccess, Visitor};
use serde::ser::SerializeStruct;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::withheld::{Text, unknown_field, withhold};
use crate::{DiagnosticKind, Severity, Strict};

/// A Serde-enabled [`hl7_core::v2::Diagnostic`]: one finding from
/// [`hl7_core::v2::Message::validate`].
///
/// Serializes as an object with four fields, all required on the way back
/// in: `"severity"` ([`Severity`]), `"kind"` ([`DiagnosticKind`]),
/// `"path"` (an `er7` path such as `"OBX[2]-5[1].1"`, a segment name, or
/// `""` for a whole-message finding), and `"detail"` (the sentence).
///
/// Example:
///
/// ```
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// use serde_hl7_v2::Diagnostic;
///
/// let message = hl7_core::v2::parse("MSH|^~\\&|LAB||EPIC||20240101||ORU^R01|1|P|2.5\r\
///                             PID|1\rOBR|1\rOBX|1|NM|X||7\rZZZ|1")?;
/// let findings: Vec<Diagnostic> = message.validate().into_iter().map(Diagnostic).collect();
///
/// let json = serde_json::to_value(&findings)?;
/// let first = &json[0];
/// assert_eq!(first["severity"], "Warning");
/// assert_eq!(first["kind"], "StructureMismatch");
/// assert!(first["detail"].as_str().unwrap().contains("Z-segments"));
///
/// let back: Vec<Diagnostic> = serde_json::from_value(json)?;
/// assert_eq!(back, findings);
/// # Ok(())
/// # }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic(pub hl7_core::v2::Diagnostic);

impl From<hl7_core::v2::Diagnostic> for Diagnostic {
    fn from(inner: hl7_core::v2::Diagnostic) -> Diagnostic {
        Diagnostic(inner)
    }
}

impl From<Diagnostic> for hl7_core::v2::Diagnostic {
    fn from(outer: Diagnostic) -> hl7_core::v2::Diagnostic {
        outer.0
    }
}

impl Deref for Diagnostic {
    type Target = hl7_core::v2::Diagnostic;

    fn deref(&self) -> &hl7_core::v2::Diagnostic {
        &self.0
    }
}

impl DerefMut for Diagnostic {
    fn deref_mut(&mut self) -> &mut hl7_core::v2::Diagnostic {
        &mut self.0
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, f)
    }
}

impl Serialize for Diagnostic {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_struct("Diagnostic", 4)?;
        state.serialize_field("severity", &Severity(self.0.severity))?;
        state.serialize_field("kind", &DiagnosticKind(self.0.kind))?;
        state.serialize_field("path", &self.0.path)?;
        state.serialize_field("detail", &self.0.detail)?;
        state.end()
    }
}

/// A log-safe view of a [`hl7_core::v2::Diagnostic`], for serializing into a log
/// collector or a metrics pipeline.
///
/// Serializes as an object with three fields, `"severity"`, `"kind"` and
/// `"path"`, and **no `"detail"`**: for a `Header`, `ValueFormat`,
/// `StructureUnknown` or `SegmentUnknown` finding the detail can quote the
/// message. The path is [`hl7_core::v2::Diagnostic::redacted_path`], so a sender's
/// segment name in an unknown-segment finding becomes `?`. Serialize-only:
/// it is a view, and a finding cannot be rebuilt from it.
///
/// ```
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// use serde_hl7_v2::RedactedDiagnostic;
///
/// let message = hl7_core::v2::parse("MSH|^~\\&|A||||20240101||ACK^A01|1|P|2.5\rMSA|AA|1\rQQMARK|x")?;
/// let findings: Vec<RedactedDiagnostic> = message
///     .validate()
///     .into_iter()
///     .map(RedactedDiagnostic)
///     .collect();
/// let json = serde_json::to_string(&findings)?;
/// assert!(json.contains(r#""path":"?[1]""#));
/// assert!(!json.contains("MARK") && !json.contains("detail"));
/// # Ok(())
/// # }
/// ```
///
/// `Debug` and `Display` write the same redacted projection, so `{:?}`,
/// `{}` and a logging macro's `?field` are as log-safe as serializing. The
/// wrapped finding is still reachable through `.0` and `Deref`; reaching
/// for it there is a deliberate choice, not an accident of formatting.
#[derive(Clone, PartialEq, Eq)]
pub struct RedactedDiagnostic(pub hl7_core::v2::Diagnostic);

impl std::fmt::Debug for RedactedDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RedactedDiagnostic")
            .field("severity", &self.0.severity)
            .field("kind", &self.0.kind)
            .field("path", &self.0.redacted_path())
            .finish()
    }
}

impl std::fmt::Display for RedactedDiagnostic {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0.redacted())
    }
}

impl From<hl7_core::v2::Diagnostic> for RedactedDiagnostic {
    fn from(inner: hl7_core::v2::Diagnostic) -> RedactedDiagnostic {
        RedactedDiagnostic(inner)
    }
}

impl From<RedactedDiagnostic> for hl7_core::v2::Diagnostic {
    fn from(outer: RedactedDiagnostic) -> hl7_core::v2::Diagnostic {
        outer.0
    }
}

impl Deref for RedactedDiagnostic {
    type Target = hl7_core::v2::Diagnostic;

    fn deref(&self) -> &hl7_core::v2::Diagnostic {
        &self.0
    }
}

impl DerefMut for RedactedDiagnostic {
    fn deref_mut(&mut self) -> &mut hl7_core::v2::Diagnostic {
        &mut self.0
    }
}

impl Serialize for RedactedDiagnostic {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_struct("RedactedDiagnostic", 3)?;
        state.serialize_field("severity", &Severity(self.0.severity))?;
        state.serialize_field("kind", &DiagnosticKind(self.0.kind))?;
        state.serialize_field("path", &self.0.redacted_path())?;
        state.end()
    }
}

const FIELDS: &[&str] = &["severity", "kind", "path", "detail"];
const EXPECTED: &str = "a Diagnostic object with \"severity\", \"kind\", \"path\", and \"detail\"";

struct DiagnosticVisitor {
    strict: bool,
}

impl<'de> Visitor<'de> for DiagnosticVisitor {
    type Value = Diagnostic;

    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        formatter.write_str(EXPECTED)
    }

    fn visit_map<V>(self, mut map: V) -> Result<Diagnostic, V::Error>
    where
        V: MapAccess<'de>,
    {
        let mut severity: Option<Severity> = None;
        let mut kind: Option<DiagnosticKind> = None;
        let mut path: Option<Text> = None;
        let mut detail: Option<Text> = None;

        while let Some(key) = map.next_key::<MapKey<'de>>()? {
            match key.name(FIELDS) {
                "severity" => {
                    if severity.is_some() {
                        return Err(de::Error::duplicate_field("severity"));
                    }
                    severity = Some(map.next_value()?);
                }
                "kind" => {
                    if kind.is_some() {
                        return Err(de::Error::duplicate_field("kind"));
                    }
                    kind = Some(map.next_value()?);
                }
                "path" => {
                    if path.is_some() {
                        return Err(de::Error::duplicate_field("path"));
                    }
                    path = Some(map.next_value()?);
                }
                "detail" => {
                    if detail.is_some() {
                        return Err(de::Error::duplicate_field("detail"));
                    }
                    detail = Some(map.next_value()?);
                }
                _ if self.strict => {
                    return Err(unknown_field(FIELDS));
                }
                _ => {
                    let _ = map.next_value::<de::IgnoredAny>()?;
                }
            }
        }

        Ok(Diagnostic(hl7_core::v2::Diagnostic {
            severity: severity
                .ok_or_else(|| de::Error::missing_field("severity"))?
                .0,
            kind: kind.ok_or_else(|| de::Error::missing_field("kind"))?.0,
            path: path.ok_or_else(|| de::Error::missing_field("path"))?.0,
            detail: detail.ok_or_else(|| de::Error::missing_field("detail"))?.0,
        }))
    }

    /// A non-self-describing format hands the fields over in declaration
    /// order: `severity`, `kind`, `path`, `detail`.
    fn visit_seq<A>(self, mut sequence: A) -> Result<Diagnostic, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let severity: Severity = next_field(&mut sequence, 0, &self)?;
        let kind: DiagnosticKind = next_field(&mut sequence, 1, &self)?;
        let path: Text = next_field(&mut sequence, 2, &self)?;
        let detail: Text = next_field(&mut sequence, 3, &self)?;
        Ok(Diagnostic(hl7_core::v2::Diagnostic {
            severity: severity.0,
            kind: kind.0,
            path: path.0,
            detail: detail.0,
        }))
    }
}

/// A struct field as a format names it: by name, borrowed from the input when
/// possible to avoid an allocation per key, or by its index in serialization
/// order, as a format that writes integers for field names does.
pub(crate) enum MapKey<'de> {
    Name(std::borrow::Cow<'de, str>),
    Index(u64),
}

impl MapKey<'_> {
    /// The field this names among `fields`. An index past the last gives
    /// `""`, which names no field and so is an unknown one.
    pub(crate) fn name(&self, fields: &[&'static str]) -> &str {
        match self {
            MapKey::Name(name) => name,
            MapKey::Index(index) => usize::try_from(*index)
                .ok()
                .and_then(|index| fields.get(index))
                .copied()
                .unwrap_or_default(),
        }
    }
}

impl<'de> Deserialize<'de> for MapKey<'de> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct KeyVisitor;
        impl<'de> Visitor<'de> for KeyVisitor {
            type Value = MapKey<'de>;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a field name")
            }

            fn visit_borrowed_str<E: de::Error>(self, value: &'de str) -> Result<Self::Value, E> {
                Ok(MapKey::Name(std::borrow::Cow::Borrowed(value)))
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(MapKey::Name(std::borrow::Cow::Owned(value.to_owned())))
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                Ok(MapKey::Index(value))
            }
        }
        deserializer
            .deserialize_identifier(KeyVisitor)
            .map_err(|error| withhold(error, "a field name"))
    }
}

/// The field at `index` of a positional struct, or an `invalid_length` error
/// naming what was expected.
pub(crate) fn next_field<'de, T, A>(
    sequence: &mut A,
    index: usize,
    expected: &dyn de::Expected,
) -> Result<T, A::Error>
where
    T: Deserialize<'de>,
    A: SeqAccess<'de>,
{
    sequence
        .next_element()?
        .ok_or_else(|| de::Error::invalid_length(index, expected))
}

impl<'de> Deserialize<'de> for Diagnostic {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer
            .deserialize_struct("Diagnostic", FIELDS, DiagnosticVisitor { strict: false })
            .map_err(|error| withhold(error, EXPECTED))
    }
}

impl<'de> Deserialize<'de> for Strict<Diagnostic> {
    /// See [`Strict`] (rule S13): an unrecognized key is an
    /// error, which does not quote the key, rather than being ignored.
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        deserializer
            .deserialize_struct("Diagnostic", FIELDS, DiagnosticVisitor { strict: true })
            .map(Strict)
            .map_err(|error| withhold(error, EXPECTED))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Diagnostic {
        Diagnostic(hl7_core::v2::Diagnostic {
            severity: hl7_core::v2::Severity::Error,
            kind: hl7_core::v2::validate::Kind::ValueFormat,
            path: "OBX[1]-5[1]".to_string(),
            detail: "NM holds letters".to_string(),
        })
    }

    #[test]
    fn redacted_diagnostics_omit_the_detail_and_the_segment_name() {
        let quoted = RedactedDiagnostic(hl7_core::v2::Diagnostic {
            severity: hl7_core::v2::Severity::Error,
            kind: hl7_core::v2::validate::Kind::ValueFormat,
            path: "OBX[1]-5[1]".to_string(),
            detail: "\"MARKVALUE\" is not a valid NM value".to_string(),
        });
        assert_eq!(
            serde_json::to_string(&quoted).unwrap(),
            r#"{"severity":"Error","kind":"ValueFormat","path":"OBX[1]-5[1]"}"#
        );
        assert_eq!(quoted.path, "OBX[1]-5[1]"); // Deref reaches the finding
        let mut unknown = RedactedDiagnostic::from(quoted.0.clone());
        unknown.kind = hl7_core::v2::validate::Kind::SegmentUnknown;
        unknown.path = "QQMARK[2]".to_string();
        let json = serde_json::to_string(&unknown).unwrap();
        assert!(
            json.contains(r#""path":"?[2]""#) && !json.contains("MARK"),
            "{json}"
        );
        let back: hl7_core::v2::Diagnostic = unknown.into();
        assert_eq!(back.path, "QQMARK[2]");
    }

    #[test]
    fn redacted_diagnostics_format_without_message_text() {
        let finding = RedactedDiagnostic(hl7_core::v2::Diagnostic {
            severity: hl7_core::v2::Severity::Warning,
            kind: hl7_core::v2::validate::Kind::SegmentUnknown,
            path: "QQMARK[2]".to_string(),
            detail: "MARKVALUE".to_string(),
        });
        for written in [
            format!("{finding:?}"),
            format!("{finding:#?}"),
            finding.to_string(),
        ] {
            assert!(!written.contains("MARK"), "{written}");
            assert!(written.contains("?[2]"), "{written}");
        }
        assert_eq!(finding.to_string(), "warning segment-unknown ?[2]");
    }

    #[test]
    fn round_trips_a_diagnostic() {
        let json = serde_json::to_string(&sample()).unwrap();
        assert_eq!(
            json,
            r#"{"severity":"Error","kind":"ValueFormat","path":"OBX[1]-5[1]","detail":"NM holds letters"}"#
        );
        let back: Diagnostic = serde_json::from_str(&json).unwrap();
        assert_eq!(back, sample());
    }

    #[test]
    fn round_trips_real_findings() {
        let message = hl7_core::v2::parse(
            "MSH|^~\\&|LAB||EPIC||20240101||ORU^R01|1|P|2.5\rZZZ|1\rOBX|1|NM|X||abc",
        )
        .unwrap();
        let findings: Vec<Diagnostic> = message.validate().into_iter().map(Diagnostic).collect();
        assert_ne!(findings.len(), 0);
        let json = serde_json::to_string(&findings).unwrap();
        let back: Vec<Diagnostic> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, findings);
    }

    #[test]
    fn rejects_a_missing_field() {
        let err =
            serde_json::from_str::<Diagnostic>(r#"{"severity":"Error","kind":"Header","path":""}"#)
                .unwrap_err();
        assert!(err.to_string().contains("detail"), "{err}");
        let err = serde_json::from_str::<Diagnostic>(r#"{"kind":"Header","path":"","detail":""}"#)
            .unwrap_err();
        assert!(err.to_string().contains("severity"), "{err}");
    }

    #[test]
    fn rejects_a_duplicate_field() {
        let err = serde_json::from_str::<Diagnostic>(
            r#"{"severity":"Error","severity":"Warning","kind":"Header","path":"","detail":""}"#,
        )
        .unwrap_err();
        assert!(err.to_string().contains("duplicate"), "{err}");
        for duplicate in [
            r#"{"severity":"Error","kind":"Header","kind":"ValueFormat","path":"","detail":""}"#,
            r#"{"severity":"Error","kind":"Header","path":"a","path":"b","detail":""}"#,
            r#"{"severity":"Error","kind":"Header","path":"","detail":"a","detail":"b"}"#,
        ] {
            let err = serde_json::from_str::<Diagnostic>(duplicate).unwrap_err();
            assert!(err.to_string().contains("duplicate"), "{err}");
        }
    }

    #[test]
    fn ignores_unknown_fields() {
        let json =
            r#"{"severity":"Warning","kind":"SegmentUnknown","path":"ZZZ","detail":"x","extra":1}"#;
        let back: Diagnostic = serde_json::from_str(json).unwrap();
        assert_eq!(back.kind, hl7_core::v2::validate::Kind::SegmentUnknown);
    }

    #[test]
    fn strict_rejects_an_unknown_field() {
        let json =
            r#"{"severity":"Warning","kind":"SegmentUnknown","path":"ZZZ","detail":"x","extra":1}"#;
        let err = serde_json::from_str::<Strict<Diagnostic>>(json).unwrap_err();
        assert!(err.to_string().contains("unknown field"), "{err}");
        assert!(!err.to_string().contains("extra"), "{err}");
    }

    #[test]
    fn strict_still_requires_every_field_the_plain_type_does() {
        let err =
            serde_json::from_str::<Strict<Diagnostic>>(r#"{"severity":"Error"}"#).unwrap_err();
        assert!(err.to_string().contains("kind"), "{err}");
    }

    #[test]
    fn deref_and_display_reach_the_inner_value() {
        let diagnostic = sample();
        assert_eq!(diagnostic.path, "OBX[1]-5[1]");
        assert_eq!(diagnostic.to_string(), diagnostic.0.to_string());
        let error = serde_json::from_str::<Diagnostic>("[]").unwrap_err();
        assert!(error.to_string().contains("Diagnostic object"), "{error}");
        assert!(serde_json::from_str::<MapKey>("true").is_err());
        let escaped: MapKey = serde_json::from_str(r#""\u006b""#).unwrap();
        assert_eq!(escaped.name(&[]), "k");
    }

    #[test]
    fn covers_serialization_and_deserialization_error_paths() {
        let diag = sample();
        let full = serde_json::to_vec(&diag).unwrap();
        for limit in 0..full.len() {
            let mut buf = vec![0_u8; limit];
            assert!(serde_json::to_writer(buf.as_mut_slice(), &diag).is_err());
        }
        let redacted = RedactedDiagnostic(diag.0.clone());
        let full_red = serde_json::to_vec(&redacted).unwrap();
        for limit in 0..full_red.len() {
            let mut buf = vec![0_u8; limit];
            assert!(serde_json::to_writer(buf.as_mut_slice(), &redacted).is_err());
        }

        for bad in [
            "{1:2}",
            r#"{"severity":1}"#,
            r#"{"kind":1}"#,
            r#"{"path":1}"#,
            r#"{"detail":1}"#,
            r#"{"extra":invalid}"#,
            r#"{"severity":"Error","kind":"Header","detail":"x"}"#,
            r#"["Error","Header"]"#,
            r#"["Error","Header","P"]"#,
        ] {
            assert!(serde_json::from_str::<Diagnostic>(bad).is_err(), "{bad}");
        }
    }
}

#[cfg(test)]
mod map_key_tests {
    use super::*;
    use serde::de::{IntoDeserializer, value::Error};

    // A format can consult the visitor before our error redaction runs.
    // The public wrong-type error uses a separate, fixed description.
    #[test]
    fn the_key_visitor_describes_the_expected_input() {
        struct Probe;

        impl<'de> Deserializer<'de> for Probe {
            type Error = Error;

            fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Error> {
                let expected: &dyn de::Expected = &visitor;
                assert_eq!(expected.to_string(), "a field name");
                visitor.visit_borrowed_str("key")
            }

            serde::forward_to_deserialize_any! {
                bool i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 char str string bytes
                byte_buf option unit unit_struct newtype_struct seq tuple tuple_struct
                map struct enum identifier ignored_any
            }
        }

        assert_eq!(MapKey::deserialize(Probe).unwrap().name(&[]), "key");
    }

    #[test]
    fn a_key_that_is_not_text_says_what_was_expected() {
        let flag: serde::de::value::BoolDeserializer<Error> = true.into_deserializer();
        let error = MapKey::deserialize(flag)
            .err()
            .expect("a boolean is not a field name");
        assert!(error.to_string().contains("a field name"), "{error}");
    }
}
