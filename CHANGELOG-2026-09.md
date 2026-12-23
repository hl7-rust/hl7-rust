# Changelog, September 2026

The sixth and seventh releases, moved verbatim out of
[`CHANGELOG.md`](CHANGELOG.md) on 2026-12-23 to keep it inside its size
budget ([`spec/docs-budget-and-links/`](spec/docs-budget-and-links/index.md)).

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

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
