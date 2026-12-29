# AGENTS.md

## Specification Driven Development

**The `spec/` directory is the source of truth.** 
- Before doing anything read all files inside the `spec/` directory using your file-reading tools.
- Treat all files inside `spec/` as strict requirements. Where any file disagrees with the spec, the spec wins: fix the file, or change the spec on purpose and bring the other files into line in the same commit. 
- Do not improvise structure, style, or citation practice.

## What this is

The `hl7` command, and the only crate in the workspace with a binary. Every
subcommand parses its arguments with `clap`, calls one library, and writes
what the library returns:

```
hl7-cli (the `hl7` binary)
  |-- hl7 v2         -> hl7-core, and hl7-2-redact for --redact
  |-- hl7 fake   -> hl7-fake
  +-- hl7 convert    -> the five conversion crates
```

**No HL7® knowledge lives here.** If a change is about what a tree, a JSON
key, a validation result, or a generated value looks like, it belongs in
the library and its spec; this crate only wires options to it. Conversely,
no other crate may grow a binary, a `clap` dependency, or argument parsing —
that is what this crate is for.

See `README.md` for the user-facing summary and `spec/index.md` for the
command's contract — **`spec/index.md` is the single source of truth.**

## Layout

```
src/main.rs         The binary calls hl7_cli::run().
src/lib.rs          The top-level `hl7` command, its subcommands, exit status,
                    and AFTER_HELP (the help text bin/check-trademarks checks).
src/v2.rs           `hl7 v2`: options, first-output-wins, edits in
                    command-line order, strict, redact, rendering.
src/fake.rs     `hl7 fake`: options, streaming output.
src/convert.rs      `hl7 convert …`: the five conversions, shared input,
                    output, and dictionary loading.
tests/main.rs       Black-box tests through the built binary, one module per
tests/main/*.rs     subcommand (spec §6).
spec/index.md       The command's contract (source of truth).
```

## Working conventions

- Keep the README migration table and the executable Bash build example
  in sync with `tests/main/top_level.rs`. Check installed commands as well
  as Rust APIs before choosing a release version.

- The umbrella's `cli` and `full` features expose `run()` with the same
  process arguments, exit behavior, and I/O as the binary.
- Test both conversion pairs together in `tests/main/top_level.rs` when
  a change affects the level of an explicit null.

- Check quote delimiters, malformed batches and dictionary member paths
  in `tests/main/top_level.rs` across all commands that read ER7.
- **Exit status is part of the contract** (spec §1): 0 success, 1 a
  run-time failure (`hl7: error: …` on standard error), 2 clap's usage
  error and `hl7 v2 --check` finding a problem. Keep clap's status; do not
  remap it. After edits, both strict mode and check mode re-read the
  edited message with the original overrides before validating it.
- **`clap` default features stay off**: no colour, no terminal detection,
  no `env` feature. The workspace's `PHI.md` promises the command reads no
  environment variable and no config file; keep that true.
- Help text that names HL7 carries ® on first use and the disclaimer in
  `AFTER_HELP`, which the top level and every subcommand print —
  `bin/check-trademarks` enforces it.
- Before finishing a change, run:
  ```sh
  cargo test -p hl7-cli
  cargo clippy -p hl7-cli --all-targets -- -D warnings
  cargo fmt --check
  bin/check-trademarks
  ```

## Making a spec-affecting change

1. **Update `spec/index.md` first**, and the library's spec if the change
   reaches it.
2. Implement it, keeping the module boundaries above.
3. Add or update the tests in `tests/main/`, and the §6 table.
4. Update `README.md`, the workspace `INSTALL.md`, and the website's CLI
   page if a user-visible option changes.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
