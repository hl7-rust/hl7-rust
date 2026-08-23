//! Redaction for HL7 v2 messages in ER7 (pipe-hat) encoding, in either
//! direction: reject by default and name what survives, or accept by
//! default and name what does not.
//!
//! An HL7 v2 message is almost entirely patient detail. A process that logs
//! one — to find a failure, to trace a flow, to answer "what happened to
//! the message the ward is asking about?" — is putting clinical data into a
//! store that is queried far more widely, and retained far longer, than the
//! message store it came from. This crate is what goes between.
//!
//! # Two dispositions, and which one to pick
//!
//! Every field is either **accepted** — it survives into the output — or
//! **rejected** — it is replaced by a mask. A [`Policy`] decides which,
//! starting from a default disposition and applying whatever exceptions you
//! name.
//!
//! | | Starts from | You name | Use when |
//! |---|---|---|---|
//! | [`Policy::reject_all`] | reject everything | what to **accept** | the payload is clinical and you are publishing a little of it |
//! | [`Policy::accept_all`] | accept everything | what to **reject** | the payload is already known-safe and you are removing a few known fields |
//!
//! **Reject by default is the safer of the two, and it is the default.**
//! The difference is what happens when a sender adds a field nobody
//! anticipated: rejecting by default masks it, accepting by default
//! publishes it. Reach for [`Policy::accept_all`] when you genuinely know
//! the whole shape of what you are handling — a synthetic corpus, a message
//! that has already been through a redactor, a feed with no patient
//! content — and not merely because it is fewer lines to write.
//!
//! [`Policy::routing_metadata`] is the built-in reject-by-default answer:
//! ten `MSH` fields — the routing and metadata a support engineer needs to
//! find one message among millions — and nothing else, from any segment.
//!
//! # Shape survives, content does not
//!
//! Field *positions* are preserved: an empty field stays empty and a
//! populated one becomes the mask. Segment identifiers are structural and
//! are always emitted.
//!
//! ```
//! use hl7_2_redact::redact;
//!
//! // PID-2 is empty and PID-3 is not; both stay where they are.
//! assert_eq!(redact("MSH|^~\\&|A\rPID|1||X"), "MSH|^~\\&|A\rPID|***||***");
//! ```
//!
//! That keeps visible which segments arrived, how many fields each carried,
//! and where the gaps are — which is most of what a structural problem
//! looks like, without any of the content.
//!
//! # What this is not
//!
//! **Not a de-identification tool.** It is a positional editor. It cannot
//! find an identifier written into a free-text `NTE` segment that a policy
//! accepts, and it has no opinion about whether what survives is anonymous
//! enough for a given purpose — that is a judgement about a whole data set,
//! made by a person.
//!
//! **Not a parser.** It never allocates proportional to a declared length,
//! and never panics on arbitrary bytes. Anything it cannot recognise as ER7
//! is handled whole rather than inspected, because the content of an
//! unrecognised payload is by definition unknown. Those properties matter
//! because the caller is usually an ingress process logging whatever
//! arrived on a socket.
//!
//! # An invalid payload: mask it, pass it, or refuse it
//!
//! [`Unrecognised`] decides what happens to a payload that is not readable
//! as ER7 at all:
//!
//! | | What comes out | Use when |
//! |---|---|---|
//! | [`Unrecognised::Reject`] | the mask, in place of the whole payload | the default: safe, and always produces a log line |
//! | [`Unrecognised::Accept`] | the payload, unchanged | you already know it is not clinical |
//! | [`Unrecognised::Refuse`] | nothing — [`Policy::try_redact`] returns [`Refused`] | a placeholder is not good enough and the caller must decide |
//!
//! Refusal is the one that needs the fallible API. `***` in a log line
//! cannot distinguish "this was masked" from "this could not be read", and
//! for a caller that must fail the operation, raise an alert, or route the
//! payload somewhere it can be inspected safely, that distinction is the
//! whole point.
//!
//! ```
//! use hl7_2_redact::{Policy, Refusal, Unrecognised};
//!
//! let policy = Policy::routing_metadata().on_unrecognised(Unrecognised::Refuse);
//!
//! // A real message is redacted as usual.
//! let redacted = policy.try_redact("MSH|^~\\&|A\rPID|1||SECRET")?;
//! assert_eq!(redacted, "MSH|^~\\&|A\rPID|***||***");
//!
//! // A payload that is invalid is refused.
//! let error = policy.try_redact(r#"{"nhsNumber": "4444444444"}"#).unwrap_err();
//! assert_eq!(error.reason(), Refusal::NotAMessageHeader);
//!
//! // The error names no content — only why, and how many bytes.
//! assert!(!error.to_string().contains("4444444444"));
//! # Ok::<(), hl7_2_redact::Refused>(())
//! ```
//!
//! An empty payload is returned unchanged under every setting, refusal
//! included: there is nothing to hide, and refusing it would turn "the
//! payload was empty" — itself the diagnosis — into an error a caller has
//! to unpick.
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
//! // Routing metadata is accepted, so the message is still findable.
//! assert!(redacted.contains("|252|252|100|100|20260729095037|"));
//! assert!(redacted.contains("ADT^A28^ADT_A05"));
//! // The patient is not.
//! assert!(!redacted.contains("SURNAME"));
//! assert!(!redacted.contains("B0000010612"));
//! // MSH-8, the security field, is not accepted.
//! assert!(!redacted.contains("SEC"));
//! ```
//!
//! Reject by default, additionally accepting the event type in `EVN-1`:
//!
//! ```
//! use hl7_2_redact::Policy;
//!
//! let policy = Policy::routing_metadata().accept("EVN", [1]);
//! let redacted = policy.redact("MSH|^~\\&|A\rEVN|A28|20260729095037");
//!
//! assert!(redacted.contains("EVN|A28|***"));
//! ```
//!
//! Accept by default, rejecting two segments outright and one field
//! elsewhere:
//!
//! ```
//! use hl7_2_redact::Policy;
//!
//! let policy = Policy::accept_all()
//!     .reject_segment("PID")
//!     .reject_segment("NK1")
//!     .reject("PV1", [7]);
//!
//! let redacted = policy.redact("MSH|^~\\&|A\rPID|1||SECRET\rPV1|1|I|||||DOCTOR");
//!
//! assert!(redacted.contains("MSH|^~\\&|A"), "{redacted}");
//! assert!(!redacted.contains("SECRET"), "{redacted}");
//! assert!(!redacted.contains("DOCTOR"), "{redacted}");
//! assert!(redacted.contains("PV1|1|I"), "{redacted}");
//! ```

#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

use std::borrow::Cow;
use std::collections::BTreeMap;

/// What a rejected value is replaced with, unless a policy says otherwise.
///
/// Three asterisks. Short enough not to bloat a log line, and distinct
/// enough from a real value to be obvious at a glance.
pub const DEFAULT_MASK: &str = "***";

/// The `MSH` field numbers [`Policy::routing_metadata`] accepts, in HL7's
/// own 1-based numbering.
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
/// policy by one, which publishes the field next to the one you meant to
/// publish.
pub const SEPARATOR_IS_FIELD_ONE: [&str; 3] = ["MSH", "BHS", "FHS"];

/// The shortest header that can be read: a three-character segment
/// identifier plus the field separator that follows it.
const MINIMUM_HEADER_LENGTH: usize = 4;

/// What happens to a field that no exception names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Disposition {
    /// Replace it with the mask.
    ///
    /// The default, and the safer of the two: a field nobody anticipated is
    /// masked rather than published.
    #[default]
    Reject,
    /// Emit it unchanged.
    Accept,
}

impl Disposition {
    /// Whether this disposition emits the value.
    #[must_use]
    pub const fn is_accept(self) -> bool {
        matches!(self, Self::Accept)
    }
}

/// What to do with a payload that is not recognisable as ER7.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Unrecognised {
    /// Replace the whole payload with the mask.
    ///
    /// The default, and the safe answer: the content is unknown, so none of
    /// it is shown. JSON, XML, a truncated frame, binary — all the same.
    #[default]
    Reject,
    /// Return the payload unchanged.
    ///
    /// What [`Policy::accept_all`] sets, and otherwise only for a caller
    /// that already knows the payload is not clinical — a protocol error
    /// string, say. Choosing it makes this crate's central guarantee
    /// conditional on the caller being right.
    Accept,
    /// Produce no output at all: the payload is refused.
    ///
    /// For a caller that must not log a placeholder and carry on — one
    /// that would rather fail the operation, raise an alert, or route the
    /// payload somewhere it can be inspected safely. A masked payload and
    /// a refused one are different facts, and `***` in a log line cannot
    /// tell them apart.
    ///
    /// Only [`Policy::try_redact`] and [`Policy::try_redact_into`] can
    /// report a refusal. The infallible [`Policy::redact`] masks whole
    /// instead, which is the same safe output [`Unrecognised::Reject`]
    /// would produce.
    Refuse,
}

/// Why a payload was refused.
///
/// Both variants mean "this is not something the crate can read as ER7".
/// They are separated because the distinction is useful in a log line: one
/// says a different format arrived, the other says a message arrived
/// truncated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// The first segment's identifier is not `MSH`, `BHS` or `FHS`.
    ///
    /// JSON, XML, a protocol error string, binary — anything that is not
    /// an HL7 v2 message at all.
    NotAMessageHeader,
    /// The identifier is right but the segment stops before declaring a
    /// field separator.
    ///
    /// A truncated frame: `MSH` and nothing after it. Distinguished from
    /// [`Refusal::NotAMessageHeader`] because it usually means a transport
    /// problem rather than a wrong sender.
    HeaderTooShort,
}

impl Refusal {
    /// A short description, without any payload content.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotAMessageHeader => {
                "the first segment's identifier is not MSH, BHS or FHS"
            }
            Self::HeaderTooShort => "the header declares no field separator",
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// A payload that [`Unrecognised::Refuse`] declined to redact.
///
/// # This error carries no payload content, deliberately
///
/// An error type that quoted the offending input would defeat the crate:
/// the refusal exists precisely because the content is unknown, and the
/// error is the thing most likely to be logged. What it carries instead is
/// the [`Refusal`] and the payload's length in bytes — enough to tell a
/// truncated frame from a wrong format in a log line, and nothing that
/// could be a patient.
///
/// # Examples
///
/// ```
/// use hl7_2_redact::{Policy, Refusal, Unrecognised};
///
/// let policy = Policy::routing_metadata().on_unrecognised(Unrecognised::Refuse);
/// let error = policy.try_redact(r#"{"nhsNumber": "4444444444"}"#).unwrap_err();
///
/// assert_eq!(error.reason(), Refusal::NotAMessageHeader);
/// assert_eq!(error.payload_length(), 27);
/// assert!(!error.to_string().contains("4444444444"));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Refused {
    /// What made the payload unreadable.
    reason: Refusal,
    /// How long the payload was, in bytes.
    length: usize,
}

impl Refused {
    /// What made the payload unreadable.
    #[must_use]
    pub const fn reason(self) -> Refusal {
        self.reason
    }

    /// How long the refused payload was, in bytes.
    ///
    /// The one measurement of the payload this type will report. Useful for
    /// telling a five-byte truncation from a five-megabyte wrong format.
    #[must_use]
    pub const fn payload_length(self) -> usize {
        self.length
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "refused a payload of {} byte(s): {}",
            self.length, self.reason
        )
    }
}

impl std::error::Error for Refused {}

/// Which fields of which segments this policy names, and what happens to
/// everything it does not.
///
/// # Order of decision
///
/// For each field, in this order:
///
/// 1. a **reject** exception naming it wins,
/// 2. otherwise an **accept** exception naming it wins,
/// 3. otherwise the policy's [`Disposition`] applies.
///
/// Reject beating accept is deliberate. A field named in both lists is a
/// policy somebody got wrong, and masking it is the direction that fails
/// safely.
///
/// # Examples
///
/// ```
/// use hl7_2_redact::Policy;
///
/// // Reject by default: nothing survives but what you accept.
/// assert_eq!(Policy::reject_all().redact("MSH|^~\\&|A\rPID|1"), "MSH|***|***\rPID|***");
/// assert_eq!(
///     Policy::reject_all().accept("MSH", [2]).redact("MSH|^~\\&|A\rPID|1"),
///     "MSH|^~\\&|***\rPID|***"
/// );
///
/// // Accept by default: everything survives but what you reject.
/// assert_eq!(Policy::accept_all().redact("MSH|^~\\&|A\rPID|1"), "MSH|^~\\&|A\rPID|1");
/// assert_eq!(
///     Policy::accept_all().reject_segment("PID").redact("MSH|^~\\&|A\rPID|1"),
///     "MSH|^~\\&|A\rPID|***"
/// );
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    /// What happens to a field no exception names.
    disposition: Disposition,
    /// Fields named as accepted.
    accept: BTreeMap<Cow<'static, str>, FieldSet>,
    /// Fields named as rejected. Consulted first.
    reject: BTreeMap<Cow<'static, str>, FieldSet>,
    /// What a rejected value becomes.
    mask: Cow<'static, str>,
    /// What to do with a payload that is not ER7.
    unrecognised: Unrecognised,
}

/// Which fields of one segment an exception covers.
///
/// A `BTreeMap` of these rather than a `HashMap`: the maps here have a
/// handful of entries, so lookup cost is identical, and a deterministic
/// iteration order makes [`Debug`] output stable enough to assert on.
#[derive(Debug, Clone, PartialEq, Eq)]
enum FieldSet {
    /// Every field of the segment.
    All,
    /// The listed field numbers, in HL7's own 1-based numbering.
    Only(Vec<usize>),
}

impl FieldSet {
    /// Whether this covers field `number`.
    fn covers(&self, number: usize) -> bool {
        match self {
            Self::All => true,
            Self::Only(fields) => fields.contains(&number),
        }
    }

    /// Add these field numbers, unless this already covers everything.
    fn extend(&mut self, fields: impl IntoIterator<Item = usize>) {
        let Self::Only(existing) = self else {
            return;
        };
        for field in fields {
            if !existing.contains(&field) {
                existing.push(field);
            }
        }
        existing.sort_unstable();
    }
}

impl Default for Policy {
    fn default() -> Self {
        Self::routing_metadata()
    }
}

impl Policy {
    /// Reject every field of every segment. The starting point for a policy
    /// that names what survives.
    ///
    /// An unrecognised payload is rejected whole.
    #[must_use]
    pub fn reject_all() -> Self {
        Self {
            disposition: Disposition::Reject,
            accept: BTreeMap::new(),
            reject: BTreeMap::new(),
            mask: Cow::Borrowed(DEFAULT_MASK),
            unrecognised: Unrecognised::Reject,
        }
    }

    /// Accept every field of every segment. The starting point for a policy
    /// that names what does not survive.
    ///
    /// An unrecognised payload is accepted unchanged, because a policy that
    /// changes nothing should change nothing. Override with
    /// [`Policy::on_unrecognised`] if that is not what you want.
    ///
    /// See the crate documentation for when this is the right starting
    /// point and when it is not.
    #[must_use]
    pub fn accept_all() -> Self {
        Self {
            disposition: Disposition::Accept,
            accept: BTreeMap::new(),
            reject: BTreeMap::new(),
            mask: Cow::Borrowed(DEFAULT_MASK),
            unrecognised: Unrecognised::Accept,
        }
    }

    /// Reject everything except [`ROUTING_METADATA_MSH_FIELDS`].
    ///
    /// What [`redact`] uses, and the policy most callers want: enough to
    /// find one message among millions, and no clinical content from any
    /// segment.
    #[must_use]
    pub fn routing_metadata() -> Self {
        Self::reject_all().accept("MSH", ROUTING_METADATA_MSH_FIELDS)
    }

    /// Accept these fields of this segment.
    ///
    /// Field numbers are HL7's own, 1-based, and this crate applies the
    /// [`SEPARATOR_IS_FIELD_ONE`] offset for you — `accept("MSH", [9])`
    /// accepts the message type, which is what `MSH-9` means to a person
    /// reading the standard.
    ///
    /// Calling this twice for the same segment unions the two lists.
    ///
    /// # Examples
    ///
    /// ```
    /// use hl7_2_redact::Policy;
    ///
    /// let policy = Policy::reject_all().accept("PID", [3]).accept("PID", [8]);
    /// let redacted = policy.redact("MSH|^~\\&\rPID|1||X^^^Y||Z||19700101|M");
    ///
    /// // PID-3 and PID-8 survive; PID-1, PID-5 and PID-7 do not.
    /// // MSH-2 is rejected too: this policy names PID only.
    /// assert_eq!(redacted, "MSH|***\rPID|***||X^^^Y||***||***|M");
    /// ```
    #[must_use]
    pub fn accept(
        mut self,
        segment: impl Into<Cow<'static, str>>,
        fields: impl IntoIterator<Item = usize>,
    ) -> Self {
        self.accept
            .entry(segment.into())
            .or_insert_with(|| FieldSet::Only(Vec::new()))
            .extend(fields);
        self
    }

    /// Accept every field of this segment.
    #[must_use]
    pub fn accept_segment(mut self, segment: impl Into<Cow<'static, str>>) -> Self {
        self.accept.insert(segment.into(), FieldSet::All);
        self
    }

    /// Reject these fields of this segment.
    ///
    /// Takes precedence over any accept exception naming the same field.
    ///
    /// # Examples
    ///
    /// ```
    /// use hl7_2_redact::Policy;
    ///
    /// let policy = Policy::accept_all().reject("PID", [5, 7]);
    /// let redacted = policy.redact("MSH|^~\\&|A\rPID|1||X||SURNAME||19700101");
    ///
    /// assert!(!redacted.contains("SURNAME"), "{redacted}");
    /// assert!(!redacted.contains("19700101"), "{redacted}");
    /// assert!(redacted.contains("|X|"), "PID-3 is untouched: {redacted}");
    /// ```
    #[must_use]
    pub fn reject(
        mut self,
        segment: impl Into<Cow<'static, str>>,
        fields: impl IntoIterator<Item = usize>,
    ) -> Self {
        self.reject
            .entry(segment.into())
            .or_insert_with(|| FieldSet::Only(Vec::new()))
            .extend(fields);
        self
    }

    /// Reject every field of this segment.
    ///
    /// The identifier still appears, so the segment's presence and length
    /// remain visible.
    #[must_use]
    pub fn reject_segment(mut self, segment: impl Into<Cow<'static, str>>) -> Self {
        self.reject.insert(segment.into(), FieldSet::All);
        self
    }

    /// Use a different mask.
    ///
    /// # Examples
    ///
    /// ```
    /// use hl7_2_redact::Policy;
    ///
    /// let policy = Policy::reject_all().mask_with("[redacted]");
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

    /// What happens to a field no exception names.
    #[must_use]
    pub const fn disposition(&self) -> Disposition {
        self.disposition
    }

    /// What this policy does with a given field of a given segment.
    ///
    /// Exposed so that a caller can assert its own policy in a test without
    /// round-tripping a message through it.
    ///
    /// # Examples
    ///
    /// ```
    /// use hl7_2_redact::{Disposition, Policy};
    ///
    /// let policy = Policy::accept_all().reject_segment("PID");
    ///
    /// assert_eq!(policy.disposition_of("PID", 5), Disposition::Reject);
    /// assert_eq!(policy.disposition_of("PV1", 5), Disposition::Accept);
    /// ```
    #[must_use]
    pub fn disposition_of(&self, segment: &str, field: usize) -> Disposition {
        // Reject is consulted first: a field named in both lists is a
        // policy somebody got wrong, and masking it fails safely.
        if self
            .reject
            .get(segment)
            .is_some_and(|fields| fields.covers(field))
        {
            return Disposition::Reject;
        }
        if self
            .accept
            .get(segment)
            .is_some_and(|fields| fields.covers(field))
        {
            return Disposition::Accept;
        }
        self.disposition
    }

    /// Whether this policy emits a given field of a given segment.
    ///
    /// Shorthand for [`Policy::disposition_of`] when the answer is a yes or
    /// a no.
    #[must_use]
    pub fn accepts(&self, segment: &str, field: usize) -> bool {
        self.disposition_of(segment, field).is_accept()
    }

    /// Return a copy of `payload` that is safe to log.
    ///
    /// Three cases are worth stating outright:
    ///
    /// - **Empty or whitespace-only input is returned unchanged.** There is
    ///   nothing to hide, and masking it would only obscure that the
    ///   payload was empty — which is itself the diagnosis.
    /// - **Anything not recognisable as an ER7 message is handled by
    ///   [`Unrecognised`]**, which by default rejects it whole.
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
        if self.try_redact_into(payload, out).is_err() {
            // This form cannot report a refusal, so it produces the same
            // safe output `Unrecognised::Reject` would. Nothing leaks; only
            // the distinction between "masked" and "refused" is lost, which
            // is what `try_redact_into` is for.
            out.push_str(&self.mask);
        }
    }

    /// [`Policy::redact`], reporting a refusal rather than masking it.
    ///
    /// Identical to [`Policy::redact`] in every case except one: when the
    /// policy is [`Unrecognised::Refuse`] and the payload is not readable
    /// as ER7, this returns [`Refused`] instead of producing output.
    ///
    /// Under the other two [`Unrecognised`] settings this never fails, so a
    /// caller that has not opted into refusal can use either form.
    ///
    /// # Errors
    ///
    /// [`Refused`] when the policy refuses invalid payloads and this one is
    /// invalid. The error names the [`Refusal`] and the payload's length,
    /// and carries no payload content.
    ///
    /// # Examples
    ///
    /// ```
    /// use hl7_2_redact::{Policy, Refusal, Unrecognised};
    ///
    /// let policy = Policy::routing_metadata().on_unrecognised(Unrecognised::Refuse);
    ///
    /// // A real message is redacted as usual.
    /// assert!(policy.try_redact("MSH|^~\\&|A\rPID|1").is_ok());
    ///
    /// // A truncated frame is refused rather than masked.
    /// let error = policy.try_redact("MSH").unwrap_err();
    /// assert_eq!(error.reason(), Refusal::HeaderTooShort);
    /// ```
    pub fn try_redact(&self, payload: &str) -> Result<String, Refused> {
        let mut out = String::with_capacity(payload.len());
        self.try_redact_into(payload, &mut out)?;
        Ok(out)
    }

    /// [`Policy::try_redact`], appending to a buffer you own.
    ///
    /// On refusal the buffer is left as it was found: nothing is appended,
    /// so a caller reusing one buffer across many messages cannot end up
    /// logging a half-written message.
    ///
    /// # Errors
    ///
    /// [`Refused`], as [`Policy::try_redact`].
    pub fn try_redact_into(&self, payload: &str, out: &mut String) -> Result<(), Refused> {
        if payload.trim().is_empty() {
            // Empty is empty under every setting, refusal included. There
            // is nothing to hide, and refusing it would turn "the payload
            // was empty" — itself the diagnosis — into an error a caller
            // has to unpick.
            out.push_str(payload);
            return Ok(());
        }

        let separator = match read_separator(payload) {
            Ok(separator) => separator,
            Err(reason) => {
                match self.unrecognised {
                    Unrecognised::Reject => out.push_str(&self.mask),
                    Unrecognised::Accept => out.push_str(payload),
                    Unrecognised::Refuse => {
                        return Err(Refused {
                            reason,
                            length: payload.len(),
                        });
                    }
                }
                return Ok(());
            }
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
        Ok(())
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
        // is fine, it just means no exception matches and the policy's
        // disposition applies throughout.
        let offset = usize::from(SEPARATOR_IS_FIELD_ONE.contains(&identifier));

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
            if self.accepts(identifier, number) {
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
    read_separator(payload).ok()
}

/// [`separator_of`], saying why when there is no answer.
///
/// The private form, because the [`Refusal`] is only meaningful to a policy
/// that refuses; a caller asking the public question wants a `char` or
/// nothing.
fn read_separator(payload: &str) -> Result<char, Refusal> {
    let Some(header) = payload.split(['\r', '\n']).find(|s| !s.is_empty()) else {
        return Err(Refusal::NotAMessageHeader);
    };

    let mut characters = header.chars();
    let identifier: String = characters.by_ref().take(3).collect();
    if !SEPARATOR_IS_FIELD_ONE.contains(&identifier.as_str()) {
        return Err(Refusal::NotAMessageHeader);
    }
    if header.chars().count() < MINIMUM_HEADER_LENGTH {
        return Err(Refusal::HeaderTooShort);
    }

    characters.next().ok_or(Refusal::HeaderTooShort)
}

/// Redact a payload under [`Policy::routing_metadata`].
///
/// The one-call form, for the common case. Construct a [`Policy`] when you
/// need different exceptions, the other default disposition, a different
/// mask, or a different answer for an unrecognised payload.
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
    fn routing_metadata_is_accepted() {
        let redacted = redact(MESSAGE);
        assert!(
            redacted.contains("|252|252|100|100|20260729095037|"),
            "{redacted}"
        );
        assert!(redacted.contains("ADT^A28^ADT_A05"), "{redacted}");
        assert!(redacted.contains("MSG1"), "{redacted}");
    }

    #[test]
    fn msh_8_the_security_field_is_not_accepted() {
        // The exception list is ten fields and MSH-8 is the one in the
        // middle that is left out; an off-by-one in either direction shows
        // up here and nowhere else.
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
    fn an_unrecognised_payload_is_rejected_whole() {
        assert_eq!(redact(r#"{"nhsNumber": "4444444444"}"#), "***");
        assert_eq!(redact("<Patient><name>Jones</name></Patient>"), "***");
        assert_eq!(redact("PID|1||NEEDLE"), "***", "no MSH means not readable");
    }

    #[test]
    fn accepting_an_unrecognised_payload_is_available_but_not_the_reject_all_default() {
        let policy = Policy::reject_all().on_unrecognised(Unrecognised::Accept);
        assert_eq!(policy.redact("not a message"), "not a message");
        assert_eq!(Policy::reject_all().redact("not a message"), "***");
    }

    #[test]
    fn accept_all_passes_an_unrecognised_payload_through() {
        // A policy that changes nothing should change nothing.
        assert_eq!(Policy::accept_all().redact("not a message"), "not a message");
        assert_eq!(Policy::accept_all().redact(r#"{"a": 1}"#), r#"{"a": 1}"#);
    }

    #[test]
    fn empty_fields_stay_empty_so_the_shape_survives() {
        assert_eq!(
            redact("MSH|^~\\&|A\rPID|1||X"),
            "MSH|^~\\&|A\rPID|***||***"
        );
    }

    #[test]
    fn the_separator_is_read_from_the_message() {
        let redacted = redact("MSH#^~\\&#252#252#100#100#20260729#SEC#ADT^A28#M1");
        assert!(redacted.contains("#252#252#"), "{redacted}");
        assert!(!redacted.contains("SEC"), "{redacted}");
        assert!(
            !redacted.contains('|'),
            "the separator is not rewritten: {redacted}"
        );
    }

    #[test]
    fn both_terminators_are_accepted_and_the_output_uses_carriage_return() {
        assert_eq!(redact("MSH|^~\\&|A\nPID|1"), "MSH|^~\\&|A\rPID|***");
        assert_eq!(redact("MSH|^~\\&|A\r\nPID|1"), "MSH|^~\\&|A\rPID|***");
    }

    #[test]
    fn a_multi_byte_character_where_the_separator_goes_does_not_panic() {
        // The fuzzer's finding: taking the fourth *byte* of `MSH…` panics
        // when that byte is mid-character. Five bytes is enough to do it.
        for payload in [
            "MSH£",
            "MSH£|A",
            "MSH\u{1F600}|A",
            "BHS\u{4e2d}",
            "FHS\u{0301}|X",
        ] {
            let _ = redact(payload);
            let _ = Policy::accept_all().redact(payload);
        }
    }

    #[test]
    fn arbitrary_input_never_panics() {
        for payload in [
            "M",
            "MS",
            "MSH",
            "MSH|",
            "|||",
            "\r\r\r",
            "MSH|^~\\&|\r\r\r",
            "\u{0}\u{0}\u{0}\u{0}",
            "MSH\u{0}A",
            "MSH||||||||||||||||||||",
        ] {
            let _ = redact(payload);
            let _ = Policy::accept_all().redact(payload);
        }
    }

    #[test]
    fn the_msh_offset_is_applied_and_other_segments_are_not_offset() {
        // `accept("MSH", [9])` must accept the message type, which is what
        // a person reading the standard means by MSH-9. `accept("PID", [3])`
        // must accept the third field of PID, with no offset.
        let policy = Policy::reject_all().accept("MSH", [9]).accept("PID", [3]);
        let redacted = policy.redact("MSH|^~\\&|A|B|C|D|E|F|ADT^A28|M1\rPID|1||THIRD|4");

        assert!(redacted.contains("ADT^A28"), "{redacted}");
        assert!(!redacted.contains("M1"), "MSH-10 is not accepted: {redacted}");
        assert!(redacted.contains("|THIRD|"), "{redacted}");
        assert!(!redacted.contains("|4"), "PID-4 is not accepted: {redacted}");
    }

    #[test]
    fn the_msh_offset_applies_to_reject_exceptions_too() {
        // The same offset, from the other direction: an accept-by-default
        // policy rejecting MSH-9 must hit the message type, not MSH-8.
        let policy = Policy::accept_all().reject("MSH", [9]);
        let redacted = policy.redact("MSH|^~\\&|A|B|C|D|E|SECRET|ADT^A28|M1");

        assert!(!redacted.contains("ADT^A28"), "{redacted}");
        assert!(redacted.contains("SECRET"), "MSH-8 is untouched: {redacted}");
        assert!(redacted.contains("M1"), "MSH-10 is untouched: {redacted}");
    }

    #[test]
    fn bhs_and_fhs_carry_the_same_offset_as_msh() {
        // A batch header is read the same way, and a policy written against
        // the standard's numbering must not shift by one here either.
        let policy = Policy::reject_all().accept("BHS", [2]);
        assert_eq!(policy.redact("BHS|^~\\&|SENDER"), "BHS|^~\\&|***");
    }

    #[test]
    fn reject_all_keeps_nothing_at_all() {
        assert_eq!(
            Policy::reject_all().redact("MSH|^~\\&|A\rPID|1"),
            "MSH|***|***\rPID|***"
        );
    }

    #[test]
    fn accept_all_changes_nothing_at_all() {
        assert_eq!(Policy::accept_all().redact(MESSAGE), MESSAGE);
    }

    #[test]
    fn accept_by_default_with_segment_exceptions() {
        let policy = Policy::accept_all().reject_segment("PID").reject("PV1", [7]);
        let redacted = policy.redact("MSH|^~\\&|A\rPID|1||SECRET\rPV1|1|I|||||DOCTOR");

        assert!(redacted.contains("MSH|^~\\&|A"), "{redacted}");
        assert_eq!(
            redacted,
            "MSH|^~\\&|A\rPID|***||***\rPV1|1|I|||||***",
            "the identifier and the empty fields survive; the content does not"
        );
    }

    #[test]
    fn accept_segment_is_the_mirror_of_reject_segment() {
        let policy = Policy::reject_all().accept_segment("EVN");
        let redacted = policy.redact("MSH|^~\\&|A\rEVN|A28|20260729");

        assert_eq!(redacted, "MSH|***|***\rEVN|A28|20260729");
    }

    #[test]
    fn reject_beats_accept_for_the_same_field() {
        // A field named in both lists is a policy somebody got wrong, and
        // masking it is the direction that fails safely.
        let policy = Policy::accept_all().accept("PID", [3]).reject("PID", [3]);

        assert_eq!(policy.disposition_of("PID", 3), Disposition::Reject);
        assert!(!policy.redact("MSH|^~\\&|A\rPID|1||X").contains("|X"));
    }

    #[test]
    fn reject_segment_beats_a_narrower_accept() {
        let policy = Policy::reject_all().accept("PID", [3]).reject_segment("PID");
        assert!(!policy.accepts("PID", 3));
    }

    #[test]
    fn exceptions_union_rather_than_replacing() {
        let policy = Policy::reject_all().accept("PID", [3]).accept("PID", [8]);
        assert!(policy.accepts("PID", 3));
        assert!(policy.accepts("PID", 8));
        assert!(!policy.accepts("PID", 5));
        assert!(!policy.accepts("PV1", 3));
    }

    #[test]
    fn a_segment_wide_exception_is_not_narrowed_by_a_later_field_list() {
        // `accept_segment` then `accept` must not quietly demote the
        // segment-wide rule to a two-element list.
        let policy = Policy::reject_all().accept_segment("PID").accept("PID", [3]);
        assert!(policy.accepts("PID", 3));
        assert!(policy.accepts("PID", 99), "still segment-wide");
    }

    #[test]
    fn the_mask_is_configurable() {
        let policy = Policy::reject_all().mask_with("[redacted]");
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
    fn an_unknown_segment_follows_the_default_disposition() {
        // The property that makes reject-by-default worth having: a segment
        // nobody anticipated is masked, not published.
        assert_eq!(
            redact("MSH|^~\\&|A\rZZZ|surprise|content"),
            "MSH|^~\\&|A\rZZZ|***|***"
        );
        // And the mirror, which is the risk accept-by-default carries.
        assert_eq!(
            Policy::accept_all()
                .reject_segment("PID")
                .redact("MSH|^~\\&|A\rZZZ|surprise|content"),
            "MSH|^~\\&|A\rZZZ|surprise|content"
        );
    }

    /// A policy that refuses whatever it cannot read.
    fn refusing() -> Policy {
        Policy::routing_metadata().on_unrecognised(Unrecognised::Refuse)
    }

    #[test]
    fn a_payload_that_is_invalid_is_refused() {
        for payload in [
            r#"{"nhsNumber": "4444444444"}"#,
            "<Patient><name>Jones</name></Patient>",
            "PID|1||NEEDLE",
            "connection reset by peer",
        ] {
            let error = refusing()
                .try_redact(payload)
                .expect_err("not an HL7 v2 message");
            assert_eq!(error.reason(), Refusal::NotAMessageHeader, "{payload}");
            assert_eq!(error.payload_length(), payload.len(), "{payload}");
        }
    }

    #[test]
    fn a_truncated_header_is_refused_as_such() {
        // The distinction worth keeping: a wrong format and a truncated
        // frame usually have different causes, and a log line saying which
        // is the difference between suspecting a sender and suspecting a
        // socket.
        for payload in ["MSH", "BHS", "FHS", "MS", "M"] {
            let error = refusing().try_redact(payload).expect_err("truncated");
            let expected = if payload.len() == 3 {
                Refusal::HeaderTooShort
            } else {
                Refusal::NotAMessageHeader
            };
            assert_eq!(error.reason(), expected, "{payload}");
        }
    }

    #[test]
    fn a_valid_payload_is_not_refused() {
        // Refusal changes nothing about a message the crate can read.
        assert_eq!(refusing().try_redact(MESSAGE).unwrap(), redact(MESSAGE));
        assert_eq!(
            refusing().try_redact("MSH|^~\\&|A\rPID|1||SECRET").unwrap(),
            "MSH|^~\\&|A\rPID|***||***"
        );
    }

    #[test]
    fn an_empty_payload_is_never_refused() {
        // Refusing it would turn "the payload was empty" — itself the
        // diagnosis — into an error a caller has to unpick.
        for payload in ["", "   ", "\r\n"] {
            assert_eq!(refusing().try_redact(payload).unwrap(), payload);
        }
    }

    #[test]
    fn a_refusal_names_no_payload_content() {
        // The property that makes this error type safe to log: it exists
        // because the content is unknown, so it must not quote it.
        let secret = "NEEDLESURNAME and 4444444444 and B0000010612";
        let error = refusing().try_redact(secret).expect_err("not a message");
        let rendered = error.to_string();

        assert!(!rendered.contains("NEEDLE"), "{rendered}");
        assert!(!rendered.contains("4444444444"), "{rendered}");
        assert!(!rendered.contains("B0000010612"), "{rendered}");
        assert!(rendered.contains(&secret.len().to_string()), "{rendered}");
        assert!(rendered.contains("MSH"), "the reason names the identifiers it wanted");
    }

    #[test]
    fn the_infallible_form_masks_where_the_fallible_one_refuses() {
        // `redact` cannot report a refusal, so it produces the same safe
        // output `Reject` would. Nothing leaks; only the distinction is
        // lost.
        let policy = refusing();
        assert_eq!(policy.redact(r#"{"a": 1}"#), "***");
        assert!(policy.try_redact(r#"{"a": 1}"#).is_err());
    }

    #[test]
    fn a_refusal_leaves_a_reused_buffer_untouched() {
        // A caller reusing one buffer across many messages must not end up
        // logging a half-written message.
        let policy = refusing();
        let mut buffer = String::from("previous contents");

        let error = policy.try_redact_into("not a message", &mut buffer);

        assert!(error.is_err());
        assert_eq!(buffer, "previous contents");
    }

    #[test]
    fn the_other_two_settings_never_refuse() {
        // A caller that has not opted into refusal can use either form.
        for policy in [
            Policy::reject_all(),
            Policy::accept_all(),
            Policy::routing_metadata(),
        ] {
            assert!(policy.try_redact("not a message").is_ok());
            assert!(policy.try_redact(MESSAGE).is_ok());
        }
    }

    #[test]
    fn refusing_arbitrary_input_never_panics() {
        for payload in [
            "M", "MS", "MSH", "MSH|", "|||", "\r\r\r", "MSH£", "MSH\u{1F600}|A",
            "\u{0}\u{0}\u{0}\u{0}", "MSH\u{0}A",
        ] {
            let _ = refusing().try_redact(payload);
            let _ = refusing().redact(payload);
        }
    }

    #[test]
    fn a_refusal_is_a_std_error() {
        // So it composes with `?`, `Box<dyn Error>` and anyhow without the
        // caller writing an adapter.
        fn boxed(payload: &str) -> Result<String, Box<dyn std::error::Error>> {
            Ok(refusing().try_redact(payload)?)
        }

        assert!(boxed("MSH|^~\\&|A").is_ok());
        assert!(boxed("not a message").is_err());
    }

    #[test]
    fn the_default_policy_is_routing_metadata() {
        assert_eq!(Policy::default(), Policy::routing_metadata());
        assert_eq!(Policy::default().disposition(), Disposition::Reject);
        for field in ROUTING_METADATA_MSH_FIELDS {
            assert!(Policy::default().accepts("MSH", field));
        }
        assert!(!Policy::default().accepts("MSH", 8));
        assert!(!Policy::default().accepts("MSH", 1));
    }

    #[test]
    fn the_two_dispositions_report_themselves() {
        assert_eq!(Policy::reject_all().disposition(), Disposition::Reject);
        assert_eq!(Policy::accept_all().disposition(), Disposition::Accept);
        assert!(Disposition::Accept.is_accept());
        assert!(!Disposition::Reject.is_accept());
        assert_eq!(Disposition::default(), Disposition::Reject);
        assert_eq!(Unrecognised::default(), Unrecognised::Reject);
    }
}
