# AGENTS.md

## Specification Driven Development

**The `spec/` directory is the source of truth.** 
- Before doing anything read all files inside the `spec/` directory using your file-reading tools.
- Treat all files inside `spec/` as strict requirements. Where any file disagrees with the spec, the spec wins: fix the file, or change the spec on purpose and bring the other files into line in the same commit. 
- Do not improvise structure, style, or citation practice.

## What this is

A Rust library that converts HL7® v2.5 messages
from pipe-delimited ER7 text to the official v2.xml XML representation. It
is the XML sibling of
[`hl7-2-from-er7-into-json`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-json)
(same parser, same data-type tables, same message-structure grammars,
different output format) — when in doubt about a shared-logic question,
check how the sibling crate handles it, and keep the two consistent unless
there's an XML-specific reason not to.

**This crate's element-naming convention is load-bearing for a fourth
crate.** [`hl7-2-from-xml-into-er7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-xml-into-er7)
reverses this crate's output without an HL7 v2.5 dictionary of its own,
relying entirely on the rule that the number after an element name's last
`.` is always that level's position (`src/xml.rs`, driven by `hl7-core`'s
dictionary; see that crate's `spec/index.md` §1.1). If you change how fields,
components, or subcomponents are named — not just what they're named,
but where the positional number appears — check that crate before
merging, or its round trip silently breaks.

See `README.md` for the user-facing pitch and `spec/index.md` for the exact,
normative conversion rules — **`spec/index.md` is the single source of
truth for behavior.** If you change what the converter does, update that
file in the same change; if you're unsure whether a change is a bug fix or
a behavior change, check it against the spec first.

## Layout

```
er7 (dependency)  ER7 parsing, delimiters, escape sequences, batch
                   splitting. Not in this crate — see spec/index.md §2.
hl7-core (dependency)  The HL7 v2.5 dictionary: data-type tables, message
                   structures, and the matcher that groups segments (used
                   with `default-features = false`, a no-op here since
                   `hl7-core` has no default features — MLLP has always lived
                   in the separate `hl7-2-mllp` crate). Not in this crate —
                   see spec/index.md §2 and §4a.
src/lib.rs        Public API: convert(), convert_with_options(),
                   convert_with_dictionary(), Options, Hl7Error,
                   split_messages(); private normalize() and root_name().
src/structure.rs   Calls hl7_core::v2::structure::group with the dictionary's grammar
                   and builds xml::Node values from the matched layout.
src/xml.rs         The Node tree, element-name sanitizing, XML rendering.
tests/main.rs  Black-box tests through the public API, incl. one
                   golden full-document comparison.
spec/index.md      Normative specification (source of truth).
samples/*.hl7      Example ER7 input files used by README examples and
                   manual testing.
```

Each module has unit tests in a trailing `#[cfg(test)] mod tests` block;
cross-cutting behavior (message-structure grouping, batch splitting) is covered in `tests/main.rs`.
The command and its tests live in `hl7-cli`. See
`hl7-cli/tests/main/er7_to_xml.rs` for the CLI contract.

## Working conventions

- Keep the round-trip limits in §6 and the README aligned with
  `cargo test -p hl7-cli xml_round_trip_limitations`.
- Test raw null markers against the active delimiters (§2.2), including
  escape and truncation. Preserve headerless fragments for diagnosis (§5).
- Keep each explicit null at its original level, even for a composite
  component or a repetition beside a blank. Check both conversion pairs
  with `cargo test -p hl7-cli nested_nulls`. Run this crate’s
  `blanks_keep_their_positions` tests for the field-level rules.

- **Rust edition 2024**, two runtime dependencies: the
  [`er7-core`](https://crates.io/crates/er7-core) crate for the ER7 encoding layer,
  and, since 0.5.0, `hl7-core` (with `default-features = false`, which is a
  no-op — `hl7-core` has no default features, so this drops nothing; MLLP has
  always lived in the separate `hl7-2-mllp` crate) for the HL7 v2.5
  data-type tables and message-structure grammars this crate used to
  hand-write in `src/types.rs`. Reading those tables
  from `hl7-core`'s dictionary is what lets a caller supply
  `--dictionary`/`convert_with_dictionary` with a vendor dialect instead
  of the bundled release — see `spec/index.md` §2 and §4a. Keep the
  dependency list to these two unless the user asks for another; a small,
  named tree is part of this crate's value proposition in a domain where
  dependencies get audited.
- **The layer boundary is the point.** This crate owns the XML renderer.
  `hl7-cli` owns the command. `hl7-core` owns the HL7 v2.5 dictionary — data-type tables,
  message structures. `er7` owns the encoding — delimiters, the value
  tree, escape sequences, batch splitting. Anything about *how ER7 is
  written* belongs in `er7`; anything about *what a v2.5 field or
  structure is* belongs in `hl7-core`; not here. See `spec/index.md` §2 for
  exactly which guarantees are inherited.
- **CLI options beyond `--flat`.** `--dictionary <FILE>` converts against a
  JSON dictionary (e.g. one built by `hl7-2-from-xsd-into-json-dictionary`
  from XSDs) instead of the bundled v2.5 tables; `--schema-shape` changes
  how that dictionary is read — from a table of what fields *are* to a
  schema that also decides what the document *contains* (`spec/index.md`
  §4a). Both are flags of `hl7 convert er7-to-xml` (in `hl7-cli`) and exercised by
  `Options::schema_shape` / `convert_with_dictionary` in `src/lib.rs`.
- Every public item must have a doc comment; `src/lib.rs` carries
  `#![warn(missing_docs)]` to enforce it. Run `cargo doc --no-deps` (or the
  check below) after adding public API.
- Match the existing doc style: a one-paragraph summary of *what* and, where
  the *why* isn't obvious from the code, a short rationale — see any
  existing `///` comment for the register to match.
- Before finishing a change, run:
  ```sh
  cargo test               # unit + integration tests
  cargo clippy --all-targets -- -D warnings
  cargo fmt --check
  cargo rustdoc --lib -- -W missing-docs   # confirms no undocumented public items
  ```
  All four are clean on `main`; keep them that way.
- New behavior needs a test. Prefer a unit test next to the code it tests
  for parsing/naming rules, and an integration test in
  `tests/main.rs` for anything that touches the public API surface.
- Fallback-first design: this crate never fails on unrecognized input below
  the MSH header (unknown segments, unknown types, non-matching structures
  all degrade gracefully — see `spec/index.md` §3.3, §4.2, §6). Preserve
  that property; don't turn a "use generic names" case into an error.

## Making a spec-affecting change

1. Update `spec/index.md` first (or alongside the code) so it states the
   new intended behavior precisely.
2. Implement it, matching the module boundaries above.
3. Add/update tests that pin the new behavior.
4. Update `README.md` only if the change affects the user-facing summary or
   examples there (README intentionally doesn't restate everything the spec
   covers — see its own "See also" pointer).
5. Run the checks in the previous section.

## Non-goals (don't "fix" these without discussion)

- Adding HL7 table/vocabulary or XSD validation — this crate is explicitly
  not a validator (`spec/index.md` §6).
- Mapping formatting escape sequences (`\.br\`, `\H\`, …) to `<escape/>`
  elements — currently out of scope by design.
- Adding message-structure grammars beyond ACK/ADT_A01/ORM_O01/ORU_R01
  speculatively; add one when a real need (a failing test case, a user
  request) motivates it, and give it the same grammar-table treatment as
  the existing four in `hl7-core/schemas/v2.5.json`.

## Benchmarks

Criterion benchmarks live in `benches/` and measure one conversion over a
short message and a 200-observation result — both synthetic, never real
patient data. `criterion` is a development dependency, so it is compiled
for `cargo bench` and never linked into the library or the binary; the
runtime dependency rule above is unchanged.

```sh
cargo bench -p hl7-2-from-er7-into-xml
cargo bench --locked -p hl7-2-from-er7-into-xml --bench convert -- --save-baseline before   # then compare a change
```

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
