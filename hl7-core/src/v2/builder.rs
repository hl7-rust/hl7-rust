//! Building a message from nothing.
//!
//! Reading is the common case, but a system that reads HL7® usually has to
//! answer in it too — an `ACK` at minimum. A [`Builder`] starts from a
//! well-formed MSH header for a chosen release and adds segments and
//! values from there.
//!
//! Errors are collected rather than returned at each step, so a chain of
//! calls stays a chain and [`Builder::build`] reports what went wrong. The
//! builder takes no timestamp from the clock and invents no control ID:
//! both are the caller's, because a message that made up its own would be
//! untraceable and untestable.

use crate::v2::message::{SegmentSelection, encode_text};
use crate::v2::{Error, Message, Options, Version};
use std::sync::Arc;

/// Assemble a message segment by segment; see the module documentation.
///
/// ```
/// use hl7_core::v2::{Builder, Version};
///
/// let message = Builder::new(Version::V2_5)?
///     .message_type("ADT", "A01")
///     .control_id("MSG00001")
///     .timestamp("20240101093851")
///     .sending("HIS", "HOSPITAL")
///     .receiving("EPIC", "CLINIC")
///     .segment("EVN")
///     .set("EVN-1", "A01")
///     .segment("PID")
///     .set("PID-3.1", "241900")
///     .set("PID-5.1.1", "SMITH")
///     .set("PID-5.2", "JOHN")
///     .build()?;
///
/// assert_eq!(message.structure_id(), "ADT_A01");
/// assert!(message.to_er7().contains("PID|||241900||SMITH^JOHN"));
/// # Ok::<(), hl7_core::v2::Error>(())
/// ```
#[derive(Debug)]
pub struct Builder {
    message: Message,
    failures: Vec<Error>,
    selection: SegmentSelection,
}

impl Builder {
    /// Start a message for `version`, with the standard delimiters
    /// (`|^~\&`), a processing ID of `P` (production), and MSH-12 set.
    ///
    /// Everything else — message type, control ID, timestamp, sender,
    /// receiver — is empty until set, and MSH-9 and MSH-10 being empty is
    /// exactly what [`Message::validate`] reports, so a half-built message
    /// says so rather than looking finished.
    /// # Errors
    ///
    /// [`Error::Dictionary`] when the release's bundled dictionary does not
    /// load (see [`Version::dictionary`]), or the error parsing the
    /// builder's own header, which a test proves well formed for every
    /// release. Either would mean the crate shipped a defect; it is
    /// reported, never a panic.
    pub fn new(version: Version) -> Result<Builder, Error> {
        Self::start(version, &Options::new())
    }

    /// Start a message for `version`, read through `dictionary` — the
    /// schema-mode counterpart of [`Builder::new`].
    /// # Errors
    ///
    /// The error parsing the builder's own header through `dictionary`, as
    /// for [`Builder::new`].
    pub fn with_dictionary(
        version: Version,
        dictionary: Arc<crate::v2::Dictionary>,
    ) -> Result<Builder, Error> {
        Self::start(version, &Options::new().with_dictionary(dictionary))
    }

    fn start(version: Version, options: &Options) -> Result<Builder, Error> {
        let header = format!("MSH|^~\\&|||||||||P|{version}");
        let message = crate::v2::parse_with_options(&header, options)?;
        Ok(Builder::from_message(message))
    }

    /// Start from an existing message, to add to it or answer it.
    #[must_use]
    pub fn from_message(message: Message) -> Builder {
        Builder {
            message,
            failures: Vec::new(),
            selection: SegmentSelection::ByPath,
        }
    }

    /// Replace MSH-9 using the message code and trigger event, e.g. `("ADT",
    /// "A01")`. The structure ID (MSH-9.3) is filled in from the
    /// dictionary, so `ADT^A04` correctly declares `ADT_A01` — but only
    /// for a release whose MSH-9 has a third component (2.3.1 onwards);
    /// 2.1, 2.2, and 2.3 get the two-component form they define.
    #[must_use]
    pub fn message_type(self, code: &str, trigger: &str) -> Builder {
        let dictionary = self.message.dictionary();
        let has_structure = dictionary
            .field_type("MSH", 9)
            .and_then(|data_type| dictionary.composite_components(data_type))
            .is_some_and(|components| components.len() >= 3);
        let structure = has_structure.then(|| dictionary.structure_id(code, trigger));
        let separators = self.message.separators();
        let mut field = encode_text(code, separators).into_owned();
        if !trigger.is_empty() || structure.is_some() {
            field.push(separators.component);
            field.push_str(&encode_text(trigger, separators));
            if let Some(structure) = structure.as_deref() {
                field.push(separators.component);
                field.push_str(&encode_text(structure, separators));
            }
        }
        self.set_er7("MSH[1]-9", &field)
    }

    /// Set MSH-10, the message control ID: the sender's own identifier for
    /// this message, which the receiver echoes in its acknowledgement.
    #[must_use]
    pub fn control_id(self, id: &str) -> Builder {
        self.set("MSH[1]-10", id)
    }

    /// Set MSH-7, the date and time the message was sent, as HL7 writes it
    /// (`YYYYMMDDHHMMSS`, optionally with a fraction and an offset).
    #[must_use]
    pub fn timestamp(self, timestamp: &str) -> Builder {
        self.set("MSH[1]-7", timestamp)
    }

    /// Set MSH-3 and MSH-4, the sending application and facility.
    #[must_use]
    pub fn sending(self, application: &str, facility: &str) -> Builder {
        self.set("MSH[1]-3.1", application)
            .set("MSH[1]-4.1", facility)
    }

    /// Set MSH-5 and MSH-6, the receiving application and facility.
    #[must_use]
    pub fn receiving(self, application: &str, facility: &str) -> Builder {
        self.set("MSH[1]-5.1", application)
            .set("MSH[1]-6.1", facility)
    }

    /// Set the processing ID in MSH-11.1 (`P` production, `T` training, or
    /// `D` debugging), preserving the processing mode in MSH-11.2.
    #[must_use]
    pub fn processing_id(self, id: &str) -> Builder {
        self.set("MSH[1]-11.1", id)
    }

    /// Append a segment with [`Message::append_segment`]. Until the next
    /// `segment` or [`Builder::encode`],
    /// [`Builder::set`] and [`Builder::set_er7`] write to this occurrence
    /// when the path names it without an index. An explicit occurrence such
    /// as `OBX[1]-5` always selects the specified segment.
    ///
    /// A name `append_segment` refuses is reported by [`Builder::build`].
    #[must_use]
    pub fn segment(mut self, name: &str) -> Builder {
        self.failures
            .extend(self.message.append_segment(name).err());
        self.selection = SegmentSelection::Appended;
        self
    }

    /// Set a value, escaping delimiters in it; see [`Message::set`].
    #[must_use]
    pub fn set(self, path: &str, value: &str) -> Builder {
        let encoded = encode_text(value, self.message.separators());
        self.set_er7(path, &encoded)
    }

    /// Set a value from text that is already ER7-encoded; see
    /// [`Message::set_er7`].
    #[must_use]
    pub fn set_er7(mut self, path: &str, er7_text: &str) -> Builder {
        self.failures.extend(
            self.message
                .set_er7_with_selection(path, er7_text, self.selection)
                .err(),
        );
        self
    }

    /// Write a [`crate::v2::ToHl7`] value's fields into the message being
    /// built. Encoding uses whole-message paths and ends the current segment
    /// selection, since an encoder can also add or remove segments.
    #[must_use]
    pub fn encode(mut self, value: &impl crate::v2::ToHl7) -> Builder {
        self.selection = SegmentSelection::ByPath;
        if let Err(error) = value.to_hl7(&mut self.message) {
            self.failures.push(error);
        }
        self
    }

    /// Finish, returning the message, or the first error a step hit.
    /// # Errors
    ///
    /// The first [`Error`] recorded while building — a path that could not
    /// be written, reported here rather than at the call that caused it, so
    /// a chain of setters reads as one expression.
    pub fn build(self) -> Result<Message, Error> {
        match self.failures.into_iter().next() {
            Some(error) => Err(error),
            None => Ok(self.message),
        }
    }

    /// Finish, and reject a message that does not pass validation. Use it
    /// for an outbound message, where sending something malformed costs
    /// more than noticing here.
    /// # Errors
    ///
    /// As [`Builder::build`], and additionally when the final MSH-12 is
    /// missing or unreadable, its dictionary cannot load, or validation
    /// fails. Explicit version and dictionary overrides still apply.
    pub fn build_valid(self) -> Result<Message, Error> {
        let message = self.build()?;
        let options = message.overrides().strict();
        Message::from_raw(message.into_raw(), &options)
    }
}

/// Build an `ACK` acknowledging `message`, in the release `message` speaks.
///
/// The reply uses the received message's dictionary and separators. It swaps
/// the complete sending and receiving application and facility fields and
/// copies the complete processing ID (MSH-11). MSA-2 echoes the received
/// control ID (MSH-10) as it was written, so the sender can match the reply to
/// the request. Only an MLLP framing byte in it is rewritten, as an escape.
/// The caller supplies the reply's own control ID and timestamp.
///
/// # Errors
///
/// [`Error::MissingMsh`] if `message` has no MSH header, which a parsed
/// message always has. [`Error::MissingField`] for `MSH-10` when the
/// message has no control ID, because a reply with an empty MSA-2 matches no
/// request. Also an error from [`Builder::with_dictionary`].
///
/// ```
/// let message = hl7_core::v2::parse("MSH|^~\\&|LAB|L|EPIC|E|20240101||ORU^R01|99|P|2.5\rPID|1")?;
/// let ack = hl7_core::v2::builder::acknowledge(&message, "AA", "ACK00001", "20240101093900")?.build()?;
/// assert_eq!(ack.get("MSA-2")?.as_deref(), Some("99"));
/// // The answer goes back where it came from.
/// assert_eq!(ack.get("MSH-5.1")?.as_deref(), Some("LAB"));
/// # Ok::<(), hl7_core::v2::Error>(())
/// ```
pub fn acknowledge(
    message: &Message,
    code: &str,
    control_id: &str,
    timestamp: &str,
) -> Result<Builder, Error> {
    let value = |path: &str| message.get(path).ok().flatten().unwrap_or_default();
    let version = message.version();
    let received = message.raw().header().ok_or(Error::MissingMsh)?;
    let echoed = received
        .field(10)
        .filter(|field| holds_value(field, message.separators()))
        .ok_or_else(|| Error::MissingField {
            path: "MSH-10".to_string(),
        })?;
    let mut builder = Builder::start(version, &message.overrides())?;
    let reply = builder.message.raw_mut();
    reply.separators = *message.separators();
    // Copy the parsed fields so that routing identities and the processing
    // mode retain their original component boundaries and escapes.
    let header = reply.segments.first_mut().ok_or(Error::MissingMsh)?;
    for (number, field) in (1..).zip(&mut header.fields) {
        let source = match number {
            1 | 2 | 11 => number,
            3 => 5,
            4 => 6,
            5 => 3,
            6 => 4,
            _ => continue,
        };
        *field = received.field(source).cloned().unwrap_or_default();
    }
    builder = builder.set("MSH[1]-12", &version.to_string());
    builder = builder
        .message_type("ACK", &value("MSH[1]-9.2"))
        .control_id(control_id)
        .timestamp(timestamp)
        .segment("MSA")
        .set("MSA-1", code);
    // Copied rather than decoded and written again, so that the sender finds
    // the control ID it wrote.
    builder
        .message
        .raw_mut()
        .segments
        .last_mut()
        .into_iter()
        .for_each(|msa| {
            msa.fields.resize_with(2, Default::default);
            msa.fields
                .iter_mut()
                .skip(1)
                .for_each(|field| *field = without_framing_bytes(echoed, message.separators()));
        });
    Ok(builder)
}

/// Whether `field` holds anything but empty and explicit-null values.
fn holds_value(field: &er7::Field, separators: &er7::Separators) -> bool {
    field
        .repetitions
        .iter()
        .flat_map(|repetition| &repetition.components)
        .flat_map(|component| &component.subcomponents)
        .any(|leaf| !leaf.value(separators).trim().is_empty())
}

/// `field` as written, except that the two bytes MLLP frames with become
/// escapes, as in every value this crate writes.
fn without_framing_bytes(field: &er7::Field, separators: &er7::Separators) -> er7::Field {
    let mut field = field.clone();
    let leaves = field
        .repetitions
        .iter_mut()
        .flat_map(|repetition| &mut repetition.components)
        .flat_map(|component| &mut component.subcomponents);
    for leaf in leaves {
        for (byte, hex) in [('\x0b', "0B"), ('\x1c', "1C")] {
            if leaf.raw.contains(byte) {
                let mut escape = String::new();
                er7::escape::Escape::Hex(hex).write_er7(&mut escape, separators);
                leaf.raw = leaf.raw.replace(byte, &escape);
            }
        }
    }
    field
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_message_from_nothing() {
        let message = Builder::new(Version::V2_5)
            .unwrap()
            .message_type("ADT", "A01")
            .control_id("1")
            .timestamp("20240101093851")
            .segment("EVN")
            .set("EVN-1", "A01")
            .segment("PID")
            .set("PID-3.1", "241900")
            .segment("PV1")
            .set("PV1-2", "I")
            .build()
            .unwrap();
        assert_eq!(message.version(), Version::V2_5);
        assert_eq!(message.structure_id(), "ADT_A01");
        assert_eq!(message.get("PID-3.1").unwrap().as_deref(), Some("241900"));
        // Built messages are valid messages.
        assert_eq!(message.validate(), []);
        // And they parse back to themselves.
        let text = message.to_er7();
        assert_eq!(crate::v2::parse(&text).unwrap().to_er7(), text);
    }

    #[test]
    fn header_helpers_always_edit_the_opening_msh() {
        let message = Builder::new(Version::V2_5)
            .unwrap()
            .segment("MSH")
            .set("MSH-10", "second")
            .sending("sender", "origin")
            .receiving("receiver", "destination")
            .message_type("ACK", "A01")
            .control_id("first")
            .timestamp("20260814")
            .processing_id("T")
            .build()
            .unwrap();
        assert_eq!(
            message.segment("MSH").unwrap().to_er7(message.separators()),
            "MSH|^~\\&|sender|origin|receiver|destination|20260814||ACK^A01^ACK|first|T|2.5"
        );
        assert_eq!(message.get("MSH[2]-10").unwrap().as_deref(), Some("second"));
    }

    #[test]
    fn changing_message_type_replaces_the_entire_field() {
        for (version, expected_type) in [("2.3", "ADT_A08"), ("2.3.1", "ADT_A08_ADT!S!A01")] {
            // The component separator is also a literal character in the structure ID.
            let header = |message_type: &str| {
                format!("MSH#_%!@#LAB####20260814##{message_type}#CTRL#P#{version}")
            };
            let original = crate::v2::parse(&header("ORU_R01_OLD_extra%other")).unwrap();
            let edited = Builder::from_message(original)
                .message_type("ADT", "A08")
                .build()
                .unwrap();
            assert_eq!(edited.structure_id(), "ADT_A01", "v{version}");
            assert_eq!(edited.to_er7(), header(expected_type), "v{version}");
            assert_eq!(
                crate::v2::parse(&edited.to_er7()).unwrap().structure_id(),
                "ADT_A01"
            );
        }
    }

    #[test]
    fn message_type_escapes_code_and_trigger_as_separate_values() {
        let edited = Builder::new(Version::V2_5)
            .unwrap()
            .message_type("X~Y", "A^B")
            .build()
            .unwrap();
        let reread = crate::v2::parse(&edited.to_er7()).unwrap();
        assert_eq!(reread.get("MSH-9.1").unwrap().as_deref(), Some("X~Y"));
        assert_eq!(reread.get("MSH-9.2").unwrap().as_deref(), Some("A^B"));
        assert_eq!(reread.structure_id(), "X~Y_A^B");
    }

    #[test]
    fn resolves_the_structure_id_through_the_dictionary() {
        let message = Builder::new(Version::V2_5)
            .unwrap()
            .message_type("ADT", "A08")
            .build()
            .unwrap();
        assert_eq!(message.get("MSH-9.3").unwrap().as_deref(), Some("ADT_A01"));
    }

    #[test]
    fn writes_the_structure_component_only_where_the_release_has_one() {
        for &version in crate::v2::version::ALL {
            let received =
                format!("MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814||ORU^R01|99|P|{version}\rPID|1");
            let message = crate::v2::parse(&received).unwrap();
            let ack = acknowledge(&message, "AA", "A1", "20260814080100")
                .unwrap()
                .build()
                .unwrap();
            let structure = ack.get("MSH-9.3").unwrap();
            if version < Version::V2_3_1 {
                assert_eq!(structure, None, "{version}");
                assert!(ack.to_er7().contains("|ACK^R01|"), "{version}");
            } else {
                assert_eq!(structure.as_deref(), Some("ACK"), "{version}");
            }
            assert_eq!(ack.validate(), [], "{version}");
        }
    }

    #[test]
    fn reports_the_first_failure_at_build_time() {
        let error = Builder::new(Version::V2_5)
            .unwrap()
            .set("PID-3.1", "241900") // no PID segment yet
            .build()
            .unwrap_err();
        assert!(matches!(error, Error::NoSuchSegment { .. }), "{error}");
    }

    #[test]
    fn alternate_constructors_and_fallible_steps_are_exercised() {
        struct Invalid;
        impl crate::v2::ToHl7 for Invalid {
            fn to_hl7(&self, message: &mut Message) -> Result<(), Error> {
                message.set("PID-1", "1")
            }
        }

        let message = Builder::with_dictionary(Version::V2_5, Version::V2_5.dictionary().unwrap())
            .unwrap()
            .message_type("ACK", "A01")
            .control_id("1")
            .build()
            .unwrap();
        assert_eq!(message.structure_id(), "ACK");
        assert!(Builder::from_message(message).build().is_ok());
        assert!(
            Builder::new(Version::V2_5)
                .unwrap()
                .encode(&Invalid)
                .build()
                .is_err()
        );
        assert!(
            Builder::new(Version::V2_5)
                .unwrap()
                .set_er7("PID-0", "already\\F\\encoded")
                .build()
                .is_err()
        );
    }

    #[test]
    fn build_valid_resolves_the_final_release() {
        let ack = |builder: Builder| {
            builder
                .message_type("ACK", "A01")
                .control_id("1")
                .set_er7("MSH-7", "20260101^D")
                .segment("MSA")
                .set("MSA-1", "AA")
                .set("MSA-2", "1")
        };
        let start = || ack(Builder::new(Version::V2_5).unwrap());
        let original = start().build_valid().unwrap();
        assert_eq!(original.version(), Version::V2_5);
        assert!(matches!(
            start().set("MSH-12", "").build_valid(),
            Err(Error::MissingVersion)
        ));
        assert!(matches!(
            start().set("MSH-12", "bad").build_valid(),
            Err(Error::BadVersion(_))
        ));
        assert!(matches!(start().set("MSH-12", "2.6").build_valid(),
            Err(Error::Invalid(errors)) if errors.iter().any(|d| d.path == "MSH[1]-7[1]")));
        let updated = start()
            .set("MSH-12", "2.6")
            .timestamp("20260101")
            .build_valid()
            .unwrap();
        assert_eq!(updated.version(), Version::V2_6);
        assert!(crate::v2::parse_with_options(&updated.to_er7(), &Options::new().strict()).is_ok());

        let forced = Options::new().with_version(Version::V2_5);
        let source = crate::v2::parse_with_options(&original.to_er7(), &forced).unwrap();
        let kept = Builder::from_message(source)
            .set("MSH-12", "2.6")
            .build_valid()
            .unwrap();
        assert_eq!(kept.version(), Version::V2_5);
        assert!(matches!(
            Builder::from_message(kept).set("MSH-12", "").build_valid(),
            Err(Error::MissingVersion)
        ));

        let dictionary = Version::V2_5.dictionary().unwrap();
        let custom = ack(Builder::with_dictionary(Version::V2_5, Arc::clone(&dictionary)).unwrap())
            .set("MSH-12", "2.6")
            .build_valid()
            .unwrap();
        assert_eq!(custom.version(), Version::V2_6);
        assert!(std::ptr::eq(custom.dictionary(), dictionary.as_ref()));
    }

    #[test]
    fn build_valid_rejects_an_incomplete_message() {
        // No message type and no control ID: not something to send.
        let error = Builder::new(Version::V2_5)
            .unwrap()
            .build_valid()
            .unwrap_err();
        assert!(matches!(&error, Error::Invalid(diagnostics) if diagnostics.len() == 2));
    }

    #[test]
    fn acknowledges_a_message() {
        let message = crate::v2::parse(
            "MSH|^~\\&|LAB|LAB1|EPIC|CLINIC|20240101||ORU^R01|99|P|2.5\rPID|1\rOBR|1\rOBX|1|NM|X||7",
        )
        .unwrap();
        let ack = acknowledge(&message, "AA", "ACK1", "20240101093900")
            .unwrap()
            .build_valid()
            .unwrap();
        assert_eq!(ack.structure_id(), "ACK");
        assert_eq!(ack.get("MSA-1").unwrap().as_deref(), Some("AA"));
        assert_eq!(ack.get("MSA-2").unwrap().as_deref(), Some("99"));
        assert_eq!(ack.get("MSH-5.1").unwrap().as_deref(), Some("LAB"));
        assert_eq!(ack.get("MSH-6.1").unwrap().as_deref(), Some("LAB1"));
        assert_eq!(ack.get("MSH-3.1").unwrap().as_deref(), Some("EPIC"));
    }

    #[test]
    fn swaps_complete_routing_fields() {
        let message = crate::v2::parse(concat!(
            "MSH|^~\\&|LAB^1.2.3^ISO|SITE^1.2.4^ISO",
            "|EHR^urn:ehr^URI|^1.2.5^ISO|20260814||ORU^R01|MSG1|P|2.5",
        ))
        .unwrap();
        let ack = acknowledge(&message, "AA", "ACK1", "20260814")
            .unwrap()
            .build_valid()
            .unwrap();
        let received = message.segment("MSH").unwrap();
        let sent = ack.segment("MSH").unwrap();
        for (from, to) in [(3, 5), (4, 6), (5, 3), (6, 4)] {
            assert_eq!(sent.field(to), received.field(from), "MSH-{to}");
        }
    }

    #[test]
    fn acknowledges_in_the_senders_release() {
        let message =
            crate::v2::parse("MSH|^~\\&|LAB|L|EPIC|E|20240101||ORU^R01|99|P|2.3\rPID|1").unwrap();
        let ack = acknowledge(&message, "AE", "1", "20240101")
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(ack.version(), Version::V2_3);
        assert_eq!(ack.get("MSH-12").unwrap().as_deref(), Some("2.3"));
    }

    #[test]
    fn message_type_omits_trailing_caret_and_timestamp_replaces_whole_msh_7() {
        let bare = Builder::new(Version::V2_3)
            .unwrap()
            .message_type("ACK", "")
            .build()
            .unwrap();
        assert_eq!(bare.get("MSH-9").unwrap().as_deref(), Some("ACK"));

        let existing =
            crate::v2::parse("MSH|^~\\&|A||B||20240101^S||ADT^A01|1|P|2.5\rEVN|A01").unwrap();
        let updated = Builder::from_message(existing)
            .timestamp("20260814120000")
            .build()
            .unwrap();
        assert_eq!(
            updated.get("MSH-7").unwrap().as_deref(),
            Some("20260814120000")
        );
        assert!(
            Builder::new(Version::V2_5)
                .unwrap()
                .set("BAD[", "x")
                .build_valid()
                .is_err()
        );
    }

    #[test]
    fn a_message_without_a_control_id_is_not_acknowledged() {
        for control_id in ["", "\"\"", "^", "  "] {
            let received = format!(
                "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814||ORU^R01|{control_id}|P|2.5\rPID|1"
            );
            let message = crate::v2::parse(&received).unwrap();
            let result = acknowledge(&message, "AA", "A1", "20260814080100").map(|_| ());
            assert_eq!(
                result,
                Err(Error::MissingField {
                    path: "MSH-10".to_string()
                }),
                "{control_id:?}"
            );
        }
    }

    #[test]
    fn msa_2_echoes_the_control_id_as_received() {
        for control_id in [
            "99",
            "A^B&C",
            "ID~2",
            r"A\X41\B",
            r"A\H\B",
            r"A\Zlocal\",
            r"X\T\Y",
            "\"q\"",
        ] {
            let received = format!(
                "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814||ORU^R01|{control_id}|P|2.5\rPID|1"
            );
            let message = crate::v2::parse(&received).unwrap();
            let ack = acknowledge(&message, "AA", "A1", "20260814080100")
                .unwrap()
                .build()
                .unwrap();
            assert!(
                ack.to_er7().ends_with(&format!("\rMSA|AA|{control_id}")),
                "{control_id:?}: {}",
                ack.to_er7()
            );
        }
    }

    #[test]
    fn msa_2_never_carries_a_framing_byte() {
        let received = "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814||ORU^R01|A\x1c1\x0b|P|2.5\rPID|1";
        let message = crate::v2::parse(received).unwrap();
        let ack = acknowledge(&message, "AA", "A1", "20260814080100")
            .unwrap()
            .build()
            .unwrap();
        assert!(
            ack.to_er7().ends_with(r"MSA|AA|A\X1C\1\X0B\"),
            "{}",
            ack.to_er7()
        );
    }
}
