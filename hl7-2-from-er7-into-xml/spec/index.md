# Specification: HL7® v2.5 ER7 → v2.xml conversion

This is the single source of truth for what this crate converts and how. It
describes observable behavior, not implementation details; where a rule is
implemented, the module is named so the two stay in sync. `README.md`
summarizes this document for newcomers — if the two disagree, this document
wins and the README should be corrected to match.

Status: describes the behavior of `hl7_2_from_er7_into_xml` as implemented. Every rule
below is exercised by a unit test (next to the code that implements it, e.g.
`src/xml.rs`'s `#[cfg(test)]` module) or an integration test
(`tests/main.rs`). A change to this document that isn't backed by a
test, or a code change that isn't reflected here, is a bug.

## 1. Scope

Convert one or more HL7 v2.5 messages, encoded in the traditional
pipe-delimited **ER7** ("Encoding Rule 7") syntax, into the official HL7
**v2.xml** XML representation (namespace `urn:hl7-org:v2xml`), as described
in HL7's XML encoding rules (see [References](#7-references)).

This crate is **not a validator**. It does not check cardinality, table
values, or data-type constraints, and it does not use or require an XSD. It
performs a structural, name-preserving translation: whatever ER7 the input
contains, well-formed XML comes out, with best-effort typed element names.

## 2. ER7 parsing (the [`er7`] crate)

[`er7`]: https://crates.io/crates/er7-core

The dependency is `er7-core`, named `er7` in `Cargo.toml` and in code; see
[`hl7-core`'s spec](../../hl7-core/spec/v2/index.md) §2.

Since 0.2.0 this crate does not parse ER7 itself. The encoding layer —
delimiters, the six-level value tree, escape sequences, batch splitting — is
the [`er7`] crate, whose own `spec/index.md` is normative for all of it.
This section states only what *this* crate relies on, and the one place it
differs.

The split is deliberate: ER7 is one small, stable encoding shared by every
HL7 v2 release, while the data-type tables and message structures below
(§3, §4) are specific to v2.5. Keeping them apart means the encoding is
maintained and tested once, and this crate is only the v2.5 dictionary on
top of it.

### 2.1 Input normalization (`normalize` in `src/lib.rs`)

Before parsing, input is tidied to the shape this crate has always
documented:

- A leading UTF-8 BOM (`\u{FEFF}`) is stripped.
- Input is split into lines on `\r` or `\n`; **each line is trimmed of
  surrounding whitespace**; empty lines are dropped.
- The surviving lines are rejoined with `\r` and handed to `er7::parse`.

The opening header declares the delimiters, and white space among its
encoding characters (component, repetition, escape, subcomponent, or
truncation) is part of the message: the trim at the end of a line stops
there, since removing one could cut an escape sequence in half. A white
space field separator is still removed at the end of a line, where it only
ends a blank field.

One consequence reaches values: because the trim runs before parsing, a
last value written as two quotation marks followed by white space, such as
`PID|1|"" ` with a trailing space, is read as the explicit null `""`, which
tells the receiver to delete what it holds. A sender that means those
characters as text must not put them last with white space after them.
Tests: `trimming_keeps_a_declared_white_space_delimiter` and
`white_space_after_a_last_null_marker_is_trimmed`.

The trimming is this crate's, not `er7`'s. `er7` deliberately trims nothing
because it guarantees a byte-for-byte round trip and cannot know whether a
trailing space is data (`er7` spec §4.1, rule R16). This crate makes no such
promise — it renders XML, where stray whitespace around a segment is noise,
and where an indented first line would otherwise become a `MissingMsh`
error rather than a converted document.

### 2.2 What `er7` guarantees, and this crate depends on

| Behavior | `er7` spec |
|----------|-----------|
| The first segment must be `MSH` (or `FHS`/`BHS`); nothing below the header can fail | §4.2, rules R5, R6 |
| The five delimiters are read from MSH-1/MSH-2, never hardcoded; omitted encoding characters fall back | §3.2, rules R1, R3 |
| A delimiter set that reuses one character for two roles is rejected | §3.3, rule R2 |
| MSH-1/MSH-2 (and FHS/BHS equivalents) are taken literally, never split or escape-decoded | §4.4.2, rule R8 |
| A field sent empty has no repetitions; empty positions below the field keep their places | §4.4.1, rule R7 |
| `\F\ \S\ \T\ \R\ \E\` and a well-formed `\Xhh..\` decode; every other sequence, and an unterminated escape character, is kept literally | §6.2, rule R13 |
| The explicit HL7 null `""` stays distinct from an empty value | §5.3, rules R10, R11 |

Two consequences worth stating, because they shape §4:

- **Decoding is on demand.** `er7` stores subcomponent text exactly as it
  arrived; this crate decodes it with `Subcomponent::value` at the point the
  text becomes XML (`src/xml.rs`), which is why the node builders take the
  message's `Separators`.
- **Explicit null depends on the delimiters.** Check the raw node’s
  `is_null()` together with `!separators.is_delimiter('"')`. When a quote
  is a delimiter, including escape or truncation, two quotes in a leaf
  are data at every depth. They do not preserve adjacent blanks.
  Test: `quote_delimiters_preserve_text_at_every_depth`.

### 2.3 Errors

`er7::Error` is mapped onto this crate's [`Hl7Error`](../src/lib.rs) by a
`From` implementation, so the public error type is unchanged:

| `er7::Error` | `Hl7Error` |
|--------------|------------|
| `Empty` | `Empty` |
| `MissingHeader(name)` | `MissingMsh` |
| `BadHeader(detail)` | `BadMshHeader(detail)` |
| `BadPath(detail)` | `BadMshHeader(detail)` — unreachable; this crate never issues a path query |

## 3. Message-structure grouping (`src/structure.rs`, `hl7_core::v2::structure`)

### 3.1 Root element name

The root element name, and the key used to look up a message-structure
grammar, is derived from MSH-9 (`root_name` in `src/lib.rs`):

1. If MSH-9.3 (the structure ID) is present, it is used as-is.
2. Otherwise, from MSH-9.1 (message code) and MSH-9.2 (trigger event):
   - no code → `HL7Message`
   - code `ACK` → `ACK` (regardless of trigger)
   - code `ADT`, trigger one of `A01`/`A04`/`A08`/`A13` → `ADT_A01` (these
     trigger events share the ADT_A01 structure per the standard)
   - no trigger → the code alone
   - otherwise → `{code}_{trigger}`, e.g. `ORU_R01`

### 3.2 Grammars

A grammar is a sequence of `Item`s (`src/structure.rs`), each either a bare
segment or a named group of items; each item carries whether it is required
and whether it may repeat. Built-in grammars exist for:

| Structure  | Notes |
|------------|-------|
| `ACK`      | MSH, SFT*, MSA, ERR* |
| `ADT_A01`  | Also used for ADT^A04, ADT^A08, ADT^A13 (see §3.1) |
| `ORM_O01`  | Order detail supports the OBR choice only (see [Limitations](#6-limitations)) |
| `ORU_R01`  | Nested PATIENT_RESULT / PATIENT / ORDER_OBSERVATION / OBSERVATION / SPECIMEN groups |

Any other structure ID has no built-in grammar and always renders flat
(§3.3).

### 3.3 Matching and fallback to flat

Segments are matched against the root's grammar greedily, left to right. A
message groups successfully only if **every** segment is consumed and every
required item is satisfied. If the match fails for any reason — an
unexpected segment (e.g. a Z-segment appears where the grammar doesn't allow
it), a required segment missing, or the caller passed `Options { flat: true
}` (`--flat` on the CLI) — the message renders **flat**: all segments become
direct children of the root element, in their original order, with no group
elements at all. Flat rendering preserves segment order. Both forms have
the same round-trip limitations (§6).

## 4. XML element naming and rendering (`src/xml.rs`)

### 4.1 Segments and fields

Each segment becomes a container element named after its ID (e.g. `<PID>`).
Each non-empty field becomes a child named `<SEG.n>` (1-based field index).
A field where every repetition is empty is omitted entirely, not rendered as
an empty element. Each repetition of a repeating field (`~`) becomes another
sibling element with the same name — repetition is not itself named or
counted in the XML.

### 4.2 Typed element names

Two lookup tables, read from the `hl7-core` dictionary (`hl7_core::v2::Dictionary`;
until 0.5.0 these were hand-written here in `src/types.rs`), drive typed
naming:

- `dict.field_type(seg, n)` — the type at field number `n` of a known
  segment (the bundled v2.5 dictionary defines MSH, SFT, EVN, PID, PD1, NK1,
  PV1, PV2, ROL, DG1, PR1, ORC, OBR, OBX, NTE, AL1, IN1, MRG, MSA, ERR,
  DSC, BLG, CTI, SPM, ACC, CTD, DB1, DRG, FT1, GT1, IN2, IN3, PDA, TQ1,
  TQ2, UB1, UB2; see `spec/schema-data-provenance/index.md` and
  `hl7-core/spec/v2/traceability.md` for schema verification and test coverage).
- `dict.composite_components(dt)` — the ordered list of component data types for
  a known composite type (CX, XPN, XCN, XAD, CE, CWE, EI, HD, TS, MSG, PT,
  VID, SN, …). A type absent from this table is treated as primitive (ST,
  ID, IS, NM, SI, DT, DTM, TX, FT, …) or as unknown.

`convert_with_dictionary` uses the supplied dictionary for both grouping and
element names. `convert` and `convert_with_options` load
`hl7_core::v2::Version::V2_5.dictionary()` and report a failure to load that
bundled dictionary as `Hl7Error::Dictionary`. The CLI reads a custom file
itself (§8).

Given a field's data type `DT`:

- If `DT` is a known composite: the field element's children are named
  `<DT.1>`, `<DT.2>`, … after `DT`'s components. A child that is itself a
  known composite type nests one further level the same way (e.g.
  `<CX.4><HD.1>…</HD.1></CX.4>`); subcomponents below that are treated as
  primitive.
- If `DT` is primitive, or unknown, or the field has exactly one component
  and one subcomponent: the field renders as a single text leaf.
- Otherwise (unknown structure — a segment or field not in the tables, with
  more than one component or subcomponent): positional **generic** names are
  used instead of type names — `<SEG.n.m>` per component, `<SEG.n.m.k>` per
  subcomponent. This is also what happens for every field of an unknown
  (including Z-) segment, since it has no entry in the segment table at all.

### 4.3 OBX-5 variable typing

OBX-5's data type is not fixed by the segment table (it carries the
sentinel `VAR`); it is instead read from OBX-2 of the same segment
(uppercased). If OBX-2 names a known composite type, OBX-5's children use
that type's component names; otherwise OBX-5 falls back to the primitive /
generic rules above.

### 4.4 HL7 null and empty elements

The two are not the same thing and are not encoded the same way, because
the [XML Encoding Rules][xml-encoding-rules] give them opposite meanings:
"the occurrence of an empty element is treated as not existing to keep
backward compatibility with ER7", while the two double quote marks `""`
tell the receiver the field "has been deleted".

- Omit empty values unless needed to preserve a null's position or to
  satisfy the schema (§4a). An empty element means "not sent".
- The **explicit null** `""` is rendered as an element whose text is the
  literal two characters `""`.
- A null component stays on the component even when its type is composite.
  In PID-5, `""^` clears XPN.1 and `""&` clears FN.1 inside XPN.1.
  The reverse converter restores the separator when the null is the only
  child left after omission of empty siblings.
- When writing repetitions as siblings, keep each blank as an empty
  element if the field contains an explicit null at any level. Dropping
  a blank could move a null or turn it into a whole-field deletion.
  `blanks_keep_their_positions_beside_a_null` checks both whole and nested
  nulls. Schema mode preserves blank repetitions independently (§4a).
- **Data that decodes to those two characters** (ER7 `\X2222\`) is not the
  null. It is written as the hex escape `\X2222\`, using the message's own
  escape character, which the reverse crate keeps. Characters that XML 1.0
  cannot carry are written the same way, byte by byte.

Before this rule, the null was written as a self-closing element, which
gave it the same encoding schema mode uses for padding an absent value —
so a receiver (this crate's own reverse sibling included) could not tell
"delete this" from "nothing was sent", and a padded document read back as
a message full of deletion markers.

[xml-encoding-rules]: https://www.hl7.eu/refactored/encoding02xml.html

### 4.5 Element name sanitizing

Every XML element name is passed through `xml::xml_name`: characters other
than ASCII letters, digits, `_`, `.`, `-` are stripped, and if the result
would not start with a letter or `_`, an `X` is prepended. This applies to
segment IDs (protecting against malformed/Z-segment IDs) and, transitively,
to every derived field/component name.

A **segment ID** goes through `xml::xml_segment_name`, which is the same
thing with `.` removed as well, so a segment element's name never contains
one. This is not cosmetic. The reverse sibling crate has no
message-structure grammar and does not need one, because it tells a group
element from a segment element by the `.` in a group's
`{structure}.{group}` name (that crate's spec §3.1) — an invariant that
holds for every real segment ID. `er7` is deliberately lenient about what
it accepts as a segment ID, though, so a message can carry `Z.1`; writing
that out as `<Z.1>` would hand the reverse crate something it must read as
a group, and flattening a group keeps only its children, so the segment and
every value in it would disappear without an error. Stripping the `.` here
keeps the invariant true by construction rather than by hope.

### 4.6 Document rendering

Output starts with `<?xml version="1.0" encoding="UTF-8"?>`, one newline,
then the root element with `xmlns="urn:hl7-org:v2xml"` and two-space
indentation per nesting level. Text content is XML-escaped for `&`, `<`,
`>` (not for quotes, which are never structurally significant in element
text). A carriage return in element text is written as `&#13;` so XML
line-ending normalization preserves it. A line feed is written literally,
including the line feed after a carriage return in a CRLF pair.
One converted message is one complete XML document; multiple
messages are never merged into one document.

## 4a. Schema mode (`Options::schema_shape`)

The dictionary can be read two ways, and the option says which.

**As a table** (the default, and what this crate has always done): the
message decides which elements appear. Every field the message carries is
written, every repetition becomes its own element, a field whose parts are
all empty is absent, and a value whose type the dictionary does not describe
falls back to positional generic names. This is right for the bundled
releases, whose tables say what a field *is* and nothing about how often it
may appear.

**As a schema** (`schema_shape: true`): the dictionary decides. Use it with a
dictionary generated by `hl7-2-from-xsd-into-json-dictionary`, where every
rule below came from the same XML Schema the output will be validated
against. Seven rules apply:

1. **Declared positions only.** A segment the dictionary lists contributes
   exactly the fields it declares. A field beyond the end of the declaration
   is not written, because the schema has nowhere to put it.
2. **Required fields are always written.** A field marked `required` gets an
   element even when the message leaves it empty, so the position stays
   visible to a validator.
3. **Empty means empty in full.** A required-but-absent field, and any
   declared component a value does not reach, is written as the whole tree
   its data type declares — `<CX.4><HD.1/><HD.2/><HD.3/></CX.4>`, not
   `<CX.4/>` — because the schema requires those elements too. Those
   padding elements are empty, and mean "not sent"; they are not the
   explicit null, which carries its own text (§4.4).
4. **Every declared component appears.** A composite writes all of the
   components its type declares, empty ones included, and drops anything past
   the end of the declaration. An explicit null at any level carries only
   its own text (§4.4).
5. **Fields that cannot repeat keep their separator.** When a field is not
   marked `repeats`, a value carrying the repetition separator stays one
   element and the separator becomes ordinary text. Splitting it would emit
   more elements than the schema allows.
6. **Undeclared types are leaves.** When the dictionary gives a type no
   components, the value is the element's text, separators included, rather
   than being broken into positional children the schema never declared.
   This applies to both fields and components of composite fields. For
   example, `A&B` in a primitive `CX.1` renders as `<CX.1>A&amp;B</CX.1>`.
   Escape sequences decode separately in each part. Empty positions keep
   their separators, and an embedded `""` keeps its two quotation marks.

7. **Padding is limited.** One message is padded with at most 1,000,000 empty
   elements (`xml::MAX_PADDING`); past that, conversion fails with
   `Hl7Error::TooMuchPadding`. The dictionary decides how much padding an
   empty field needs, and a type may name itself or a type that contains it.
   Depth is capped at 8, but each level can be as wide as its type, so
   without this rule one empty field could produce tens of megabytes.

Whether a field is occupied is decided on what the sender wrote, not on
whether the value is meaningful: trailing component and subcomponent
separators are trimmed away, so `PID-9` of `^^` is absent, while `PID-13` of
`^^^~` is present with two repetitions, because the schema counts elements.

## 5. Batch / multi-message input (`split_messages` in `src/lib.rs`)

Input may hold one message, several concatenated messages, or an HL7 batch
file:

- Lines are split on `\r`/`\n`, their starts trimmed (BOM and white
  space), blank lines dropped, and the rest rejoined with `\r`. Trimming
  before splitting matters, because `er7` identifies a segment by its
  leading run of letters and digits, so an indented line would not be
  recognized as the `MSH` that starts a message.
- The text is then split by `er7::split_messages` (`er7` spec §9, rule
  R21), and each message is normalized (§2.1) under its own header's
  delimiters:
  - Batch envelope segments — `FHS`, `BHS`, `BTS`, `FTS` — are dropped. The
    name is matched exactly, so a longer local segment such as `BTSX` is
    kept. (Before 0.2.0 this crate reached the same answer by checking that
    the character after the three-letter code was not alphanumeric; the two
    rules agree on every input.)
  - A new message starts at each `MSH` line. A body fragment before the
    first header or immediately after an envelope is kept separately.
    Converting that fragment returns `Hl7Error::MissingMsh`.
- `split_messages` returns owned `String`s, one per message, with segments
  joined by `\r`.

Each resulting message is converted independently; the CLI joins the
resulting XML documents with a blank line between them (§8).

## 6. Limitations

These are intentional scope boundaries, not defects:

- **Not a validator.** No XSD validation, cardinality checking, or HL7 table
  (vocabulary) checking is performed; the input is assumed to be reasonably
  well-formed HL7 v2.5.
- **Four built-in grammars.** Only `ACK`, `ADT_A01`, `ORM_O01`, and
  `ORU_R01` are grouped into message-structure elements; every other
  structure ID renders flat (§3.3).
- **Round-trip limits.** Outside schema mode, a field without an explicit
  null loses blank repetitions (`AA~~BB` returns as `AA~BB`).
  Literal text resembling a hex escape can change meaning. Both
  `\E\X01\E\` and `\X01\` produce the XML text `\X01\`, which the reverse
  converter reads as a hex escape. Keep the original ER7 for replay.
  A character XML cannot carry can also come back as that literal text,
  when the same value holds an unpaired escape character or the value is a
  later header's field 2.
  See [reverse conversion §5](../../hl7-2-from-xml-into-er7/spec/index.md#5-fallback-behavior-and-limitations).
- **ORM_O01 order detail** supports the common OBR choice only; messages
  using the RQD/RQ1/RXO/ODS/ODT detail-segment alternative render flat.
- **Formatting escape sequences** (`\.br\`, `\H\`, `\N\`, locally-defined
  `\Z...\`, etc.) are preserved as literal text, not mapped to `<escape/>`
  elements as some v2.xml producers do.
- **Data-type tables are scoped to common v2.5 messages.** Segments and
  composite types outside the bundled `hl7-core` dictionary's tables still
  convert (via the generic fallback in §4.2), just without type-derived
  names. A caller with a fuller or different dictionary — for example one
  built by `hl7-2-from-xsd-into-json-dictionary` from a vendor's own XSDs
  — can pass it to `convert_with_dictionary` (or `--dictionary` on the
  CLI) instead of the bundled release.
- **Two dependencies, by design.** This crate depends on [`er7`] for the
  encoding layer and on `hl7-core` (`default-features = false`) for the HL7
  v2.5 dictionary — data-type tables, message structures — that it used to
  carry as hand-written tables in `src/types.rs` before 0.5.0. Reading the
  dictionary rather than hard-coding it is what makes `--dictionary` and
  `--schema-shape` (§4a) possible. Anything about ER7 itself belongs in
  `er7`; anything about what a v2.5 field or structure means belongs in
  `hl7-core`; not here (§2).

- **Development dependencies are separate.** `criterion` is compiled only
  for `cargo bench`. This crate has no `fuzz/` directory and no
  `libfuzzer-sys` dependency — it is not one of the crates
  [`spec/rust-fuzz/index.md`](../../spec/rust-fuzz/index.md) lists as
  fuzzed. `criterion` is not linked into the library or the binary, and
  does not reach anyone who depends on this crate, so it does not count
  against the rule above.

## 7. References

- [`er7-core`](https://crates.io/crates/er7-core) — the ER7 encoding layer this crate
  is built on; its `spec/index.md` is normative for everything in §2
- [HL7 v2.xml encoding](https://www.hl7.eu/refactored/encoding02xml.html)
- [XML schemas for HL7 v2.5 and earlier (Australian Digital Health Agency)](https://implementer.digitalhealth.gov.au/standards/v2-xml-xml-schemas-for-hl7-version-2-5-and-earlier)
- [Microsoft BizTalk: HL7 2.X and 2.XML schemas](https://learn.microsoft.com/en-us/biztalk/adapters-and-accelerators/accelerator-hl7/hl7-2-x-and-2-xml-schemas)
- [InterSystems Healthcare HL7 XML](https://github.com/intersystems-ib/Healthcare-HL7-XML)
- [`hl7-2-from-er7-into-json`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-json) —
  this crate's JSON sibling; §0 of its own `spec/index.md` states exactly
  where the two are meant to diverge
- [`hl7-2-from-xml-into-er7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-xml-into-er7)
  — reads this crate's v2.xml output back into ER7. Its `spec/index.md` §1.1
  documents the positional naming convention (§4.2 below) it depends on —
  changing that convention here without checking there breaks the round
  trip.

## 8. Command line

This crate has no binary and no argument parser. The command line that
used to ship here as `hl7-2-from-er7-into-xml` is `hl7 convert er7-to-xml`, in the `hl7-cli`
crate, and its contract — options, input and output, exit status — is
[`hl7-cli/spec/index.md`](../../hl7-cli/spec/index.md) §4.2.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
