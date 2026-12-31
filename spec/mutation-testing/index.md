[hl7-rust](../../README.md) → spec → Mutation testing

# Mutation testing

Line coverage says a test *ran* a line; it does not say a test would notice
if the line were wrong. Mutation testing asks the second question directly:
[cargo-mutants](https://mutants.rs/) rewrites one expression at a time (`+`
to `-`, a guard to `true`, a function body to `Default::default()`) and
runs the crate's tests. A mutant the tests fail on is **caught**; one they
pass with is **missed**, and every missed mutant names a behaviour no test
pins down.

## Contents

- [The rules](#the-rules)
- [Running it](#running-it)
- [The score](#the-score)
- [The record](#the-record)
- [Accepted mutants](#accepted-mutants)

## The rules

1. **A crate is mutated against its own tests only**
   (`test_workspace = false` in `.cargo/mutants.toml`), **with every feature
   on** (`--all-features`, as the coverage gate builds). A mutant that only
   another crate's tests catch is a gap in this crate's suite, because this
   crate is published and tested on its own; and code behind `clock` or
   `noncompliance` is otherwise never compiled, so its mutants could not be
   caught or missed, only ignored.
2. **Production code only.** `tests/`, `benches/`, `examples/` and the
   fuzz workspaces are excluded, matching the coverage denominator
   ([`spec/test-coverage/index.md`](../test-coverage/index.md)).
3. **A weekly check, not a pull-request gate.** A full run takes about half
   an hour, so `.github/workflows/mutation.yml` runs it weekly and on demand
   across two shards (`hl7-core` and the other 16 crates) and aggregates all 17
   reports once. The gate MUST compare names, not counts: it fails on any
   missed or timed-out mutant that [`accepted.txt`](accepted.txt) does not
   name, so a new survivor cannot take the place of an accepted one. The
   score is recorded here, with its machine, toolchain, and date, and a
   change that lowers a crate's score should say why.
4. **A missed mutant is closed by a test, or accepted here with a reason.**
   An equivalent mutant (one no input can tell apart from the original) is
   accepted by name in [`accepted.txt`](accepted.txt), with its reason
   below, rather than silenced in the code. A timeout is accepted by name
   in the same file; one that is caught in a later run needs no change.

## Running it

```sh
make test-mutants              # every crate, results in target/mutants/<crate>/
bin/test-mutants hl7-2-mllp    # one crate
bin/test-mutants --shard other # all measured crates except hl7-core
```

`bin/test-mutants` runs `cargo mutants -p <crate> -j 4` per crate with the
lean `mutants` build profile from the root `Cargo.toml`, then prints one
summary line per completed crate. Misses and mutant timeouts count as
completed measurements. If the baseline fails, the tool fails to run, or
an outcome file cannot be read, the script reports the affected crate,
continues with the remaining crates, and exits unsuccessfully. CI compares
the survivor count with the accepted count only after a successful run.
`mutants.out/missed.txt` in each crate's output directory lists what survived.

The reverse XML converter shares `src/escape.rs` through a symlink to
the reverse JSON converter. For the XML run, stage the current workspace
in a temporary directory and copy that module as a regular file, as Cargo
does when packaging it. Run the same mutations and tests there and write
reports to the usual output directory. Leave the checkout link intact.
Both crates must exercise the shared escape logic under their own tests.

### Comparing serial and sharded runs

Dispatch the [mutation workflow](../../.github/workflows/mutation.yml)
with `compare_serial=true` to add a third job running all 17 crates in
sequence on the same commit. Scheduled runs keep the two shards. Store
the serial reports separately so they cannot overwrite missing shard
results or contribute to the survivor and timeout counts.

`bin/check-mutant-reports target/mutants` requires a complete report for
every workspace member except the two re-export crates. The runner uses
`--crate NAME` to apply the same checks to each measurement before
printing its summary. Require the following from cargo-mutants.

- `mutants.json` lists at least one planned mutation for the named crate.
- `outcomes.json` records completion, one successful baseline and exactly
  the planned mutations, including duplicate descriptions. Every mutation
  belongs to that crate and has one of the four measured outcomes. The
  per-outcome and total counts must agree with those entries.
- Each of `caught.txt`, `missed.txt`, `timeout.txt` and `unviable.txt`
  matches the corresponding outcome descriptions, with a newline after
  each entry so the CI line counts agree. Individual files may be empty
  when no mutation had that outcome.

Validate both runs independently before comparing them. Give the checker the
serial reports as a second directory to compare each crate's caught,
missed, timed-out and unviable mutants by description. Ignore line order
because the four workers finish in different orders. Keep duplicate
counts and report differences even when totals agree. A failed comparison
needs investigation, including possible variation in test timeouts.

## The score

**score = caught ÷ (caught + missed)**. Timeouts (a mutant that makes a test
loop past cargo-mutants' limit) and unviable mutants (ones that do not
compile) are reported but left out of the score: a timeout is detected,
though crudely, and an unviable mutant tests nothing.

## The record

Apple M4 Max (16 cores), macOS, `rustc 1.100.0`, cargo-mutants 27.1.0,
`-j 4`. `hl7` and `serde-hl7` re-export other crates and have no mutants
of their own.

cargo-mutants makes no mutants inside `macro_rules!` tables, so the serde
crates' scores do not cover the key tables of the v3 objects or the enum name
tables, which define the wire format. Tests that compare literal JSON for
each type and variant cover those instead.

**First run, 2026-11-26** (default features): 1,247 caught, 81 missed,
**93.9%**; `hl7-2-mllp` 88.0%, `hl7-2-from-er7-into-xml` 89.2%,
`serde-hl7-v3` 90.0% were lowest. About 30 minutes for the workspace.

**After closing the survivors, 2026-11-27** (all features): the 81 became 8,
with 1,322 caught, **99.4%**.

**2026-12-05** (all features, `rustc 1.100.1`, uncommitted audit fixes on
`ee0d789`), updated **2026-12-07** after rerunning the four crates changed by
the 2026-12-07 audit fixes and `hl7_2::Dictionary` consolidation
(`hl7-2`, `hl7-2-from-er7-into-json`, `hl7-3`, `hl7-3-soap`; `hl7-2` dropped
from 8 missed to 7 after eliminating the redundant CLI guard in `hl7-2/src/main.rs`).

| Crate | Caught | Missed | Timeout | Unviable | Score |
|---|---:|---:|---:|---:|---:|
| `hl7-2` | 496 | 7 | 6 | 79 | 98.6% |
| `hl7-2-from-er7-into-json` | 92 | 0 | 0 | 17 | 100.0% |
| `hl7-2-from-xsd-into-json-dictionary` | 133 | 0 | 0 | 3 | 100.0% |
| `hl7-2-from-json-into-er7` | 120 | 0 | 1 | 15 | 100.0% |
| `hl7-2-mllp` | 110 | 2 | 5 | 13 | 98.2% |
| `hl7-2-xml-lite-helper` | 108 | 0 | 0 | 2 | 100.0% |
| `hl7-2-from-er7-into-xml` | 100 | 1 | 0 | 13 | 99.0% |
| `hl7-2-soap` | 86 | 0 | 0 | 11 | 100.0% |
| `hl7-3-soap` | 97 | 0 | 0 | 12 | 100.0% |
| `hl7-2-from-xml-into-er7` | 60 | 0 | 0 | 8 | 100.0% |
| `hl7-3` | 55 | 0 | 0 | 6 | 100.0% |
| `serde-hl7-v2` | 41 | 0 | 0 | 61 | 100.0% |
| `serde-hl7-v3` | 11 | 0 | 0 | 26 | 100.0% |
| `hl7-2-derive` | 6 | 0 | 0 | 21 | 100.0% |
| `hl7-3-derive` | 1 | 0 | 0 | 8 | 100.0% |
| **workspace** | **1,516** | **10** | **12** | **295** | **99.3%** |

The unviable counts are mutants that do not compile (for example
`Default::default()` for a type with no default), and are most of
`serde-hl7-v2`. A timeout is a mutant that sends a test into a loop; it is
detected, if crudely.

**2026-12-21** (all features, same machine), the first run of the two
crates added by the nineteenth release, which the crate lists had left out:
`hl7-fake` (then `hl7-random`) 27 caught, 0 missed; `hl7-cli` 54 caught,
0 missed. The first pass missed 8 and 3, closed with tests.

**2026-12-23** (all features, `rustc 1.100.1`), only the lines changed since
`6e187ba`: 181 mutants, 10 missed. Tests closed nine, and the tenth went when
its expression was rewritten. After review fixes to `hl7-core`, the two
converters into ER7, and the two Serde crates, reruns of the files changed
missed none.

**2026-12-23** (all features, `rustc 1.100.1`), the first run of
`hl7-2-redact`, new to the workspace: 85 caught, 0 missed. The first pass missed one,
closed with a test.

### December 27 hosted run and December 28 follow-up

The [2026-12-27 run](https://github.com/hl7-rust/hl7-rust/actions/runs/52091006993)
on `3db955b` (Ubuntu, Rust 1.100.1, cargo-mutants 27.1.0, all features,
`-j 4`) measured `hl7-core` at 578 caught, 10 missed, 7 timeouts and
87 unviable (**98.3%**). Across the 16 completed crates, 30 survived.
The reverse XML run stopped when cargo-mutants refused to overwrite
`src/escape.rs`, so there was no workspace score.

The follow-up retired three of the ten historical allowances. The
`collect_z_segments` guard is gone. Two guards previously thought
equivalent can be distinguished by an empty repetition containing a
component delimiter and by empty or null components beyond a type's
definition. The test
`empty_and_null_values_skip_format_and_component_checks` caught both
changes independently. That left seven of the 30 survivors at that point.

For the others, tests exercise the generic tree, diagnostic formatting,
field-name expectations, dictionary aliases, the shared hex escape
decision, terminal output, file replacement and envelope retention.
Both forward converters check a field for explicit nulls only when a
blank needs a decision. This removes the redundant repetition count
guard. Each converter tests the positions of blanks beside a null.

Local checks on 2026-12-28 used an Apple M4 Max, macOS 27.2.1,
Rust 1.100.1 and cargo-mutants 27.1.0 with all features. The full
reverse XML run caught 92 with 11 unviable. The full `serde-hl7-v3`
run, including the new attribute reader, caught 16 with 30 unviable.
Targeted runs in the other seven affected crates caught 27 with two
unviable. None missed or timed out. These checks do not establish a
new workspace score.

The December 28 delimiter review removed a fourth allowance at
`hl7-core/src/v2/validate.rs:469`. Validation now decodes subcomponents
with the message separators and skips empty text. This removes the
redundant raw null check and keeps literal quotes when `"` is a delimiter.
On the same machine and toolchain, targeted runs with `-j 4` exercised
dictionary loading, null edits, validation, the generic tree and both
forward converters. The core tests caught 17 mutations, JSON caught 11
and XML caught 9. Five more were unviable. None survived or timed out.

### December 29 report checks

On 2026-12-29, the previous checker accepted 17 sets of empty text
files. [The regression test](../../bin/test-mutant-reports) now rejects
that case and checks that a truncated survivor list fails the run even
when later crates complete.

On macOS 27.2.1 (arm64), Rust 1.100.1 and cargo-mutants 27.1.0,
`bin/test-mutants hl7-3-derive` on `5870c4d` with the runner changes
and all features caught one mutation. Eight were unviable and none
survived or timed out. The checker accepted that report and 13 earlier
local reports, 228 outcomes in total. These include targeted reruns
across revisions. The hosted comparison on one revision remains open.

### First hosted run across two shards

The [serial run](https://github.com/hl7-rust/hl7-rust/actions/runs/47644099507)
on 2026-12-06 (`a02a5d7`) took 27 min 44 s and used 1,660 runner-seconds.
The [sharded run](https://github.com/hl7-rust/hl7-rust/actions/runs/49138437025)
on 2026-12-13 (`612682a`) took 14 min 28 s and used 1,655 runner-seconds
(853 and 793 for the shards, 9 for aggregation). The timing API reported
zero billed Ubuntu minutes for both runs. Cleanup and source revisions
also changed, so the elapsed time difference includes more than sharding.

The aggregate included all 15 crates. Twelve had identical counts. These
three differed, in order of caught / missed / timed out / unviable.

| Crate | Serial | Sharded |
|---|---|---|
| `hl7-2` | 496 / 8 / 6 / 77 | 496 / 7 / 6 / 79 |
| `hl7-2-from-er7-into-json` | 212 / 0 / 1 / 18 | 92 / 0 / 0 / 17 |
| `hl7-3-soap` | 90 / 0 / 0 / 11 | 97 / 0 / 0 / 12 |

All three new counts agree with the local reruns recorded above. Comparing
the two strategies on the same revision would isolate any remaining drift.

### December 30, 2026 hosted comparison across all 17 crates

The [2026-12-30 `compare_serial=true` run](https://github.com/hl7-rust/hl7-rust/actions/runs/52648843617)
on `7b5502f` (Ubuntu, Rust 1.101.0, cargo-mutants 27.1.0, all features,
`-j 4`) ran both the sharded and serial strategies on one revision. The
`hl7-core` shard finished in 20 min 18 s (1,218 s), the other-16 shard in
19 min 41 s (1,181 s), the serial job in 36 min 05 s (2,165 s), and
aggregation in 13 s. `bin/check-mutant-reports` verified that **all 2,261
mutant outcomes match** identically between the serial and sharded runs
across all 17 crates, with 6 missed (matching the 6 accepted equivalent
mutants) and 13 timed out.

| Crate | Caught | Missed | Timed out | Unviable | Score |
|---|---:|---:|---:|---:|---:|
| `hl7-core` | 593 | 3 | 7 | 87 | 99.5% |
| `hl7-2-from-json-into-er7` | 169 | 0 | 1 | 25 | 100.0% |
| `hl7-2-from-xsd-into-json-dictionary` | 126 | 0 | 0 | 3 | 100.0% |
| `hl7-2-soap` | 126 | 0 | 0 | 11 | 100.0% |
| `hl7-3-soap` | 122 | 0 | 0 | 12 | 100.0% |
| `hl7-2-mllp` | 113 | 2 | 5 | 13 | 98.3% |
| `hl7-cli` | 113 | 0 | 0 | 5 | 100.0% |
| `hl7-2-xml-lite-helper` | 108 | 0 | 0 | 2 | 100.0% |
| `hl7-2-from-er7-into-xml` | 90 | 1 | 0 | 13 | 98.9% |
| `hl7-2-from-xml-into-er7` | 90 | 0 | 0 | 11 | 100.0% |
| `hl7-2-redact` | 85 | 0 | 0 | 4 | 100.0% |
| `hl7-2-from-er7-into-json` | 82 | 0 | 0 | 17 | 100.0% |
| `serde-hl7-v2` | 44 | 0 | 0 | 65 | 100.0% |
| `hl7-fake` | 27 | 0 | 0 | 6 | 100.0% |
| `serde-hl7-v3` | 16 | 0 | 0 | 30 | 100.0% |
| `hl7-2-derive` | 5 | 0 | 0 | 20 | 100.0% |
| `hl7-3-derive` | 1 | 0 | 0 | 8 | 100.0% |
| **workspace (17 crates)** | **1,910** | **6** | **13** | **332** | **99.7%** |

## Accepted mutants

[`accepted.txt`](accepted.txt) holds the names the gate accepts. The six
missed mutants are explained below; line numbers are from the December 27
run. Each change is equivalent under the measured feature configuration.

- `hl7-core/src/v2/validate.rs:299` — replacing `<` with `<=` in
  `structure` retries the same failed grouping when no segment was
  removed, giving the same error.
- `hl7-core/src/v2/validate.rs:648` — `!time.is_empty()` replaced by
  `true` in `split_offset`. A bare offset (`-0500`) fails either way,
  for its length or its sign.
- `hl7-core/src/v2/typed.rs:137` — the default `check_hl7_text` replaced by
  `Ok(())`, which is what its body does.
- `hl7-2-from-er7-into-xml/src/xml.rs:218` — `>` for `>=` on a field's
  repetition count: with exactly one repetition the joined text is the
  repetition itself.
- `hl7-2-mllp/src/framer.rs:190` — `>` for `>=` in `push`: at offset zero
  there is nothing to drain either way.
- `hl7-2-mllp/src/framer.rs:55` — `Tolerance::lenient` returning
  `Default::default()`. With the `noncompliance` feature on (the all-features
  run) the default *is* lenient, so the two are equal; the build without that
  feature distinguishes them, and `strict_and_lenient_are_what_they_say_whatever_the_features`
  covers it there.

The 13 accepted timeouts are the ones the December 30 run measured. Each
one stops a reader or a search from advancing, or keeps it from ending, so
a test loops until cargo-mutants stops it.
