# Specification: HL7® v2.5 ER7 → JSON conversion

This is the single source of truth for what this crate converts and how. It
describes observable behavior, not implementation details; where a rule is
implemented, the module is named so the two stay in sync. `README.md`
summarizes this document for newcomers — if the two disagree, this document
wins and the README should be corrected to match.

Status: describes the behavior of `hl7_2_from_er7_into_json` as implemented. Every
rule below is exercised by a unit test (next to the code that implements
it, e.g. `src/json.rs`'s `#[cfg(test)]` module) or an integration test
(`tests/main.rs`). A change to this document that isn't backed by a
test, or a code change that isn't reflected here, is a bug.

## 0. Relationship to `hl7-2-from-er7-into-xml`

This crate is the JSON sibling of `hl7-2-from-er7-into-xml`. Sections 1–3
below (ER7 parsing and message-structure grouping) describe identical
behavior between the two crates — same grammar, same delimiter rules, same
escape rules, same message-structure grammars — and both crates now share
the same upstream building blocks: `er7` for the ER7 encoding layer and
`hl7-core` (`hl7_core::v2::Dictionary`) for the v2.5 data types and message structures
(see `hl7-core/spec/v2/index.md` §0). **Section 4 (element/key naming and rendering)
is where the two
diverge in behavior**, because JSON and XML are different target formats
with different native capabilities (JSON has real arrays and a real null;
XML does not). Where this document says "unlike XML", that is the
deliberate difference; everything else is intentionally kept identical so
the two crates stay easy to compare and cross-reference.

This crate is **not a validator**, same as its sibling: no XSD/schema
validation, cardinality, or table checking is performed.

## 1. Scope

Convert one or more HL7 v2.5 messages, encoded in the traditional
pipe-delimited **ER7** ("Encoding Rule 7") syntax, into a JSON document.
There is no official "v2.json" HL7 standard equivalent to v2.xml; this
crate defines its own JSON mapping (§4), designed to preserve the same
information the v2.xml encoding preserves — including HL7's own typed
field/component naming — while using idiomatic JSON constructs (objects,
arrays, `null`, strings) instead of inventing an XML-shaped JSON wrapper.

## 2. ER7 parsing (the [`er7`] crate)

[`er7`]: https://crates.io/crates/er7-core

The dependency is `er7-core`, named `er7` in `Cargo.toml` and in code; see
[`hl7-core`'s spec](../../hl7-core/spec/v2/index.md) §2.

Identical to the sibling crate. Since 0.2.0 neither crate parses ER7
itself: the encoding layer — delimiters, the six-level value tree, escape
sequences, batch splitting — is the [`er7`] crate, whose own
`spec/index.md` is normative for all of it. See the sibling's
`spec/index.md` §2 for the fully worked rationale; behavior here is the
same.

The split is deliberate: ER7 is one small, stable encoding shared by every
HL7 v2 release, while the data-type tables and message structures below
(§3, §4) are specific to v2.5.

### 2.1 Input normalization (`normalize` in `src/lib.rs`)

Before parsing, input is tidied to the shape this crate has always
documented: BOM stripped; lines split on `\r`/`\n`; **each line trimmed**;
empty lines dropped; the rest rejoined with `\r` and handed to
`er7::parse`.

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
trailing space is data (`er7` spec §4.1, rule R16). This crate makes no
such promise — it renders JSON, where stray whitespace around a segment is
noise, and where an indented first line would otherwise become a
`MissingMsh` error rather than a converted document.

### 2.2 What `er7` guarantees, and this crate depends on

| Behavior | `er7` spec |
|----------|-----------|
| The first segment must be `MSH` (or `FHS`/`BHS`); nothing below the header can fail | §4.2, rules R5, R6 |
| The five delimiters are read from MSH-1/MSH-2, never hardcoded; omitted encoding characters fall back | §3.2, rules R1, R3 |
| A delimiter set that reuses one character for two roles is rejected | §3.3, rule R2 |
| MSH-1/MSH-2 (and FHS/BHS equivalents) are taken literally, never split or escape-decoded | §4.4.2, rule R8 |
| A field sent empty has no repetitions; empty positions below the field keep their places | §4.4.1, rule R7 |
| `\F\ \S\ \T\ \R\ \E\` and a well-formed `\Xhh..\` decode; every other sequence, and an unterminated escape character, is kept literally | §6.2, rule R13 |
| The explicit HL7 null `""` stays distinct from an empty value (§4.5) | §5.3, rules R10, R11 |

Two consequences worth stating, because they shape §4:

- **Decoding is on demand.** `er7` stores subcomponent text exactly as it
  arrived; this crate decodes it with `Subcomponent::value` at the point the
  text becomes JSON (`src/json.rs`), which is why the node builders take the
  message's `Separators`.
- **Explicit null depends on the delimiters.** Check the raw node’s
  `is_null()` together with `!separators.is_delimiter('"')`. When a quote
  is a delimiter, including escape or truncation, two quotes in a leaf
  are data at every depth. They do not preserve adjacent blanks.
  Test: `quote_delimiters_preserve_text_at_every_depth`.

### 2.3 Errors

`er7::Error` is mapped onto this crate's [`Hl7Error`](../src/lib.rs) by a
`From` implementation, with the following mapping:

| `er7::Error` | `Hl7Error` |
|--------------|------------|
| `Empty` | `Empty` |
| `MissingHeader(name)` | `MissingMsh` |
| `BadHeader(detail)` | `BadMshHeader(detail)` |
| `BadPath(detail)` | `BadMshHeader(detail)` — unreachable; this crate never issues a path query |

## 3. Message-structure grouping (`src/structure.rs`)

Identical to the sibling crate:

- The root key (and grammar lookup key) comes from `Dictionary::structure_id`:
  MSH-9.3 verbatim when present, otherwise derived from MSH-9.1/9.2, with
  `ACK` collapsing every trigger to one structure and `ADT^A01/A04/A08/A13`
  all mapping to `ADT_A01` in the bundled v2.5 dictionary.
- The bundled v2.5 dictionary supplies grammars for `ACK`, `ADT_A01`,
  `ORM_O01` (OBR order-detail choice only), and `ORU_R01`; a custom
  `Dictionary` supplies its own `structures` and `aliases`. Any other
  structure ID, or a message whose segment sequence doesn't exactly fit its
  grammar (extra/missing/Z segments), falls back to **flat** rendering:
  every segment becomes a direct child of the root, in original order, with
  no group nesting. `Options { flat: true }` (`--flat`) forces this
  unconditionally.

A required group is never left empty, including after the matcher backtracks
out of one it tried.

### 3.1 When segment order is lost

A JSON object collects same-named siblings into one array at the position of
the first. Segment order survives when each segment or group key occurs in
one adjacent run within its own parent. The check uses the emitted keys,
including the removal of dots from segment names (§4.2).

For example, grouping an ORU keeps each observation's notes inside its own
group. Flattening `OBX NTE OBX NTE` collects both observations before both
notes. Even with grouping enabled, an ADT_A01 can have a patient role before
`PV1` and a visit role after it. Both use the root-level key `ROL`, so the
visit role moves ahead of `PV1`. Call `preserves_segment_order(er7, options)`
to detect this case or pass `--require-order` to `hl7 convert er7-to-json` (§8) to reject the conversion.
`convert_preserving_order(er7, options)` checks and converts in one parse,
returning `None` when order would be lost.
Callers that need the exact sequence should keep the ER7 for replay. The
regression tests are
`order_loss_is_reported_for_flat_and_for_ungroupable_messages`,
`grouped_adt_roles_across_a_visit_lose_order`, `order_uses_rendered_segment_keys`,
`require_order_fails_the_cli_only_when_order_would_be_lost` (in `hl7-cli`).

## 4. JSON key naming and rendering (`src/json.rs`)

### 4.1 Two-stage build

Conversion builds an intermediate [`Node`](../src/json.rs) tree — one node per
segment, field, repetition, and component, each carrying a *key* and either
child nodes or leaf text — using exactly the same typed-naming rules as the
XML sibling (§4.2 below). Then, and only then, the tree is turned into a
[`Value`](../src/json.rs) (JSON) tree, where **same-named sibling nodes
collapse into one JSON array** rather than becoming duplicate object keys.
This second stage has no XML equivalent — it's the reason repeating fields
and repeating groups render as real JSON arrays here instead of the
repeated-sibling-element trick XML uses.

### 4.2 Typed key names

A **segment's own key** is its segment ID with any `.` removed. This is not
cosmetic. The reverse sibling crate has no message-structure grammar and
does not need one, because it tells a group key from a segment key by the
`.` in a group's `{structure}.{group}` name (that crate's spec §3.1) — an
invariant that holds for every real segment ID. `er7` is deliberately
lenient about what it accepts as a segment ID, though, so a message can
carry `Z.1`; writing that out as the key `"Z.1"` would hand the reverse
crate something it must read as a group, and the segment and every value in
it would disappear without an error. Stripping the `.` keeps the invariant
true by construction rather than by hope.

Two lookups on `hl7_core::v2::Dictionary` drive typed naming, matching the sibling
crate (§0):

- `dict.field_type(seg, n)` — the type at field number `n` of a known
  segment (the bundled v2.5 dictionary defines MSH, SFT, EVN, PID, PD1, NK1,
  PV1, PV2, ROL, DG1, PR1, ORC, OBR, OBX, NTE, AL1, IN1, MRG, MSA, ERR,
  DSC, BLG, CTI, SPM, ACC, CTD, DB1, DRG, FT1, GT1, IN2, IN3, PDA, TQ1,
  TQ2, UB1, UB2; see `spec/schema-data-provenance/index.md` and
  `hl7-core/spec/v2/traceability.md` for schema verification and test coverage).
- `dict.composite_components(dt)` — the ordered component data types for a
  known composite type (CX, XPN, XCN, XAD, CE, CWE, EI, HD, TS, MSG, PT,
  VID, SN, …). Anything absent is primitive (ST, ID, IS, NM, SI, DT, DTM,
  TX, FT, …) or unknown.

The three `*_with_dictionary` functions use the supplied dictionary for
both grouping and key names. The other conversion and order-checking
functions load `hl7_core::v2::Version::V2_5.dictionary()` and report a failure
to load that bundled dictionary as `Hl7Error::Dictionary`. The CLI reads
a custom file itself (§8).

Given a field's data type `DT`:

- Known composite `DT`: the field's value is an object keyed `"DT.1"`,
  `"DT.2"`, … after `DT`'s components. A component that is itself a known
  composite type nests one further object level the same way (e.g.
  `"CX.4": {"HD.1": ..., "HD.2": ..., "HD.3": ...}`); subcomponents below
  that are treated as primitive.
- Primitive or unknown type with exactly one component and one
  subcomponent: the field's value is a JSON **string** — the raw
  (escape-decoded) text, verbatim. Numeric-looking HL7 types (NM, SI, …)
  are still emitted as strings, never as JSON numbers: HL7 numeric text can
  carry leading zeros, explicit `+`, or trailing-zero decimal precision
  that a JSON number would silently normalize away, so this crate never
  performs that coercion.
- Otherwise (unknown structure — a segment or field outside the tables,
  with more than one component or subcomponent): positional **generic**
  keys are used instead of type names — `"SEG.n.m"` per component,
  `"SEG.n.m.k"` per subcomponent. This is also what happens for every field
  of an unknown (including Z-) segment.

### 4.3 Repetition and grouping become arrays

- A field with more than one repetition (`~`) produces a JSON **array**
  under the field's key, one array entry per repetition, each built per
  §4.2.
- A repeating segment or repeating group (per the structure grammar, §3)
  produces a JSON array under the segment ID or group key, one entry per
  occurrence — e.g. two `OBX` segments in one `OBSERVATION` group produce
  `"OBX": [ {...}, {...} ]`.
- A key that occurs exactly once — the common case — is **not** wrapped in
  a single-element array; its value is the object/string/null directly (a segment with no fields is
  `[]`, §4.5).
  Callers that need a uniform shape should treat a bare value and a
  one-element array as equivalent, or use a JSON path library that does.
- Sibling grouping is order-preserving: keys appear in first-occurrence
  order, matching the order segments/fields appeared in the source message.
- **A repeated key is grouped at its first occurrence**, which is the one
  place the mapping loses something a JSON object cannot hold. Segments
  `PID, ZZ1, ORC, PID` become `"PID": [ … , … ], "ZZ1": …, "ORC": …`: both
  `PID` entries keep their order relative to each other, but the two
  segments that sat *between* them no longer do. A JSON object cannot carry
  the same key twice, so there is nowhere else to put the second `PID`.
  Adjacent repeats keep their order, as do repeats in separate group objects.

### 4.4 OBX-5 variable typing

Identical rule to the XML sibling: OBX-5 has no fixed type; it's read from
OBX-2 of the same segment (uppercased). If OBX-2 names a known composite
type, OBX-5 is keyed by that type's components; otherwise it falls back to
the primitive/generic rules in §4.2.

### 4.5 HL7 null and absent fields

- A leaf whose ER7 escape sequences decode to two quotation marks is a
  JSON string containing those two characters. For example, `\X2222\` is
  text even when it appears beside an explicit null in a repeating field.
- The raw ER7 null marker (`""`) becomes JSON **`null`**.
- Omit empty fields, components and subcomponents. A missing key means
  "not sent". Only an explicit HL7 null becomes JSON `null`.
- A null component stays on the component even when its type is composite.
  In PID-5, `""^` clears XPN.1 and `""&` clears FN.1 inside XPN.1.
  The reverse converter restores the separator when the null is the only
  child left after omission of empty siblings.
- Omit blank repetitions unless the field contains an explicit null at
  any level. In that case keep each blank as an empty string in the array.
  Dropping a blank could move a null or turn it into a whole-field deletion.
  `blanks_keep_their_positions_only_beside_a_null` checks both whole and
  nested nulls and a field with no null.
- A segment with no fields at all (`EVN` alone) is an empty array,
  `"EVN": []`, and one such occurrence among several is an inner `[]`.

### 4.6 String escaping

Field text is written as a JSON string per RFC 8259: `"`, `\`, and control
characters (`U+0000`–`U+001F`) are escaped; every other character,
including non-ASCII UTF-8, passes through unescaped. Unlike XML, `&`, `<`,
and `>` need **no** escaping in a JSON string — decoded ER7 text such as
`A&B` or `<200` appears in the output exactly as decoded.

### 4.7 Document shape

The whole document is one JSON object with exactly one top-level key: the
message's root name (§3), holding an object of that message's top-level
segments/groups, built the same way as any other container (§4.1–§4.3).
This mirrors the XML sibling's root element directly:

```json
{
  "ORM_O01": {
    "MSH": { "MSH.1": "|", "...": "..." },
    "ORM_O01.PATIENT": { "PID": { "...": "..." } },
    "ORM_O01.ORDER": { "ORC": { "...": "..." }, "...": "..." }
  }
}
```

Group keys carry the full official HL7 group name, prefixed by the message
structure ID (e.g. `ORM_O01.PATIENT`, not just `PATIENT`) — the same
convention the XML sibling uses for group element names, and the same
naming HL7's own chapter-2 structure tables use.

By default the document is rendered **pretty**: two-space indentation, one
key/value or array entry per line, a trailing newline at the end of the
document. `Options { compact: true }` (`--compact`) instead renders it as
one line with no insignificant whitespace. Both are exactly equivalent
JSON; pretty is the default because it matches this crate's sibling's
default (indented XML) and is far more readable for manual inspection.

## 5. Batch / multi-message input (`split_messages` in `src/lib.rs`)

Identical to the sibling crate (see its spec §5). Line starts are trimmed
and blank lines dropped, the text is split by `er7::split_messages` (`er7`
spec §9, rule R21), and then each message is normalized (§2.1) under its
own header's delimiters. In the split, batch envelope segments (`FHS`, `BHS`, `BTS`, `FTS`) are dropped, matched
by exact name so a longer local segment such as `BTSX` is kept; a new
message starts at each `MSH` line. A body fragment before the first header
or immediately after an envelope is kept separately for error reporting.
Segments are rejoined with `\r`.

Each resulting message converts to its own, independent JSON document
(never merged into one array or one object).

## 6. Limitations

Same scope boundaries as the XML sibling, restated for this crate:

- **Not a validator.** No JSON Schema equivalent, cardinality checking, or
  HL7 table (vocabulary) checking is performed.
- **Four built-in grammars** (`ACK`, `ADT_A01`, `ORM_O01`, `ORU_R01`);
  everything else renders flat — still valid JSON, just without group
  nesting. "Flat" is lossless for values but not for the *order* of
  non-adjacent repeats of one segment name: see §4.3. Where segment
  sequence carries meaning and the structure has no built-in grammar, the
  XML sibling keeps it and this mapping does not.
- **ORM_O01 order detail** supports the common OBR choice only; RQD/RQ1/
  RXO/ODS/ODT alternatives render flat.
- **Formatting escape sequences** (`\.br\`, `\H\`, `\N\`, locally-defined
  `\Z...\`, etc.) are preserved as literal text, not mapped to a dedicated
  JSON structure.
- **All scalars are strings** (§4.2) — this crate never emits a JSON
  number or boolean, by design, to avoid lossy numeric coercion of HL7
  text.
- **Single-vs-array ambiguity is inherent to the mapping** (§4.3): a
  consumer that always expects an array for a given key (because it *can*
  repeat) must normalize a bare value into a one-element array itself;
  this crate does not do so, to keep the common (non-repeating) case
  uncluttered.
- **Two runtime dependencies.** This crate depends on [`er7`] for
  the encoding layer and [`hl7-core`](../../hl7-core/spec/v2/index.md)
  (`default-features = false`) for the dictionary and message structures.
  Neither brings in `serde` or `serde_json`.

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
- [HL7 v2.xml encoding](https://www.hl7.eu/refactored/encoding02xml.html) —
  the XML encoding this crate's JSON mapping is modeled on (no equivalent
  official JSON encoding exists).
- [RFC 8259 — The JavaScript Object Notation (JSON) Data Interchange Format](https://www.rfc-editor.org/rfc/rfc8259)
- [XML schemas for HL7 v2.5 and earlier (Australian Digital Health Agency)](https://implementer.digitalhealth.gov.au/standards/v2-xml-xml-schemas-for-hl7-version-2-5-and-earlier)
- `hl7-2-from-er7-into-xml` — this crate's XML sibling; its `spec/index.md`
  documents §1–3 in full depth.
- [`hl7-2-from-json-into-er7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-json-into-er7)
  — reads this crate's JSON output back into ER7. Its `spec/index.md` §1.1
  documents the positional key-naming convention (§4.2 above) it depends
  on — changing that convention here without checking there breaks the
  round trip.

## 8. Command line

This crate has no binary and no argument parser. The command line that
used to ship here as `hl7-2-from-er7-into-json` is `hl7 convert er7-to-json`, in the `hl7-cli`
crate, and its contract — options, input and output, exit status — is
[`hl7-cli/spec/index.md`](../../hl7-cli/spec/index.md) §4.1.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
