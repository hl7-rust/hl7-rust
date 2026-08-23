//! Deny-by-default redaction for HL7 v2 messages in ER7 (pipe-hat)
//! encoding.
//!
//! An HL7 v2 message is almost entirely patient detail. A process that logs
//! one — to find a failure, to trace a flow, to answer "what happened to
//! the message the ward is asking about?" — is putting clinical data into a
//! store that is queried far more widely, and retained far longer, than the
//! message store it came from. This crate is what goes between.
//!
//! # The rule is deny by default
//!
//! Every field of every segment is masked unless a [`Policy`] names it.
//! That is the opposite of the usual shape, where a list of sensitive
//! fields is redacted and everything else passes — and the difference is
//! what happens when a sender adds a field. Under an allow-list, an
//! unforeseen field is masked. Under a deny-list, it is published.
//!
//! [`Policy::routing_metadata`] is the built-in answer: ten `MSH` fields —
//! the routing and metadata a support engineer needs to find one message
//! among millions — and nothing else, from any segment.
//!
//! # Shape survives, content does not
//!
//! Field *positions* are preserved: an empty field stays empty and a
//! populated one becomes the mask. That keeps visible which segments
//! arrived, how many fields each carried, and where the gaps are — which is
//! most of what a structural problem looks like, without any of the
//! content.
//!
//! ```
//! use hl7_2_redact::redact;
//!
//! // PID-2 is empty and PID-3 is not; both stay where they are.
//! assert_eq!(redact("MSH|^~\\&|A\rPID|1||X"), "MSH|^~\\&|A\rPID|***||***");
//! ```
//!
//! # What this is not
//!
//! **Not a de-identification tool.** It is a positional editor. It cannot
//! find an identifier written into a free-text `NTE` segment that a policy
//! allows, and it has no opinion about whether what survives is anonymous
//! enough for a given purpose — that is a judgement about a whole data set,
//! made by a person.
//!
//! **Not a parser.** It never rejects a message, never allocates
//! proportional to a declared length, and never panics on arbitrary bytes.
//! Anything it cannot recognise as ER7 is masked whole rather than
//! inspected, because the content of an unrecognised payload is by
//! definition unknown. Those properties matter because the caller is
//! usually an ingress process logging whatever arrived on a socket.
//!
//! # Examples
//!
//! The default policy, which is what most callers want:
//!
//! ```
//! use hl7_2_redact::redact;
//!
//! let message = "MSH|^~\\&|252|252|100|100|20260729095037|SEC|ADT^A28^ADT_A05|MSG1|P|2.5\r\
//!                PID|1||B0000010612^^^328^PI||SURNAME^FORENAME||20010909|M";
//!
//! let redacted = redact(message);
//!
//! // Routing metadata survives, so the message is still findable.
//! assert!(redacted.contains("|252|252|100|100|20260729095037|"));
//! assert!(redacted.contains("ADT^A28^ADT_A05"));
//! // The patient does not.
//! assert!(!redacted.contains("SURNAME"));
//! assert!(!redacted.contains("B0000010612"));
//! // MSH-8, the security field, is not on the allow-list.
//! assert!(!redacted.contains("SEC"));
//! ```
//!
//! A policy of your own — here, additionally keeping the event type in
//! `EVN-1`:
//!
//! ```
//! use hl7_2_redact::Policy;
//!
//! let policy = Policy::routing_metadata().keep("EVN", [1]);
//! let redacted = policy.redact("MSH|^~\\&|A\rEVN|A28|20260729095037");
//!
//! assert!(redacted.contains("EVN|A28|***"));
//! ```

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use std::borrow::Cow;
use std::collections::BTreeMap;

/// What a masked value is replaced with, unless a policy says otherwise.
///
/// Three asterisks. Short enough not to bloat a log line, and distinct
/// enough from a real value to be obvious at a glance.
pub const DEFAULT_MASK: &str = "***";

/// The `MSH` field numbers [`Policy::routing_metadata`] keeps, in HL7's own
/// 1-based numbering.
///
/// Chosen for being routing and metadata rather than content:
///
/// | | |
/// |---|---|
/// | `MSH-2` | encoding characters — needed to parse the message at all |
/// | `MSH-3`, `MSH-4` | sending application and facility |
/// | `MSH-5`, `MSH-6` | receiving application and facility |
/// | `MSH-7` | date and time of the message |
/// | `MSH-9` | message type |
/// | `MSH-10` | message control id |
/// | `MSH-11` | processing id |
/// | `MSH-12` | version id |
///
/// `MSH-8` (security) is deliberately absent. `MSH-1` is the field
/// separator itself: structural, and reconstructed when the fields are
/// rejoined, so it is never a candidate.
pub const ROUTING_METADATA_MSH_FIELDS: [usize; 10] = [2, 3, 4, 5, 6, 7, 9, 10, 11, 12];

/// The segments whose field 1 **is** the field separator.
///
/// In `MSH|^~\&|252`, `MSH-1` is the `|` itself and `MSH-2` is `^~\&`.
/// Splitting on the separator therefore yields `MSH-2` as the first element
/// after the identifier, so field numbering for these three segments is one
/// higher than for every other segment. Getting this wrong shifts an entire
/// allow-list by one, which publishes the field next to the one you meant
/// to publish.
pub const SEPARATOR_IS_FIELD_ONE: [&str; 3] = ["MSH", "BHS", "FHS"];

/// The shortest header that can be read: a three-character segment
/// identifier plus the field separator that follows it.
const MINIMUM_HEADER_LENGTH: usize = 4;

/// What to do with a payload that is not recognisable as ER7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Unrecognised {
    /// Replace the whole payload with the mask.
    ///
    /// The default, and the safe answer: the content is unknown, so none of
    /// it is shown. JSON, XML, a truncated frame, binary — all the same.
    #[default]
    MaskWhole,
    /// Return the payload unchanged.
    ///
    /// Only for a caller that already knows the payload is not clinical —
    /// a protocol error string, say. Choosing this makes the crate's
    /// central guarantee conditional on the caller being right.
    Passthrough,
}

/// Which fields of which segments survive redaction.
///
/// Deny by default: a segment that is not named has every field masked, and
/// a field that is not named within a named segment is masked too.
///
/// # Examples
///
/// ```
/// use hl7_2_redact::Policy;
///
/// // Nothing at all survives.
/// assert_eq!(Policy::deny_all().redact("MSH|^~\\&|A\rPID|1"), "MSH|***|***\rPID|***");
///
/// // Except what you name.
/// let policy = Policy::deny_all().keep("MSH", [2]);
/// assert_eq!(policy.redact("MSH|^~\\&|A\rPID|1"), "MSH|^~\\&|***\rPID|***");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    /// Segment identifier to the field numbers kept, in HL7's numbering.
    ///
    /// A `BTreeMap` rather than a `HashMap`: the maps here have a handful
    /// of entries, so lookup cost is identical, and a deterministic
    /// iteration order makes [`Debug`] output stable enough to assert on.
    keep: BTreeMap<Cow<'static, str>, Vec<usize>>,
    /// What a masked value becomes.
    mask: Cow<'static, str>,
    /// What to do with a payload that is not ER7.
    unrecognised: Unrecognised,
}

impl Default for Policy {
    fn default() -> Self {
        Self::routing_metadata()
    }
}

impl Policy {
    /// Mask everything. The starting point for a policy of your own.
    #[must_use]
    pub fn deny_all() -> Self {
        Self {
            keep: BTreeMap::new(),
            mask: Cow::Borrowed(DEFAULT_MASK),
            unrecognised: Unrecognised::MaskWhole,
        }
    }

    /// Keep [`ROUTING_METADATA_MSH_FIELDS`] and nothing else.
    ///
    /// What [`redact`] uses, and the policy most callers want: enough to
    /// find one message among millions, and no clinical content from any
    /// segment.
    #[must_use]
    pub fn routing_metadata() -> Self {
        Self::deny_all().keep("MSH", ROUTING_METADATA_MSH_FIELDS)
    }

    /// Also keep these fields of this segment.
    ///
    /// Field numbers are HL7's own, 1-based, and this crate applies the
    /// [`SEPARATOR_IS_FIELD_ONE`] offset for you — `keep("MSH", [9])` keeps
    /// the message type, which is what `MSH-9` means to a person reading
    /// the standard.
    ///
    /// Calling this twice for the same segment unions the two lists.
    ///
    /// # Examples
    ///
    /// ```
    /// use hl7_2_redact::Policy;
    ///
    /// let policy = Policy::deny_all().keep("PID", [3]).keep("PID", [8]);
    /// let redacted = policy.redact("MSH|^~\\&\rPID|1||X^^^Y||Z||19700101|M");
    ///
    /// // PID-3 and PID-8 survive; PID-1, PID-5 and PID-7 do not.
    /// // MSH-2 is masked too: this policy names PID only.
    /// assert_eq!(redacted, "MSH|***\rPID|***||X^^^Y||***||***|M");
    /// ```
    #[must_use]
    pub fn keep(mut self, segment: impl Into<Cow<'static, str>>, fields: impl IntoIterator<Item = usize>) -> Self {
        let entry = self.keep.entry(segment.into()).or_default();
        for field in fields {
            if !entry.contains(&field) {
                entry.push(field);
            }
        }
        entry.sort_unstable();
        self
    }

    /// Use a different mask.
    ///
    /// # Examples
    ///
    /// ```
    /// use hl7_2_redact::Policy;
    ///
    /// let policy = Policy::deny_all().mask_with("[redacted]");
    /// assert_eq!(policy.redact("MSH|^~\\&|A"), "MSH|[redacted]|[redacted]");
    /// ```
    #[must_use]
    pub fn mask_with(mut self, mask: impl Into<Cow<'static, str>>) -> Self {
        self.mask = mask.into();
        self
    }

    /// Change what happens to a payload that is not recognisable as ER7.
    #[must_use]
    pub fn on_unrecognised(mut self, unrecognised: Unrecognised) -> Self {
        self.unrecognised = unrecognised;
        self
    }

    /// Whether this policy keeps a given field of a given segment.
    ///
    /// Exposed so that a caller can assert its own policy in a test without
    /// round-tripping a message through it.
    #[must_use]
    pub fn keeps(&self, segment: &str, field: usize) -> bool {
        self.keep
            .get(segment)
            .is_some_and(|fields| fields.contains(&field))
    }

    /// Return a copy of `payload` that is safe to log.
    ///
    /// Three cases are worth stating outright:
    ///
    /// - **Empty or whitespace-only input is returned unchanged.** There is
    ///   nothing to hide, and masking it would only obscure that the
    ///   payload was empty — which is itself the diagnosis.
    /// - **Anything not recognisable as an ER7 message is handled by
    ///   [`Unrecognised`]**, which by default masks it whole.
    /// - **The field separator is read from the message**, not assumed to
    ///   be `|`.
    ///
    /// Both `\r` and `\n` are accepted as segment terminators on input; the
    /// result always uses `\r`.
    #[must_use]
    pub fn redact(&self, payload: &str) -> String {
        let mut out = String::with_capacity(payload.len());
        self.redact_into(payload, &mut out);
        out
    }

    /// [`Policy::redact`], appending to a buffer you own.
    ///
    /// For a caller redacting on a logging hot path: the buffer can be
    /// reused across calls, so a steady stream of messages does not mean a
    /// steady stream of allocations.
    ///
    /// # Examples
    ///
    /// ```
    /// use hl7_2_redact::Policy;
    ///
    /// let policy = Policy::routing_metadata();
    /// let mut buffer = String::new();
    ///
    /// for message in ["MSH|^~\\&|A\rPID|1", "MSH|^~\\&|B\rPID|2"] {
    ///     buffer.clear();
    ///     policy.redact_into(message, &mut buffer);
    ///     assert!(buffer.starts_with("MSH|^~\\&|A") || buffer.starts_with("MSH|^~\\&|B"));
    /// }
    /// ```
    pub fn redact_into(&self, payload: &str, out: &mut String) {
        if payload.trim().is_empty() {
            out.push_str(payload);
            return;
        }

        let Some(separator) = separator_of(payload) else {
            match self.unrecognised {
                Unrecognised::MaskWhole => out.push_str(&self.mask),
                Unrecognised::Passthrough => out.push_str(payload),
            }
            return;
        };

        let mut first = true;
        for segment in payload
            .split(['\r', '\n'])
            .filter(|segment| !segment.is_empty())
        {
            if !first {
                out.push('\r');
            }
            first = false;
            self.redact_segment(segment, separator, out);
        }
    }

    /// Redact one segment into `out`.
    ///
    /// The index arithmetic is the fiddly part, and it is fiddly because
    /// `MSH` is. Splitting `MSH|^~\&|252|…` on the separator gives
    /// `["MSH", "^~\&", "252", …]`, so element 0 is the segment identifier,
    /// element 1 is `MSH-2`, and element *n* is `MSH-(n + 1)`. For every
    /// other segment element *n* is simply field *n*. See
    /// [`SEPARATOR_IS_FIELD_ONE`].
    fn redact_segment(&self, segment: &str, separator: char, out: &mut String) {
        let mut fields = segment.split(separator);

        let Some(identifier) = fields.next() else {
            return;
        };
        out.push_str(identifier);

        // The identifier may be a partial or malformed segment header; that
        // is fine, it just means nothing matches and everything is masked.
        let offset = usize::from(SEPARATOR_IS_FIELD_ONE.contains(&identifier));
        let kept = self.keep.get(identifier);

        for (index, field) in fields.enumerate() {
            out.push(separator);

            // `index` is 0-based over the fields after the identifier, so
            // the field number is `index + 1`, plus one again for the
            // segments whose field 1 is the separator itself.
            let number = index + 1 + offset;

            if field.is_empty() {
                // An empty field carries nothing about a patient, and
                // preserving it is what keeps a redacted message's shape
                // readable. The asymmetry is deliberate.
                continue;
            }
            if kept.is_some_and(|fields| fields.contains(&number)) {
                out.push_str(field);
            } else {
                out.push_str(&self.mask);
            }
        }
    }
}

/// The field separator a message declares, if it declares one readably.
///
/// The separator is whatever the sender put in field 1 of the header: the
/// fourth *character* of the first segment. `|` in practice, but not by
/// assumption.
///
/// Taking the fourth **byte** — `&header[3..4]` — panics when that byte is
/// in the middle of a multi-byte character, which a three-character
/// identifier followed by any non-ASCII character produces. A fuzzer finds
/// it in seconds with a five-byte input, and an ingress process takes
/// whatever arrives on a socket, so a five-byte frame must not be able to
/// stop one.
///
/// # Examples
///
/// ```
/// use hl7_2_redact::separator_of;
///
/// assert_eq!(separator_of("MSH|^~\\&|A"), Some('|'));
/// assert_eq!(separator_of("MSH#^~\\&#A"), Some('#'));
/// assert_eq!(separator_of(r#"{"nhsNumber": "4444444444"}"#), None);
/// assert_eq!(separator_of("MSH"), None);
/// ```
#[must_use]
pub fn separator_of(payload: &str) -> Option<char> {
    let header = payload.split(['\r', '\n']).find(|s| !s.is_empty())?;

    let mut characters = header.chars();
    let identifier: String = characters.by_ref().take(3).collect();
    if !SEPARATOR_IS_FIELD_ONE.contains(&identifier.as_str()) {
        return None;
    }
    if header.chars().count() < MINIMUM_HEADER_LENGTH {
        return None;
    }

    characters.next()
}

/// Redact a payload under [`Policy::routing_metadata`].
///
/// The one-call form, for the common case. Construct a [`Policy`] when you
/// need a different allow-list, a different mask, or a different answer for
/// an unrecognised payload.
///
/// # Examples
///
/// ```
/// use hl7_2_redact::redact;
///
/// assert_eq!(redact(""), "");
/// assert_eq!(redact("   "), "   ");
/// assert_eq!(redact(r#"{"nhsNumber": "4444444444"}"#), "***");
/// assert_eq!(redact("<Patient><name>Jones</name></Patient>"), "***");
/// ```
#[must_use]
pub fn redact(payload: &str) -> String {
    Policy::routing_metadata().redact(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A message carrying values distinctive enough that finding any of
    /// them in an output is unambiguous.
    const MESSAGE: &str = concat!(
        "MSH|^~\\&|252|252|100|100|20260729095037|SECRET|ADT^A28^ADT_A05|MSG1|P|2.5|||AL|NE\r",
        "EVN|A28|20260729095037\r",
        "PID|1||NEEDLE0612^^^328^PI||NEEDLESURNAME^NEEDLEFORENAME||20010909|M\r",
        "PD1|||^^UNK|UNK\r",
        "PV1||N"
    );

    #[test]
    fn no_patient_marker_survives() {
        // The test the whole crate is for.
        let redacted = redact(MESSAGE);
        assert!(!redacted.contains("NEEDLE"), "{redacted}");
        assert!(!redacted.contains("20010909"), "{redacted}");
    }

    #[test]
    fn routing_metadata_survives() {
        let redacted = redact(MESSAGE);
        assert!(redacted.contains("|252|252|100|100|20260729095037|"), "{redacted}");
        assert!(redacted.contains("ADT^A28^ADT_A05"), "{redacted}");
        assert!(redacted.contains("MSG1"), "{redacted}");
    }

    #[test]
    fn msh_8_the_security_field_is_not_kept() {
        // The allow-list is ten fields and MSH-8 is the one in the middle
        // that is left out; an off-by-one in either direction shows up here
        // and nowhere else.
        assert!(!redact(MESSAGE).contains("SECRET"), "{}", redact(MESSAGE));
    }

    #[test]
    fn empty_input_is_returned_unchanged() {
        // Masking an empty payload would obscure that it was empty, which
        // is itself the diagnosis.
        assert_eq!(redact(""), "");
        assert_eq!(redact("   "), "   ");
        assert_eq!(redact("\r\n"), "\r\n");
    }

    #[test]
    fn an_unrecognised_payload_is_masked_whole() {
        assert_eq!(redact(r#"{"nhsNumber": "4444444444"}"#), "***");
        assert_eq!(redact("<Patient><name>Jones</name></Patient>"), "***");
        assert_eq!(redact("PID|1||NEEDLE"), "***", "no MSH means not readable");
    }

    #[test]
    fn passthrough_is_available_but_not_the_default() {
        let policy = Policy::deny_all().on_unrecognised(Unrecognised::Passthrough);
        assert_eq!(policy.redact("not a message"), "not a message");
        assert_eq!(Policy::deny_all().redact("not a message"), "***");
    }

    #[test]
    fn empty_fields_stay_empty_so_the_shape_survives() {
        assert_eq!(redact("MSH|^~\\&|A\rPID|1||X"), "MSH|^~\\&|A\rPID|***||***");
    }

    #[test]
    fn the_separator_is_read_from_the_message() {
        let redacted = redact("MSH#^~\\&#252#252#100#100#20260729#SEC#ADT^A28#M1");
        assert!(redacted.contains("#252#252#"), "{redacted}");
        assert!(!redacted.contains("SEC"), "{redacted}");
        assert!(!redacted.contains('|'), "the separator is not rewritten: {redacted}");
    }

    #[test]
    fn both_terminators_are_accepted_and_the_output_uses_carriage_return() {
        let with_newlines = "MSH|^~\\&|A\nPID|1";
        let with_both = "MSH|^~\\&|A\r\nPID|1";

        assert_eq!(redact(with_newlines), "MSH|^~\\&|A\rPID|***");
        assert_eq!(redact(with_both), "MSH|^~\\&|A\rPID|***");
    }

    #[test]
    fn a_multi_byte_character_where_the_separator_goes_does_not_panic() {
        // The fuzzer's finding: taking the fourth *byte* of `MSH…` panics
        // when that byte is mid-character. Five bytes is enough to do it.
        for payload in ["MSH£", "MSH£|A", "MSH\u{1F600}|A", "BHS\u{4e2d}", "FHS\u{0301}|X"] {
            let _ = redact(payload);
        }
    }

    #[test]
    fn arbitrary_input_never_panics() {
        for payload in [
            "M", "MS", "MSH", "MSH|", "|||", "\r\r\r", "MSH|^~\\&|\r\r\r",
            "\u{0}\u{0}\u{0}\u{0}", "MSH\u{0}A", "MSH||||||||||||||||||||",
        ] {
            let _ = redact(payload);
        }
    }

    #[test]
    fn the_msh_offset_is_applied_and_other_segments_are_not_offset() {
        // `keep("MSH", [9])` must keep the message type, which is what a
        // person reading the standard means by MSH-9. `keep("PID", [3])`
        // must keep the third field of PID, with no offset.
        let policy = Policy::deny_all().keep("MSH", [9]).keep("PID", [3]);
        let redacted = policy.redact("MSH|^~\\&|A|B|C|D|E|F|ADT^A28|M1\rPID|1||THIRD|4");

        assert!(redacted.contains("ADT^A28"), "{redacted}");
        assert!(!redacted.contains("M1"), "MSH-10 is not kept: {redacted}");
        assert!(redacted.contains("|THIRD|"), "{redacted}");
        assert!(!redacted.contains("|4"), "PID-4 is not kept: {redacted}");
    }

    #[test]
    fn bhs_and_fhs_carry_the_same_offset_as_msh() {
        // A batch header is read the same way, and a policy written against
        // the standard's numbering must not shift by one here either.
        let policy = Policy::deny_all().keep("BHS", [2]);
        assert_eq!(policy.redact("BHS|^~\\&|SENDER"), "BHS|^~\\&|***");
    }

    #[test]
    fn deny_all_keeps_nothing_at_all() {
        assert_eq!(Policy::deny_all().redact("MSH|^~\\&|A\rPID|1"), "MSH|***|***\rPID|***");
    }

    #[test]
    fn keep_unions_rather_than_replacing() {
        let policy = Policy::deny_all().keep("PID", [3]).keep("PID", [8]);
        assert!(policy.keeps("PID", 3));
        assert!(policy.keeps("PID", 8));
        assert!(!policy.keeps("PID", 5));
        assert!(!policy.keeps("PV1", 3));
    }

    #[test]
    fn the_mask_is_configurable() {
        let policy = Policy::deny_all().mask_with("[redacted]");
        assert_eq!(policy.redact("MSH|^~\\&|A"), "MSH|[redacted]|[redacted]");
        assert_eq!(policy.redact("not a message"), "[redacted]");
    }

    #[test]
    fn redact_into_appends_and_can_reuse_a_buffer() {
        let policy = Policy::routing_metadata();
        let mut buffer = String::new();

        policy.redact_into("MSH|^~\\&|A", &mut buffer);
        let after_first = buffer.clone();

        buffer.clear();
        policy.redact_into("MSH|^~\\&|A", &mut buffer);

        assert_eq!(buffer, after_first, "a reused buffer gives the same answer");
    }

    #[test]
    fn an_unknown_segment_has_every_field_masked() {
        // The property that makes this an allow-list: a segment nobody
        // anticipated is masked, not published.
        let redacted = redact("MSH|^~\\&|A\rZZZ|surprise|content");
        assert_eq!(redacted, "MSH|^~\\&|A\rZZZ|***|***");
    }

    #[test]
    fn the_default_policy_is_routing_metadata() {
        assert_eq!(Policy::default(), Policy::routing_metadata());
        for field in ROUTING_METADATA_MSH_FIELDS {
            assert!(Policy::default().keeps("MSH", field));
        }
        assert!(!Policy::default().keeps("MSH", 8));
        assert!(!Policy::default().keeps("MSH", 1));
    }
}
