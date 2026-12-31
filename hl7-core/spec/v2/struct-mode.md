[`hl7-core` specification](index.md) → §6 Struct mode

## 6. Struct mode (`src/typed.rs`, `hl7-2-derive`)

`FromHl7` reads a caller's type from a message; `ToHl7` writes one back.
`#[derive(FromHl7)]` and `#[derive(ToHl7)]` (feature `derive`) generate
both from one attribute per field:

| attribute | on read | on write |
|---|---|---|
| `#[hl7("PID-5.1")]` | read the path via `FromHl7Value` | write the path via `ToHl7Value` |
| `#[hl7(nested)]` | the field's own `FromHl7` | the field's own `ToHl7` |
| `#[hl7(raw)]` | a `Raw` holding the whole message | skipped |
| none | `Default::default()` | skipped |

Generated code uses the absolute path `::hl7_core::v2` by default. For a renamed
dependency, set `#[hl7(crate = ...)]` on the struct. The attribute accepts
a bare path (`crate = hl7::v2`) or a quoted path (`crate = "::vendor::hl7_core::v2"`).

### 6.1 Value conversion

A scalar (`T` or `Option<T>`) is read from the one position a write to the same
path goes to: the first occurrence of the segment unless the path gives an
index, and, when the path names a component or subcomponent, the first
repetition unless it gives one. A later segment or repetition is never read in
its place, so a position with no value is absent even when another occurrence
has one. A struct therefore never mixes the values of two results or two
identifiers. `Message::get` is not bound by this rule: it returns the first
match anywhere (§4).

`FromHl7Value` is implemented for `String`, `bool`, the integer and
floating-point types, and `Option<T>` and `Vec<T>` of those:

- a plain type is **required**: a path that names nothing is
  `Error::MissingField`, because a non-optional field is a promise;
- `Option<T>` reads absent, empty, and the explicit null as `None`;
- `Vec<T>` reads through `Message::repetitions`, so `#[hl7("PID-3")]` gives
  one entry per repetition rather than one string containing all of them. It
  leaves out repetitions with no value, so an index is not a position;
- `Vec<Option<T>>` gives an entry for every repetition, `None` where there is
  no value, so an index is a position and a write puts every value back where it
  was (an explicit null, read as `None`, is written as empty);
- `bool` reads `Y`/`N` (and `1`/`0`, `true`/`false`) and writes `Y`/`N`;
- a value that does not fit its Rust type is `Error::BadValue`, naming the
  path.

A caller can implement `FromHl7Text` to read a custom scalar, or
`ToHl7Text` to write it. In each direction the corresponding value trait
then supports required (`T`), optional (`Option<T>`), and repeating
(`Vec<T>`) fields, including fields on derived structs.

A write of a non-finite `f32` or `f64` is `BadValue`, before anything changes,
for scalars, options, and vectors. The check is `ToHl7Text::check_hl7_text`,
which accepts everything by default.

Writing back what was read leaves the message as it is:

- a write is skipped when the text already there reads as the value being
  written, so `007` read as an integer, `7.40` read as a float, and `1` read
  as a `bool` keep their spelling;
- a write of no value (`None`, or empty text) to a position that holds the
  explicit null `""` keeps the null, which is an instruction to delete. Use
  `Message::clear` to remove it;
- an unedited `Vec<T>` leaves a field with explicit nulls among its
  repetitions as it is. An edited one closes gaps, nulls included; use
  `Vec<Option<T>>` to keep positions.

A caller's own `ToHl7Text` type compares spellings unless it overrides
`matches_hl7_text` to compare values.

A path such as `PID-5` names a value that can have parts. Reading one into a
scalar gives the parts and their delimiters as one string, and a write escapes
delimiters (§7.1). So that this never turns parts into one value:

- writing back text that was not edited leaves the message as it is (a
  `Vec<T>` of values without parts still closes the gaps it does not list);
- edited text that holds a component, subcomponent, or repetition delimiter is
  `UnwritablePath` when the value it would replace has parts. For a list, that
  is any repetition's value. Nothing changes. Name each part in its own path,
  or use `Message::set_er7`.

Text with no delimiter replaces the whole value.

A vector write to `MSH`, `FHS`, or `BHS` field 1 or 2, even an empty one, is
refused.

A vector write preflights every field, repetition, component, and subcomponent position it will write or clear against `dictionary::MAX_POSITION` (10,000) before changing the message, so a rejected vector write leaves the message unchanged.

Writing a `Vec<T>` to a field such as `PID-3` replaces its repetitions in
order. An empty vector clears the field. For a component or subcomponent
path such as `PID-3.1`, the writer clears that position in any remaining
repetitions and preserves their other data. These edits apply to the
selected segment occurrence (the first by default). A vector write needs
a field path with an open repetition index, even if the vector is empty.
In a `Vec<Option<T>>`, `None` empties that repetition's value.

A vector write never moves a value onto data it did not come from. These are
`UnwritablePath` and change nothing:

- a path with no segment occurrence, when a segment after the first has a
  value there: reading gathers them all, but a write goes to one;
- a `Vec<T>` at a component or subcomponent path, when some repetition has a
  value there already and the vector would fill one that has none, if that one
  comes before the last value or holds other data. Reading
  `111^^^A~^^^B~333^^^C` at `PID-3.1` gives `111` and `333`, and writing those
  in order would give `333` to authority `B`;
- such a `Vec<T>` with more or fewer values than are there, when it would
  replace a value with the text of another one and some repetition holds other
  data. Removing the first of `111^^^A~222^^^B` would give `222` to authority `A`.

Use `Vec<Option<T>>` for those. A `Vec<T>` with as many values as before is
taken to be in the same order: each value replaces the one at its index.
`ToHl7::to_hl7` writes field by field, so when a later field is refused the
earlier ones are already written.

### 6.2 Multi-modal access

A `#[hl7(raw)]` field of type `Raw` gives the caller access to the parsed
message alongside its typed fields. `Message::raw` exposes the underlying
`er7::Message`. Both reuse the parsed data.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
