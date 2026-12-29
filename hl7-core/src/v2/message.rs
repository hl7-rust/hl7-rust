//! The parsed message: what release it speaks, what structure it is, and
//! how to read, change, and write it back.
//!
//! A [`Message`] is an `er7::Message` plus the two things `er7` cannot
//! know — which HL7® release the sender used, and which dictionary that
//! selects — and every mode reads it through those. It is also the
//! multi-modal escape hatch the design calls for: the raw message is never
//! consumed or discarded, so a caller who has decoded into a struct can
//! still reach [`Message::raw`] for the one vendor field the struct does
//! not model, without re-parsing.

use crate::v2::dictionary::Dictionary;
use crate::v2::generic::Node;
use crate::v2::structure::{self, Layout};
use crate::v2::validate::{Diagnostic, Severity};
use crate::v2::{Error, Options, Version, generic};
use er7::{Path, Segment, Separators};
use std::borrow::Cow;
use std::sync::Arc;

/// How a write resolves a segment path without an occurrence index.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SegmentSelection {
    ByPath,
    Appended,
}

/// One parsed HL7 v2 message.
///
/// Built by [`crate::v2::parse`] or [`crate::v2::parse_with_options`]; see the
/// crate documentation for the three modes that read it.
#[derive(Debug, Clone)]
pub struct Message {
    raw: er7::Message,
    version: Version,
    dictionary: Arc<Dictionary>,
    // Only explicit choices survive a change to MSH-12.
    forced_version: Option<Version>,
    custom_dictionary: bool,
}

impl Message {
    /// Parse `text` under `options`. See [`crate::v2::parse_with_options`],
    /// which is the same call under the name callers reach for.
    pub(crate) fn parse(text: &str, options: &Options) -> Result<Message, Error> {
        let raw = er7::parse(&crate::v2::normalize(text))?;
        Self::from_raw(raw, options)
    }

    /// Resolve the current header without rendering or trimming edited fields.
    pub(crate) fn from_raw(raw: er7::Message, options: &Options) -> Result<Message, Error> {
        if raw.segments.first().is_none_or(|s| s.name != "MSH") {
            return Err(Error::MissingMsh);
        }
        // RCA-IN-2, RCA-IN-6: a message must say what release it speaks.
        // MSH-12 is required even when `Options::version` is set; the
        // option only chooses which release reads a message that has one.
        let declared = raw.query("MSH[1]-12.1").ok().flatten().unwrap_or_default();
        if declared.trim().is_empty() {
            return Err(Error::MissingVersion);
        }
        let nearest = Version::nearest(&declared).ok_or(Error::BadVersion(declared))?;
        let version = options.version.unwrap_or(nearest);
        let dictionary = match &options.dictionary {
            Some(dictionary) => Arc::clone(dictionary),
            None => version.dictionary()?,
        };
        let message = Message {
            raw,
            version,
            dictionary,
            forced_version: options.version,
            custom_dictionary: options.dictionary.is_some(),
        };
        if options.strict {
            let failures: Vec<Diagnostic> = message
                .validate()
                .into_iter()
                .filter(|diagnostic| diagnostic.severity == Severity::Error)
                .collect();
            if !failures.is_empty() {
                return Err(Error::Invalid(failures));
            }
        }
        Ok(message)
    }

    /// The HL7 release this message is read as: MSH-12 resolved through
    /// [`Version::nearest`], or whatever [`Options::version`] forced.
    #[must_use]
    pub fn version(&self) -> Version {
        self.version
    }

    /// The dictionary this message is read through.
    #[must_use]
    pub fn dictionary(&self) -> &Dictionary {
        &self.dictionary
    }

    pub(crate) fn overrides(&self) -> Options {
        Options {
            version: self.forced_version,
            dictionary: self.custom_dictionary.then(|| Arc::clone(&self.dictionary)),
            strict: false,
        }
    }

    /// The message structure ID: MSH-9.3 when the sender supplied one,
    /// otherwise derived from MSH-9.1 and MSH-9.2 through the dictionary —
    /// `ORU_R01`, `ADT_A01`, `ACK`.
    ///
    /// Read from the message each time rather than cached at parse, so a
    /// message whose header was changed — by [`Message::set`] or by
    /// [`crate::v2::Builder`] — reports what it now says it is.
    #[must_use]
    pub fn structure_id(&self) -> String {
        let query = |path: &str| self.raw.query(path).ok().flatten();
        match query("MSH[1]-9.3").filter(|id| !id.is_empty()) {
            Some(id) => id,
            None => self.dictionary.structure_id(
                &query("MSH[1]-9.1").unwrap_or_default(),
                &query("MSH[1]-9.2").unwrap_or_default(),
            ),
        }
    }

    /// The delimiters this message declared in MSH-1 and MSH-2.
    #[must_use]
    pub fn separators(&self) -> &Separators {
        &self.raw.separators
    }

    /// The underlying `er7` message — the escape hatch.
    ///
    /// Everything this crate knows is derived from here, and nothing is
    /// lost on the way in, so a caller who needs a field no mode models
    /// reads it here rather than parsing the text a second time.
    #[must_use]
    pub fn raw(&self) -> &er7::Message {
        &self.raw
    }

    /// The underlying `er7` message, mutably. Changes are visible to every
    /// other method immediately, including [`Message::to_er7`].
    pub fn raw_mut(&mut self) -> &mut er7::Message {
        &mut self.raw
    }

    /// Take the underlying `er7` message, dropping the dictionary.
    #[must_use]
    pub fn into_raw(self) -> er7::Message {
        self.raw
    }

    /// Every segment, in message order.
    pub fn segments(&self) -> impl Iterator<Item = &Segment> {
        self.raw.segments.iter()
    }

    /// The first segment named `name`.
    #[must_use]
    pub fn segment(&self, name: &str) -> Option<&Segment> {
        self.raw.segment(name)
    }

    /// The `occurrence`-th (1-based) segment named `name`.
    #[must_use]
    pub fn segment_at(&self, name: &str, occurrence: usize) -> Option<&Segment> {
        self.raw.segment_at(name, occurrence)
    }

    /// Write the message back as ER7.
    ///
    /// For a message parsed and not modified this reproduces the input,
    /// differing only where the input was not canonical (other segment
    /// terminators, blank lines, leading whitespace) — that guarantee is
    /// `er7`'s, and this crate does not weaken it.
    #[must_use]
    pub fn to_er7(&self) -> String {
        self.raw.to_er7()
    }

    /// Write the message back as ER7, choosing the segment terminator; see
    /// [`er7::RenderOptions`].
    #[must_use]
    pub fn to_er7_with(&self, options: er7::RenderOptions) -> String {
        self.raw.to_er7_with(options)
    }

    // ---- generic mode ---------------------------------------------------

    /// The whole message as a navigable tree, with segments grouped into
    /// the message structure when they fit it and left flat when they do
    /// not. See [`crate::v2::generic`] for the naming rules.
    #[must_use]
    pub fn tree(&self) -> Node {
        self.tree_with_options(true)
    }

    /// The message as a tree, with message-structure grouping optionally
    /// suppressed. A flat tree is one node per segment under the root, and
    /// is what a caller who navigates by segment name wants.
    #[must_use]
    pub fn tree_with_options(&self, grouped: bool) -> Node {
        let separators = &self.raw.separators;
        let mut occurrences: Vec<usize> = Vec::with_capacity(self.raw.segments.len());
        let mut counts: std::collections::BTreeMap<&str, usize> =
            std::collections::BTreeMap::default();
        for segment in &self.raw.segments {
            let count = counts.entry(segment.name.as_str()).or_default();
            // RCA-EXC-2: a count of the elements of `self.raw.segments`, so
            // at most its length, which is at most `isize::MAX`.
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "RCA-EXC-2: counts elements of a slice, proof above"
            )]
            let next = *count + 1;
            *count = next;
            occurrences.push(next);
        }
        let nodes: Vec<Node> = self
            .raw
            .segments
            .iter()
            .zip(&occurrences)
            .map(|(segment, occurrence)| {
                generic::segment(segment, *occurrence, &self.dictionary, separators)
            })
            .collect();
        let structure_id = self.structure_id();
        let children = match grouped.then(|| self.layout()).flatten() {
            Some(layout) => build(&layout, &nodes, &structure_id),
            None => nodes,
        };
        generic::root(&structure_id, children)
    }

    /// How this message's segments fit its structure, or `None` when the
    /// dictionary has no grammar for it or the segments do not fit.
    #[must_use]
    pub fn layout(&self) -> Option<Vec<Layout>> {
        let items = self.dictionary.structure(&self.structure_id())?;
        let names: Vec<&str> = self
            .raw
            .segments
            .iter()
            .map(|segment| segment.name.as_str())
            .collect();
        structure::group(items, &names)
    }

    // ---- reading --------------------------------------------------------

    /// The value at `path`, e.g. `PID-5.1`, `OBX[2]-5`, `MSH-9.3`.
    ///
    /// Returns the decoded text of the first match, or `None` when the path
    /// names nothing in this message. Path syntax is `er7`'s; see
    /// [`er7::Path`].
    ///
    /// # The explicit null reads as empty here
    ///
    /// Decoded, `""` *is* the empty string, so a field the sender nulled
    /// and a field they left empty both come back as `Some("")`. The two
    /// are opposite instructions — "clear what you have" against "I am
    /// saying nothing about this" — and acting on the wrong one leaves a
    /// withdrawn allergy on a record, so where the difference matters, ask
    /// a reader that keeps it:
    ///
    /// ```
    /// let message = hl7_core::v2::parse("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rPID|1|\"\"||X")?;
    ///
    /// // Indistinguishable through `get`: PID-2 is null, PID-3 is empty.
    /// assert_eq!(message.get("PID-2")?.as_deref(), Some(""));
    /// assert_eq!(message.get("PID-3")?.as_deref(), Some(""));
    ///
    /// // Distinct in the tree: the null is a node, the empty field is not.
    /// let tree = message.tree();
    /// let null = tree.descendants().find(|n| n.path() == "PID[1]-2[1]").unwrap();
    /// assert!(null.is_null());
    /// assert!(tree.descendants().all(|n| n.path() != "PID[1]-3[1]"));
    /// # Ok::<(), hl7_core::v2::Error>(())
    /// ```
    ///
    /// [`Message::set_null`] is the writing half of the same distinction
    /// (§7.2).
    /// # Errors
    ///
    /// [`Error::Path`] when `path` is not a valid HL7 path.
    pub fn get(&self, path: &str) -> Result<Option<String>, Error> {
        Ok(self.raw.query(path)?)
    }

    /// Every value matching `path`. A path that omits an occurrence or a
    /// repetition matches all of them, so `OBX-5` reads every result in the
    /// message in one call.
    /// # Errors
    ///
    /// [`Error::Path`] when `path` is not a valid HL7 path.
    pub fn get_all(&self, path: &str) -> Result<Vec<String>, Error> {
        Ok(self.raw.query_all(path)?)
    }

    /// Every repetition of the field at `path`, in message order.
    ///
    /// This differs from [`Message::get_all`] at exactly one point: a path
    /// that names a whole field, such as `PID-3`, is one value to `er7` —
    /// the field's text, repetition separators and all — because that is
    /// what the field *is*. Here it is the repetitions, because a caller
    /// asking for a list of them is asking about `241900~99~7` as three
    /// identifiers rather than one string. Paths that already name a
    /// repetition or a component behave as [`Message::get_all`].
    ///
    /// ```
    /// let message = hl7_core::v2::parse("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rPID|1||241900~99~7")?;
    /// assert_eq!(message.repetitions("PID-3")?, ["241900", "99", "7"]);
    /// assert_eq!(message.get("PID-3")?.as_deref(), Some("241900~99~7"));
    /// # Ok::<(), hl7_core::v2::Error>(())
    /// ```
    /// # Errors
    ///
    /// [`Error::Path`] when `path` is not a valid HL7 path.
    pub fn repetitions(&self, path: &str) -> Result<Vec<String>, Error> {
        let parsed = Path::parse(path)?;
        let Some(number) = parsed.field else {
            return self.get_all(path);
        };
        if parsed.repetition.is_some() || parsed.component.is_some() {
            return self.get_all(path);
        }
        let mut values = Vec::new();
        let named = self
            .raw
            .segments
            .iter()
            .filter(|segment| segment.name == parsed.segment);
        for (occurrence, segment) in (1_usize..).zip(named) {
            if parsed
                .segment_occurrence
                .is_some_and(|wanted| wanted != occurrence)
            {
                continue;
            }
            values.extend(segment.field(number).into_iter().flat_map(|field| {
                field
                    .repetitions
                    .iter()
                    .map(|repetition| repetition.to_text(&self.raw.separators))
            }));
        }
        Ok(values)
    }

    /// The text at `path` in every repetition of field `number`, one list for
    /// each segment `path` matches. A repetition with nothing there gives an
    /// empty string, so an index in the list is a repetition's position.
    pub(crate) fn values_by_repetition(&self, path: &Path, number: usize) -> Vec<Vec<String>> {
        let separators = &self.raw.separators;
        let text = |repetition: &er7::Repetition| match (path.component, path.subcomponent) {
            (None, _) => Some(repetition.to_text(separators)),
            (Some(component), None) => repetition
                .component(component)
                .map(|component| component.to_text(separators)),
            (Some(component), Some(subcomponent)) => repetition
                .component(component)
                .and_then(|component| component.subcomponent(subcomponent))
                .map(|subcomponent| subcomponent.value(separators).into_owned()),
        };
        (1_usize..)
            .zip(self.raw.segments_named(&path.segment))
            .filter(|(occurrence, _)| {
                path.segment_occurrence
                    .is_none_or(|wanted| wanted == *occurrence)
            })
            .map(|(_, segment)| {
                segment
                    .field(number)
                    .into_iter()
                    .flat_map(|field| &field.repetitions)
                    // hl7-core/spec/v2/index.md §6.1: nothing there is the empty string.
                    .map(|repetition| text(repetition).unwrap_or(String::new()))
                    .collect()
            })
            .collect()
    }

    /// Whether each repetition of field `number` in `segment` holds data
    /// outside the component or subcomponent `path` names.
    pub(crate) fn has_siblings(segment: &er7::Segment, path: &Path, number: usize) -> Vec<bool> {
        let beside = |repetition: &er7::Repetition| {
            (1_usize..)
                .zip(&repetition.components)
                .any(|(component, content)| {
                    (1_usize..)
                        .zip(&content.subcomponents)
                        .any(|(subcomponent, leaf)| {
                            let mapped = path.component.is_none_or(|n| n == component)
                                && path.subcomponent.is_none_or(|n| n == subcomponent);
                            !mapped && !leaf.is_empty()
                        })
                })
        };
        segment
            .field(number)
            .into_iter()
            .flat_map(|field| &field.repetitions)
            .map(beside)
            .collect()
    }

    /// The data type the dictionary gives the field at `path`, resolving
    /// OBX-5 through OBX-2. `None` when the segment or field is unknown.
    /// # Errors
    ///
    /// [`Error::Path`] when `path` is not a valid HL7 path.
    pub fn type_of(&self, path: &str) -> Result<Option<String>, Error> {
        let path = Path::parse(path)?;
        let Some(field) = path.field else {
            return Ok(None);
        };
        let occurrence = path.segment_occurrence.unwrap_or(1);
        let Some(segment) = self.raw.segment_at(&path.segment, occurrence) else {
            return Ok(None);
        };
        Ok(match self.dictionary.field_type(&path.segment, field) {
            Some(crate::v2::dictionary::VARIABLE) => self
                .dictionary
                .variable_type(segment, &self.raw.separators)
                .map(str::to_string)
                .or_else(|| {
                    segment
                        .first_value(2, 1, &self.raw.separators)
                        .map(|v| v.trim().to_ascii_uppercase())
                        .filter(|v| !v.is_empty())
                }),
            other => other.map(str::to_string),
        })
    }

    // ---- writing --------------------------------------------------------

    /// Set the value at `path`, creating whatever the path names and the
    /// message does not yet have.
    ///
    /// `value` is data, not wire format: delimiters inside it are escaped,
    /// so setting `SMITH^JOHN` writes one component containing a literal
    /// caret. A value of exactly two quotation marks is escaped as literal
    /// text. Use [`Message::set_null`] to write the explicit null.
    /// Use [`Message::set_er7`] to write text that is already
    /// encoded, and note that setting a level replaces everything beneath
    /// it — `set("PID-5", ...)` replaces all repetitions of PID-5, while
    /// `set("PID-5[1]", ...)` replaces only the first.
    ///
    /// The segment must already exist; [`Message::append_segment`] and
    /// [`crate::v2::Builder`] create segments.
    ///
    /// ```
    /// let mut message = hl7_core::v2::parse("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rPID|1")?;
    /// message.set("PID-5.1", "SMITH")?;
    /// message.set("PID-5.2", "JOHN")?;
    /// assert_eq!(message.get("PID-5")?.as_deref(), Some("SMITH^JOHN"));
    /// # Ok::<(), hl7_core::v2::Error>(())
    /// ```
    /// # Errors
    ///
    /// [`Error::Path`] when `path` is not a valid HL7 path, or names a
    /// position that cannot be written.
    pub fn set(&mut self, path: &str, value: &str) -> Result<(), Error> {
        self.write_value(&Path::parse(path)?, Some(value))
    }

    /// Set the value at `path` to text that is already ER7-encoded, so its
    /// delimiters keep their structural meaning: `set_er7("PID-5",
    /// "SMITH^JOHN")` writes two components.
    ///
    /// Only the levels below the one the path names may divide the text. A
    /// delimiter at that level or above is refused, so writing to
    /// `PID-5.1.2` takes no component, repetition, or subcomponent
    /// separator.
    /// # Errors
    ///
    /// [`Error::Path`] when `path` is not a valid HL7 path, or names a
    /// position that cannot be written.
    pub fn set_er7(&mut self, path: &str, er7_text: &str) -> Result<(), Error> {
        self.set_er7_with_selection(path, er7_text, SegmentSelection::ByPath)
    }

    pub(crate) fn set_er7_with_selection(
        &mut self,
        path: &str,
        er7_text: &str,
        selection: SegmentSelection,
    ) -> Result<(), Error> {
        self.write(&Path::parse(path)?, er7_text, Create::Yes, selection)
    }

    /// Set the value at `path` to the HL7 explicit null `""`, which tells
    /// the receiver to clear the value rather than leave it alone. This is
    /// not the same as [`Message::clear`].
    /// # Errors
    ///
    /// [`Error::Path`] when `path` is not a valid HL7 path, or names a
    /// position that cannot be written. [`Error::UnwritablePath`] when a
    /// quotation mark is a delimiter and no null marker can be written.
    pub fn set_null(&mut self, path: &str) -> Result<(), Error> {
        if self.separators().is_delimiter('"') {
            return Err(Error::UnwritablePath(
                "a quotation mark is a delimiter, so this message cannot encode null".into(),
            ));
        }
        self.set_er7(path, er7::message::NULL)
    }

    /// Empty the value at `path`, as if the sender had never populated it.
    /// Compare [`Message::set_null`], which says "clear this" out loud.
    ///
    /// Clearing what is already absent does nothing and succeeds — it does
    /// not create the empty field it would then be emptying, and it does
    /// not fail on a missing segment. That is what makes writing an
    /// `Option::None` in struct mode a no-op rather than a message full of
    /// empty components.
    /// # Errors
    ///
    /// [`Error::Path`] when `path` is not a valid HL7 path, or names a
    /// position that cannot be written.
    pub fn clear(&mut self, path: &str) -> Result<(), Error> {
        self.write_value(&Path::parse(path)?, None)
    }

    /// Set plain text or clear an existing value at an already-parsed path.
    pub(crate) fn write_value(&mut self, path: &Path, value: Option<&str>) -> Result<(), Error> {
        match value {
            Some(text) => {
                let encoded = encode_text(text, &self.raw.separators);
                self.write(path, &encoded, Create::Yes, SegmentSelection::ByPath)
            }
            None => self.write(path, "", Create::No, SegmentSelection::ByPath),
        }
    }

    /// Write already-encoded text at `path`, growing the message to fit
    /// when `create` says to and stopping quietly when it does not.
    fn write(
        &mut self,
        path: &Path,
        encoded: &str,
        create: Create,
        selection: SegmentSelection,
    ) -> Result<(), Error> {
        let separators = self.raw.separators;
        let Some(number) = path.field else {
            return Err(Error::UnwritablePath(
                "a path must name a field to be written".to_string(),
            ));
        };
        if encoded.contains([separators.field, '\r', '\n']) {
            return Err(Error::UnwritablePath(
                "encoded value may not contain a field separator or line break".to_string(),
            ));
        }
        check_write(path, number, encoded, &separators)?;
        let occurrence = path.segment_occurrence.unwrap_or(1);
        let selected = if selection == SegmentSelection::Appended
            && path.segment_occurrence.is_none()
            && self
                .raw
                .segments
                .last()
                .is_some_and(|last| last.name == path.segment)
        {
            self.raw.segments.last_mut()
        } else {
            self.raw.segment_at_mut(&path.segment, occurrence)
        };
        let segment = match selected {
            Some(segment) => segment,
            None if create == Create::No => return Ok(()),
            None => {
                return Err(Error::NoSuchSegment {
                    name: path.segment.clone(),
                    occurrence,
                });
            }
        };
        if segment.is_header() && number <= 2 {
            return Err(Error::UnwritablePath(format!(
                "{}-{number} declares the message delimiters and cannot be rewritten",
                segment.name
            )));
        }
        let Some(field) = grow(&mut segment.fields, number, create) else {
            return Ok(());
        };
        if path.repetition.is_none() && path.component.is_none() {
            field.repetitions.clear();
            if !encoded.is_empty() {
                field.repetitions.extend(
                    encoded
                        .split(separators.repetition)
                        .map(|text| repetition_from(text, &separators)),
                );
            }
            return Ok(());
        }
        let repetition = path.repetition.unwrap_or(1);
        let Some(repetition) = grow(&mut field.repetitions, repetition, create) else {
            return Ok(());
        };
        // Each level below the one the path names is filled by splitting
        // the text on that level's delimiter, so `set_er7("PID-5",
        // "SMITH^JOHN")` writes two components while `set` — which escaped
        // the caret first — writes one.
        match (path.component, path.subcomponent) {
            (None, _) => {
                *repetition = repetition_from(encoded, &separators);
            }
            (Some(component), None) => {
                let Some(slot) = grow(&mut repetition.components, component, create) else {
                    return Ok(());
                };
                *slot = component_from(encoded, &separators);
            }
            (Some(component), Some(subcomponent)) => {
                let Some(component) = grow(&mut repetition.components, component, create) else {
                    return Ok(());
                };
                let Some(slot) = grow(&mut component.subcomponents, subcomponent, create) else {
                    return Ok(());
                };
                *slot = er7::Subcomponent::new(encoded);
            }
        }
        Ok(())
    }

    /// Append a segment named `name` and return it for populating. Header
    /// segments start with the active delimiters in fields 1 and 2.
    ///
    /// The name is three ASCII capitals or digits starting with a capital.
    /// A further `MSH` is allowed: it starts the next message of a stream
    /// (see [`crate::v2::split_messages`]).
    ///
    /// ```
    /// let mut message = hl7_core::v2::parse("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5")?;
    /// message.append_segment("PID")?;
    /// message.set("PID-3.1", "241900")?;
    /// assert!(message.to_er7().ends_with("\rPID|||241900"));
    /// # Ok::<(), hl7_core::v2::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::UnwritablePath`] for any other name, leaving the message as
    /// it was.
    pub fn append_segment(&mut self, name: &str) -> Result<&mut Segment, Error> {
        let segment = self.new_segment(name)?;
        Ok(self.raw.segments.push_mut(segment))
    }

    /// Insert a segment at `index`, initialized as in [`Self::append_segment`].
    /// Inserting is how a segment lands in the place its structure expects
    /// rather than after everything else.
    ///
    /// # Errors
    ///
    /// [`Error::UnwritablePath`] when `index` is `0` (the MSH header stays
    /// first) or past the end of the segment list (the index is never
    /// clamped), or for a name [`Self::append_segment`] refuses.
    pub fn insert_segment(&mut self, index: usize, name: &str) -> Result<&mut Segment, Error> {
        let count = self.raw.segments.len();
        if index == 0 || index > count {
            return Err(Error::UnwritablePath(format!(
                "segment index {index} is outside 1..={count}"
            )));
        }
        let segment = self.new_segment(name)?;
        Ok(self.raw.segments.insert_mut(index, segment))
    }

    fn new_segment(&self, name: &str) -> Result<Segment, Error> {
        check_segment_name(name, self.separators())?;
        let mut segment = Segment {
            name: name.to_string(),
            fields: Vec::new(),
        };
        if segment.is_header() {
            let separators = self.separators();
            // The declaration itself is literal ER7. Keep each field in one leaf.
            for raw in [
                separators.field.to_string(),
                separators.encoding_characters(),
            ] {
                segment.fields.push(er7::Field {
                    repetitions: vec![er7::Repetition {
                        components: vec![er7::Component {
                            subcomponents: vec![er7::Subcomponent::new(raw)],
                        }],
                    }],
                });
            }
        }
        Ok(segment)
    }

    /// Remove the `occurrence`-th (1-based) segment named `name`, returning
    /// it. The MSH header cannot be removed.
    pub fn remove_segment(&mut self, name: &str, occurrence: usize) -> Option<Segment> {
        let (index, _) = self
            .raw
            .segments
            .iter()
            .enumerate()
            .filter(|(_, segment)| segment.name == name)
            .nth(occurrence.checked_sub(1)?)?;
        if index == 0 {
            return None;
        }
        Some(self.raw.segments.remove(index))
    }

    /// Remove every segment named `name`, returning how many went. The MSH
    /// header is never removed.
    pub fn remove_segments(&mut self, name: &str) -> usize {
        let before = self.raw.segments.len();
        let mut header = true;
        self.raw.segments.retain(|segment| {
            let keep = header || segment.name != name;
            header = false;
            keep
        });
        // Retaining never grows the list, so the difference is the count removed.
        before.abs_diff(self.raw.segments.len())
    }

    // ---- validation and struct mode -------------------------------------

    /// Check this message against its dictionary; see [`crate::v2::validate`].
    ///
    /// Never fails and never changes the message: it reports. Parsing with
    /// [`Options::strict`] runs the same check and turns any
    /// [`Severity::Error`] into a parse failure.
    #[must_use]
    pub fn validate(&self) -> Vec<Diagnostic> {
        crate::v2::validate::validate(self)
    }

    /// Decode into a type that implements [`crate::v2::FromHl7`] — struct mode.
    ///
    /// ```
    /// # #[cfg(feature = "derive")] fn main() -> Result<(), hl7_core::v2::Error> {
    /// use hl7_core::v2::FromHl7;
    ///
    /// #[derive(FromHl7)]
    /// struct Patient {
    ///     #[hl7("PID-3.1")]
    ///     id: String,
    ///     #[hl7("PID-5.1.1")]
    ///     family_name: String,
    /// }
    ///
    /// let message = hl7_core::v2::parse("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rPID|1||241900||SMITH^JOHN")?;
    /// let patient: Patient = message.decode()?;
    /// assert_eq!(patient.id, "241900");
    /// assert_eq!(patient.family_name, "SMITH");
    /// # Ok(())
    /// # }
    /// # #[cfg(not(feature = "derive"))] fn main() {}
    /// ```
    /// # Errors
    ///
    /// Whatever the type's [`FromHl7`](crate::v2::FromHl7) implementation
    /// reports: a path it could not read, or a value it could not convert.
    pub fn decode<T: crate::v2::FromHl7>(&self) -> Result<T, Error> {
        T::from_hl7(self)
    }
}

impl std::fmt::Display for Message {
    /// The message as ER7; see [`Message::to_er7`].
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_er7())
    }
}

/// Whether a write may bring into being what it is writing to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Create {
    /// Grow the message so the path exists.
    Yes,
    /// Leave the message alone if the path does not already exist.
    No,
}

/// Refuse, before anything changes, a write that could not be carried out as
/// asked.
fn check_write(
    path: &Path,
    number: usize,
    encoded: &str,
    separators: &Separators,
) -> Result<(), Error> {
    // A delimiter at or above the level the path names would create a
    // sibling or an ancestor that only appears when the message is read
    // again; only the levels below the target may divide the text.
    let above: &[char] = match (path.repetition, path.component, path.subcomponent) {
        (_, _, Some(_)) => &[
            separators.repetition,
            separators.component,
            separators.subcomponent,
        ],
        (_, Some(_), None) => &[separators.repetition, separators.component],
        (Some(_), None, None) => &[separators.repetition],
        (None, None, None) => &[],
    };
    if encoded.contains(above) {
        return Err(Error::UnwritablePath(
            "encoded value may not contain a delimiter at or above the level written".to_string(),
        ));
    }
    // Every position is checked before anything grows, so a refused
    // write leaves the message as it was.
    for (position, level) in [
        (Some(number), "field"),
        (path.repetition, "repetition"),
        (path.component, "component"),
        (path.subcomponent, "subcomponent"),
    ] {
        if let Some(position) = position {
            check_position(position, level)?;
        }
    }
    Ok(())
}

/// Refuse a name that would change the message's structure on the wire.
fn check_segment_name(name: &str, separators: &Separators) -> Result<(), Error> {
    let delimiters = [
        separators.field,
        separators.component,
        separators.repetition,
        separators.subcomponent,
    ];
    let well_formed = name.len() == 3
        && name.starts_with(|c: char| c.is_ascii_uppercase())
        && name
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        && !name.contains(delimiters);
    if well_formed {
        return Ok(());
    }
    // The name is not quoted: it may be message text.
    Err(Error::UnwritablePath(
        "a new segment needs a three-character name".to_string(),
    ))
}

/// Refuse a position that no write can address.
pub(crate) fn check_position(position: usize, level: &'static str) -> Result<(), Error> {
    // Positions are 1-based; zero names nothing, and there is no declared
    // fallback for it (RCA-DECL-5), so it is a refusal rather than slot 0.
    if position == 0 {
        return Err(Error::UnwritablePath(format!(
            "{level} positions start at 1, not 0"
        )));
    }
    if position > crate::v2::dictionary::MAX_POSITION {
        return Err(Error::UnwritablePath(format!(
            "{level} position {position} exceeds maximum {}",
            crate::v2::dictionary::MAX_POSITION
        )));
    }
    Ok(())
}

/// Grow `list` so that `position` (1-based, already checked) exists, giving
/// the slot there, or `None` when the caller must leave the message alone.
fn grow<T: Default>(list: &mut Vec<T>, position: usize, create: Create) -> Option<&mut T> {
    let index = position.checked_sub(1)?;
    if list.len() <= index {
        if create == Create::No {
            return None;
        }
        list.resize_with(position, Default::default);
    }
    list.get_mut(index)
}

/// Encode plain text for one value, including the literal spelling of the null marker
/// and MLLP framing control bytes (`0x0B` / `0x1C`).
pub(crate) fn encode_text<'a>(text: &'a str, separators: &Separators) -> Cow<'a, str> {
    if text == er7::message::NULL {
        let mut encoded = String::new();
        er7::escape::Escape::Hex("2222").write_er7(&mut encoded, separators);
        return Cow::Owned(encoded);
    }
    let escaped = er7::escape::escape(text, separators);
    if !escaped.contains(['\x0b', '\x1c']) {
        return escaped;
    }
    let mut out = String::with_capacity(escaped.len());
    for ch in escaped.chars() {
        match ch {
            '\x0b' => er7::escape::Escape::Hex("0B").write_er7(&mut out, separators),
            '\x1c' => er7::escape::Escape::Hex("1C").write_er7(&mut out, separators),
            _ => out.push(ch),
        }
    }
    Cow::Owned(out)
}

/// Split already-encoded text into one repetition's components.
fn repetition_from(text: &str, separators: &Separators) -> er7::Repetition {
    er7::Repetition {
        components: text
            .split(separators.component)
            .map(|text| component_from(text, separators))
            .collect(),
    }
}

/// Split already-encoded text into one component's subcomponents.
fn component_from(text: &str, separators: &Separators) -> er7::Component {
    er7::Component {
        subcomponents: text
            .split(separators.subcomponent)
            .map(er7::Subcomponent::new)
            .collect(),
    }
}

/// Turn a matched layout into tree nodes, cloning each segment's node into
/// the group it landed in.
fn build(layout: &[Layout], nodes: &[Node], root_name: &str) -> Vec<Node> {
    layout
        .iter()
        // A layout index always names one of `nodes` (the matcher built it
        // from them); `get` keeps that a fact about the data, not a panic.
        .filter_map(|item| match item {
            Layout::Segment(index) => nodes.get(*index).cloned(),
            Layout::Group { name, items } => Some(generic::group(
                root_name,
                name,
                build(items, nodes, root_name),
            )),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "MSH|^~\\&|hphis||EPIC||20131011093851||ADT^A01|14AAACVDD|P|2.5";

    fn message() -> Message {
        crate::v2::parse(&format!("{HEADER}\rPID|1||241900||TEST^FOUAZ\rNK1|1")).unwrap()
    }

    #[test]
    fn position_zero_is_refused_and_growth_creates_or_skips() {
        // First failing input: position 0 has no slot, and no fallback is declared.
        assert!(matches!(
            check_position(0, "field"),
            Err(Error::UnwritablePath(reason)) if reason == "field positions start at 1, not 0"
        ));
        assert!(check_position(1, "field").is_ok());
        let mut list: Vec<u8> = Vec::new();
        assert!(grow(&mut list, 0, Create::Yes).is_none());
        // Absent and not to be created.
        assert!(grow(&mut list, 2, Create::No).is_none());
        assert_eq!(list.len(), 0);
        // Absent and created: the list grows to exactly the position.
        assert!(grow(&mut list, 2, Create::Yes).is_some());
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn reads_version_and_structure_off_the_header() {
        let message = message();
        assert_eq!(message.version(), Version::V2_5);
        assert_eq!(message.structure_id(), "ADT_A01");
        // A trigger event that shares a structure resolves through the
        // dictionary's aliases.
        let other =
            crate::v2::parse("MSH|^~\\&|A||||1||ADT^A08|1|P|2.5\rEVN|A08\rPID|1\rPV1|1").unwrap();
        assert_eq!(other.structure_id(), "ADT_A01");
        // MSH-9.3 wins when the sender supplies one.
        let explicit = crate::v2::parse("MSH|^~\\&|A||||1||ADT^A08^ADT_A08|1|P|2.5").unwrap();
        assert_eq!(explicit.structure_id(), "ADT_A08");
    }

    #[test]
    fn reads_the_version_from_msh_12() {
        let message = crate::v2::parse("MSH|^~\\&|A||||1||ACK|1|P|2.3.1\rMSA|AA|1").unwrap();
        assert_eq!(message.version(), Version::V2_3_1);
        // Only MSH-12.1 selects the release. Later VID components carry
        // other text even when the release needs the nearest-older fallback.
        let message = crate::v2::parse("MSH|^~\\&|A||||1||ACK|1|P|2.5.2^LOCAL\rMSA|AA|1").unwrap();
        assert_eq!(message.version(), Version::V2_5_1);
    }

    #[test]
    fn rejects_an_absent_empty_or_unreadable_msh_12() {
        // RCA-TEST-8: exact errors, not just "is_err".
        let absent = "MSH|^~\\&|A||||1||ACK|1|P\rMSA|AA|1";
        let empty = "MSH|^~\\&|A||||1||ACK|1|P|\rMSA|AA|1";
        let unreadable = "MSH|^~\\&|A||||1||ACK|1|P|HL7\rMSA|AA|1";
        let too_old = "MSH|^~\\&|A||||1||ACK|1|P|2.0\rMSA|AA|1";
        for text in [absent, empty] {
            assert_eq!(crate::v2::parse(text).unwrap_err(), Error::MissingVersion);
        }
        assert_eq!(
            crate::v2::parse(unreadable).unwrap_err(),
            Error::BadVersion("HL7".to_string())
        );
        assert_eq!(
            crate::v2::parse(too_old).unwrap_err(),
            Error::BadVersion("2.0".to_string())
        );
        assert_eq!(
            Error::MissingVersion.to_string(),
            "MSH-12 (version ID) is missing or empty"
        );
        assert_eq!(
            Error::BadVersion("2.0".to_string()).to_string(),
            "MSH-12 (version ID) \"2.0\" is not a readable HL7 v2 release (2.1 or later)"
        );
        // Strict mode reports the same error, before validation runs.
        assert_eq!(
            crate::v2::parse_with_options(absent, &Options::new().strict()).unwrap_err(),
            Error::MissingVersion
        );
        // A forced version only overrides how a present, readable MSH-12
        // is interpreted; it never stands in for a missing one.
        let forced = Options::new().with_version(Version::V2_3);
        for text in [absent, empty] {
            assert_eq!(
                crate::v2::parse_with_options(text, &forced).unwrap_err(),
                Error::MissingVersion
            );
        }
        assert_eq!(
            crate::v2::parse_with_options(unreadable, &forced).unwrap_err(),
            Error::BadVersion("HL7".to_string())
        );
        let present = "MSH|^~\\&|A||||1||ACK|1|P|2.5\rMSA|AA|1";
        assert_eq!(
            crate::v2::parse_with_options(present, &forced)
                .unwrap()
                .version(),
            Version::V2_3
        );
    }

    #[test]
    fn reads_values_by_path() {
        let message = message();
        assert_eq!(message.get("PID-5.1").unwrap().as_deref(), Some("TEST"));
        assert_eq!(message.get("PID-5").unwrap().as_deref(), Some("TEST^FOUAZ"));
        assert_eq!(message.get("PID-99").unwrap(), None);
        assert_eq!(message.get("ZZZ-1").unwrap(), None);
        assert!(matches!(message.get("PID-0"), Err(Error::Path(_))));
        assert_eq!(message.type_of("PID-5").unwrap().as_deref(), Some("XPN"));
        assert_eq!(message.type_of("ZZZ-1").unwrap(), None);
    }

    #[test]
    fn writes_values_creating_what_is_missing() {
        let mut message = message();
        message.set("PID-8", "F").unwrap();
        assert_eq!(message.get("PID-8").unwrap().as_deref(), Some("F"));
        // Beyond the current end of the segment.
        message.set("PID-11.3", "SEATTLE").unwrap();
        assert_eq!(message.get("PID-11.3").unwrap().as_deref(), Some("SEATTLE"));
        // Into a repetition that does not exist yet.
        message.set("PID[1]-3[2].1", "OTHER").unwrap();
        assert_eq!(
            message.get_all("PID-3.1").unwrap(),
            ["241900".to_string(), "OTHER".to_string()]
        );
        // A missing segment is an error, not a silent no-op.
        assert!(matches!(
            message.set("OBX-5", "x"),
            Err(Error::NoSuchSegment { .. })
        ));
        assert!(matches!(
            message.set("PID", "x"),
            Err(Error::UnwritablePath(_))
        ));
    }

    #[test]
    fn set_escapes_and_set_er7_does_not() {
        let mut message = message();
        message.set("PID-5.1", "SMITH^JOHN").unwrap();
        // One component holding a literal caret ...
        assert!(message.to_er7().contains("\\S\\"), "{}", message.to_er7());
        assert_eq!(
            message.get("PID-5.1").unwrap().as_deref(),
            Some("SMITH^JOHN")
        );
        // ... versus two components.
        let mut message = message2();
        message.set_er7("PID-5", "SMITH^JOHN").unwrap();
        assert_eq!(message.get("PID-5.2").unwrap().as_deref(), Some("JOHN"));
    }

    fn message2() -> Message {
        crate::v2::parse(&format!("{HEADER}\rPID|1")).unwrap()
    }

    #[test]
    fn distinguishes_clearing_from_nulling() {
        let mut message = message();
        message.set_null("PID-5").unwrap();
        assert!(message.to_er7().contains("|\"\""));
        message.clear("PID-5").unwrap();
        assert!(!message.to_er7().contains("\"\""));
        // Clearing what was never there leaves no trace of having tried:
        // no empty components, no error about the missing segment.
        let before = message.to_er7();
        message.clear("PID-5.3").unwrap();
        message.clear("PID-40.2").unwrap();
        message.clear("OBX-5").unwrap();
        assert_eq!(message.to_er7(), before);
    }

    #[test]
    fn adds_and_removes_segments() {
        let mut message = message();
        message.append_segment("OBX").unwrap();
        message.set("OBX-3.1", "GLU").unwrap();
        assert!(message.to_er7().ends_with("OBX|||GLU"));
        message.insert_segment(1, "EVN").unwrap();
        assert_eq!(message.raw().segments[1].name, "EVN");
        // An index past the end or before the header is rejected, not clamped.
        let count = message.raw().segments.len();
        for index in [0, count + 1, usize::MAX] {
            assert!(
                matches!(
                    message.insert_segment(index, "NTE"),
                    Err(Error::UnwritablePath(_))
                ),
                "index {index}"
            );
        }
        assert_eq!(message.raw().segments.len(), count);
        message.insert_segment(count, "NTE").unwrap();
        assert_eq!(message.remove_segments("NK1"), 1);
        assert!(message.segment("NK1").is_none());
        // The header stays put whatever is asked.
        assert_eq!(message.remove_segments("MSH"), 0);
        assert!(message.remove_segment("MSH", 1).is_none());
    }

    #[test]
    fn reports_the_delimiters_the_message_declared() {
        let message = crate::v2::parse("MSH#*~\\&#A#B#C#D#20260101##ADT*A01#1#P#2.5").unwrap();
        let separators = message.separators();
        assert_eq!((separators.field, separators.component), ('#', '*'));
    }

    #[test]
    fn round_trips_an_unmodified_message() {
        let text = format!("{HEADER}\rPID|1||241900||TEST^FOUAZ\rNK1|1");
        assert_eq!(crate::v2::parse(&text).unwrap().to_er7(), text);
    }

    #[test]
    fn falls_back_to_a_flat_tree_when_the_structure_does_not_fit() {
        let message = message(); // ADT_A01 requires EVN and PV1
        assert!(message.layout().is_none());
        let tree = message.tree();
        assert_eq!(tree.name(), "ADT_A01");
        assert!(tree.child("PID").is_some(), "segments must stay reachable");
    }

    #[test]
    fn parse_rejects_batch_headers_and_pins_opening_msh_version() {
        assert!(matches!(
            crate::v2::parse("FHS|^~\\&|A|||||||||2.5"),
            Err(Error::MissingMsh)
        ));
        assert!(matches!(
            crate::v2::parse("MSH|^~\\&|A\rMSH|^~\\&|B||||20240101||ACK|1|P|2.5"),
            Err(Error::MissingVersion)
        ));
    }

    #[test]
    fn mutation_guards_protect_header_delimiters_injection_and_position_bounds() {
        let mut msg = message();
        assert!(matches!(
            msg.set("MSH-1", "|"),
            Err(Error::UnwritablePath(_))
        ));
        assert!(matches!(
            msg.set("MSH-2", "^~\\&"),
            Err(Error::UnwritablePath(_))
        ));
        assert!(matches!(
            msg.set_er7("PID-5", "SMITH|INJECT\rOBX|1|NM|GLU||999"),
            Err(Error::UnwritablePath(_))
        ));
        assert!(matches!(
            msg.set("PID-10001", "x"),
            Err(Error::UnwritablePath(_))
        ));
        msg.set("PID-5.1", "a\x0bb\x1cc").unwrap();
        assert!(!msg.to_er7().as_bytes().contains(&0x0b));
        assert!(!msg.to_er7().as_bytes().contains(&0x1c));
        assert_eq!(msg.get("PID-5.1").unwrap().as_deref(), Some("a\x0bb\x1cc"));
    }

    #[test]
    fn type_of_resolves_primitive_and_lowercase_obx_2_values() {
        let text = concat!(
            "MSH|^~\\&|A||||20240101||ORU^R01|1|P|2.5\r",
            "OBX|1|NM|X||7\r",
            "OBX|2|ce|X||A^B\r",
            "OBX|3||X||blank"
        );
        let msg = crate::v2::parse(text).unwrap();
        assert_eq!(msg.type_of("OBX[1]-5").unwrap().as_deref(), Some("NM"));
        assert_eq!(msg.type_of("OBX[2]-5").unwrap().as_deref(), Some("CE"));
        assert_eq!(msg.type_of("OBX[3]-5").unwrap(), None);
        assert!(msg.type_of("BAD[").is_err());
        assert!(msg.repetitions("BAD[").is_err());
        let mut msg = message();
        assert!(msg.clear("BAD[").is_err());
        assert!(msg.set("PID-5[10001]", "x").is_err());
        assert!(msg.set("PID-5.10001", "x").is_err());
        assert!(msg.set("PID-5.10001.1", "x").is_err());
        assert!(msg.set("PID-5.1.10001", "x").is_err());
        assert!(msg.remove_segment("PID", 0).is_none());
    }
}

#[cfg(test)]
mod position_limit_tests {
    use super::*;

    #[test]
    fn the_largest_position_is_allowed_and_the_next_is_not() {
        assert!(check_position(crate::v2::dictionary::MAX_POSITION, "field").is_ok());
        assert!(check_position(crate::v2::dictionary::MAX_POSITION + 1, "field").is_err());
    }
}
