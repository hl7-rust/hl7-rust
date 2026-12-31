# AGENTS.md

## Specification Driven Development

**The `spec/` directory is the source of truth.** 
- Before doing anything read all files inside the `spec/` directory using your file-reading tools.
- Treat all files inside `spec/` as strict requirements. Where any file disagrees with the spec, the spec wins: fix the file, or change the spec on purpose and bring the other files into line in the same commit. 
- Do not improvise structure, style, or citation practice.

## What this is

`hl7-core` has two halves, each a feature: `src/v2/` (this file) and
`src/v3/` ([AGENTS-v3.md](AGENTS-v3.md)). Neither may depend on the other.

The v2 half reads, navigates, validates, modifies, and writes
HL7® v2 messages in three modes: generic, schema-based, and struct-based.

It is the **dictionary layer** of the `hl7-rust` family, and that is the
whole point of its existence. Published standalone as `hl7-core` (crate name
`hl7_core::v2` in code); most users reach it through the `hl7` umbrella crate's
`hl7::v2` re-export instead:

```
er7            the ER7 encoding (delimiters, escapes, paths, rendering)
  |
hl7-core         this crate (`hl7_core::v2::...` directly, or `hl7::v2::...` via
               the umbrella): releases 2.1-2.9, data types, message
               structures, three modes, mutation, validation
  |
  +-- hl7-2-mllp    transport (MLLP over TCP)
  +-- hl7-2-from-er7-into-json / -into-xml / from-json / from-xml
  +-- serde-hl7-v2  Serde for this crate's own Message/Node/Diagnostic
```

Anything about *how ER7 is written* belongs in `er7`, not here. Anything
about *what a segment or field means* belongs here and not in the
conversion crates. Both forward converters (`hl7-2-from-er7-into-xml` and
`hl7-2-from-er7-into-json`) depend on this crate's `Dictionary` for segment,
composite, and structure tables, while the two reverse converters
(`hl7-2-from-json-into-er7`, `hl7-2-from-xml-into-er7`) carry no tables,
rebuilding ER7 from the numeric suffix of each key or element name.
**If you change the v2.5 tables or the node-naming rules, check those
crates**: their key and element names follow the same rules on purpose, and
a divergence is a bug in whichever moved.

See `README.md` for the user-facing pitch and `spec/v2/index.md` for the exact,
normative rules — **`spec/v2/index.md` is the single source of truth for
behavior.** If you change what this crate does, update that file in the same
change.

## Layout

```
er7 (dependency)   ER7 parsing, delimiters, escapes, paths, rendering,
                   batch splitting. Not in this repo — see spec/v2/index.md §2.
src/v2/mod.rs         Public API: parse(), parse_with_options(), Options,
                   Error, split_messages(), normalize(), re-exports.
src/v2/version.rs     Version (2.1 ... 2.9), MSH-12 resolution, nearest-older
                   fallback, and the bundled-dictionary cache.
src/v2/dictionary.rs  Dictionary: segment field types, composite component
                   types, structures, aliases; the JSON format, including
                   `inherits` deltas and sparse position overrides.
src/v2/json.rs        The hand-written JSON reader dictionaries load through.
src/v2/generic.rs     Generic mode: the Node tree and its naming rules.
src/v2/structure.rs   The greedy matcher that groups segments into a structure.
src/v2/message.rs     Message: version, structure ID, get/set/clear, segments,
                   tree, layout, round-tripping.
src/v2/typed.rs       Struct mode: FromHl7/ToHl7, value conversion, Raw.
src/v2/validate.rs    Diagnostics, severities, and the format checks.
src/v2/builder.rs     Builder and acknowledge(), including routing field swaps.
schemas/*.json     Bundled dictionaries. v2.5 is complete; the rest are
                   deltas of it (spec/v2/index.md §3.4).
tests/main.rs  Black-box tests through the public API (the CLI's are in hl7-cli).
tests/main/spec.rs The specification checking itself: every test named in
                   spec/v2/index.md §13 must still exist.
tests/main/scratch_nhs.rs  Loads dictionaries from a private NHS Wales corpus;
                   ignored by default, because the corpus is only on the
                   maintainer's machine. Run it with `--ignored`; it then
                   fails when HL7_2_NHS_DICTIONARIES names no corpus.
tests/main/field_types.rs  Change detector for the bundled field and component
                   types, against field_types.snapshot. Not verification.
samples/*.hl7      Example messages for the README and manual testing.
samples/acme.json  A vendor dialect, for the README's schema-mode example
                   and the schema-mode CLI test.
spec/v2/index.md      Normative specification (source of truth).
spec/v2/struct-mode.md  Its §6.1 and §6.2, kept apart for the size budget.
```

The derive macros live in the sibling crate `hl7-2-derive`, behind this
crate's optional `derive` feature, so the default build keeps exactly one
dependency.

Each module has unit tests in a trailing `#[cfg(test)] mod tests` block;
anything crossing module boundaries — the three modes over one message,
round trips, the CLI contract — goes in `tests/main.rs` instead.

## Working conventions

- **Rust edition 2024**, two runtime dependencies by default:
  [`er7-core`](https://crates.io/crates/er7-core) for v2, named `er7` in
  `Cargo.toml` and in code, and `hl7-2-xml-lite-helper` for v3, neither with
  dependencies of its own. Keep it that
  way unless the user asks otherwise; a small tree is part of this
  crate's value proposition in a domain where dependencies get audited. The
  `derive` feature is the one sanctioned exception, and it is opt-in.
- Hand-rolling the JSON reader (`src/v2/json.rs`) instead of pulling in
  `serde_json` is deliberate, matching the family's zero-dependency stance.
  Serde support for this crate's types exists, but as the opt-in sibling
  crate `serde-hl7-v2` (`serde_hl7::v2` through the `serde-hl7` umbrella),
  which depends on this crate — never the other way round.
- **Fallback-first.** Reading never fails below the MSH header: unknown
  segments, unknown types, unmodelled releases, and structure mismatches
  degrade to positional names and a flat tree, and are *reported* by
  `validate()` rather than raised. Preserve that; don't turn a "use generic
  names" case into an error.
- **Outbound validation** resolves the final MSH-12, preserving explicit
  release and dictionary overrides. Check segment ID syntax even when
  there is no structure grammar.
- **Dictionary knowledge goes in `schemas/`, not in code.** Structure
  aliases, per-release differences, and vendor dialects are data. If you
  find yourself writing a `match` on a segment name in Rust, ask whether it
  belongs in JSON.
- Check `Separators::is_delimiter` before treating a raw quote pair as
  an explicit null. See §7.2 for reads, validation and writes.
- Reject misspelled dictionary settings at their JSON paths. Keep dialect
  names open. Preserve malformed batch fragments for the parser (§9).
- Every public item must have a doc comment; `src/v2/mod.rs` carries
  `#![warn(missing_docs)]` to enforce it.
- Match the existing doc style: a one-paragraph summary of *what* and,
  where the *why* isn't obvious from the code, a short rationale — see any
  existing `///` comment for the register to match.
- Before finishing a change, run:
  ```sh
  cargo test --all-features
  cargo clippy --all-targets --all-features -- -D warnings
  cargo fmt --check
  cargo rustdoc --lib -- -W missing-docs   # no undocumented public items
  ```
  All four are clean on `main`; keep them that way. Run the derive crate's
  tests too when you touch anything the macros generate against.
- New behavior needs a test. Prefer a unit test next to the code for naming
  and parsing rules, and an integration test for anything touching the
  public API or the CLI contract.

## Making a spec-affecting change

The spec is not documentation that trails the code; it is the artifact the
code implements, and `tests/main/spec.rs` enforces part of that mechanically.

1. **Update `spec/v2/index.md` first** so it states the new intended behavior
   precisely. If you cannot write the rule down, you do not yet know what
   you are building.
2. Implement it, matching the module boundaries above.
3. Add or update the tests that pin it.
4. **Add the rule to the §13 traceability table**, naming those tests.
   `tests/main/spec.rs` fails if the table names a test that does not exist, so
   a rename or a deletion cannot quietly hollow the spec out. It cannot
   check the other direction — that a test still tests what its name says —
   so that part is on you.
5. Update `README.md` only if the change affects the user-facing summary or
   examples there. The README is a tour; the spec is the truth, and when
   they disagree the README is what gets corrected.
6. Run the checks above.

Numbered sections are referenced from doc comments and from the sibling
crates' files, so renumbering is a rename across the repo — `grep -rn '§'`
before and after.

## Adding dictionary coverage

Per-release coverage is deliberately incremental (`spec/v2/index.md` §3.4), and
that is a design position, not a to-do: v2.5 is complete and every other
release is a delta covering what this crate models today.

When adding to it:

- Edit the release's file in `schemas/`, not the Rust tables.
- Use the sparse `{"12": "ID"}` form for a single field rather than
  restating a whole segment — restating one claims a field count for that
  release, and an over-claim is worse than a gap.
- **Add only differences you can source.** A wrong data type is silently
  wrong data; a missing one is a positional name that still reads. When in
  doubt, leave it inherited and say so.
- Update the coverage table in `spec/v2/index.md` §3.4 in the same change.
- Add a test that the difference actually shows up — see
  `a_release_difference_changes_how_a_field_reads` in
  `tests/main.rs`.

## Non-goals (don't "fix" these without discussion)

- Becoming a conformance validator: HL7 vocabulary tables, field lengths,
  and conformance profiles are out of scope (`spec/v2/index.md` §11).
- Transport: MLLP framing belongs to `hl7-2-mllp`; files and queues to the
  caller.
- Converting to JSON or XML — that is what the four sibling crates do.
  `src/v2/json.rs` reads dictionaries; it is not a message renderer, and it
  should not grow into one.
- Partial message-structure grouping. It is all-or-nothing on purpose
  (`spec/v2/index.md` §4.5): a partial match would have to guess where an
  unexpected segment belongs.
- Making the builder read the clock or invent control IDs — both would make
  outbound messages untestable and untraceable.
- Pulling in `serde`/`serde_json`, or making `derive` a default feature.
  Serde for `Message`, `Node`, and `Diagnostic` already exists in
  `serde-hl7-v2`, one layer up; the absence here is not a gap to fill.
- Adding message-structure grammars speculatively; add one when a real need
  (a failing case, a user request) motivates it, and give it the same
  treatment as the four already in `schemas/v2.5.json`.

## Benchmarks

Criterion benchmarks live in `benches/parse.rs` and measure the five
things this crate is asked to do — parsing, `get`, the tree, validation,
and rendering — over a short ADT and a 200-observation lab result, both
synthetic, never real patient data (see the workspace's `spec/phi/index.md`).
`criterion` is a development dependency, so it is compiled for `cargo
bench` and never linked into the library or the binary; the runtime
dependency rule above is unchanged.

```sh
cargo bench -p hl7-core
cargo bench --locked -p hl7-core --bench parse -- --save-baseline before   # then compare a change
```

For a local timing regression check and whole-process peak memory, follow
the [workspace benchmark procedure](../spec/benchmark/index.md#local-regression-and-memory-check).
It runs this same target in two separate processes.

## Fuzzing

`fuzz/` is a cargo-fuzz workspace of its own (nightly plus
`libfuzzer-sys`), outside the workspace above so that neither reaches the
crate's dependency list — see
[`spec/rust-fuzz/index.md`](../spec/rust-fuzz/index.md).

```sh
cargo +nightly fuzz run dictionary -- -max_total_time=60
cargo +nightly fuzz run parse -- -max_total_time=60
```

`parse` covers parsing, validation, and encoded writes. `dictionary` is `Dictionary::from_json`, schema mode's public entry point
for a vendor's dialect file — the untrusted structured input `SECURITY.md`
used to name as an open gap for this crate specifically. It asserts
loading is **total** (any bytes produce a `Dictionary` or an `Error`,
never a panic), that structure nesting stays within `src/v2/json.rs`'s own
`MAX_DEPTH` (256), and that the three "list the names, then look one up"
accessor pairs (`segment_names`/`segment_fields`,
`type_names`/`is_composite`+`composite_components`,
`structure_ids`/`structure`) agree with each other. A crash writes its
input to `fuzz/artifacts/dictionary/`; reproduce it with
`cargo +nightly fuzz run dictionary <that file>`. Corpus and artifacts are
gitignored.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
