# Specification: HL7® v2 parsing, navigation, modification, and validation

This is the single source of truth for what this crate does and how. It
describes observable behavior, not implementation details; where a rule is
implemented, the module is named so the two stay in sync. `README.md`
summarizes this document for newcomers — if the two disagree, this document
wins and the README should be corrected to match.

Status: describes the behavior of `hl7-2` (reached as `hl7_2::...` directly,
or `hl7::v2::...` through the `hl7` umbrella crate) as implemented. Every rule below
is exercised by a unit test (next to the code that implements it, in that
module's `#[cfg(test)]` block) or an integration test
(`tests/main.rs`, `../hl7-2-derive/tests/main.rs`). A change to
this document that isn't backed by a test, or a code change that isn't
reflected here, is a bug.

## 0. Relationship to the rest of the family

Four layers, each owning exactly one thing:

```
er7                      the ER7 encoding: delimiters, escapes, paths,
                         byte-for-byte rendering, batch splitting
  |
hl7-2                   this crate: the HL7 v2 dictionary — releases
                         2.1-2.9, data types, message structures; three
                         parsing modes; mutation; validation
  |
  +-- hl7-2-mllp                  transport (MLLP over TCP)
  +-- hl7-2-from-er7-into-json    format conversions
  +-- hl7-2-from-er7-into-xml
  +-- hl7-2-from-json-into-er7
  +-- hl7-2-from-xml-into-er7
  +-- serde-hl7-v2                Serde for this crate's own types

hl7-2-from-xsd-into-json-dictionary     writes the dictionaries this
                                         crate reads, from HL7 v2.xml XSDs
```

Anything about *how ER7 is written* belongs in `er7`, not here (§2).
Anything about *what a segment or field means* belongs here.
`hl7-2-from-er7-into-xml` reads its data types and message structures from
this crate as of its 0.5.0. Of the other three conversion crates, only
`hl7-2-from-er7-into-json` still carries its own copy of the v2.5 type
lookup. `hl7-2-from-json-into-er7` and `hl7-2-from-xml-into-er7` carry no
tables at all: they rebuild ER7 from the numeric suffix of each JSON key or
XML element name, which supplies the position. This crate's
`schemas/v2.5.json` was generated from the forward JSON converter's copy,
and any consolidation has to compare that converter's naming behavior
against this crate's dictionary first. Where that content
originally came from — no HL7® file is vendored anywhere in this workspace —
is traced as far back as it goes in
[`spec/schema-data-provenance/index.md`](../../spec/schema-data-provenance/index.md).

A dictionary need not be hand-written or bundled:
`hl7-2-from-xsd-into-json-dictionary` generates one from a directory of HL7
v2.xml schemas, which is how a site that has schemas rather than
dictionaries gets a dialect this crate can read (§3.2.1).

Node naming (§4.2) is deliberately identical to those crates' key and
element naming, so a path through this crate's tree, a key in the JSON
crate's output, and an element in the XML crate's output all read the same.

Serialization: struct mode (§6) is decode and encode of the *caller's*
structs. Serde for this crate's own `Message`, `Node`, and `Diagnostic` is
`serde-hl7-v2` (`serde_hl7::v2` through the `serde-hl7` umbrella), an
opt-in sibling that depends on this crate; this crate never depends on
`serde`, and has no `serde` feature.

## 1. Scope

The crate is published standalone as `hl7-2`, and its library is named
`hl7_2`. Most users instead reach it through the `hl7` umbrella crate,
whose library re-exports it as `hl7::v2` — one module per HL7 standard,
alongside `hl7::v3`, leaving only `hl7::fhir` free for later. Sources live
under `src/`.
The command-line tool is `hl7-v2`.

Read one or more HL7 v2 messages in the pipe-delimited **ER7** encoding
and, through a dictionary for the release the sender speaks:

- **Generic mode** (§4) — a navigable tree of everything in the message,
  named by data type where the dictionary knows one and positionally where
  it does not.
- **Schema mode** (§5) — the same, through a dictionary the caller wrote
  and loaded at runtime.
- **Struct mode** (§6) — a caller's own Rust types, filled from paths, with
  the whole message still reachable from the same object.
- **Mutation and building** (§7) — change a parsed message, or build one
  from nothing, and write valid ER7 back out.
- **Validation** (§8) — check a message against its dictionary and report;
  optionally refuse.

Out of scope: transport, HL7 vocabulary tables, conformance profiles, and
conversion to JSON or XML. Those have owners of their own —
`hl7-2-mllp` frames messages for a network, and the four conversion
crates translate formats — which is why this crate can be about meaning
alone.

## 2. The ER7 layer (the [`er7`] crate)

[`er7`]: https://crates.io/crates/er7

This crate does not parse ER7. It reads and writes messages through `er7`,
and inherits its guarantees:

1. **Delimiters come from the message.** MSH-1 and MSH-2 declare them; the
   standard `|^~\&` is a default, not an assumption.
2. **Text is stored as sent** and decoded on demand, which is what makes a
   byte-for-byte round trip possible.
3. **The explicit null `""` is distinct from an absent value**, at every
   level, and stays distinct through this crate (§4.3, §7.2).
4. **Paths** (`PID-5.1`, `OBX[2]-5[1].1.2`) are `er7::Path`; this crate
   adds no path syntax of its own.
5. **Round trip**: a message parsed and not modified writes back byte for
   byte, after the normalization in §2.1.

### 2.1 Input normalization (`normalize` in `src/lib.rs`)

Before parsing, input is tidied: a leading byte-order mark is dropped,
lines are split on `\r` or `\n` (or both), each line is trimmed, blank
lines are dropped, and the rest are rejoined with `\r`. `er7` deliberately
trims nothing; this crate does, because a message indented for readability
would otherwise be a missing-header error rather than a message.

**Trimming is leading and trailing, and covers all Unicode whitespace** —
every character with the `White_Space` property (`char::is_whitespace`):
space, tab, no-break space, ideographic space, and the rest, not only ASCII.
Leading whitespace on a line precedes the segment name, so it is never part
of a value. Trailing whitespace is, when the line ends in a value: the last
value in a segment loses its trailing whitespace on parse, while the same
value anywhere else in the segment keeps it. This is a decision (2026-11-27),
taken knowing that asymmetry, because HL7 v2 treats trailing blanks as
insignificant: ST, and the ID and IS types that follow its rules, is "left
justified with trailing blanks optional" (v2.5 chapter 2A, 2.A.74, 2.A.35,
2.A.36), and TX says "Trailing spaces should be removed" (2.A.78). A
receiver comparing values should therefore ignore trailing whitespace, which
is what the round-trip properties in §13 assert.

### 2.2 Errors

Only a message with no usable MSH header or unreadable MSH-12 release fails
to parse: `Error::Empty`, `Error::MissingMsh`, `Error::BadMshHeader`,
`Error::MissingVersion`, `Error::BadVersion`. Everything below the header
degrades (§4.2, §8) rather than failing. `er7::Error::BadPath` surfaces as
`Error::Path` from the call that used the path, not from parsing.

## 3. The dictionary (`src/dictionary.rs`, `schemas/`)

A **dictionary** is what a release, or a vendor dialect, says about
segments, data types, and message structures. It is JSON, read by the
hand-written reader in `src/json.rs`, and the same format serves the
bundled releases and schema mode.

That reader accepts objects and arrays nested at most **256** deep and
reports an ordinary `Error` past that. Reading is recursive, so nesting
depth is stack depth: without a limit a few kilobytes of `[[[[…` overflow
the stack and abort the process, and a dictionary is a file loaded from
somewhere — a vendor, a deployment's configuration directory — so a
malformed one must produce an error a caller can handle, not a crash it
cannot. A real dictionary nests a handful of levels.

### 3.1 Format

```json
{
  "version": "2.5",
  "description": "...",
  "inherits": "2.5",
  "types":      { "XPN": ["FN", "ST", "ST", "ST", "ST", "IS", "ID", "ID", "DR", "TS"] },
  "segments":   { "PID": ["SI", "CX", "CX", "CX", "XPN"],
                  "NK1": ["SI", {"type": "XPN", "repeats": true}],
                  "MSH": { "12": "ID" } },
  "aliases":    { "ADT_A04": "ADT_A01" },
  "structures": { "ACK": [
                    {"segment": "MSH", "required": true},
                    {"segment": "MSA", "required": true},
                    {"segment": "ERR", "repeats": true},
                    {"group": "PATIENT", "repeats": true, "items": ["PID", "PV1"]}
                  ] }
}
```

- `types` maps a composite data type to its component data types, in order.
  A type absent from `types` is primitive (or unknown, which behaves the
  same: treat the value as a scalar).
- `segments` maps a segment name to its field data types, index 0 being
  field 1. The sentinel `"VAR"` marks a field whose type another field
  names — only OBX-5, whose type is in OBX-2 (§4.4).
- `aliases` maps `CODE_TRIGGER` to the structure that carries it, which is
  how `ADT^A08` resolves to `ADT_A01` (§4.1).
- `structures` maps a message structure ID to its grammar. An item is an
  object with `segment` or with `group` + `items`, each with optional
  `required` and `repeats` (both default false); a bare string is the
  shorthand for an optional, non-repeating segment.

### 3.2 Two forms for a type list

A **list** (`["SI", "CX"]`) states the whole thing and replaces what was
inherited. An **object** (`{"12": "ID"}`) states individual 1-based
positions and leaves the rest inherited — which is how a release delta
restates MSH-12 without restating MSH. A position the object leaves unstated
and that no inherited list covers reads as unknown, not as some default. A
position key must be a number from 1 to 10,000 (`dictionary::MAX_POSITION`);
anything else, including a larger number, is a `dictionary::Error` naming
the key, because the tables are sized by it and a caller's dictionary must
not be able to decide how much is allocated.

### 3.2.1 Two forms for a position

Either form may write a position as a bare data type name (`"XPN"`) or as an
object that also states cardinality (`{"type": "XPN", "repeats": true}`).
The two are the same declaration when the object states nothing else.

`required` and `repeats` both default to false, and `Dictionary::field_cardinality`
reports them for any segment and field. They exist because a dictionary
generated from XML Schema knows a field's `minOccurs` and `maxOccurs`, and
both change what a faithful conversion emits: a **required** field is written
even when the message leaves it empty, so the position stays visible to a
validator, and a field that does **not** repeat keeps its repetition
separator as ordinary text instead of being split into several elements
(`hl7-2-from-er7-into-xml`, its `spec/index.md` §4a, "Schema mode").

The exact upper bound is not modelled — "at most 10" and "unbounded" both
read as `"repeats": true`, because nothing downstream distinguishes them.
Cardinality is kept for `segments` only: composite components neither repeat
nor are individually required, so an object form under `types` states a type
and nothing more.

The `hl7-2-from-xsd-into-json-dictionary` crate generates this form from a
directory of HL7 v2.xml XSD files, which is how a site with schemas rather
than dictionaries gets one.

### 3.3 Inheritance

`"inherits": "2.5"` starts from that bundled release and layers the
document over it: a listed entry replaces, `null` removes, anything
unmentioned is inherited. `Dictionary::from_json_over` layers over a
dictionary the caller already has instead, ignoring `inherits`.

### 3.4 Bundled releases and their coverage

`Version` covers the fourteen published releases 2.1 … 2.9.
`schemas/v2.*.json` are embedded at compile time and parsed on first use.
Releases without a file of their own (2.7.1, 2.8.1, 2.8.2) resolve to their
base release's file.

**v2.5 is the complete base**: its tables are the ones the sibling
conversion crates ship, covering the common segments, composite data types,
and the four structures ACK, ADT_A01, ORM_O01, ORU_R01.

**Every other release is a delta of v2.5 covering the differences this
crate models today, and inherits the rest.** What is modelled:

| release | modelled differences from v2.5 |
|---|---|
| 2.1, 2.2, 2.3 | MSH-9 has no message-structure component; MSH-12 is a plain `ID`; `ERR` is the one-field form; no `SFT`, no `SPM`; the pre-2.5 `ACK` structure |
| 2.3.1 | `ERR` one-field form; no `SFT`, no `SPM`; pre-2.5 `ACK`. MSH-9.3 and the `VID` composite arrived here, so both are inherited |
| 2.4 | `ERR` one-field form; no `SFT`, no `SPM`; pre-2.5 `ACK` |
| 2.5.1 | nothing this crate models changed |
| 2.6 | MSH-7 becomes a scalar `DTM` (§8) |
| 2.7, 2.8, 2.9 | MSH-7 remains `DTM`. The `TS` composite is withdrawn, so other fields inherited as `TS` no longer expand into named components. |

This is honest incompleteness, not a claim of full per-release fidelity:
where a release differs from v2.5 in a way not listed above, this crate
currently reads it as v2.5 would. The consequences are bounded by design —
an unmodelled difference shows up as a positional name instead of a typed
one (§4.2), or as a missing warning in §8, never as a rejected message or a
lost value. Filling a gap means editing one JSON file and adding a test;
new coverage should be added when a real message motivates it rather than
speculatively.

### 3.5 Choosing a release

MSH-12 is always required, even under `Options::version`. MSH-12.1 is
resolved by `Version::nearest`: an exact match if there is one, otherwise the newest
known release no newer than what was declared (so `2.5.2` reads as `2.5.1`
and `3.0` as `2.9`). After trimming surrounding whitespace, the resolver
accepts one to three dot-separated unsigned decimal components (ASCII
digits, each fitting in a `u32`). Omitted trailing components compare as
zero. Empty components, signs, suffixes, and extra components are errors.
A version older than 2.1 or an unreadable one fails
parsing with `Error::BadVersion`, and an absent or empty MSH-12 fails with
`Error::MissingVersion`; there is no default release (RCA-IN-2, RCA-IN-6). `Options::version`, when
set, then replaces the release the message is read as, but it never stands
in for a missing or unreadable MSH-12: those fail the same way.

## 4. Generic mode (`src/generic.rs`, `src/structure.rs`)

`Message::tree` returns a `Node` tree. Nothing in the message is dropped
and nothing is an error.

### 4.1 The root and message structure

The root node is named the **message structure ID**: MSH-9.3 when the
sender supplied one, otherwise resolved from MSH-9.1 and MSH-9.2 through
the dictionary — an alias (§3.1), then a structure named `CODE_TRIGGER`,
then one named `CODE` (which is how `ACK^A01` reaches `ACK`), then
`CODE_TRIGGER` unresolved. A message with no MSH-9 at all is `HL7Message`.

The structure ID is read from the message on each call, so a message whose
header was changed reports what it now says it is.

### 4.2 Node names

| level | dictionary knows the type | it does not |
|---|---|---|
| group | `ORU_R01.ORDER_OBSERVATION` | — |
| segment | `PID` | `ZPD` |
| field | `PID.5` | `ZPD.2` |
| component | `XPN.1` (the field's type) | `ZPD.2.1` |
| subcomponent | `FN.1` (the component's type) | `ZPD.2.1.1` |

A field whose type the dictionary knows expands into components named after
that type; a component whose own type is composite expands into
subcomponents named after *its* type. Otherwise names are positional, and
a value with no internal structure stays a leaf.

Every node also carries the `er7` path that locates it —
`PID[1]-5[1].1.2` — which is what makes a node found by exploring
immediately readable and writable by path.

**Names and paths are two different vocabularies and are not
interchangeable.** A name (`XPN.1`) says what a node *is*, in HL7's own
data-type vocabulary, and is what `Node::child` and `Node::find` match on.
A path (`PID-5.1`) says *where* a node is, and is what `Message::get`,
`Message::set`, and the CLI's `--query` take. `XPN.1` as a path would name
field 1 of a segment called `XPN`, which no message has.

### 4.3 What survives

- **Repetitions** are separate sibling nodes with the same name: `A~B~C` in
  PID-3 is three `PID.3` nodes, at paths `PID[1]-3[1]`, `[2]`, `[3]`.
  Reading them by path takes `Message::repetitions`, not
  `Message::get_all`: a path naming a whole field is one value to `er7` —
  the field's text, repetition separators and all — because that is what
  the field *is*, so `get_all("PID-3")` gives `["241900~99~7"]` where
  `repetitions("PID-3")` gives the three. Paths that already name a
  repetition or a component behave identically in both.
- **Empty fields and repetitions** produce no node.
- **The explicit null `""`** produces a node with `is_null()` true, so
  "clear this value" stays distinguishable from "nothing to say".
- **`Node::text`** is the decoded text of the node and everything beneath
  it, delimiters intact, so a field reads as `SMITH^JOHN` whether or not
  the dictionary knew what an `XPN` is.

### 4.4 OBX-5

OBX-5's data type is whatever OBX-2 names. If OBX-2 names a composite the
dictionary knows, OBX-5 expands with that type's component names; otherwise
OBX-5 is a scalar. Validation (§8) additionally resolves OBX-2 when it names
a primitive with a checkable format (`SI`, `NM`, `DT`, `TM`, `DTM`), even
though such a type is not a composite and does not change the tree: an
`OBX|1|NM|...||NOT_NUMERIC` is a `ValueFormat` error at `OBX[1]-5[1]`. An
OBX-2 naming any other unknown or local type leaves OBX-5 unchecked.

### 4.5 Message-structure grouping

When the dictionary has a grammar for the structure ID, a greedy
recursive-descent matcher arranges the segments into its groups; group
nodes are named `STRUCTURE.GROUP`.

Matching is **all-or-nothing**: unless every segment is consumed by the
grammar, the tree is flat instead. A partial match would have to guess
where an unexpected segment belongs, and a wrong guess is worse than no
grouping. `Message::tree_with_options(false)` asks for a flat tree
outright, and `Message::layout` exposes the match itself.

### 4.6 Detached nodes

`Node::new` constructs a standalone snapshot from the same six facts the
accessors expose: name, path, kind, text, explicit-null state, and children.
Every value is preserved exactly. The constructor does not consult a
dictionary, validate that a name agrees with a path or kind, derive a parent's
text from its children, or attach the node to a `Message`.

That distinction is deliberate: a tree produced by `Message::tree` remains
derived from one parsed message under one dictionary, while a detached node is
for restoring a previously serialized tree or building synthetic tooling data.
Changing a detached node cannot change a message, and its caller is responsible
for any consistency between its fields.

## 5. Schema mode (`Dictionary::from_json`, `Options::with_dictionary`)

Schema mode is generic mode with a dictionary the caller supplies:
everything in §4 applies, using the caller's segment tables, data types,
aliases, and structures. A schema is JSON in the §3 format, loaded at
runtime, so adding a field the business just invented is a configuration
change rather than a release.

A schema that inherits a bundled release gets the standard segments for
free and states only its dialect. A schema that inherits nothing describes
the world by itself, and everything it omits reads positionally (§4.2).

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

Generated code uses the absolute path `::hl7_2` by default. For a renamed
dependency, set `#[hl7(crate = ...)]` on the struct. The attribute accepts
a bare path (`crate = hl7`) or a quoted path (`crate = "::vendor::hl7_2"`).

### 6.1 Value conversion

`FromHl7Value` is implemented for `String`, `bool`, the integer and
floating-point types, and `Option<T>` and `Vec<T>` of those:

- a plain type is **required**: a path that names nothing is
  `Error::MissingField`, because a non-optional field is a promise;
- `Option<T>` reads absent, empty, and the explicit null as `None`;
- `Vec<T>` reads through `Message::repetitions`, so `#[hl7("PID-3")]` gives
  one entry per repetition rather than one string containing all of them;
- `bool` reads `Y`/`N` (and `1`/`0`, `true`/`false`) and writes `Y`/`N`;
- a value that does not fit its Rust type is `Error::BadValue`, naming the
  path.

A caller can implement `FromHl7Text` to read a custom scalar, or
`ToHl7Text` to write it. In each direction the corresponding value trait
then supports required (`T`), optional (`Option<T>`), and repeating
(`Vec<T>`) fields, including fields on derived structs.

Writing a `Vec<T>` to a field such as `PID-3` replaces its repetitions in
order. An empty vector clears the field. For a component or subcomponent
path such as `PID-3.1`, the writer clears that position in any remaining
repetitions and preserves their other data. These edits apply to the
selected segment occurrence (the first by default). A vector write needs
a field path with an open repetition index, even if the vector is empty.

### 6.2 Multi-modal access

A `#[hl7(raw)]` field of type `Raw` gives the caller access to the parsed
message alongside its typed fields. `Message::raw` exposes the underlying
`er7::Message`. Both reuse the parsed data.

## 7. Mutation and building (`src/message.rs`, `src/builder.rs`)

### 7.1 Writing values

`Message::set(path, value)` writes data: delimiters inside `value` are
escaped, so `SMITH^JOHN` becomes one component containing a literal caret.
`Message::set_er7(path, text)` writes text that is already encoded, so the
same string becomes two components. Both create whatever the path names and
the message lacks — fields, repetitions, components, subcomponents — but
**not segments**: a write to a segment that is not there is
`Error::NoSuchSegment`, because inventing one silently would put it in the
wrong place.

Writing at a level replaces everything beneath it. A write to `PID-3`
replaces all its repetitions. At that path, `set_er7` splits encoded text
on the message's repetition separator, while `set` escapes a separator in
plain text. A write to `PID-3[2]` replaces only the second repetition.

### 7.2 Clearing versus nulling

`Message::set_null(path)` writes the HL7 explicit null `""` — "clear this
value". `Message::clear(path)` empties it, as if never sent. Clearing what
is already absent does nothing and succeeds: it does not create the empty
field it would then be emptying, which is what keeps writing an
`Option::None` in struct mode from filling a message with empty components.

Plain-text writes encode a value of exactly two quotation marks with the
hex escape `X2222`, so it reads back as two quotation marks. In encoded
ER7, bare `""` denotes null. Both null and empty fields read as `Some("")`
through `get`. The tree (§4.3) marks null nodes with `is_null()` and
omits empty fields. `raw().query_path_raw()` also preserves the distinction.

### 7.3 Segments

New MSH, FHS, and BHS segments start with the message's active delimiter
set in fields 1 and 2. Other segment types start empty.
`insert_segment` returns `Err(Error::UnwritablePath)` for an index of `0` or
past the end of the segment list; it never clamps.
The MSH header is never removed: it carries the delimiters, so a message
without it is not a message.

### 7.4 Building

`Builder::new(version)` starts from a well-formed MSH for that release
(standard delimiters, processing ID `P`, MSH-12 set) and everything else
empty. Failures are collected and reported by `build`, so a chain of calls
stays a chain; `build_valid` additionally refuses a message that fails §8.

After `Builder::segment`, `set` and `set_er7` write to the appended segment
when its name matches and the path omits the occurrence. An explicit index
always selects that occurrence. Other names select their first occurrence.
`from_message` and whole-message `encode` leave no segment selected.

The caller supplies timestamps and control IDs. `builder::acknowledge` builds
an `ACK` using the received message's resolved release, dictionary, and ER7
separators. The dictionary governs the reply's MSH-9 and validation. The
reply swaps the complete routing fields MSH-3/MSH-4 with MSH-5/MSH-6
and copies MSH-11, including its processing mode. These copies preserve
component boundaries, empty components, and escapes. MSA-2 echoes MSH-10.

`Builder::new`, `Builder::with_dictionary`, `builder::acknowledge`, and
`Version::dictionary` report header or dictionary failures through `Result`
(`spec/rust-checked-arithmetic`, RCA-P-1). `Version::dictionary` caches
both success and failure.

`Builder::message_type` replaces all of MSH-9 with one repetition.
It writes the code and trigger, then the resolved structure ID if the
dictionary defines MSH-9.3 (bundled releases from 2.3.1 onwards). Earlier
releases use only the code and trigger, including on acknowledgements.

## 8. Validation (`src/validate.rs`)

`Message::validate` checks a message against its dictionary and returns
diagnostics. It never fails and never changes the message.

**`Severity::Error` — the message contradicts the dictionary it claims:**

| kind | when |
|---|---|
| `Header` | MSH-9.1 or MSH-10 is empty |
| `SegmentMissing` | a segment or group the structure requires is absent |
| `StructureMismatch` | the segments do not fit the structure |
| `ValueFormat` | an `SI`, `NM`, `DT`, `TM`, or `DTM` value is not one |

**`Severity::Warning` — the dictionary does not cover the message:**

| kind | when |
|---|---|
| `Header` | MSH-12 names an unmodelled release, or was emptied by hand after parsing (parsing itself rejects an empty MSH-12) |
| `StructureUnknown` | no grammar for this structure ID |
| `StructureMismatch` | removing only Z-segments absent from the structure gives a match (§8.1) |
| `SegmentUnknown` | a segment the dictionary does not define |
| `FieldUnknown` | a field past the end of the segment's definition |
| `ComponentUnknown` | a component past the end of the data type's definition |

Only the value formats with a machine-checkable shape are checked. `ST`,
`TX`, `ID`, `IS` and the rest are constrained by HL7 tables and lengths,
which this crate does not model, so it says nothing about them rather than
guessing. Empty values and explicit nulls are not checked.

**Dates and times** (`DT`, `TM`, `DTM`) are checked for calendar and clock
validity, not only digit count: month 01-12; a day that exists in that month,
with 29 February valid only in a leap year (divisible by 4, except centuries
not divisible by 400); hour 00-23; minute and second 00-59; and a `+/-HHMM`
offset whose hour is 00-23 and minute 00-59. A fraction of a second needs the
seconds it fractions, so `2025.1` and `20250101.5` are errors while
`20250101093851.5` is not. Precision is as supplied: `2025` and `202501` are
valid and are never padded. Test: `validate::tests::rejects_impossible_dates_and_times_and_orphan_fractions`.

### 8.0 Logging diagnostics

`Diagnostic::detail` quotes the message for `ValueFormat` (the value),
`StructureUnknown` (the structure ID from MSH-9), `SegmentUnknown` (the
sender's segment name, which is also in `path`); the `Header` warning about
an unmodelled MSH-12 also quotes the declared version, including edits made
after parsing. `Diagnostic::redacted()` returns
`"{severity} {kind} {path}"` using the fixed `Kind::as_str` names and the
numeric position, with a `SegmentUnknown` segment name replaced by `?`
(`warning segment-unknown ?[1]`). It never contains message text, so an
operator can count and locate failures from it. Callers that log diagnostics
should use it, or log `severity`, `kind` and a numeric position themselves;
see `spec/phi/index.md`. The CLI's `--redact` (§12) uses it. Test:
`validate::tests::redacted_diagnostics_never_carry_message_text`, and for the CLI
`integration::redact_keeps_message_text_out_of_check_output_and_errors`.

### 8.1 Z-segments

Local Z-segments never produce `SegmentUnknown`. Validation enforces the
order and cardinality of every Z-segment named in the selected structure,
including inside groups. A mismatch earns a warning if omitting the
Z-segments absent from that structure makes the remaining segments fit.

### 8.2 Strict mode

`Options::strict` runs the same check at parse time and turns any
`Severity::Error` into `Error::Invalid`, carrying the diagnostics. Warnings
never fail a parse: a coverage gap in this crate is not the sender's error.

## 9. Batches and multiple messages (`split_messages` in `src/lib.rs`)

`split_messages` splits input into one string per MSH segment. Batch
envelope segments (FHS, BHS, BTS, FTS) are dropped; each message is then
independent, with its own delimiters and its own release.

## 10. Errors

Every failure is one `Error` variant; below MSH, reading degrades (§2.2, §4.2, §8).

| variant | raised by | when |
|---|---|---|
| `Empty` | parsing | no segments in input |
| `MissingMsh` | parsing | first segment is not MSH |
| `BadMshHeader` | parsing | unusable MSH delimiters |
| `MissingVersion` | parsing | MSH-12 absent or empty (§3.5) |
| `BadVersion` | parsing | MSH-12.1 unreadable or `< 2.1` (§3.5) |
| `Path` | path calls | invalid path (`PID-0`, empty segment) |
| `NoSuchSegment` | `set`/`set_er7`/`set_null` | segment absent (§7.1) |
| `UnwritablePath` | writes | no field, or vector write on one repetition |
| `MissingField` | struct mode | required field absent (§6.1) |
| `BadValue` | struct mode | value does not fit Rust type (§6.1) |
| `Dictionary` | dictionary load | malformed JSON or wrong shape (§3.1) |
| `Invalid` | strict parse, `build_valid` | validation `Severity::Error` (§8.2) |

`Error::Dictionary` reports position (`segments.PID[0]`) and syntax byte offset;
`Error::Invalid` carries every error-level diagnostic. Unknown segments, unknown
types, unmodelled releases, and structure mismatches produce diagnostics, not errors.

## 11. Limitations

- **Per-release coverage is incremental** (§3.4). v2.5 is complete; other
  releases model the listed differences and inherit the rest.
- **Only four message structures are bundled** (ACK, ADT_A01, ORM_O01,
  ORU_R01). Anything else reads flat, with a `StructureUnknown` warning,
  until a grammar is added to `schemas/` or supplied by a schema (§5).
- **Not a conformance validator.** No HL7 tables, no lengths, no
  conformance profiles, no cardinality beyond what a structure states.
- **Grouping is all-or-nothing** (§4.5), including for messages carrying
  Z-segments.
- **No transport.** MLLP framing is `hl7-2-mllp`'s; files and queues are
  the caller's.
- **`Node::text` decodes escape sequences** that stand for characters;
  formatting escapes (`\.br\`, `\H\`) are left as sent, as `er7` leaves
  them.

## 12. Command line (`src/main.rs`)

```
hl7-v2 [OPTIONS] [FILE]
```

Reads FILE, or standard input when FILE is absent or `-`. Input may hold
one message, several, or a batch; each is handled separately.

Output — the first one given wins, and the default is `--tree`:

| option | prints |
|---|---|
| `-t, --tree` | the message as an indented tree (§4) |
| `-q, --query PATH` | every value at PATH, one per line |
| `-c, --check` | validation diagnostics (§8), or `ok` |
| `-e, --er7` | the message back as ER7 |

Options: `-s, --set PATH=VALUE` (repeatable) and `-n, --null PATH` edit
before printing; `-v, --hl7-version VER` forces a release; `-d,
--dictionary FILE` reads through a schema (§5); `-f, --flat` suppresses
grouping; `-p, --paths` shows each node's path; `-S, --strict` fails on a
validation error; `-R, --redact` keeps message text out of what is printed:
`--check` prints `Diagnostic::redacted()` lines (§8.0), a `--strict` failure
lists its errors the same way, and any other parse error says only that
parsing failed (`message N: cannot parse (details withheld by --redact)`);
`-o, --output FILE` writes to a file.

Successive trees are separated by a blank line; the value and ER7 outputs
are not, so they can be piped into another tool.

Exit status: 0 on success, 1 on a usage or parse error — including a
`--strict` validation failure, since strict mode turns a validation problem
into a parse error — and 2 when `--check` (without `--strict`) finds a
problem while still parsing and rendering successfully.

## 13. Traceability

This table names the tests that exercise each section.

Unit tests live in their module's `#[cfg(test)] mod tests`; integration
tests in `tests/main.rs`, property tests (proptest, generated inputs that
shrink to a minimal failing case) in `tests/main/properties.rs`; derive tests in
`../hl7-2-derive/tests/main.rs`.

| § | rule | test |
|---|---|---|
| 2.1 | input normalization | `tests::normalizes_before_parsing` |
| 2.2 | only a bad header fails | `tests::maps_er7_errors_onto_this_crates_type` |
| 3.1 | dictionary format, structure shorthand | `dictionary::tests::reads_structures_including_the_string_shorthand` |
| 3.2 | list replaces, object overrides positions | `dictionary::tests::a_sparse_delta_restates_one_position_and_keeps_the_rest` |
| 3.3 | `inherits`: replace, remove, inherit | `dictionary::tests::a_delta_adds_removes_and_inherits`, `dictionary::tests::layering_over_an_explicit_base_ignores_inherits` |
| 3.4 | every bundled release loads and reads | `version::tests::bundled_dictionaries_all_load`, `integration::every_bundled_release_reads_a_message_that_declares_it`, `integration::a_release_difference_changes_how_a_field_reads` |
| 3.4, 8 | MSH-7 changes from TS to DTM | `integration::message_timestamp_follows_the_declared_release` |
| 3.5 | release choice and nearest-older fallback | `version::tests::falls_back_to_the_nearest_older_release`, `message::tests::reads_the_version_from_msh_12`, `message::tests::rejects_an_absent_empty_or_unreadable_msh_12`, `tests::forcing_a_version_overrides_the_header`, `integration::rejects_malformed_release_numbers_before_selecting_a_dictionary` |
| 4.1 | structure ID, aliases, MSH-9.3 | `message::tests::reads_version_and_structure_off_the_header` |
| 4.2 | node names, typed and positional | `generic::tests::names_known_types_after_the_type_and_the_rest_positionally` |
| 4.2 | every node carries its path | `generic::tests::every_node_carries_the_path_that_reads_it_back` |
| 4.3 | repetitions are siblings; `repetitions` vs `get_all` | `generic::tests::repetitions_are_separate_siblings`, and the doc test on `Message::repetitions` |
| 4.3 | the explicit null survives | `generic::tests::the_explicit_null_survives` |
| 4.4 | OBX-5 typed by OBX-2 | `generic::tests::obx_5_takes_its_type_from_obx_2`, `dictionary::tests::resolves_obx_5_through_obx_2`, `validate::tests::checks_obx_5_against_a_primitive_named_by_obx_2` |
| 4.5 | grouping, and its all-or-nothing fallback | `structure::tests::*`, `generic::tests::groups_nest_under_the_structure_id`, `message::tests::falls_back_to_a_flat_tree_when_the_structure_does_not_fit` |
| 4.6 | detached node construction preserves every public part | `generic::tests::constructs_a_detached_node_from_public_parts` |
| 5 | schema mode end to end | `integration::schema_mode_teaches_the_parser_one_vendors_dialect` |
| 6 | the four attributes | `derive::reads_each_annotated_field_from_its_path`, `derive::nests_structs_and_keeps_the_raw_message` |
| 6.1 | required, optional, repeating, bad values | `typed::tests::reads_scalars_repetitions_and_absences`, `typed::tests::a_required_field_that_is_absent_is_an_error`, `typed::tests::a_value_of_the_wrong_shape_names_the_path`, `typed::tests::booleans_read_the_spellings_senders_use` |
| 6.1 | custom scalar conversion on derived fields | `integration::derived_fields_use_custom_scalar_conversions` |
| 6.1 | vector writes replace existing values at the selected path | `integration::writing_a_shorter_vector_replaces_existing_repetitions`, `integration::writing_a_component_vector_preserves_sibling_values`, `typed::tests::vector_writes_require_a_field_with_an_open_repetition` |
| 6.2 | the raw escape hatch | `integration::struct_mode_keeps_the_generic_escape_hatch_on_the_same_object` |
| 7.1 | set escapes, `set_er7` does not; creation | `message::tests::set_escapes_and_set_er7_does_not`, `message::tests::writes_values_creating_what_is_missing`, `integration::escaped_text_survives_the_whole_trip` |
| 7.2 | empty, null, and literal quotes | `message::tests::distinguishes_clearing_from_nulling`, `integration::two_quotation_marks_round_trip_as_text` |
| 7.1, 7.2 | replacing, nulling, and clearing repeating fields | `integration::whole_field_edits_replace_all_repetitions`, `integration::encoded_field_edits_use_the_declared_separators` |
| 7.3 | segment edits and header delimiters | `message::tests::adds_and_removes_segments`, `integration::new_headers_declare_the_active_delimiters` |
| 7.4 | building, and `acknowledge` | `builder::tests::*`, `integration::building_a_reply_to_a_message`, `integration::a_builder_makes_a_message_from_nothing_that_parses_back` |
| 7.4 | builder write selection | `integration::builder_setters_fill_the_appended_segment`, `integration::whole_message_encoding_ends_the_builders_segment_selection` |
| 7.4 | reply routing, processing ID, and dictionary | `builder::tests::swaps_complete_routing_fields`, `integration::acknowledgements_copy_the_complete_processing_id`, `integration::acknowledgements_use_the_received_messages_dictionary` |
| 8 | every diagnostic kind | `validate::tests::*` |
| 8.1 | Z-segment leniency | `validate::tests::unknown_segments_and_fields_are_warnings_not_errors`, `integration::the_samples_parse_and_report_what_they_should`, `integration::strict_mode_checks_z_segments_named_in_the_structure` |
| 8.2 | strict mode | `tests::strict_mode_turns_diagnostics_into_a_failure`, `integration::strict_mode_is_the_difference_between_reporting_and_refusing` |
| 9 | batch splitting | `tests::splits_batches_into_messages`, `integration::a_batch_file_becomes_one_message_each` |
| 10 | error variants | `message::tests::reads_values_by_path`, `message::tests::writes_values_creating_what_is_missing`, `dictionary::tests::reports_where_a_malformed_dictionary_is_wrong` |
| 2, 7 | round trip after parse and after edit | `message::tests::round_trips_an_unmodified_message`, `integration::reading_modifying_and_writing_round_trips`, `properties::rendered_er7_is_a_fixed_point` |
| 2.1 | leading and trailing Unicode whitespace is trimmed from each line | `tests::normalizes_before_parsing`, `properties::line_trimming_drops_unicode_whitespace_at_a_segment_end` |
| 2.2, 8 | reading arbitrary text never panics | `properties::reading_arbitrary_text_never_panics` |
| 7.1 | `set` then `get` returns the text written, for generated text | `properties::set_then_get_returns_the_text_written` |
| 8.0 | redacted diagnostics carry no message text, for generated messages | `properties::redacted_diagnostics_never_contain_message_text` |
| 12 | the CLI contract | `integration::the_cli_*` |

## 14. References

- HL7 v2 standards: <https://www.hl7.org/implement/standards/>
- `er7` crate (the encoding layer): <https://crates.io/crates/er7>
- `hl7-2-derive` (the macros): <https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-derive>
- `hl7-2-mllp` (MLLP transport): <https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-mllp>
- Sibling conversion crates: <https://github.com/hl7-rust>

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
