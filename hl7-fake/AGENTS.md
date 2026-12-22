# AGENTS.md

## Specification Driven Development

**The `spec/` directory is the source of truth.** 
- Before doing anything read all files inside the `spec/` directory using your file-reading tools.
- Treat all files inside `spec/` as strict requirements. Where any file disagrees with the spec, the spec wins: fix the file, or change the spec on purpose and bring the other files into line in the same commit. 
- Do not improvise structure, style, or citation practice.

## What this is

A library that makes synthetic HL7® v2 messages for testing an interface
without patient data. It builds them with `hl7-core`'s `Builder` and returns
`hl7_core::v2::Message`:

```
hl7-core
  |
hl7-fake     this crate: Generator, Kind
  |
hl7-cli        `hl7 fake`, the command line built on it
```

It has no command line of its own and must not grow one: argument parsing
belongs to `hl7-cli`, so that depending on this crate never compiles
`clap`.

See `README.md` for the user-facing pitch and `spec/index.md` for the exact,
normative rules — **`spec/index.md` is the single source of truth for
behavior.**

## Layout

```
src/lib.rs      Generator, Kind, UnknownKind, the panels, and the message
                builders. Small enough to stay one file.
tests/main.rs   Black-box tests for every rule in spec/index.md §6.
spec/index.md   Normative specification (source of truth).
```

## The rules that matter most

- **Deterministic.** Every value comes from the one seeded ChaCha8
  generator. Never read the clock, the environment, or `rand`'s
  thread/OS generators, and never swap ChaCha8 for `StdRng` (its algorithm
  is not fixed across `rand` releases). Changing the order in which values
  are drawn changes every message after it for every seed — that is a
  behavior change, so say so in the changelog.
- **Made up, and marked as test traffic** (spec §3, §4). MSH-11 `T`,
  `SYNTHETIC` facilities and assigning authority, `SYN` control IDs, 555-01xx
  telephone numbers. Never add a value taken from a real record, a real
  facility, or a real person — see the workspace's `spec/phi/index.md`.
- **Valid under every release.** `every_kind_validates_under_every_release`
  must keep passing for 2.1 ... 2.9. A new field or segment is only added if
  it validates in every release, or is written only where it does.

## Dependencies

`hl7-core`, `fake`, and `rand`, the last two with default features off. Keep
it there: no `clap`, no `serde`, no `chrono`. A new message type needs a
structure `hl7-core` bundles; add the structure there first.

## Working conventions

- **Rust edition 2024**, the workspace's checked-arithmetic lints
  (`[lints] workspace = true`): ranges and choices go through `rand`, and
  arithmetic through `checked_*`.
- Every public item has a doc comment; `src/lib.rs` carries
  `#![warn(missing_docs)]`.
- Before finishing a change, run:
  ```sh
  cargo test -p hl7-fake -p hl7-cli
  cargo clippy -p hl7-fake --all-targets -- -D warnings
  cargo fmt --check
  ```

## Making a spec-affecting change

1. **Update `spec/index.md` first** so it states the new behavior precisely.
2. Implement it in `src/lib.rs`.
3. Add or update the tests in `tests/main.rs`, and the §6 table.
4. Update `README.md` if the user-facing summary changes, and
   `hl7-cli/spec/index.md` §3 if `hl7 fake` is affected.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
