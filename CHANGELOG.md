# Changelog

Notable changes to this workspace, newest first.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
loosely, with one deliberate departure: **this workspace has no single
version number.** Seventeen crates version independently on crates.io, so
each entry below is dated and lists the crate versions that carried it.
`cargo` resolves per crate; a date here is what a person needs to line up
"the release where X changed" with what is in their `Cargo.lock`.

Every crate follows [Semantic Versioning](https://semver.org/). While a
crate is `0.x`, a minor bump is the one allowed to break — including a
raised minimum supported Rust version, which is always a breaking change
and never lands in a patch
([`spec/rust-msrv-n-minus-2/index.md`](spec/rust-msrv-n-minus-2/index.md)).
The full release runbook — the inter-crate version-requirement check, the
tag-and-sign step, and who may decide a release is warranted — is
[`spec/release-process/index.md`](spec/release-process/index.md).

## Unreleased

Minor version bumps warranted on release for `hl7-2`, `hl7-2-from-er7-into-json`,
`hl7-2-from-er7-into-xml`, `hl7-2-from-json-into-er7`, `hl7-2-from-xml-into-er7`,
`hl7-3`, and `hl7-3-soap`.

- **`hl7-2`**: fixed `MRG-6` (`CX`) and `MRG-7` (`XPN`) in `schemas/v2.5.json`;
  preflighted field, component, subcomponent, length, and surplus-repetition
  positions in `Vec<T>::to_hl7_value` before mutating so a rejected write leaves
  the message untouched; updated `hl7-v2` CLI argument parsing to allow at most
  one input operand including `-`, and changed `--strict` post-edit checking to
  re-parse the emitted ER7 text (`parse_with_options`) so header and release
  edits are revalidated cleanly.
- **`hl7-2-from-er7-into-json`**: replaced the crate's hand-carried v2.5 type
  and grammar tables (`src/types.rs` and `THIRD-PARTY-NOTICES.md` removed) with
  `hl7-2` (`hl7_2::Dictionary`), matching `hl7-2-from-er7-into-xml`; added
  `Hl7Error::Dictionary`, `convert_with_dictionary`,
  `convert_preserving_order_with_dictionary`,
  `preserves_segment_order_with_dictionary`, and CLI `--dictionary <FILE>`.
- **`hl7-3`**: raised `hl7-2-xml-lite-helper` dependency to `0.2.3` and
  switched `hl7_3::message::parse` to `parse_single` so trailing text and
  multiple root elements are rejected.
- **`hl7-3-soap`**: added `Evidence::control_id_root` and
  `evaluate_correlated_with_root` so correlated control-ID evaluation can
  check both `@extension` and `@root` (including root-only identifiers such as
  IHE ITI-55).
- **`er7` 0.5**: `hl7-2`, `hl7-2-from-er7-into-json`,
  `hl7-2-from-er7-into-xml`, `hl7-2-from-json-into-er7`, and
  `hl7-2-from-xml-into-er7` require `er7 = "0.5.1"` (was `0.4.0`). `hl7-2`
  re-exports `er7` types, so its dependents move together. `er7` 0.5
  bounds the header name an `Error::MissingHeader` carries to 8 characters
  and fixes batch splitting of local segments such as `BTS-LOCAL`.
- **Dependencies**: `getrandom` 0.4.4, `r-efi` 7.2.0, `serde_json` 1.0.157;
  site `@sveltejs/kit` 3.5.2 and `vite` 8.4.2.
- **CI, test automation, website, and docs**: added a 40 GiB free-space guard
  to `.github/workflows/free-disk-space.sh`, consolidated CI rustdoc into one
  `cargo doc` call, sharded `.github/workflows/mutation.yml` across two matrix
  runners with artifact aggregation, pinned GitHub Actions to commit SHAs in
  `hl7-rust.github.io/.github/workflows/deploy.yml` with matching Dependabot
  tracking, and synced `spec/conformance/index.md`, `plan.md`, `BENCHMARKS.md`,
  `llms.json`, `hl7-rust-maintainer-skill/SKILL.md`, and website pages.

## 2026-12-05, fourteenth release

Thirteen more v2.5 segments are typed. Output and validation change for
messages that carry them.

| Crate | Version |
|---|---|
| `hl7` | 0.5.0 |
| `hl7-2` | 0.6.0 |
| `hl7-2-from-er7-into-json` | 0.8.0 |
| `hl7-2-from-er7-into-xml` | 0.10.0 |
| `hl7-2-mllp` | 0.5.0 |
| `serde-hl7` | 0.4.0 |
| `serde-hl7-v2` | 0.4.0 |

### Changed

- `hl7`, `hl7-2-mllp`, `serde-hl7`, `serde-hl7-v2`: require `hl7-2` 0.6.
  Their public APIs carry its types, so each takes a minor bump.
- `hl7-2`, `hl7-2-from-er7-into-json`, and so `hl7-2-from-er7-into-xml`: the
  v2.5 tables now define ACC, CTD, DB1, DRG, FT1, GT1, IN2, IN3, PDA, TQ1,
  TQ2, UB1, and UB2. **Output changes** for messages carrying them: keys and
  element names use data types (`CE.1`) instead of positions (`ACC.2.1`).
  Validation no longer warns that these segments are unknown, and checks their
  `SI`, `NM`, `DT`, `TM`, and `DTM` values, so strict mode can refuse a
  message it accepted before. The types come from a third-party dictionary
  and are not checked against HL7®'s schemas
  ([provenance](spec/schema-data-provenance/index.md)).

## 2026-12-05, thirteenth release

Fixes from the 2026-12-03 audit and the open items of the 2026-11-30 audit.
Some input that was accepted is now refused, and some output has changed.

| Crate | Version |
|---|---|
| `hl7` | 0.4.0 |
| `hl7-2` | 0.5.0 |
| `hl7-2-from-er7-into-json` | 0.7.0 |
| `hl7-2-from-er7-into-xml` | 0.9.0 |
| `hl7-2-from-json-into-er7` | 0.7.0 |
| `hl7-2-from-xml-into-er7` | 0.9.0 |
| `hl7-2-mllp` | 0.4.0 |
| `hl7-2-soap` | 0.3.0 |
| `hl7-2-xml-lite-helper` | 0.2.3 |
| `hl7-3-soap` | 0.3.0 |
| `serde-hl7` | 0.3.0 |
| `serde-hl7-v2` | 0.3.0 |

`hl7-2-derive`, `hl7-2-from-xsd-into-json-dictionary`, `hl7-3`,
`hl7-3-derive`, and `serde-hl7-v3` do not release.

### Changes

- `hl7-2`: `set_er7` refuses a delimiter at or above the level written; a
  refused write no longer grows the message; a vector can no longer clear
  `MSH-1` or `MSH-2`; `hl7-v2 --strict` also validates edits.
- `hl7-2` (breaking): `append_segment` returns `Result`; it, `insert_segment`,
  and `Builder::segment` refuse a name that is not three capitals or digits
  starting with a capital.
- `hl7-2-from-er7-into-json` (output change): a segment with no fields is
  `[]`, not `null`. `hl7-2-from-json-into-er7` reads `[]` back as that
  segment, so upgrade it first or together.
- `hl7-2-soap`, `hl7-3-soap` (wire change): `faultcode` is written
  `soapenv:…`; a 403 no longer lists the accepted assigning authorities.
- `hl7-3-soap`: new `response::success_with_root` and
  `message::control_id_root`.
- `hl7-2-from-xml-into-er7`: input holding more than one document is an error
  instead of converting only the first.
- `hl7-2-from-er7-into-xml`: literal `""` data stays distinct from the
  explicit null, and control bytes use the message's escape character.
- `hl7-2-xml-lite-helper`: new `parse_single`, which the XML reverse
  converter now requires.
- `hl7-2`: typed writes refuse non-finite floats (new defaulted
  `ToHl7Text::check_hl7_text`).
- `hl7-2`, `hl7-2-from-er7-into-json`: a required group is no longer matched
  empty.
- `hl7-2-mllp`: the lenient size limit no longer depends on how reads split.
- `hl7-2-soap`, `hl7-3-soap`: `evaluate` rejects an envelope with two `Body`
  elements.
- `serde-hl7-v2`: `Message` deserialization errors no longer quote message
  text.
- `hl7-2-from-er7-into-json`: new `convert_preserving_order`;
  `--require-order` now parses each message once.
- The lab sample and quickstart keep only lipid results under the lipid-panel
  order (not yet reviewed by a laboratory informatician).
- Six new fuzz targets, for nine fuzzed crates in all.
- CI: actions are pinned to commit hashes and installed tools to versions.

Also a cryptographic inventory
(`spec/post-quantum-cryptography/inventory.md`), a CI check that keeps it
current (`bin/check-crypto`), `cargo deny` bans, and deployment guidance on
TLS in the threat model.

## 2026-12-03, twelfth release

All seventeen crates release. This release also carries everything listed
under the eleventh release below, which was prepared but never published.

| Crate | Version |
|---|---|
| `hl7` | 0.3.0 |
| `hl7-2` | 0.4.0 |
| `hl7-2-derive` | 0.3.0 |
| `hl7-2-from-er7-into-json` | 0.6.0 |
| `hl7-2-from-er7-into-xml` | 0.8.0 |
| `hl7-2-from-json-into-er7` | 0.6.0 |
| `hl7-2-from-xml-into-er7` | 0.8.0 |
| `hl7-2-from-xsd-into-json-dictionary` | 0.2.2 |
| `hl7-2-mllp` | 0.3.0 |
| `hl7-2-soap` | 0.2.2 |
| `hl7-2-xml-lite-helper` | 0.2.2 |
| `hl7-3` | 0.3.0 |
| `hl7-3-derive` | 0.3.0 |
| `hl7-3-soap` | 0.2.2 |
| `serde-hl7` | 0.2.0 |
| `serde-hl7-v2` | 0.2.0 |
| `serde-hl7-v3` | 0.2.0 |

### Security

Upgrade is recommended for anything that handles input from another system.

- Redacted diagnostics could repeat message text from a malformed segment
  name.
- The JSON and XML to ER7 converters could let a value or name add fields
  or segments to their output.
- `hl7-2` writers, MLLP acknowledgements, and SOAP response evaluation now
  reject input that could inject delimiters or frame bytes, or be read as
  accepted when it is ambiguous.
- Allocation and recursion limits were added to the dictionary, XSD, XML,
  MLLP, and Serde readers.

### Changed (breaking)

- **`hl7-2`** reads and validates MSH-7 as a scalar `DTM` from v2.6.
  Strict parsing now rejects invalid message timestamps and legacy
  precision components in those releases. Through v2.5.1 MSH-7 remains
  a composite `TS`.

- **`hl7-2`** plain-text setters now preserve a value of exactly two
  quotation marks across an ER7 round trip. Use `set_null` or pass the
  bare null marker to `set_er7` to request an explicit null.

- **`hl7-2`** acknowledgements now use the received message's dictionary
  to resolve the reply's structure ID and validate its segments. Callers
  using a vendor schema can add any segments it requires before `build_valid()`.

- **`hl7-2`** strict validation now enforces the order and repetition
  rules for Z-segments named in a vendor's message structure. Additional
  Z-segments outside that structure still produce only a warning when
  the rest of the message fits.

- **`hl7-2`** now directs `Builder::set` and `Builder::set_er7` to the
  just-appended segment when its name matches an unindexed path. When
  building repeated observations, use `OBX[1]-5` to edit the first one
  explicitly. Whole-message `encode` ends the segment selection.

- **`hl7-2-from-json-into-er7` and `hl7-2-from-xml-into-er7`** now return
  `BadMshHeader` if the opening header declares a field separator other
  than one character, or its encoding text contains a field separator,
  carriage return, or line feed. These declarations could shift later
  values into a different field or segment when the output was read back.

- **`hl7-2`** now removes stale values when writing a shorter or empty
  `Vec<T>` to an existing message. Component and subcomponent mappings
  preserve sibling data in every repetition. Vector mappings must leave
  the repetition index open (for example, `PID-3` or `PID-3.1`).

- **`hl7-2`** now checks the whole release number in MSH-12.1 before
  selecting a dictionary. Declarations such as `2.5beta`, `2.5.`, and
  `2.5.1.0` return `Error::BadVersion`, including with a version override.
  Numeric releases such as `2.5.2` still use the nearest older dictionary.

- **`hl7-2`** now provides `FromHl7Value` for types that implement
  `FromHl7Text`, and `ToHl7Value` for types that implement `ToHl7Text`.
  Derived structs can use these types in required, optional, and repeating
  fields. If your type implements both traits for the same direction, keep
  the text implementation for scalar conversion or the value implementation
  for custom message access.

- **`hl7-2`, `hl7-2-from-er7-into-json`, `hl7-2-from-er7-into-xml`,
  `hl7-2-from-json-into-er7`, `hl7-2-from-xml-into-er7`**: the `er7`
  requirement moves from 0.2.2 to 0.4.0. Each crate re-exports `er7` or
  exposes its types, so each takes a minor bump, as does any crate that
  re-exports one of them. From `er7` 0.4.0, text that is exactly two
  quotation marks is escaped as `\X2222\` rather than written as an explicit
  null, and an MSH-2 with more than five encoding characters is rejected.

- **`hl7-2-derive`** rejects a malformed `#[hl7("...")]` path at compile
  time, and **`serde-hl7-v3`** takes `hl7-3` 0.3.0.

- **`hl7-3`**: `FromElement::from_element` now returns
  `Result<Self, Error>`, and `FromElementValue::from_attribute` /
  `from_child_text` take the field name and return `Result<Self, Error>`.
  A number that is unparseable or out of range, and a boolean that is not
  `true`/`false`/`1`/`0`, are the new `Error::InvalidValue`; they used to read
  as `0` / `false`. An absent value still reads as the type's default.
  `bool` now also accepts `1`/`0`. `#[derive(FromElement)]` (`hl7-3-derive`)
  generates the fallible form.

### Changed

- **`hl7-2`** now initializes delimiter fields when inserting or appending
  an MSH, FHS, or BHS segment, including through `Builder::segment`.

- **`hl7-2`** acknowledgements now copy MSH-11 in full, preserving the
  incoming processing mode (MSH-11.2) alongside the processing ID.

- **`hl7-2`** now replaces the entire MSH-9 field when
  `Builder::message_type` changes a message type. This clears stale
  repetitions and components, including a previous structure ID on v2.3
  and earlier messages.

- **`hl7-2-from-json-into-er7` and `hl7-2-from-xml-into-er7`** preserve
  unnumbered values after out-of-order fields, components, and subcomponents.
  Each such value follows the highest sibling position seen so far.

- **`hl7-2-mllp`**: the optional `jiff` dependency (feature `clock`) moves from
  0.2 to 1.0; `now()` uses the renamed `jiff::ZonedDateTime`. No `jiff` type is
  in the public API and output is unchanged, so this is a patch-level change.

### Fixed

- **`hl7-2-from-xsd-into-json-dictionary`** preserves component numbers
  when a schema skips or reorders them. Regenerate dictionaries from
  affected schemas to place each component type at its declared position.

- **`hl7-2-from-er7-into-xml`** keeps subcomponent separators as text
  inside schema-declared primitives. For example, `--schema-shape` writes
  `A&B` as `<CX.1>A&amp;B</CX.1>` for an identifier's text component.

- **`hl7-2-from-er7-into-xml`** preserves carriage returns in field text
  when the generated XML is read by a parser. Previously both CR and CRLF
  were read back as a single LF.

- The typed JSON converters preserve a pair of literal quotation marks
  through an ER7 round trip, including in repetitions and composite fields.
  Previously the converters could turn that text into an explicit null.

- **`hl7-2-from-er7-into-json`** now detects segment reordering in grouped
  messages, including ADT_A01 roles on either side of PV1. The library and
  `--require-order` also check local segment names using their emitted JSON keys.

## 2026-11-25, eleventh release

**Prepared but not published.** These changes ship in the twelfth release.

Eleven crates release. `hl7-2` takes a minor bump to 0.4.0 because it carries
the breaking changes listed below. Every crate that raises its `hl7-2`
requirement to 0.4.0 *and* exposes an `hl7_2` type in its public API
(`hl7-2-mllp`'s re-export and `v2::Message` returns,
`hl7-2-from-er7-into-xml`'s `&hl7_2::Dictionary` parameter,
`serde-hl7-v2`'s public wrapper fields, `hl7`'s `v2` re-export) takes a
minor bump too: a downstream crate still on `hl7-2` 0.3 would otherwise stop
compiling on a `cargo update`, because its `hl7_2::Message` is no longer the
type these crates take and return. `serde-hl7` re-exports `serde-hl7-v2` and
follows it to a minor bump. `hl7-2-from-xsd-into-json-dictionary` exposes no
`hl7_2` type and stays a patch. The remaining additive work ships as patch
bumps.

| Crate | Version |
|---|---|
| `hl7-2` | 0.4.0 |
| `serde-hl7-v2` | 0.2.0 |
| `serde-hl7-v3` | 0.1.2 |
| `serde-hl7` | 0.2.0 |
| `hl7-2-soap` | 0.2.2 |
| `hl7-3-soap` | 0.2.2 |
| `hl7-2-from-er7-into-json` | 0.5.3 |
| `hl7` | 0.3.0 |
| `hl7-2-mllp` | 0.3.0 |
| `hl7-2-from-er7-into-xml` | 0.8.0 |
| `hl7-2-from-xsd-into-json-dictionary` | 0.2.2 |

`hl7-3` and its breaking `FromElement` change are not part of this release.

### Changed

- **`hl7-2` (breaking)**: `Builder::new`, `Builder::with_dictionary`,
  `builder::acknowledge` and `Version::dictionary` now return `Result` instead
  of panicking if the builder's own header, a bundled dictionary file, or a
  message's MSH header were ever unusable. A caller adds `?`:
  `Builder::new(Version::V2_5)?`, `acknowledge(&message, "AA", id, ts)?.build()?`,
  `Version::V2_5.dictionary()?`. These failures cannot happen with the shipped
  files (tests load every one), but a library for clinical traffic reports
  them rather than aborting the caller (`spec/rust-checked-arithmetic` RCA-P-1).
- **`hl7-2-from-er7-into-xml` (breaking)**: `Hl7Error` gains a `Dictionary`
  variant for the bundled-dictionary failure above.
- **Workspace**: every crate now inherits the checked-arithmetic Clippy lint set
  in the root `Cargo.toml` (`[workspace.lints]`, RCA-ENF-1). Byte-offset
  arithmetic in the XML and JSON readers was replaced by reading from the
  unread remainder of the text; behaviour is unchanged.

- **License**: the license option `CC-BY-NC-SA-4.0` is replaced by
  `CC-BY-SA-4.0` in every crate, the workspace `LICENSE.md`, and
  `LICENSES/` (now `LICENSES/cc-by-sa-4.0/`). The other six licenses are
  unchanged.

### Fixed

- **`hl7-2`**: validation is stricter, so a message that passed `--strict`
  before can now fail it.
  - OBX-5 is checked when OBX-2 names `SI`, `NM`, `DT`, `TM` or `DTM`; an `NM`
    result holding `NOT_NUMERIC` used to pass.
  - `DT`, `TM` and `DTM` values are checked for calendar and clock validity
    (`20250230`, month 13, hour 24, and a fraction without seconds such as
    `2025.1` are errors).
- **`hl7-2`**: `Builder::message_type`, and so `builder::acknowledge` and
  `hl7-2-mllp`'s ACKs, no longer write MSH-9.3 for 2.1, 2.2, and 2.3, whose
  MSH-9 has no structure component; those replies used to fail the crate's
  own validation.
- **`serde-hl7-v2`**: `RedactedDiagnostic`'s `Debug` no longer prints the
  wrapped finding's detail and segment name; it writes the redacted fields, and
  a new `Display` writes `hl7_2::Diagnostic::redacted`.
- **`hl7-2-soap`, `hl7-3-soap`**: `evidence()` and `evaluate_correlated()`
  read the code and the control ID from one acknowledgement inside the SOAP
  `Body`; a split, header-only, or duplicated acknowledgement is no evidence.
  `evaluate_correlated()`'s rejection reasons are fixed strings and no longer
  quote the peer's fault or status text.
- **`serde-hl7-v2`, `serde-hl7-v3`**: every struct wrapper now deserializes
  from a non-self-describing format (`bincode`, `postcard`) as well as from
  JSON; before, such a format serialized successfully and failed to read back
  (`serde-hl7-v2` rule S17; `serde-hl7-v3` rule S14).
- **`hl7-2-from-xsd-into-json-dictionary`**: a segment field reference whose
  number is above 10,000 (`PID.99999999999`) is skipped like one with no
  number, instead of sizing the field list from it (spec §3.3).
- **`hl7-2`**: `Cardinality::UNSTATED`, the named fallback for a field the
  dictionary says nothing about (equal to `Cardinality::default()`).
- **`hl7-2`**: a dictionary's sparse position override must be a number from
  1 to 10,000 (`dictionary::MAX_POSITION`); a larger one is a
  `dictionary::Error`, where it used to size the field table from the number
  (spec §3.2).
- **`hl7-2-mllp`**: `IoTransport::receive` returns an `io::Error` instead of
  panicking when the stream's `Read` reports more bytes than the buffer it
  was given.

### Added

- **`serde-hl7-v2`**: `RedactedDiagnostic`, a serialize-only log-safe view of a
  finding (`severity`, `kind`, masked `path`, no `detail`; rule S16). It needs
  the new `hl7_2::Diagnostic::redacted_path`, so its `hl7-2` requirement is
  now 0.4.0.
- **`hl7-2`**: `hl7-v2 --redact` (`-R`) keeps message text out of `--check`
  output, `--strict` failures and other parse errors.
- **`hl7-2-soap`, `hl7-3-soap`**: `response::evaluate_correlated()`, `evidence()`,
  `AckCode` and `Evidence`. A sender can require a positive acknowledgement
  that names the control ID it sent, and tell `CA` from `AA`; `evaluate` is
  unchanged and still believes a bare 2xx.
- **`hl7-2-from-er7-into-json`**: `preserves_segment_order()` and the CLI's
  `--require-order` report, or refuse, a conversion whose JSON cannot keep
  segments in their original order (flat output, or a message with a local
  segment, where an `NTE` can move to the wrong `OBX`).
- **`hl7-2`**: `Diagnostic::redacted()` and `Kind::as_str()`, a log-safe form
  of a diagnostic that never contains text from the message
  (`spec/phi/index.md`).

### Changed (breaking)

Input that is supplied but malformed is now rejected instead of replaced by a
default or clamped (`spec/rust-checked-arithmetic`, RCA-IN-2, RCA-IN-3).

- **`hl7-2`**: `Message::insert_segment` returns `Result<&mut Segment, Error>`
  and fails with `Error::UnwritablePath` for index `0` or past the end of the
  segment list; it used to clamp to the end.
- **`hl7-2`**: a message whose MSH-12 is absent, empty, unreadable, or older
  than 2.1 is now rejected by `parse` / `parse_with_options` instead of being
  read as v2.5. New `Error::MissingVersion` and `Error::BadVersion(String)`
  (the `Error` enum is not `#[non_exhaustive]`, so exhaustive matches must
  add them). MSH-12 is required even when `Options::version` is set:
  the option only overrides which release a present, readable MSH-12 is read
  as, and never lets a message without one parse. Callers that relied on the
  v2.5 default must add MSH-12 to the message.

## 2026-11-19, tenth release

Two additive patch releases complete generic-tree round trips without changing
an existing wire shape or parser behavior.

### Added

- **`hl7-2` 0.3.3**: `Node::new` constructs an explicitly detached generic
  tree snapshot from its six public parts. The constructor preserves those
  parts verbatim and does not invent a dictionary or message attachment.
- **`serde-hl7-v2` 0.1.2**: `Node` now deserializes its documented six-key
  shape recursively. Default mode ignores unknown keys, while `Strict<Node>`
  rejects them at every depth; both require every documented field and reject
  duplicates.

### Released

`hl7-2` 0.3.3 · `serde-hl7-v2` 0.1.2

## 2026-11-15, ninth release

Maintenance release. `hl7-2` (0.3.2), `hl7-2-from-er7-into-json` (0.5.2),
`hl7-2-from-er7-into-xml` (0.7.2), `hl7-2-from-json-into-er7` (0.5.2) and
`hl7-2-from-xml-into-er7` (0.7.2) now require `er7` 0.2.2. Dependencies
refreshed; site toolchain bumped (TypeScript held at 6). No API changes.

## 2026-10-16, eighth release

Maintenance release; every crate takes a patch bump. `hl7-2-from-json-into-er7`
and `hl7-2-from-xml-into-er7` now require `er7` 0.2 (was 0.1). Dependencies
refreshed with `cargo update`, CI actions and the site toolchain bumped
(Dependabot #11-#21). No API changes.

## 2026-09-10, seventh release

Three new crates, each at its first version. Nothing already published
changes: `hl7-2` 0.3.0 and `hl7-3` 0.2.0 are the versions the new crates
depend on, and no other crate's manifest was touched.

### Added

- **`serde-hl7-v2`**: Serde support for `hl7-2`. A same-named wrapper per
  public type — `Message` (serialized as `{"version", "er7"}`: the release
  it was read as plus its ER7 text, re-parsed through `hl7-2` on the way
  back so the dictionary is resolved, never shipped), `Node` (the
  dictionary-named tree, six keys per node, `Serialize` only),
  `Diagnostic`, `Version`, `NodeKind`, `Severity`, `DiagnosticKind` —
  plus `Strict<T>` for fixture typos and `Message::seed(&options)` for
  schema mode. Two runtime dependencies, `serde` and `hl7-2`; every impl
  hand-written; `spec/` with fifteen S-numbered rules checked by
  `cargo test` against its own coverage table.
- **`serde-hl7-v3`**: Serde support for `hl7-3`. Wrappers for `Message`,
  `ControlAct`, `Element`, `Ii`, `Cd`, `Ivl`, `Pq`, `Ed`, `NullFlavor`, and
  the six RIM classes; keys are the lowerCamelCase field names, which are
  HL7® v3's own XML names wherever a field has one; `Strict<T>` nests to
  any depth. The fourteen object types are written by one `macro_rules!`
  so their shapes and strictness cannot drift. Two runtime dependencies,
  `serde` and `hl7-3`.
- **`serde-hl7`**: the umbrella. `serde_hl7::v2` and `serde_hl7::v3`, each
  behind a feature of the same name, both on by default — the shape of
  the `hl7` crate, one layer up.
- **Why these exist** — evaluated first, then built at the maintainer's
  direction: [`serde-hl7/plan.md`](serde-hl7/plan.md). The workspace's
  "no serialization framework" property (`spec/phi/index.md`) is
  unchanged for the fourteen existing crates; these three are the opt-in
  bridge, the same pattern `serde-er7` uses over `er7`.

### Released

`serde-hl7` 0.1.0 · `serde-hl7-v2` 0.1.0 · `serde-hl7-v3` 0.1.0

## 2026-09-09, sixth release

Two **patch** bumps of the `hl7` umbrella crate alone, three minutes
apart, carrying no code change. Recorded here after the fact, on
2026-09-10, when the accuracy sweep that followed the seventh release
found them on crates.io with no changelog entry and no tag: the runbook
in [`spec/release-process/index.md`](spec/release-process/index.md)
requires both; this entry closes the first half of that gap, and the
tags `hl7-v0.2.1` (on `8c622b2`) and `hl7-v0.2.2` (on `dc80f52`), cut
2026-09-13 after verifying each published package's `Cargo.toml`,
`src/lib.rs`, and `README.md` byte-identical to that commit's, close the
second.

### Changed

- **`hl7`'s crates.io description wording**, from "HL7® implementation
  using Rust" to "HL7® message tooling implementation using Rust", so
  the umbrella's listing reads as tooling for HL7 messages rather than as
  an implementation of HL7 itself — commit `dc80f52`, "Improve name
  distinction", which also aligned `hl7/README.md` and the root
  `README.md` title.

### Released

`hl7` 0.2.1 · `hl7` 0.2.2

## 2026-08-29, fifth release

Every crate takes a **minor** bump, not a patch — the MSRV change below is,
by this document's own rule two paragraphs up, always a breaking change.

### Changed

- **MSRV raised from N-3 to N-2**: current stable is 1.98.0, so the floor
  moves from 1.95 to 1.96 —
  [`spec/rust-msrv-n-minus-2/index.md`](spec/rust-msrv-n-minus-2/index.md).
  The mechanism changed with the number: `rust-version` now lives once, in
  the root `Cargo.toml`'s `[workspace.package]`, and every member inherits
  it as `rust-version.workspace = true` instead of declaring its own
  literal value. Verified rather than assumed: `cargo metadata` confirms
  all fourteen crates resolve to `1.96`, `cargo package` confirms the
  published manifest carries a literal `rust-version = "1.96"` (not the
  workspace reference, which would be meaningless outside this repository),
  and `cargo +1.96 check --workspace --all-targets` is clean with no code
  changes needed.

### Fixed

- **A `BrokenPipe` race in `hl7-2`'s own test suite**, which ships inside
  the published package. The integration test helper wrote a message to
  the CLI's stdin and unwrapped the result; the specific test that hit it
  passes deliberately bad usage, which makes the CLI exit before reading
  stdin at all, so the write raced the child closing its end of the pipe.
  Whether it failed was decided by process scheduling, not by anything the
  test controlled — which is why it passed locally every time and only
  once, in CI. The fix stops treating that write's failure as fatal: a
  `BrokenPipe` there means the child didn't want the input, which is the
  exact scenario under test, not an infrastructure failure.

### Released

`hl7` 0.2.0 · `hl7-2` 0.3.0 · `hl7-3` 0.2.0 · `hl7-2-derive` 0.2.0 ·
`hl7-3-derive` 0.2.0 · `hl7-2-mllp` 0.2.0 · `hl7-2-soap` 0.2.0 ·
`hl7-3-soap` 0.2.0 · `hl7-2-xml-lite-helper` 0.2.0 ·
`hl7-2-from-er7-into-xml` 0.7.0 · `hl7-2-from-xml-into-er7` 0.7.0 ·
`hl7-2-from-er7-into-json` 0.5.0 · `hl7-2-from-json-into-er7` 0.5.0 ·
`hl7-2-from-xsd-into-json-dictionary` 0.2.0

## 2026-08-26, fourth release

Metadata only — no crate behavior changed. Released for the same reason
the first release was: a `Cargo.toml` `description` reaches crates.io
only through a release.

### Changed

- **Every crate's description carries the trademark notice.** crates.io
  renders the description string as-is, so each one now has three parts
  in order, the format the family's facade crates use: the description
  proper with ® on the first use of a word mark, the verbatim
  disclaimer, and "This project is an independent work."
  `bin/check-trademarks` now enforces all three on every publishable
  manifest — the `Cargo.toml` surface its scope note had recorded as
  deferred — and was plant-tested: removing any of the three parts
  fails CI.
- **Git tags, from this release forward.** Every published version now
  gets an annotated `<crate>-v<version>` tag at the release commit, the
  family convention from the `fhir-rust` sibling. Earlier releases
  remain untagged; signing tags and commits is still open.

### Released

`hl7` 0.1.5 · `hl7-2` 0.2.7 · `hl7-3` 0.1.7 · `hl7-2-derive` 0.1.7 ·
`hl7-3-derive` 0.1.5 · `hl7-2-mllp` 0.1.7 · `hl7-2-soap` 0.1.5 ·
`hl7-3-soap` 0.1.5 · `hl7-2-xml-lite-helper` 0.1.5 ·
`hl7-2-from-er7-into-xml` 0.6.4 · `hl7-2-from-xml-into-er7` 0.6.4 ·
`hl7-2-from-er7-into-json` 0.4.6 · `hl7-2-from-json-into-er7` 0.4.6 ·
`hl7-2-from-xsd-into-json-dictionary` 0.1.5

## 2026-08-26, third release

The first release with a code change behind it rather than documentation
alone, and the first with CI standing behind the claim that it builds.

### Added

- **`#![forbid(unsafe_code)]` on every crate root** — fourteen libraries and
  six binaries, the binaries being separate crates that need their own
  attribute. `unsafe` was already absent; this makes its absence a property
  the compiler enforces rather than one a reviewer has to take on trust.
  `forbid` cannot be lifted by an `allow` further down, verified by negative
  test: adding one fails with E0453.
- **CI at the repository root**, running the gates that were previously run
  only on a laptop. The three documents that declared "No CI" were corrected
  in the same change.
- **A trademark checker** (`bin/check-trademarks`) enforcing the three
  fair-use rules across the workspace, so compliance is a check rather than
  a habit.
- **The trademark disclaimer in every crate's rustdoc**, which is what
  docs.rs renders — previously it reached README readers but not API readers.
- `GOVERNANCE.md` and `SECURITY.md`, with the files that previously declared
  both absent — `MAINTAINERS.md`, `RFC.md`, `AI_STATEMENT.md` — updated in
  the same change. GitHub private vulnerability reporting enabled, since
  `SECURITY.md` names it as the preferred channel.
- `CODE_OF_CONDUCT.md`, with `CONTRIBUTING.md`'s Conduct section pointing at
  it.
- Root `PHI.md`, fronting `spec/phi/index.md` for a privacy-officer reader.
- `RFC.md`: twelve open questions with the evidence that would settle each.
- `spec/professionalization/`, the rules this repository holds itself to.
- `CONTRIBUTING.md` widened past code — reporting what a real feed contains,
  ways to help that need no Rust, and sponsorship, with what it does not buy.
- `plan.md`, `tasks.md`, and `.github/FUNDING.yml`.

### Fixed

- One overbroad claim in a spec, corrected rather than left standing.
- Removed a stray `__pycache__/tm.cpython-311.pyc` committed by accident,
  and added `__pycache__/` and `*.pyc` to `.gitignore`.

### Released

`hl7` 0.1.4 · `hl7-2` 0.2.6 · `hl7-3` 0.1.6 · `hl7-2-derive` 0.1.6 ·
`hl7-3-derive` 0.1.4 · `hl7-2-mllp` 0.1.6 · `hl7-2-soap` 0.1.4 ·
`hl7-3-soap` 0.1.4 · `hl7-2-xml-lite-helper` 0.1.4 ·
`hl7-2-from-er7-into-xml` 0.6.3 · `hl7-2-from-xml-into-er7` 0.6.3 ·
`hl7-2-from-er7-into-json` 0.4.5 · `hl7-2-from-json-into-er7` 0.4.5 ·
`hl7-2-from-xsd-into-json-dictionary` 0.1.4

## 2026-08-26, second release

### Changed

- **HL7®'s fair use rules for its word marks are now implemented**, and the
  notice shipped in the first release did not meet them. The disclaimer
  wording is prescribed by HL7 and cannot be paraphrased; the verbatim text
  now appears at the top of every README and in `LICENSE.md`, at the end of
  every other document that uses the marks, and in the website footer, which
  puts it on all 51 rendered pages. The ® follows the first use of each word
  mark on every page, and the Fast Healthcare Interoperability Resources are
  referred to as the "HL7® FHIR® standard" in places of prominence. The
  rules and what was done about each are in
  [`spec/hl7-trademarks-fair-use/index.md`](spec/hl7-trademarks-fair-use/index.md).

### Fixed

- Four broken relative links in specs, all pre-dating this work:
  `hl7-2-from-er7-into-json` and `hl7-2-from-er7-into-xml` linked `src/*.rs`
  from inside `spec/` without `../`, and the MSRV spec linked a
  `spec/README.md` that does not exist.

### Released

`hl7` 0.1.3 · `hl7-2` 0.2.5 · `hl7-3` 0.1.5 · `hl7-2-derive` 0.1.5 ·
`hl7-3-derive` 0.1.3 · `hl7-2-mllp` 0.1.5 · `hl7-2-soap` 0.1.3 ·
`hl7-3-soap` 0.1.3 · `hl7-2-xml-lite-helper` 0.1.3 ·
`hl7-2-from-er7-into-xml` 0.6.2 · `hl7-2-from-xml-into-er7` 0.6.2 ·
`hl7-2-from-er7-into-json` 0.4.4 · `hl7-2-from-json-into-er7` 0.4.4 ·
`hl7-2-from-xsd-into-json-dictionary` 0.1.3

## 2026-08-26, first release

Documentation and policy only — no crate behavior changed. Released
anyway, and only for one reason: the trademark notice belongs on the
crates.io page of every crate, and a README reaches crates.io only through
a release. Every crate took a patch bump; no dependency requirement needed
editing, because each is a caret range a patch satisfies.

### Added

- **A conformance statement**
  ([`spec/conformance/index.md`](spec/conformance/index.md)): what
  "supports HL7® v2 releases 2.1 through 2.9" means, with the 24 segments,
  42 composite data types, and 4 message structures listed by name, what
  happens to input outside that set, and the out-of-scope list.
- **A PHI statement** ([`spec/phi/index.md`](spec/phi/index.md)): what
  these crates do with patient data, what they never do, and where a value
  can escape — `Error::BadValue` carries the offending text verbatim, and a
  `ValueFormat` diagnostic formats the value into its detail string.
- **Benchmarks for `hl7-2` itself** (`hl7-2/benches/parse.rs`): five
  Criterion groups covering parse, path read, tree, validate, and render.
  Previously only the conversion crates had benchmarks. Method and measured
  figures in [`spec/benchmark/index.md`](spec/benchmark/index.md) and
  [`BENCHMARKS.md`](BENCHMARKS.md).
- **`CONTRIBUTING.md`**, leading with redaction and never pasting patient
  data.
- **[`COMPARISONS.md`](COMPARISONS.md)**: interface engines, HAPI, the
  other Rust crates, and hand-rolled pipe splitting — including four cases
  where you should choose something else.
- **[`INSTALL.md`](INSTALL.md)**, **[`NEWS.md`](NEWS.md)**,
  **[`MAINTAINERS.md`](MAINTAINERS.md)**,
  **[`AI_STATEMENT.md`](AI_STATEMENT.md)**, **`CITATION.cff`** (with ORCID),
  **`CODEOWNERS`**, and this file.
- **Website**: `/docs/conformance/`, `/docs/comparison/`,
  `/docs/benchmarks/`, `/docs/patient-data/`, and a `/news/` section.
- **`help/outreach/index.md`**: research on reaching HL7 and Rust
  professionals, including the trademark question that gates promotional
  use of the name.

### Changed

- `LICENSE.md` now leads with the `SPDX-License-Identifier` expression, and
  states what the license does not cover: the HL7 standards themselves, and
  the "HL7" trademark.
- `hl7-2` gained a `[dev-dependencies]` entry for Criterion. Development
  only; it is never linked into the library or the binary, so the runtime
  dependency surface is unchanged.
- **Every README carries the HL7 trademark notice** directly under its
  title, which is what crates.io renders. `LICENSE.md` and `NEWS.md` carry
  the same wording.

### Released

`hl7` 0.1.2 · `hl7-2` 0.2.4 · `hl7-3` 0.1.4 · `hl7-2-derive` 0.1.4 ·
`hl7-3-derive` 0.1.2 · `hl7-2-mllp` 0.1.4 · `hl7-2-soap` 0.1.2 ·
`hl7-3-soap` 0.1.2 · `hl7-2-xml-lite-helper` 0.1.2 ·
`hl7-2-from-er7-into-xml` 0.6.1 · `hl7-2-from-xml-into-er7` 0.6.1 ·
`hl7-2-from-er7-into-json` 0.4.3 · `hl7-2-from-json-into-er7` 0.4.3 ·
`hl7-2-from-xsd-into-json-dictionary` 0.1.2

## 2026-08-21

### Added

- `#[hl7(crate = ...)]` on the derive macros, so `#[derive(FromHl7)]` and
  `#[derive(FromElement)]` work when `hl7-2` or `hl7-3` has been renamed in
  the consuming crate's `Cargo.toml`, or is reached through the `hl7`
  umbrella crate.

### Changed

- The MSRV policy — current stable minus three releases — is pinned as
  `rust-version` in every member's `Cargo.toml`. Crates with no other
  change were released solely to carry the pin, so that `cargo` reports a
  clear "requires rustc 1.x" rather than an error from the middle of a
  build.

### Documentation

- Stated that `get` cannot distinguish the explicit null from an empty
  field, and which calls can.

### Released

`hl7` 0.1.1 · `hl7-2` 0.2.3 · `hl7-3` 0.1.3 · `hl7-2-derive` 0.1.3 ·
`hl7-3-derive` 0.1.1 · `hl7-2-mllp` 0.1.3 · `hl7-2-soap` 0.1.1 ·
`hl7-3-soap` 0.1.1 · `hl7-2-from-xsd-into-json-dictionary` 0.1.1

## 2026-08-20

### Fixed

- **Silent data corruption in the v2.xml and JSON conversion pairs.** The
  forward and reverse crates disagreed about naming, so a round trip could
  return a message that was not the one that went in — without an error.
  This is the most serious defect the project has had, and the round trip
  is now a test rather than an assumption.
- The command line reports a second input file instead of silently reading
  standard input and ignoring it.

### Added

- Fuzz targets, and Criterion benchmarks for the conversion crates.
- The N-3 MSRV policy, written down.

### Released

`hl7-2` 0.2.2 · `hl7-2-from-er7-into-xml` 0.6.0 ·
`hl7-2-from-xml-into-er7` 0.6.0 · `hl7-2-from-er7-into-json` 0.4.2 ·
`hl7-2-from-json-into-er7` 0.4.2 · `hl7-2-xml-lite-helper` 0.1.1

The two v2.xml conversion crates took a minor bump rather than a patch
because the naming fix changed output.

## 2026-08-19

The first release of the workspace as a workspace.

### Added

- **`hl7-3`**: the HL7 v3 foundation — six RIM backbone classes, the `II`,
  `CD`, `IVL`, `PQ`, and `ED` data types, `NullFlavor`, and the three-level
  message envelope. A foundation, not a full implementation, and its own
  §1 says so.
- **`hl7-3-derive`**: `#[derive(FromElement)]` for `hl7-3`'s struct mode.
- **`hl7-3-soap`**: HL7 v3 over SOAP, sibling of `hl7-2-soap` — v3's own
  historically dominant transport.
- **`hl7-2-soap`**, **`hl7-2-xml-lite-helper`**, and
  **`hl7-2-from-xsd-into-json-dictionary`**, born in this workspace with no
  prior repository.

### Changed

- **Every `hl7-v2*` crate was renamed to `hl7-2*`.** `hl7-v2` itself
  because that name already belonged to an unrelated crate on crates.io,
  and the rest for consistency with it. The archived repositories those
  directories came from still carry their original `hl7-v2*` names.
- `clippy::pedantic` harmonized across the workspace.
- Documentation audited and corrected across every crate.

### Infrastructure

- The workspace was assembled from what were previously separate
  repositories, merged with `git subtree` so each crate's commit history is
  still walkable under its own directory. One `Cargo.lock` at the root
  covers all members.

### Released

`hl7` 0.1.0 · `hl7-2` 0.2.0, 0.2.1 · `hl7-3` 0.1.0, 0.1.1, 0.1.2 ·
`hl7-2-derive` 0.1.2 · `hl7-3-derive` 0.1.0 · `hl7-2-mllp` 0.1.1, 0.1.2 ·
`hl7-2-soap` 0.1.0 · `hl7-3-soap` 0.1.0 ·
`hl7-2-from-er7-into-xml` 0.5.0 · `hl7-2-from-xml-into-er7` 0.5.0 ·
`hl7-2-from-er7-into-json` 0.4.1 · `hl7-2-from-json-into-er7` 0.4.1 ·
`hl7-2-xml-lite-helper` 0.1.0 ·
`hl7-2-from-xsd-into-json-dictionary` 0.1.0

## Before the workspace

Each crate directory was its own repository, and its history is still
reachable: `git log <crate>/` reaches back before this workspace existed.
`hl7-3`, `hl7-3-derive`, and `hl7-3-soap` are the exceptions — they were
born here.

Two pieces of history worth knowing when reading old versions on crates.io:

- **The `hl7` crate name was claimed in 2019** by an unrelated "An HL7 2.x
  parser" at 0.0.1 and 0.0.2. This project's first release under that name
  is 0.1.0, on 2026-08-19. A crates.io page showing a 2019 creation date
  beside a 0.1.x version is that history, not neglect.
- **`er7` is a separate project**, in its own repository and its own
  organization: <https://github.com/er7-rust/er7-rust>. Encoding-level
  changes are recorded there, not here.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
