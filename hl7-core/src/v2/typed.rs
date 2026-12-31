//! Struct mode: compile-time types for the feed that does not change.
//!
//! For a stable, long-lived interface, the right shape for a message is a
//! struct — the field names are checked, the types are converted once, and
//! the compiler notices when the code and the interface drift apart. That
//! is what [`FromHl7`] and [`ToHl7`] are, and what
//! `#[derive(FromHl7)]` writes for you when the `derive` feature is on.
//!
//! ## The escape hatch is part of the design
//!
//! Real feeds are stable until they are not: one vendor puts something in
//! `ZPD-2` that no struct models, and the choice becomes re-parse the raw
//! message or rewrite the library. Neither is necessary here. A struct can
//! carry a [`Raw`] field, which holds the whole parsed message alongside
//! the typed data, so the fallback is a method call on the object you
//! already have:
//!
//! ```
//! # #[cfg(feature = "derive")] fn main() -> Result<(), hl7_core::v2::Error> {
//! use hl7_core::v2::{FromHl7, Raw};
//!
//! #[derive(FromHl7)]
//! struct Admission {
//!     #[hl7("PID-3.1")]
//!     patient_id: String,
//!     #[hl7("PID-7.1")]
//!     birth_date: Option<String>,
//!     #[hl7("PID-3")]
//!     all_identifiers: Vec<String>,
//!     #[hl7(raw)]
//!     raw: Raw,
//! }
//!
//! let text = "MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rPID|1||241900~99~7||SMITH\rZPD|local";
//! let admission: Admission = hl7_core::v2::parse(text)?.decode()?;
//! assert_eq!(admission.patient_id, "241900");
//! assert_eq!(admission.all_identifiers.len(), 3);
//! assert_eq!(admission.birth_date, None);
//! // The one field no struct models, without a second parse:
//! assert_eq!(admission.raw.get("ZPD-1")?.as_deref(), Some("local"));
//! # Ok(())
//! # }
//! # #[cfg(not(feature = "derive"))] fn main() {}
//! ```

use crate::v2::{Error, Message};

/// A type that can be read out of a message — struct mode's entry point.
///
/// Implement it by hand, or derive it with `#[derive(FromHl7)]` and one
/// `#[hl7(...)]` attribute per field:
///
/// | attribute | meaning |
/// |---|---|
/// | `#[hl7("PID-5.1")]` | read this path through [`FromHl7Value`] |
/// | `#[hl7(nested)]` | the field's own `FromHl7` reads the same message |
/// | `#[hl7(raw)]` | the field is a [`Raw`] holding the whole message |
pub trait FromHl7: Sized {
    /// Read `message` into `Self`.
    /// # Errors
    ///
    /// [`Error`] when the message does not carry what this type needs, or
    /// carries it in a form the type cannot read.
    fn from_hl7(message: &Message) -> Result<Self, Error>;
}

/// A type that can be written back into a message, the inverse of
/// [`FromHl7`]. Derive it with `#[derive(ToHl7)]`, which uses the same
/// attributes and skips `raw` fields.
pub trait ToHl7 {
    /// Write `self` into `message`, creating fields as needed. Segments
    /// must already exist — see [`crate::v2::Builder`].
    /// # Errors
    ///
    /// [`Error`] when a value cannot be written where it belongs.
    fn to_hl7(&self, message: &mut Message) -> Result<(), Error>;
}

/// A type one struct field can be read from, given a path.
///
/// Implemented for every [`FromHl7Text`] scalar (including [`String`],
/// numbers, and [`bool`]), and for `Option<T>` and `Vec<T>` of those: `Option` for a
/// field that may be absent, `Vec` for one that repeats. A `Vec` reads
/// through [`Message::repetitions`], so `#[hl7("PID-3")]` on a `Vec` gives
/// one entry per repetition rather than one string holding all of them.
pub trait FromHl7Value: Sized {
    /// Read the value at `path` out of `message`.
    /// # Errors
    ///
    /// [`Error`] when the message does not carry what this type needs, or
    /// carries it in a form the type cannot read.
    fn from_hl7_value(message: &Message, path: &str) -> Result<Self, Error>;
}

/// The inverse of [`FromHl7Value`]. A [`ToHl7Text`] scalar can be written
/// as a required, optional, or repeating field.
///
/// Writing back a value that was not edited leaves the message as it is. An
/// edited value with delimiters in it cannot replace one that has parts, such
/// as all of `PID-5`: it is refused, because the parts would become one
/// escaped value. Name each part in its own path instead.
pub trait ToHl7Value {
    /// Write `self` to `path` in `message`.
    /// # Errors
    ///
    /// [`Error`] when a value cannot be written where it belongs.
    fn to_hl7_value(&self, message: &mut Message, path: &str) -> Result<(), Error>;
}

/// A scalar that can be converted from the text of one HL7® value.
///
/// This is the piece to implement for a domain type of your own — a
/// `PatientId`, a date type from whichever calendar crate you use — after
/// which `Option<T>` and `Vec<T>` work too, via [`FromHl7Value`].
pub trait FromHl7Text: Sized {
    /// Convert `text`, which is the decoded value at `path`. `path` is for
    /// the error message only.
    /// # Errors
    ///
    /// [`Error`] when the message does not carry what this type needs, or
    /// carries it in a form the type cannot read.
    fn from_hl7_text(text: &str, path: &str) -> Result<Self, Error>;
}

/// The inverse of [`FromHl7Text`]: how a scalar is written as HL7 text.
pub trait ToHl7Text {
    /// The text to write, or `None` to leave the field empty.
    fn to_hl7_text(&self) -> Option<String>;

    /// Whether `text`, as read from a message, already stands for this
    /// value, so that writing the value would only respell it. Such a write
    /// is skipped (spec §6.1). The default compares the spelling; a type
    /// that reads several spellings as one value should compare values.
    fn matches_hl7_text(&self, text: &str) -> bool {
        self.to_hl7_text().as_deref() == Some(text)
    }

    /// Refuse a value that must not be written, before anything is changed.
    /// `path` is for the error message only. The default accepts every value.
    /// # Errors
    ///
    /// [`Error`] when writing the value would produce something that cannot
    /// be read back, such as a non-finite number.
    fn check_hl7_text(&self, path: &str) -> Result<(), Error> {
        let _ = path;
        Ok(())
    }
}

impl FromHl7Text for String {
    fn from_hl7_text(text: &str, _path: &str) -> Result<String, Error> {
        Ok(text.to_string())
    }
}

impl ToHl7Text for String {
    fn to_hl7_text(&self) -> Option<String> {
        Some(self.clone())
    }
}

impl ToHl7Text for str {
    fn to_hl7_text(&self) -> Option<String> {
        Some(self.to_string())
    }
}

impl<T: ToHl7Text + ?Sized> ToHl7Text for &T {
    fn to_hl7_text(&self) -> Option<String> {
        (**self).to_hl7_text()
    }

    fn matches_hl7_text(&self, text: &str) -> bool {
        (**self).matches_hl7_text(text)
    }

    fn check_hl7_text(&self, path: &str) -> Result<(), Error> {
        (**self).check_hl7_text(path)
    }
}

/// `ID`-typed yes/no fields, which HL7 writes as `Y` and `N`. `1`/`0` and
/// `true`/`false` are accepted too, because senders write them; `Y`/`N` is
/// what gets written back.
impl FromHl7Text for bool {
    fn from_hl7_text(text: &str, path: &str) -> Result<bool, Error> {
        match text.trim() {
            "Y" | "y" | "1" | "true" | "TRUE" => Ok(true),
            "N" | "n" | "0" | "false" | "FALSE" => Ok(false),
            other => Err(Error::BadValue {
                path: path.to_string(),
                expected: "Y or N".to_string(),
                found: other.to_string(),
            }),
        }
    }
}

impl ToHl7Text for bool {
    fn to_hl7_text(&self) -> Option<String> {
        Some(if *self { "Y" } else { "N" }.to_string())
    }

    fn matches_hl7_text(&self, text: &str) -> bool {
        bool::from_hl7_text(text, "").is_ok_and(|read| read == *self)
    }
}

/// Numbers parse with their own `FromStr`, reported against the path.
macro_rules! numbers {
    ($($type:ty),*) => {$(
        impl FromHl7Text for $type {
            fn from_hl7_text(text: &str, path: &str) -> Result<$type, Error> {
                text.trim().parse().map_err(|_| Error::BadValue {
                    path: path.to_string(),
                    expected: stringify!($type).to_string(),
                    found: text.to_string(),
                })
            }
        }

        impl ToHl7Text for $type {
            fn to_hl7_text(&self) -> Option<String> {
                Some(self.to_string())
            }

            fn matches_hl7_text(&self, text: &str) -> bool {
                text.trim().parse::<$type>().is_ok_and(|read| read == *self)
            }
        }
    )*};
}

numbers!(
    i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize
);

/// Floating-point numbers must be finite (`RCA-FLT-2`, `RCA-FLT-4`): `NaN`
/// and infinities are rejected as [`Error::BadValue`].
macro_rules! floats {
    ($($type:ty),*) => {$(
        impl FromHl7Text for $type {
            fn from_hl7_text(text: &str, path: &str) -> Result<$type, Error> {
                text.trim()
                    .parse::<$type>()
                    .ok()
                    .filter(|value| value.is_finite())
                    .ok_or_else(|| Error::BadValue {
                        path: path.to_string(),
                        expected: stringify!($type).to_string(),
                        found: text.to_string(),
                    })
            }
        }

        impl ToHl7Text for $type {
            fn to_hl7_text(&self) -> Option<String> {
                Some(self.to_string())
            }

            fn matches_hl7_text(&self, text: &str) -> bool {
                text.trim()
                    .parse::<$type>()
                    .is_ok_and(|read| read.total_cmp(self).is_eq())
            }

            fn check_hl7_text(&self, path: &str) -> Result<(), Error> {
                if self.is_finite() {
                    return Ok(());
                }
                Err(Error::BadValue {
                    path: path.to_string(),
                    expected: stringify!($type).to_string(),
                    found: self.to_string(),
                })
            }
        }
    )*};
}

floats!(f32, f64);

/// A required scalar uses the same conversion as an optional scalar and
/// reports the path if the field has no value.
impl<T: FromHl7Text> FromHl7Value for T {
    fn from_hl7_value(message: &Message, path: &str) -> Result<Self, Error> {
        Option::<T>::from_hl7_value(message, path)?.ok_or_else(|| Error::MissingField {
            path: path.to_string(),
        })
    }
}

impl<T: ToHl7Text> ToHl7Value for T {
    fn to_hl7_value(&self, message: &mut Message, path: &str) -> Result<(), Error> {
        self.check_hl7_text(path)?;
        let target = position(path)?;
        let text = self.to_hl7_text();
        match text.as_deref() {
            // Writing no value over an explicit null would withdraw the
            // instruction the null gives.
            None | Some("") if is_null_at(message, &target) => return Ok(()),
            None => return message.clear(path),
            Some("") => {}
            Some(text) => {
                if read_at(message, &target).is_some_and(|read| self.matches_hl7_text(&read)) {
                    return Ok(());
                }
                let separators = message.separators();
                let levels = [
                    separators.repetition,
                    separators.component,
                    separators.subcomponent,
                ];
                check_not_flattened(message, text, path, || has_parts(message, &target, &levels))?;
            }
        }
        message.set(path, text.as_deref().unwrap_or_default())
    }
}

/// The one position a scalar path names: the first occurrence of the segment
/// and, under a component, the first repetition, unless the path says which.
/// Struct mode reads and writes a scalar here and nowhere else (spec §6.1).
fn position(path: &str) -> Result<er7::Path, Error> {
    let mut target = er7::Path::parse(path)?;
    target.segment_occurrence = target.segment_occurrence.or(Some(1));
    if target.component.is_some() {
        target.repetition = target.repetition.or(Some(1));
    }
    Ok(target)
}

/// The value at `target`, or `None` when it is absent, empty, or null.
fn read_at(message: &Message, target: &er7::Path) -> Option<String> {
    message
        .raw()
        .query_path(target)
        .into_iter()
        .next()
        .filter(|text| !text.is_empty())
}

/// Whether `target` holds the explicit null.
fn is_null_at(message: &Message, target: &er7::Path) -> bool {
    !message.separators().is_delimiter('"')
        && message
            .raw()
            .query_path_raw(target)
            .first()
            .is_some_and(|raw| raw == er7::message::NULL)
}

/// Whether a value at `target` is divided by one of `levels`. In raw text a
/// delimiter that is data is escaped, so any other one divides.
fn has_parts(message: &Message, target: &er7::Path, levels: &[char]) -> bool {
    message
        .raw()
        .query_path_raw(target)
        .iter()
        .any(|raw| raw.contains(levels))
}

/// Refuse `text` when it holds delimiters and the value it would replace is
/// divided by one of `levels` (spec §6.1). Reading such a value gives its
/// parts and their delimiters as one string; writing that string escapes the
/// delimiters, which would turn the parts into one value.
fn check_not_flattened(
    message: &Message,
    text: &str,
    path: &str,
    divided: impl FnOnce() -> bool,
) -> Result<(), Error> {
    let separators = message.separators();
    let delimiters = [
        separators.repetition,
        separators.component,
        separators.subcomponent,
    ];
    if text.contains(delimiters) && divided() {
        return Err(Error::UnwritablePath(format!(
            "{path}: the value there has parts, and this text would replace them with one \
             escaped value; name each part in its own path, or use `Message::set_er7`"
        )));
    }
    Ok(())
}

/// Absent, empty, and explicit-null values all read as `None`.
impl<T: FromHl7Text> FromHl7Value for Option<T> {
    fn from_hl7_value(message: &Message, path: &str) -> Result<Self, Error> {
        read_at(message, &position(path)?)
            .map(|text| T::from_hl7_text(&text, path))
            .transpose()
    }
}

impl<T: ToHl7Text> ToHl7Value for Option<T> {
    fn to_hl7_value(&self, message: &mut Message, path: &str) -> Result<(), Error> {
        match self {
            Some(value) => value.to_hl7_value(message, path),
            // An explicit null reads as `None`; writing that back keeps it.
            None if is_null_at(message, &position(path)?) => Ok(()),
            None => message.clear(path),
        }
    }
}

/// Read repetitions in message order, including matching segments when
/// the path leaves the segment occurrence open.
impl<T: FromHl7Text> FromHl7Value for Vec<T> {
    fn from_hl7_value(message: &Message, path: &str) -> Result<Self, Error> {
        message
            .repetitions(path)?
            .iter()
            .filter(|text| !text.is_empty())
            .map(|text| T::from_hl7_text(text, path))
            .collect()
    }
}

/// Read one entry per repetition, `None` where a repetition has no value, so
/// an entry's index is its repetition's position and a write puts every value
/// back where it came from.
impl<T: FromHl7Text> FromHl7Value for Vec<Option<T>> {
    fn from_hl7_value(message: &Message, path: &str) -> Result<Self, Error> {
        let target = er7::Path::parse(path)?;
        let texts = match (target.field, target.repetition) {
            (Some(number), None) => message.values_by_repetition(&target, number).concat(),
            _ => message.repetitions(path)?,
        };
        texts
            .iter()
            .map(|text| {
                (!text.is_empty())
                    .then(|| T::from_hl7_text(text, path))
                    .transpose()
            })
            .collect()
    }
}

/// Replace the list at the selected field, component, or subcomponent.
impl<T: ToHl7Text> ToHl7Value for Vec<T> {
    fn to_hl7_value(&self, message: &mut Message, path: &str) -> Result<(), Error> {
        let values: Vec<Option<&T>> = self.iter().map(Some).collect();
        write_list(&values, message, path, Positions::Unknown)
    }
}

/// Replace the list by position; `None` empties that repetition's value.
impl<T: ToHl7Text> ToHl7Value for Vec<Option<T>> {
    fn to_hl7_value(&self, message: &mut Message, path: &str) -> Result<(), Error> {
        let values: Vec<Option<&T>> = self.iter().map(Option::as_ref).collect();
        write_list(&values, message, path, Positions::Known)
    }
}

/// Whether a list says which repetition each of its values belongs to.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Positions {
    /// `Vec<Option<T>>`: an entry for every repetition.
    Known,
    /// `Vec<T>`: reading leaves out the repetitions with no value.
    Unknown,
}

fn write_list<T: ToHl7Text>(
    values: &[Option<&T>],
    message: &mut Message,
    path: &str,
    positions: Positions,
) -> Result<(), Error> {
    let mut target = er7::Path::parse(path)?;
    let field_number = target
        .field
        .ok_or_else(|| Error::UnwritablePath(format!("{path}: a repeating value needs a field")))?;
    if target.repetition.is_some() {
        return Err(Error::UnwritablePath(format!(
            "{path}: a repeating value needs an open repetition index"
        )));
    }
    // Checked here, not only per write: an empty vector writes nothing
    // and goes straight to truncating the field.
    if field_number <= 2 && matches!(target.segment.as_str(), "MSH" | "FHS" | "BHS") {
        return Err(Error::UnwritablePath(format!(
            "{}-{field_number} declares the message delimiters and cannot be rewritten",
            target.segment
        )));
    }
    // Every value and position is checked before the first write so a
    // rejected vector leaves the message unchanged.
    crate::v2::message::check_position(field_number, "field")?;
    if let Some(component) = target.component {
        crate::v2::message::check_position(component, "component")?;
    }
    if let Some(subcomponent) = target.subcomponent {
        crate::v2::message::check_position(subcomponent, "subcomponent")?;
    }
    if !values.is_empty() {
        crate::v2::message::check_position(values.len(), "repetition")?;
    }
    let occurrence = target.segment_occurrence.unwrap_or(1);
    if target.component.is_some()
        && let Some(existing) = message
            .raw()
            .segment_at(&target.segment, occurrence)
            .and_then(|segment| segment.field(field_number))
            .map(|field| field.repetitions.len())
        && existing > values.len()
    {
        crate::v2::message::check_position(existing, "repetition")?;
    }
    for value in values.iter().flatten() {
        value.check_hl7_text(path)?;
    }
    check_list_positions(values, message, &target, field_number, positions, path)?;
    target.segment_occurrence = Some(occurrence);
    let existing = message.values_by_repetition(&target, field_number).concat();
    let texts: Vec<Option<String>> = values
        .iter()
        .map(|value| value.and_then(ToHl7Text::to_hl7_text))
        .collect();
    let parts = [
        message.separators().component,
        message.separators().subcomponent,
    ];
    // Every edit checks the same open repetition path before any writes.
    let divided = has_parts(message, &target, &parts);
    let nulls = nulls_by_repetition(message, &target, existing.len());
    // The list as it was read, without the repetitions that have no value.
    // Closing those gaps would put a value with parts in another's place, or
    // remove an explicit null.
    if positions == Positions::Unknown
        && (divided || nulls.contains(&true))
        && is_as_read(values, &existing)
    {
        return Ok(());
    }
    // Whether the repetition at `index` already says what would be written.
    let unchanged = |index: usize| {
        let value = values.get(index).copied().flatten();
        let text = texts.get(index).and_then(Option::as_deref);
        match (value, text) {
            (Some(value), Some(text)) if !text.is_empty() => existing
                .get(index)
                .is_some_and(|read| !read.is_empty() && value.matches_hl7_text(read)),
            _ => nulls.get(index) == Some(&true),
        }
    };
    for (index, text) in texts.iter().enumerate() {
        if let Some(new) = text
            && !unchanged(index)
        {
            check_not_flattened(message, new, path, || divided)?;
        }
    }
    for (index, text) in texts.iter().enumerate() {
        if !unchanged(index) {
            target.repetition = index.checked_add(1);
            message.write_value(&target, text.as_deref())?;
        }
    }
    let Some(field) = message
        .raw_mut()
        .segment_at_mut(&target.segment, occurrence)
        .and_then(|segment| segment.field_mut(field_number))
    else {
        return Ok(());
    };
    if target.component.is_none() {
        field.repetitions.truncate(values.len());
    } else {
        // Later repetitions may still hold siblings outside the mapped path.
        for repetition in (1..=field.repetitions.len()).skip(values.len()) {
            target.repetition = Some(repetition);
            message.write_value(&target, None)?;
        }
    }
    Ok(())
}

/// Which of the first `count` repetitions at `target` hold the explicit null.
fn nulls_by_repetition(message: &Message, target: &er7::Path, count: usize) -> Vec<bool> {
    let mut at = target.clone();
    (1..=count)
        .map(|repetition| {
            at.repetition = Some(repetition);
            is_null_at(message, &at)
        })
        .collect()
}

/// Whether `values` are the ones a `Vec<T>` reads from `existing`: as many as
/// there are repetitions with a value, each standing for that one's text.
fn is_as_read<T: ToHl7Text>(values: &[Option<&T>], existing: &[String]) -> bool {
    let listed = || existing.iter().filter(|text| !text.is_empty());
    values.iter().flatten().count() == listed().count()
        && values
            .iter()
            .flatten()
            .zip(listed())
            .all(|(value, text)| value.matches_hl7_text(text))
}

/// Refuse a list that would put a value on data it does not belong to (spec
/// §6.1).
fn check_list_positions<T: ToHl7Text>(
    values: &[Option<&T>],
    message: &Message,
    target: &er7::Path,
    field_number: usize,
    positions: Positions,
    path: &str,
) -> Result<(), Error> {
    let existing = message.values_by_repetition(target, field_number);
    // Reading an open occurrence gathers every segment; writing goes to one.
    if existing
        .iter()
        .skip(1)
        .flatten()
        .any(|text| !text.is_empty())
    {
        return Err(Error::UnwritablePath(format!(
            "{path}: several segments have values here; name one, such as {}[1]",
            target.segment
        )));
    }
    if positions == Positions::Known || target.component.is_none() {
        return Ok(());
    }
    let siblings = message
        .raw()
        .segment_at(&target.segment, target.segment_occurrence.unwrap_or(1))
        .map_or(Vec::new(), |segment| {
            Message::has_siblings(segment, target, field_number)
        });
    let existing = existing.first().map_or(&[][..], Vec::as_slice);
    let Some(last) = existing.iter().rposition(|text| !text.is_empty()) else {
        // Nothing was there to be read, so nothing can be misplaced.
        return Ok(());
    };
    let new: Vec<String> = values
        .iter()
        .map(|value| {
            value
                .and_then(ToHl7Text::to_hl7_text)
                .unwrap_or(String::new())
        })
        .collect();
    // Reading skips a repetition with no value. A list built from that reading
    // is one place early from there on, and a value added at its end lands on
    // the skipped repetition's siblings.
    let filled = existing
        .iter()
        .zip(&new)
        .map(|(old, new)| old.is_empty() && !new.is_empty());
    let fills = filled.clone().take(last).any(|filled| filled)
        || filled
            .zip(&siblings)
            .any(|(filled, beside)| filled && *beside);
    // With entries added or removed, a value that now stands in for a
    // different one, and was elsewhere before, has left its siblings behind.
    let count = |texts: &[String]| texts.iter().filter(|text| !text.is_empty()).count();
    let shifted = count(existing) != count(&new)
        && siblings.contains(&true)
        && existing.iter().zip(values).any(|(old, value)| {
            value.is_some_and(|value| {
                !value.matches_hl7_text(old)
                    && existing
                        .iter()
                        .any(|other| !other.is_empty() && value.matches_hl7_text(other))
            })
        });
    if fills || shifted {
        return Err(Error::UnwritablePath(format!(
            "{path}: the list does not say which repetition each value belongs to, and \
             writing it would put a value beside another one's data; use a list of options"
        )));
    }
    Ok(())
}

/// The whole parsed message, kept alongside typed data.
///
/// A struct field of this type is what makes struct mode multi-modal: the
/// typed fields cover the interface as specified, and this covers the day
/// it turns out not to have been. See the module documentation.
#[derive(Debug, Clone)]
pub struct Raw {
    message: Message,
}

impl Raw {
    /// Keep `message` alongside typed data. `#[hl7(raw)]` calls this.
    #[must_use]
    pub fn new(message: Message) -> Raw {
        Raw { message }
    }

    /// The message itself, with everything on [`Message`] available.
    #[must_use]
    pub fn message(&self) -> &Message {
        &self.message
    }

    /// The value at `path`; see [`Message::get`].
    /// # Errors
    ///
    /// [`Error::Path`] when `path` is not a valid HL7 path.
    pub fn get(&self, path: &str) -> Result<Option<String>, Error> {
        self.message.get(path)
    }

    /// Every value at `path`; see [`Message::get_all`].
    /// # Errors
    ///
    /// [`Error::Path`] when `path` is not a valid HL7 path.
    pub fn get_all(&self, path: &str) -> Result<Vec<String>, Error> {
        self.message.get_all(path)
    }

    /// The message as a navigable tree; see [`Message::tree`].
    #[must_use]
    pub fn tree(&self) -> crate::v2::generic::Node {
        self.message.tree()
    }

    /// The message as ER7, exactly as it arrived.
    #[must_use]
    pub fn to_er7(&self) -> String {
        self.message.to_er7()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rPID|1||241900~99||SMITH^JOHN|||M";

    #[derive(Debug)]
    struct Patient {
        id: String,
        all_ids: Vec<String>,
        sequence: u32,
        middle: Option<String>,
        raw: Raw,
    }

    #[derive(Debug)]
    struct Empty;

    impl ToHl7Text for Empty {
        fn to_hl7_text(&self) -> Option<String> {
            None
        }
    }

    /// Read a `T` at `path`, change it, and write it back.
    fn rewrite<T: FromHl7Value + ToHl7Value>(
        pid: &str,
        path: &str,
        change: impl FnOnce(&mut T),
    ) -> Result<String, Error> {
        let mut message =
            crate::v2::parse(&format!("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rPID|{pid}")).unwrap();
        let before = message.to_er7();
        let mut value = T::from_hl7_value(&message, path)?;
        change(&mut value);
        let result = value.to_hl7_value(&mut message, path);
        let after = message.to_er7();
        if result.is_err() {
            assert_eq!(after, before, "a refused write changes nothing");
        }
        result.map(|()| after.split_once("PID|").unwrap().1.to_string())
    }

    #[test]
    fn an_unedited_value_with_parts_is_written_back_as_it_was() {
        for pid in [
            "SMITH&VAN^JOHN",
            "A^B~C^D",
            r"SMITH \T\ SONS^X",
            "A~~B^C",
            "1~2",
        ] {
            let same = |_: &mut String| {};
            assert_eq!(rewrite::<String>(pid, "PID-1", same).unwrap(), pid);
            let same = |_: &mut Option<String>| {};
            assert_eq!(rewrite::<Option<String>>(pid, "PID-1", same).unwrap(), pid);
            let same = |_: &mut Vec<String>| {};
            assert_eq!(rewrite::<Vec<String>>(pid, "PID-1", same).unwrap(), pid);
            let same = |_: &mut Vec<Option<String>>| {};
            assert_eq!(
                rewrite::<Vec<Option<String>>>(pid, "PID-1", same).unwrap(),
                pid
            );
        }
        // One part of a component, and an open repetition.
        let same = |_: &mut String| {};
        assert_eq!(
            rewrite::<String>("A^B&C~D^E&F", "PID-1.2", same).unwrap(),
            "A^B&C~D^E&F"
        );
    }

    #[test]
    fn a_list_of_literal_delimiters_round_trips() {
        let mut message = crate::v2::parse(TEXT).unwrap();
        let values = vec!["n^w".to_string(); 128];
        values.to_hl7_value(&mut message, "PID-3").unwrap();
        let reread = crate::v2::parse(&message.to_er7()).unwrap();
        assert_eq!(reread.repetitions("PID-3").unwrap(), values);
    }

    #[test]
    fn an_edit_cannot_turn_parts_into_one_escaped_value() {
        let refused = |result: Result<String, Error>| {
            assert!(
                matches!(result, Err(Error::UnwritablePath(_))),
                "{result:?}"
            );
        };
        let edit = |text: &mut String| *text = "SMITH^JANE".to_string();
        refused(rewrite::<String>("SMITH^JOHN", "PID-1", edit));
        let grow = |texts: &mut Vec<String>| texts.push("3^^^C".to_string());
        refused(rewrite::<Vec<String>>("1^^^A~2^^^B", "PID-1", grow));
        let shrink = |texts: &mut Vec<String>| drop(texts.remove(0));
        refused(rewrite::<Vec<String>>("1^^^A~2^^^B", "PID-1", shrink));

        // Text without delimiters replaces the whole value (spec §7.1).
        let plain = |text: &mut String| *text = "JONES".to_string();
        assert_eq!(
            rewrite::<String>("SMITH^JOHN", "PID-1", plain).unwrap(),
            "JONES"
        );
        // Where there are no parts to lose, a delimiter is data.
        let data = |text: &mut String| *text = "SMITH & SONS".to_string();
        assert_eq!(
            rewrite::<String>("SMITH", "PID-1", data).unwrap(),
            r"SMITH \T\ SONS"
        );
        let data = |texts: &mut Vec<String>| texts.push("C&D".to_string());
        assert_eq!(
            rewrite::<Vec<String>>("A~B", "PID-1", data).unwrap(),
            r"A~B~C\T\D"
        );
        // Shortening a list of plain values still works.
        let shrink = |texts: &mut Vec<String>| drop(texts.remove(0));
        assert_eq!(rewrite::<Vec<String>>("A~B", "PID-1", shrink).unwrap(), "B");
        let empty = |text: &mut String| text.clear();
        assert_eq!(rewrite::<String>("A^B|x", "PID-1", empty).unwrap(), "|x");
    }

    // The shape `#[derive(FromHl7)]` generates, written out so the trait is
    // tested without the derive feature.
    impl FromHl7 for Patient {
        fn from_hl7(message: &Message) -> Result<Patient, Error> {
            Ok(Patient {
                id: FromHl7Value::from_hl7_value(message, "PID-3.1")?,
                all_ids: FromHl7Value::from_hl7_value(message, "PID-3.1")?,
                sequence: FromHl7Value::from_hl7_value(message, "PID-1")?,
                middle: FromHl7Value::from_hl7_value(message, "PID-5.3")?,
                raw: Raw::new(message.clone()),
            })
        }
    }

    #[test]
    fn reads_scalars_repetitions_and_absences() {
        let patient: Patient = crate::v2::parse(TEXT).unwrap().decode().unwrap();
        assert_eq!(patient.id, "241900");
        assert_eq!(patient.all_ids, ["241900", "99"]);
        assert_eq!(patient.sequence, 1);
        assert_eq!(patient.middle, None);
        // And the escape hatch still reaches what the struct does not model.
        assert_eq!(patient.raw.get("PID-8").unwrap().as_deref(), Some("M"));
        assert_eq!(patient.raw.message().version(), crate::v2::Version::V2_5);
        assert_eq!(patient.raw.get_all("PID-3.1").unwrap(), ["241900", "99"]);
        assert!(patient.raw.tree().find("PID.5").is_some());
        assert_eq!(patient.raw.to_er7(), TEXT);
    }

    #[test]
    fn a_required_field_that_is_absent_is_an_error() {
        let message = crate::v2::parse("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rPID|1").unwrap();
        let error = Patient::from_hl7(&message).unwrap_err();
        assert!(
            matches!(&error, Error::MissingField { path } if path == "PID-3.1"),
            "{error}"
        );
    }

    #[test]
    fn a_value_of_the_wrong_shape_names_the_path() {
        let message = crate::v2::parse("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rPID|x||9").unwrap();
        let error = Patient::from_hl7(&message).unwrap_err();
        assert!(
            matches!(&error, Error::BadValue { path, .. } if path == "PID-1"),
            "{error}"
        );
        assert!(error.to_string().contains("u32"), "{error}");
    }

    #[test]
    fn writes_scalars_options_and_repetitions_back() {
        let mut message = crate::v2::parse("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rPID|1").unwrap();
        "SMITH"
            .to_string()
            .to_hl7_value(&mut message, "PID-5.1")
            .unwrap();
        7u32.to_hl7_value(&mut message, "PID-1").unwrap();
        true.to_hl7_value(&mut message, "PID-30").unwrap();
        None::<String>.to_hl7_value(&mut message, "PID-8").unwrap();
        vec!["A".to_string(), "B".to_string()]
            .to_hl7_value(&mut message, "PID-3.1")
            .unwrap();
        assert_eq!("literal".to_hl7_text().as_deref(), Some("literal"));
        Empty.to_hl7_value(&mut message, "PID-2").unwrap();
        assert_eq!(message.get("PID-5.1").unwrap().as_deref(), Some("SMITH"));
        assert_eq!(message.get("PID-1").unwrap().as_deref(), Some("7"));
        assert_eq!(message.get("PID-30").unwrap().as_deref(), Some("Y"));
        assert_eq!(message.get_all("PID-3.1").unwrap(), ["A", "B"]);
    }

    #[test]
    fn vector_writes_require_a_field_with_an_open_repetition() {
        let mut message = crate::v2::parse(TEXT).unwrap();
        for values in [vec![9u32], vec![]] {
            for path in ["PID", "PID-3[2].1"] {
                assert!(matches!(
                    values.to_hl7_value(&mut message, path),
                    Err(Error::UnwritablePath(reason)) if reason.contains(path)
                ));
            }
        }
        assert_eq!(message.to_er7(), TEXT);
    }

    #[test]
    fn booleans_read_the_spellings_senders_use() {
        for (text, expected) in [("Y", true), ("n", false), ("1", true), ("0", false)] {
            assert_eq!(bool::from_hl7_text(text, "PID-30").unwrap(), expected);
        }
        assert_eq!(true.to_hl7_text().as_deref(), Some("Y"));
        assert_eq!(false.to_hl7_text().as_deref(), Some("N"));
        assert!(bool::from_hl7_text("maybe", "PID-30").is_err());

        let mut msg = crate::v2::parse(TEXT).unwrap();
        assert!(Option::<String>::from_hl7_value(&msg, "BAD[").is_err());
        assert!(Vec::<String>::from_hl7_value(&msg, "BAD[").is_err());
        assert!(vec!["a"].to_hl7_value(&mut msg, "BAD[").is_err());
        assert!(vec!["a"].to_hl7_value(&mut msg, "ZZZ-1").is_err());
        assert!(
            Vec::<String>::new()
                .to_hl7_value(&mut msg, "MSH-2.1")
                .is_err()
        );
    }

    #[test]
    fn floats_reject_non_finite_values() {
        assert_eq!(f64::from_hl7_text("3.5", "OBX-5").unwrap(), 3.5_f64);
        assert_eq!(f32::from_hl7_text("-1.25", "OBX-5").unwrap(), -1.25_f32);
        assert_eq!(3.5_f64.to_hl7_text().as_deref(), Some("3.5"));
        let slice = "SMITH";
        assert_eq!(
            <&str as ToHl7Text>::to_hl7_text(&slice).as_deref(),
            Some("SMITH")
        );
        for bad in ["NaN", "inf", "-inf", "Infinity", "1e999"] {
            assert!(
                matches!(
                    f64::from_hl7_text(bad, "OBX-5"),
                    Err(Error::BadValue { .. })
                ),
                "{bad}"
            );
            assert!(
                matches!(
                    f32::from_hl7_text(bad, "OBX-5"),
                    Err(Error::BadValue { .. })
                ),
                "{bad}"
            );
        }
    }

    const HEADER: &str = "MSH|^~\\&|A||||1||ORU^R01|1|P|2.5";

    #[test]
    fn a_scalar_reads_only_the_position_it_writes_to() {
        let text = format!(
            "{HEADER}\rPID|1||111~222^^^HOSPB^MR\rOBX|1|NM|GLU^Glucose\r\
             OBX|2|NM|K^Potassium||6.9|mmol/L||HH"
        );
        let mut message = crate::v2::parse(&text).unwrap();
        for path in ["OBX-5", "OBX-6", "OBX-8", "PID-3.4", "PID-3.5", "PID-3.4.1"] {
            let value = Option::<String>::from_hl7_value(&message, path).unwrap();
            assert_eq!(value, None, "{path}");
            assert!(matches!(
                String::from_hl7_value(&message, path),
                Err(Error::MissingField { .. })
            ));
            value.to_hl7_value(&mut message, path).unwrap();
        }
        assert_eq!(message.to_er7(), text);
        // An index in the path still selects, and no component keeps the field.
        let read = |path| Option::<String>::from_hl7_value(&message, path).unwrap();
        assert_eq!(read("OBX[2]-5").as_deref(), Some("6.9"));
        assert_eq!(read("PID-3[2].4").as_deref(), Some("HOSPB"));
        assert_eq!(read("PID-3").as_deref(), Some("111~222^^^HOSPB^MR"));
        assert_eq!(read("PID-3.1").as_deref(), Some("111"));
    }

    #[test]
    fn writing_back_what_was_read_keeps_how_it_was_written() {
        fn same<T: FromHl7Value + ToHl7Value>(pid: &str, path: &str) {
            let after = rewrite::<T>(pid, path, |_| {}).unwrap();
            assert_eq!(after, pid, "{path}");
        }
        let pid = r#"007|7.40|1|||||""|0.0"#;
        same::<u32>(pid, "PID-1");
        same::<i64>(pid, "PID-1");
        same::<Option<u32>>(pid, "PID-1");
        same::<f64>(pid, "PID-2");
        same::<Option<f32>>(pid, "PID-2");
        same::<bool>(pid, "PID-3");
        same::<Option<bool>>(pid, "PID-3");
        same::<Option<String>>(pid, "PID-8");
        same::<Vec<String>>(pid, "PID-8");
        same::<Vec<Option<String>>>(pid, "PID-8");
        same::<Option<String>>(r#"A^"""#, "PID-1.2");
        same::<Vec<u32>>("007~008", "PID-1");
        same::<Vec<Option<u32>>>(r#"007~""~008"#, "PID-1");
        same::<Vec<u32>>(r#"007~""~008"#, "PID-1");
        same::<Vec<String>>(r#"A~""~B"#, "PID-1");
        same::<Vec<String>>(r#"A^x~""^y"#, "PID-1.1");
        same::<Vec<Option<f64>>>("7.40^a~8.50^b", "PID-1.1");
    }

    #[test]
    fn an_edited_value_is_still_written() {
        let edit = |value: &mut u32| *value = 8;
        assert_eq!(rewrite::<u32>("007", "PID-1", edit).unwrap(), "8");
        let empty = |value: &mut Option<String>| *value = None;
        assert_eq!(
            rewrite::<Option<String>>("x|y", "PID-1", empty).unwrap(),
            "|y"
        );
        let edit = |values: &mut Vec<u32>| values[1] = 9;
        assert_eq!(
            rewrite::<Vec<u32>>("007~008", "PID-1", edit).unwrap(),
            "007~9"
        );
    }

    #[test]
    fn a_shortened_list_of_numbers_keeps_each_value_with_its_own_data() {
        let shrink = |values: &mut Vec<u32>| {
            values.remove(0);
        };
        let result = rewrite::<Vec<u32>>("001^^^A~002^^^B", "PID-1.1", shrink);
        assert!(
            matches!(result, Err(Error::UnwritablePath(_))),
            "{result:?}"
        );
    }
}
