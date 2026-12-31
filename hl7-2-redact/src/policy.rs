//! Policies, and applying one to a message (spec §2 to §6).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use crate::segments::{is_site_segment_name, is_standard_segment_name};

/// What replaces a rejected value, unless a policy says otherwise.
pub const DEFAULT_MASK: &str = "***";

/// The `MSH` fields [`Policy::routing_metadata`] accepts, by HL7®'s own
/// numbers.
///
/// | | |
/// |---|---|
/// | `MSH-2` | encoding characters |
/// | `MSH-3`, `MSH-4` | sending application and facility |
/// | `MSH-5`, `MSH-6` | receiving application and facility |
/// | `MSH-7` | date and time of the message |
/// | `MSH-9` | message type |
/// | `MSH-11` | processing ID |
/// | `MSH-12` | version |
///
/// `MSH-8` (security) is left out, and so is `MSH-10` (control ID), because
/// some senders build it from a patient's number. If yours do not, add it with
/// `.accept("MSH", [10])`. `MSH-1` is the field separator itself.
pub const ROUTING_METADATA_MSH_FIELDS: [usize; 9] = [2, 3, 4, 5, 6, 7, 9, 11, 12];

/// The segments whose field 1 is the field separator, so the first text after
/// the separator is field 2.
const HEADERS: [&str; 3] = ["MSH", "BHS", "FHS"];

/// The most encoding characters a header can declare (`MSH-2`).
const MAX_ENCODING_CHARACTERS: usize = 5;

/// The encoding characters HL7 uses, none of which can separate fields.
const USUAL_ENCODING_CHARACTERS: [char; 4] = ['^', '~', '\\', '&'];

/// The field separator HL7 recommends, and almost every sender uses.
const USUAL_SEPARATOR: char = '|';

/// What happens to a field that no exception names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Disposition {
    /// Replace it with the mask.
    #[default]
    Reject,
    /// Keep it.
    Accept,
}

impl Disposition {
    /// Whether the value is kept.
    #[must_use]
    pub const fn is_accept(self) -> bool {
        matches!(self, Self::Accept)
    }
}

/// What to do with text that cannot be read as an HL7 v2 message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Unrecognised {
    /// Replace all of it with the mask.
    #[default]
    Reject,
    /// Return it unchanged. Only for a caller that knows the text is safe.
    Accept,
    /// Report it: [`Policy::try_redact`] returns [`Refused`]. The forms that
    /// cannot report anything mask it whole instead.
    Refuse,
}

/// Why text could not be read as an HL7 v2 message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Refusal {
    /// It does not start with `MSH`, `BHS` or `FHS`.
    NotAMessageHeader,
    /// It stops straight after the header's name.
    HeaderTooShort,
    /// The header's delimiters cannot be right: the field separator is not one
    /// that can be trusted, `MSH-2` is not one to five different punctuation
    /// characters, or `MSH-3` is only punctuation. Spec §3 has the rules.
    UnusableDelimiters,
    /// The header line holds a control character, or a line or paragraph
    /// separator.
    ControlCharacterInHeader,
}

impl Refusal {
    /// A short description, with nothing from the message in it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotAMessageHeader => "it does not start with MSH, BHS or FHS",
            Self::HeaderTooShort => "the header declares no field separator",
            Self::UnusableDelimiters => "the header's delimiters are unusable",
            Self::ControlCharacterInHeader => {
                "the header line holds a control character or line separator"
            }
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// Text that [`Unrecognised::Refuse`] declined to redact.
///
/// It carries the reason and the length, never the text, so it is safe to log.
///
/// ```
/// use hl7_2_redact::{Policy, Refusal, Unrecognised};
///
/// let policy = Policy::routing_metadata().on_unrecognised(Unrecognised::Refuse);
/// let refused = policy.try_redact("SMITH^JOHN").unwrap_err();
///
/// assert_eq!(refused.reason(), Refusal::NotAMessageHeader);
/// assert_eq!(
///     refused.to_string(),
///     "not a readable HL7 v2 message (10 bytes): it does not start with MSH, BHS or FHS"
/// );
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Refused {
    reason: Refusal,
    length: usize,
}

impl Refused {
    /// Why the text could not be read.
    #[must_use]
    pub const fn reason(self) -> Refusal {
        self.reason
    }

    /// How long the text was, in bytes.
    #[must_use]
    pub const fn payload_length(self) -> usize {
        self.length
    }
}

impl std::fmt::Display for Refused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "not a readable HL7 v2 message ({} bytes): {}",
            self.length, self.reason
        )
    }
}

impl std::error::Error for Refused {}

/// The fields of one segment that an exception covers.
#[derive(Debug, Clone, PartialEq, Eq)]
enum FieldSet {
    /// Every field.
    All,
    /// These fields.
    Only(BTreeSet<usize>),
}

impl FieldSet {
    fn covers(&self, number: usize) -> bool {
        match self {
            Self::All => true,
            Self::Only(fields) => fields.contains(&number),
        }
    }

    /// Add fields, unless the set already covers them all.
    fn extend(&mut self, more: impl IntoIterator<Item = usize>) {
        if let Self::Only(fields) = self {
            fields.extend(more);
        }
    }
}

/// Exceptions by segment name.
type Exceptions = BTreeMap<Cow<'static, str>, FieldSet>;

/// Which fields survive, and what replaces the rest.
///
/// The crate documentation says how to choose one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    disposition: Disposition,
    accept: Exceptions,
    reject: Exceptions,
    names: BTreeSet<Cow<'static, str>>,
    mask: Cow<'static, str>,
    /// `None` until the caller chooses; see [`Policy::unrecognised`].
    unrecognised: Option<Unrecognised>,
}

impl Default for Policy {
    fn default() -> Self {
        Self::routing_metadata()
    }
}

impl Policy {
    fn new(disposition: Disposition) -> Self {
        Self {
            disposition,
            accept: Exceptions::new(),
            reject: Exceptions::new(),
            names: BTreeSet::new(),
            mask: Cow::Borrowed(DEFAULT_MASK),
            unrecognised: None,
        }
    }

    /// Reject every field. Name what to keep with [`Policy::accept`].
    #[must_use]
    pub fn reject_all() -> Self {
        Self::new(Disposition::Reject)
    }

    /// Accept every field. Name what to mask with [`Policy::reject`].
    ///
    /// Only for messages already known to be safe: a field nobody named is
    /// published.
    #[must_use]
    pub fn accept_all() -> Self {
        Self::new(Disposition::Accept)
    }

    /// Reject everything except [`ROUTING_METADATA_MSH_FIELDS`]. This is the
    /// default policy, and the one [`redact`] uses.
    #[must_use]
    pub fn routing_metadata() -> Self {
        Self::reject_all().accept("MSH", ROUTING_METADATA_MSH_FIELDS)
    }

    /// Accept these fields of this segment, by HL7's own numbers, which count
    /// `MSH-1` as the field separator. Calling it again adds to the list.
    ///
    /// ```
    /// use hl7_2_redact::Policy;
    ///
    /// let policy = Policy::reject_all().accept("PID", [8]);
    /// assert_eq!(
    ///     policy.redact("MSH|^~\\&|LAB\rPID|1||241900||SMITH||19700101|M"),
    ///     "MSH|***|***\rPID|***||***||***||***|M"
    /// );
    /// ```
    #[must_use]
    pub fn accept(
        mut self,
        segment: impl Into<Cow<'static, str>>,
        fields: impl IntoIterator<Item = usize>,
    ) -> Self {
        add(&mut self.accept, segment.into(), fields);
        self
    }

    /// Accept every field of this segment.
    #[must_use]
    pub fn accept_segment(mut self, segment: impl Into<Cow<'static, str>>) -> Self {
        self.accept.insert(segment.into(), FieldSet::All);
        self
    }

    /// Reject these fields of this segment. This wins over any accept
    /// exception for the same field.
    ///
    /// ```
    /// use hl7_2_redact::Policy;
    ///
    /// let policy = Policy::accept_all().reject("PID", [5, 7]);
    /// assert_eq!(
    ///     policy.redact("MSH|^~\\&|LAB\rPID|1||241900||SMITH||19700101"),
    ///     "MSH|^~\\&|LAB\rPID|1||241900||***||***"
    /// );
    /// ```
    #[must_use]
    pub fn reject(
        mut self,
        segment: impl Into<Cow<'static, str>>,
        fields: impl IntoIterator<Item = usize>,
    ) -> Self {
        add(&mut self.reject, segment.into(), fields);
        self
    }

    /// Reject every field of this segment. Its name is still kept.
    #[must_use]
    pub fn reject_segment(mut self, segment: impl Into<Cow<'static, str>>) -> Self {
        self.reject.insert(segment.into(), FieldSet::All);
        self
    }

    /// Keep this segment name, though HL7 does not define it. Its fields are
    /// masked or kept as the policy says for any other segment.
    ///
    /// Naming a segment in an exception keeps its name too.
    ///
    /// ```
    /// use hl7_2_redact::Policy;
    ///
    /// let message = "MSH|^~\\&|LAB\rZPD|local";
    /// let policy = Policy::routing_metadata();
    /// assert_eq!(policy.redact(message), "MSH|^~\\&|LAB\r***|***");
    ///
    /// let policy = policy.keep_segment_name("ZPD");
    /// assert_eq!(policy.redact(message), "MSH|^~\\&|LAB\rZPD|***");
    /// ```
    #[must_use]
    pub fn keep_segment_name(mut self, name: impl Into<Cow<'static, str>>) -> Self {
        self.names.insert(name.into());
        self
    }

    /// Use a different mask.
    #[must_use]
    pub fn mask_with(mut self, mask: impl Into<Cow<'static, str>>) -> Self {
        self.mask = mask.into();
        self
    }

    /// Choose what happens to text that is not a readable message.
    #[must_use]
    pub const fn on_unrecognised(mut self, unrecognised: Unrecognised) -> Self {
        self.unrecognised = Some(unrecognised);
        self
    }

    /// What happens to a field no exception names.
    #[must_use]
    pub const fn disposition(&self) -> Disposition {
        self.disposition
    }

    /// What happens to text that is not a readable message.
    ///
    /// Unless [`Policy::on_unrecognised`] says otherwise, it is rejected. The
    /// one exception is [`Policy::accept_all`] with nothing rejected, which
    /// changes nothing and so accepts it.
    #[must_use]
    pub fn unrecognised(&self) -> Unrecognised {
        self.unrecognised.unwrap_or(if self.changes_nothing() {
            Unrecognised::Accept
        } else {
            Unrecognised::Reject
        })
    }

    /// What this policy does with one field of a segment, so that a test can
    /// check a policy without a message.
    ///
    /// ```
    /// use hl7_2_redact::{Disposition, Policy};
    ///
    /// let policy = Policy::routing_metadata();
    /// assert_eq!(policy.disposition_of("MSH", 9), Disposition::Accept);
    /// assert_eq!(policy.disposition_of("PID", 5), Disposition::Reject);
    /// ```
    #[must_use]
    pub fn disposition_of(&self, segment: &str, field: usize) -> Disposition {
        let named = |list: &Exceptions| list.get(segment).is_some_and(|set| set.covers(field));
        // Reject first: a field in both lists is a mistake, and masking it is
        // the safe way to be wrong.
        if named(&self.reject) {
            Disposition::Reject
        } else if named(&self.accept) {
            Disposition::Accept
        } else {
            self.disposition
        }
    }

    /// Whether this policy keeps one field of a segment.
    #[must_use]
    pub fn accepts(&self, segment: &str, field: usize) -> bool {
        self.disposition_of(segment, field).is_accept()
    }

    /// A copy of `payload` that is safe to log.
    ///
    /// Empty text, and text that is only white space, is returned unchanged.
    /// Segments may end in `\r`, `\n` or both; in the result, `\r` separates
    /// them.
    #[must_use]
    pub fn redact(&self, payload: &str) -> String {
        let mut out = String::with_capacity(payload.len());
        self.redact_into(payload, &mut out);
        out
    }

    /// [`Policy::redact`], appending to a buffer you can reuse.
    pub fn redact_into(&self, payload: &str, out: &mut String) {
        if self.try_redact_into(payload, out).is_err() {
            out.push_str(&self.mask);
        }
    }

    /// [`Policy::redact`], reporting text that is not a readable message if
    /// the policy says [`Unrecognised::Refuse`].
    ///
    /// # Errors
    ///
    /// [`Refused`], only under [`Unrecognised::Refuse`]. It carries none of the
    /// text.
    pub fn try_redact(&self, payload: &str) -> Result<String, Refused> {
        let mut out = String::with_capacity(payload.len());
        self.try_redact_into(payload, &mut out)?;
        Ok(out)
    }

    /// [`Policy::try_redact`], appending to a buffer you can reuse. A refusal
    /// appends nothing.
    ///
    /// # Errors
    ///
    /// [`Refused`], as [`Policy::try_redact`].
    pub fn try_redact_into(&self, payload: &str, out: &mut String) -> Result<(), Refused> {
        if payload.trim().is_empty() {
            out.push_str(payload);
            return Ok(());
        }
        let header = match Header::read(payload) {
            Ok(header) => header,
            Err(reason) => {
                match self.unrecognised() {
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
        for (index, line) in lines(payload).enumerate() {
            let first = index == 0;
            if !first {
                out.push('\r');
            }
            self.redact_line(line, &header, first, out);
        }
        Ok(())
    }

    /// Redact one line, which may be a segment or the rest of a note.
    fn redact_line(&self, line: &str, header: &Header<'_>, first: bool, out: &mut String) {
        let (name, rest) = match line.split_once(header.separator) {
            Some((name, rest)) => (name, Some(rest)),
            None => (line, None),
        };
        let is_segment = self.keeps_name(name);
        out.push_str(if is_segment { name } else { &self.mask });

        let is_header = HEADERS.contains(&name);
        // A note can hold a line that looks like a header. Unless this is a
        // header the message can have here, no exception keeps its fields.
        let may_keep = !is_header || first || header.is_repeated_by(rest);
        let keeps = |number| {
            is_segment && self.accepts(name, number) && (may_keep || self.disposition.is_accept())
        };

        let first_number: usize = if is_header { 2 } else { 1 };
        let fields = rest.into_iter().flat_map(|r| r.split(header.separator));
        let checks_lines = !self.changes_nothing();
        let checks_forms = checks_lines && name == "MSH";
        let component = header.encoding.chars().next().unwrap_or_default();
        let mut ran_on = false;
        for (number, field) in (first_number..).zip(fields) {
            out.push(header.separator);
            // What follows a field that runs into another line is that line's,
            // at positions the policy did not mean.
            ran_on = ran_on || (checks_lines && self.runs_into_another_line(field));
            // An empty field stays empty, which is what keeps the shape.
            if !field.is_empty() {
                let shifted = checks_forms && !has_header_form(number, field, component);
                out.push_str(if keeps(number) && !ran_on && !shifted {
                    field
                } else {
                    &self.mask
                });
            }
        }
    }

    /// Whether a field seems to hold a segment break that was not split on
    /// (spec §5.2).
    fn runs_into_another_line(&self, field: &str) -> bool {
        if field.chars().any(is_control_or_line_separator) {
            return true;
        }
        field
            .len()
            .checked_sub(3)
            .and_then(|at| field.split_at_checked(at))
            .is_some_and(|(before, name)| {
                (before.ends_with(|c: char| c.is_whitespace() || c == '\\')
                    || before.ends_with("\\r")
                    || before.ends_with("\\n"))
                    && (self.names_segment(name) || is_site_segment_name(name))
            })
    }

    /// Whether HL7 or this policy knows `name` as a segment's.
    fn names_segment(&self, name: &str) -> bool {
        is_standard_segment_name(name)
            || self.names.contains(name)
            || self.accept.contains_key(name)
            || self.reject.contains_key(name)
    }

    /// Whether `name` is written out, rather than masked as text that is not a
    /// segment name.
    fn keeps_name(&self, name: &str) -> bool {
        self.names_segment(name)
            || self.changes_nothing()
            || (self.disposition.is_accept() && is_site_segment_name(name))
    }

    /// Whether every field of every segment is accepted.
    fn changes_nothing(&self) -> bool {
        self.disposition.is_accept() && self.reject.is_empty()
    }
}

/// Add fields to a segment's exception.
fn add(
    exceptions: &mut Exceptions,
    segment: Cow<'static, str>,
    fields: impl IntoIterator<Item = usize>,
) {
    exceptions
        .entry(segment)
        .or_insert_with(|| FieldSet::Only(BTreeSet::new()))
        .extend(fields);
}

/// What the first segment declares.
struct Header<'a> {
    /// `MSH`, or `BHS` or `FHS` for a batch.
    name: &'a str,
    /// Field 1.
    separator: char,
    /// Field 2.
    encoding: &'a str,
}

impl<'a> Header<'a> {
    fn read(payload: &'a str) -> Result<Self, Refusal> {
        let line = lines(payload).next().unwrap_or_default();
        let (name, rest) = line
            .split_at_checked(3)
            .filter(|(name, _)| HEADERS.contains(name))
            .ok_or(Refusal::NotAMessageHeader)?;
        let mut characters = rest.chars();
        let separator = characters.next().ok_or(Refusal::HeaderTooShort)?;
        let mut fields = characters.as_str().split(separator);
        let encoding = fields.next().unwrap_or_default();
        let third = fields.next().unwrap_or_default();

        // A separator that is not one splits the message in the wrong places,
        // so the fields would not be the ones a policy names.
        let length = encoding.chars().count();
        if !is_delimiter(separator)
            || USUAL_ENCODING_CHARACTERS.contains(&separator)
            || (separator != USUAL_SEPARATOR && line.contains(USUAL_SEPARATOR))
            || !(1..=MAX_ENCODING_CHARACTERS).contains(&length)
            || !encoding.chars().all(is_delimiter)
            || (encoding != DEFAULT_MASK && repeats_a_character(encoding))
            || is_left_over_punctuation(third)
        {
            return Err(Refusal::UnusableDelimiters);
        }
        if line.chars().any(is_control_or_line_separator) {
            return Err(Refusal::ControlCharacterInHeader);
        }
        Ok(Self {
            name,
            separator,
            encoding,
        })
    }

    /// Whether a later header line belongs to the same batch: only a batch has
    /// later headers, and they declare the same encoding characters.
    fn is_repeated_by(&self, rest: Option<&str>) -> bool {
        self.name != "MSH"
            && rest.is_some_and(|rest| first_field(rest, self.separator) == self.encoding)
    }
}

/// The text before the first separator, or all of it.
fn first_field(text: &str, separator: char) -> &str {
    text.split_once(separator).map_or(text, |(field, _)| field)
}

/// Whether a character can be a delimiter: punctuation or a symbol.
fn is_delimiter(character: char) -> bool {
    !(character.is_alphanumeric() || character.is_whitespace() || character.is_control())
}

/// Whether any character is there twice.
fn repeats_a_character(text: &str) -> bool {
    let mut seen = BTreeSet::new();
    !text.chars().all(|character| seen.insert(character))
}

/// Whether `MSH-3` is what a separator too many leaves of `MSH-2`, rather than
/// the name of an application: punctuation and symbols alone.
fn is_left_over_punctuation(field: &str) -> bool {
    // An explicit null, and the mask of an earlier redaction, are neither.
    !matches!(field, "" | "\"\"" | DEFAULT_MASK) && field.chars().all(is_delimiter)
}

/// Whether an `MSH` field that HL7 gives a fixed form has it (spec §5.3). A
/// separator too many or too few puts a neighbor's value in a position that a
/// policy keeps, and the form is what gives that away. Other fields pass.
fn has_header_form(number: usize, field: &str, component: char) -> bool {
    if field == "\"\"" {
        return true;
    }
    let mut parts = field.split(component);
    let first = parts.next().unwrap_or_default();
    match number {
        7 => {
            is_time_stamp(first)
                && parts
                    .next()
                    .is_none_or(|degree| matches!(degree, "" | "Y" | "L" | "D" | "H" | "M" | "S"))
                && parts.next().is_none()
        }
        9 => {
            is_message_code(first)
                && parts
                    .next()
                    .is_none_or(|event| event.is_empty() || is_message_code(event))
                && parts.next().is_none_or(is_structure_id)
                && parts.next().is_none()
        }
        11 => {
            matches!(first, "P" | "D" | "T")
                && parts
                    .next()
                    .is_none_or(|mode| matches!(mode, "" | "A" | "R" | "I" | "T"))
                && parts.next().is_none()
        }
        12 => is_version(first) && parts.all(is_version_detail),
        _ => true,
    }
}

/// Whether `text` is a time stamp: four to fourteen digits, then an optional
/// fraction and an optional zone.
fn is_time_stamp(text: &str) -> bool {
    let local = match text.rsplit_once(['+', '-']) {
        Some((local, zone)) if zone.len() == 4 && is_digits(zone) => local,
        Some(_) => return false,
        None => text,
    };
    let (whole, fraction) = match local.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (local, None),
    };
    (4..=14).contains(&whole.len())
        && is_digits(whole)
        && fraction.is_none_or(|digits| (1..=4).contains(&digits.len()) && is_digits(digits))
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

/// Three capitals or digits, as `ADT` and `A01` are.
fn is_message_code(text: &str) -> bool {
    text.len() == 3 && is_identifier(text)
}

/// A message structure such as `ADT_A01`, or nothing.
fn is_structure_id(text: &str) -> bool {
    text.is_empty() || ((3..=7).contains(&text.len()) && is_identifier(text))
}

fn is_identifier(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
}

/// A version such as `2.5` or `2.5.1`.
fn is_version(text: &str) -> bool {
    let parts = text.split('.');
    (2..=3).contains(&parts.clone().count())
        && parts
            .into_iter()
            .all(|part| part.len() == 1 && is_digits(part))
}

/// The country and profile parts that can follow a version: codes, which have
/// no lower case and no spaces.
fn is_version_detail(text: &str) -> bool {
    text.bytes().all(|byte| {
        byte.is_ascii_uppercase() || byte.is_ascii_digit() || matches!(byte, b'_' | b'.' | b'&')
    })
}

/// Whether a character can end a line for some reader, or command a terminal.
fn is_control_or_line_separator(character: char) -> bool {
    character.is_control() || matches!(character, '\u{2028}' | '\u{2029}')
}

/// The lines of a message that hold anything.
fn lines(payload: &str) -> impl Iterator<Item = &str> {
    payload.split(['\r', '\n']).filter(|line| !line.is_empty())
}

/// The field separator a message declares, or `None` if its header cannot be
/// read.
///
/// ```
/// use hl7_2_redact::separator_of;
///
/// assert_eq!(separator_of("MSH|^~\\&|LAB"), Some('|'));
/// assert_eq!(separator_of("MSH |^~\\&|LAB"), None);
/// ```
#[must_use]
pub fn separator_of(payload: &str) -> Option<char> {
    Header::read(payload).ok().map(|header| header.separator)
}

/// A copy of `payload` that is safe to log, under
/// [`Policy::routing_metadata`].
///
/// ```
/// use hl7_2_redact::redact;
///
/// assert_eq!(redact("MSH|^~\\&|LAB\rPID|1||241900"), "MSH|^~\\&|LAB\rPID|***||***");
/// assert_eq!(redact("{\"name\": \"Smith\"}"), "***");
/// ```
#[must_use]
pub fn redact(payload: &str) -> String {
    Policy::routing_metadata().redact(payload)
}
