# Changelog, October and November 2026

The eighth to eleventh releases of the HL7® crates, moved verbatim out of
[`CHANGELOG.md`](CHANGELOG.md) on 2026-12-23 to keep it inside its size
budget ([`spec/docs-budget-and-links/`](spec/docs-budget-and-links/index.md)).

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

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
