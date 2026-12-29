# AGENTS.md

## Specification Driven Development

**The `spec/` directory is the source of truth.** 
- Before doing anything read all files inside the `spec/` directory using your file-reading tools.
- Treat all files inside `spec/` as strict requirements. Where any file disagrees with the spec, the spec wins: fix the file, or change the spec on purpose and bring the other files into line in the same commit. 
- Do not improvise structure, style, or citation practice.

## What this is

A thin wrapper crate: `src/lib.rs` holds only re-exports and their docs. It
exists so a caller can `cargo add hl7` and pick everything else by feature,
with one module per HL7® standard or layer. `v2` and `v3` are on by
default; `full` turns on everything except `mllp-noncompliance`.

Today that's `hl7::v2` and `hl7::v3`. Room is left for `hl7::fhir` as that
standard gets implemented, its own crate, re-exported here the same way.
The `serde` feature re-exports the sibling `serde-hl7` umbrella.

## Layout

```
src/lib.rs      The whole crate: feature-gated `pub use` lines and docs.
tests/main.rs   Compile checks that each feature re-exports its crate.
```

There is no `spec/index.md` here — this crate is too thin to need one.
`hl7-core`'s spec covers `hl7::v2`, and `hl7-core`'s covers `hl7::v3`; this
crate only re-exports them.

## Working conventions

- A breaking change to a converter's public errors also breaks the
  `convert` re-export. Update the umbrella minor version and wiring tests.

- **This crate carries no logic of its own.** Parsing, validation,
  dictionaries, all of it lives in `hl7-core` (and, in time, the other
  per-standard crates). If a change here does anything beyond adding or
  wiring up a `pub use`, it almost certainly belongs in the crate being
  re-exported instead.
- Each feature only turns on a dependency (or its feature). Every new
  library crate in the workspace gets a feature here and joins `full`.
  `cli` re-exports `hl7-cli`'s library. Its minimum version must include
  the library target (0.6.3 or later).
- Behavior gets tested where it lives; `tests/main.rs` only checks wiring.
- Adding a new standard (`hl7::fhir`, ...) means adding a new sibling
  crate with its own dictionary, tests, and spec, then one `pub use` line
  here. It does not mean growing this crate's own logic.
- Every public item must have a doc comment; `src/lib.rs` carries
  `#![warn(missing_docs)]` to enforce it.
- Before finishing a change, run:
  ```sh
  cargo test -p hl7 --all-features
  cargo clippy -p hl7 --all-targets --all-features -- -D warnings
  cargo fmt --check
  ```

## Non-goals (don't "fix" these without discussion)

- Implementing HL7 behavior directly in this crate. That's `hl7-core`'s job
  (and future standard-specific crates' job), never this one's.
- Flattening the `v2` module away, or otherwise hiding which standard a
  type belongs to. The per-standard namespace is the point.
- Turning `serde`, or anything beyond `v2` and `v3`, on by default.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
