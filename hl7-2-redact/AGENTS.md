# AGENTS.md

## Specification Driven Development

**The `spec/` directory is the source of truth.** 
- Before doing anything read all files inside the `spec/` directory using your file-reading tools.
- Treat all files inside `spec/` as strict requirements. Where any file disagrees with the spec, the spec wins: fix the file, or change the spec on purpose and bring the other files into line in the same commit. 
- Do not improvise structure, style, or citation practice.

## What this is

A redactor for HL7® v2 messages on their way into a log. It stands alone:
nothing in the workspace depends on it but the `hl7` umbrella, and it does not
use `hl7-core` or `er7`, because it has to handle text that they would reject.

## Layout

```
src/lib.rs           crate documentation and re-exports.
src/policy.rs        Policy, and applying one to a message.
src/segments.rs      the segment names HL7 defines.
tests/main.rs        black-box tests of every rule in spec/index.md.
tests/oracle/mod.rs  what may appear in a result, written separately from the
                     code. The property tests and the fuzz target share it.
benches/redact.rs    Criterion benchmark.
fuzz/                cargo-fuzz workspace of its own.
spec/index.md        normative specification (source of truth).
```

## The one thing to understand before touching this crate

**When in doubt, mask.** Text reaches the output only if a rule in the spec says
why it is safe. Both serious bugs in version 0.1 came from trusting text for
where it stood: a line's first item was taken to be a segment name, and the
header's fourth character to be a separator. A note with a line break, or one
stray space, then leaked patient details.

## Dependencies

None, deliberately (spec §7). Do not add one.

## Working conventions

- Examples and tests use made-up patients only.
- Changing what a default policy keeps is a breaking change, whichever way.
- Do not add a "de-identify" or "anonymize" function (spec §1).
- Before finishing a change, run:
  ```sh
  cargo test -p hl7-2-redact
  cargo clippy -p hl7-2-redact --all-targets -- -D warnings
  cargo fmt --check
  ```

## Making a spec-affecting change

1. **Update `spec/index.md` first** so it states the new behavior precisely.
2. Implement it.
3. Add or update the tests in `tests/main.rs`, and `tests/oracle/mod.rs` if
   what may be kept has changed.
4. Update `README.md` if the summary or the examples change.
5. Run the checks above, and the fuzz target.

## Fuzzing

`fuzz/` is a cargo-fuzz workspace of its own (nightly plus `libfuzzer-sys`),
outside the workspace above so that neither reaches the crate's dependency
list.

```sh
cargo +nightly fuzz run redact -- -max_total_time=60
```

It asserts that no input makes the crate panic, and that every result passes the
oracle. A crash writes its input to `fuzz/artifacts/redact/`.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
