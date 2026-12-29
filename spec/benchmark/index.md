[hl7-rust](../../README.md) → spec → Benchmark

# Benchmarks

How performance is measured here, what the numbers mean, and what they are
not evidence of. A number without its method is a marketing claim, so the
method comes first and the figures come last.

## Contents

- [The rules](#the-rules)
- [What is measured, and why those five](#what-is-measured-and-why-those-five)
- [The inputs](#the-inputs)
- [Running them](#running-them)
- [Comparing a change](#comparing-a-change)
- [Local regression and memory check](#local-regression-and-memory-check)
- [Capturing a run for review](#capturing-a-run-for-review)
- [Measured figures](#measured-figures)
- [Reading those figures](#reading-those-figures)
- [What these numbers are not](#what-these-numbers-are-not)

## The rules

1. **Every published figure names its machine, its toolchain, and its
   date.** A number without those three is not reproducible and is not
   published.
2. **Every benchmark is in the repository and runnable by anyone**, with
   one command, on inputs that are also in the repository.
3. **Inputs are synthetic.** No real patient data, ever, for any reason —
   see [`spec/phi/index.md`](../phi/index.md).
4. **Criterion, defaults, no tuning.** Whatever Criterion's warm-up and
   sample count are, unchanged, so the numbers are comparable to anyone
   else's Criterion run.
5. **The published figure is the middle of Criterion's three**, its point
   estimate. The outer two are its confidence interval and are reported
   alongside rather than quietly dropped.
6. **A performance claim in a pull request carries a before-and-after** from
   the same machine in the same sitting. Cross-machine comparison is not
   evidence.
7. **Correctness outranks speed.** A faster parser that loses a value, or
   that stops round-tripping byte for byte, is not faster.

## What is measured, and why those five

`hl7-core/benches/parse.rs` measures five operations separately rather than
one end-to-end figure, because they scale differently and a given interface
pays for only some of them:

| Group | The operation | Paid |
|---|---|---|
| `parse` | Text in, `Message` out | Once per message |
| `get` | One field read by path | Once per field an integration cares about |
| `tree` | The whole generic tree, every value named | Only when something walks the message |
| `validate` | The message against its dictionary | Only when validation is asked for |
| `render` | `Message` back to ER7 text | Once per message written out |

One combined "messages per second" would hide which of those an interface
is actually paying for. A feed that reads two fields and forwards the
message pays `parse` plus two `get`s; a converter pays `parse` plus `tree`;
a strict receiver pays `parse` plus `validate`. Those are different costs
and they deserve different numbers.

The conversion crates each have their own `benches/convert.rs` measuring
one conversion end to end, which is the right shape for them, because a
conversion *is* the operation.

## The inputs

Two, at the two sizes that matter:

- **small** — a four-segment `ADT^A08` (MSH, EVN, PID, PV1), **177 bytes**.
  The shape most interfaces move in bulk, and the one where per-message
  overhead dominates.
- **large** — an `ORU^R01` carrying 200 observations as OBR/OBX/NTE
  triples, **29,104 bytes**. The shape that decides whether a parser keeps
  up with a day's traffic, and where per-segment cost dominates.

Both are built in code at the top of the benchmark file, so the input is
readable next to the measurement and cannot drift.

Neither is a claim about a representative message mix. There isn't one:
site traffic varies more between two hospitals than between these two
sizes. They are chosen to bracket the range, not to average it.

## Running them

```sh
cargo bench -p hl7-core                  # the five groups above
cargo bench                              # every crate that has benchmarks
cargo bench -p hl7-core -- parse         # one group
```

Benchmarks build under the `bench` profile, which is `release` plus debug
assertions off. Running them under `--profile dev` measures the debug build
and is meaningless.

## Comparing a change

The only comparison that means anything is against the same machine, in the
same sitting, minutes apart:

```sh
git stash
cargo bench --locked -p hl7-core --bench parse -- --save-baseline before
git stash pop
cargo bench --locked -p hl7-core --bench parse -- --baseline before
```

Criterion prints the change and whether it considers it significant. Treat
anything under about 5% on a laptop as noise: thermal state, other
processes, and allocator behavior move numbers by that much between runs
that changed nothing.

## Local regression and memory check

On Linux or macOS with Python 3, run the following on one idle host with
the same toolchain, minutes apart. Choose an unused baseline directory.

```sh
bin/bench-regression save target/before
# Apply the change, preserving the baseline directory.
bin/bench-regression compare target/before
```

Both commands build the locked `hl7-core` parse benchmark in the bench
profile and run all ten synthetic cases with Criterion defaults. The
comparison reads a copy of the saved samples in a fresh report directory.
It exits 1 if any case's 95% confidence interval for the relative change
in mean time lies entirely above +5%. Review the interval and repeat on
an idle host before attributing a slowdown to code. An incomplete run,
missing case or incompatible host or compiler is an error (exit 2).

Each command also runs the same executable separately in Criterion test
mode, once through all ten cases. The operating system reports peak
resident bytes for that child, including setup, dictionaries, allocator
and harness. This excludes Cargo, compilation and statistical analysis.
It measures the process as a whole. It cannot attribute allocations to
individual operations. Memory changes are reported for inspection and
do not fail the timing check. Neither command updates published figures.
Run `bin/test-bench-regression` to check the threshold, incomplete results,
and baseline isolation using synthetic reports.

## Capturing a run for review

On an idle machine, give `save` the CPU model, memory, OS version, and
architecture. Use a fresh directory and Python 3.11 or later.

```sh
bin/bench-regression save target/measurement --machine "Apple M4 Max, 128 GB, macOS 27.2.1, arm64"
bin/bench-regression verify target/measurement
```

This saves a candidate `record.json` alongside the raw results. It records
the date, compiler, locked crate and Criterion versions, Git revision,
and whether the checkout had local changes. The private `run.json` also
contains the hostname. Keep it local.

Use Criterion's slope for linear samples and its mean for flat samples.
Check the point against all 100 iteration counts and elapsed times.
Take the point estimate and both 95% bounds from the same statistic. Show
three significant digits, with one time unit per row. Compute MiB/s from
unrounded nanoseconds and the byte counts in the parse and render reports.
The byte counts must agree for each input.

`verify` reconstructs the ten rows and metadata from the saved run and
checks the candidate without timing anything. Check a proposed replacement
with `bin/bench-regression verify target/measurement --record spec/benchmark/record.json`.
Review the host load and source revision before publishing. Update the
three tables and their interpretation together, then run `bin/check-docs`.
Neither command replaces a publication.

## Measured figures

**Machine:** Apple M4 Max, 128 GB, macOS 26.6.1, arm64.
**Toolchain:** rustc 1.98.0 (88d9e12ae 2026-08-18), release profile.
**Date:** 2026-08-30 (historical). Idle-machine remeasurement is tracked in
[`tasks.md`](../../tasks.md).
**Crates:** `hl7-2` 0.3.0, `er7` 0.2.1.
**Method:** `cargo bench -p hl7-2` (that crate is now `hl7-core`), Criterion defaults, machine otherwise
idle.
**Record:** [`record.json`](record.json) (all three benchmark publications are checked against this record by `bin/check-docs`).

(An earlier revision of this table, measured 2026-08-26 on `hl7-2` 0.2.6
against `er7` 0.1.1, went stale as-is once `hl7-2` released twice more
without a re-measurement — the risk `plan.md` had already flagged as a
watch item. This revision re-ran the same suite on 2026-08-30 against those
versions; newer releases have landed since.)

| Group | Input | Time | Throughput |
|---|---|---|---|
| `parse` | small, 177 B | 2.81 µs | 60.1 MiB/s |
| `parse` | large, 29,104 B | 373 µs | 74.3 MiB/s |
| `get` | small, `PID-5.1` | 79.2 ns | — |
| `get` | large, `OBX[200]-5` | 1.80 µs | — |
| `tree` | small | 13.0 µs | — |
| `tree` | large | 1.44 ms | — |
| `validate` | small | 6.40 µs | — |
| `validate` | large | 602 µs | — |
| `render` | small, 177 B | 367 ns | 460 MiB/s |
| `render` | large, 29,104 B | 28.5 µs | 974 MiB/s |

Criterion's confidence intervals for the same run, lower and upper:

| Group | Input | Interval |
|---|---|---|
| `parse` | small | 2.79 – 2.82 µs |
| `parse` | large | 371 – 376 µs |
| `get` | small | 78.4 – 80.1 ns |
| `get` | large | 1.77 – 1.83 µs |
| `tree` | small | 12.8 – 13.1 µs |
| `tree` | large | 1.44 – 1.45 ms |
| `validate` | small | 6.38 – 6.42 µs |
| `validate` | large | 598 – 607 µs |
| `render` | small | 365 – 369 ns |
| `render` | large | 28.3 – 28.7 µs |

`render` small was also re-run a second time to check for the kind of
run-to-run noise the previous measurement reported (a 13% swing between
two runs minutes apart): this time the two runs agreed within about 1%
(363 ns and 367 ns, overlapping intervals). That doesn't retract the
earlier finding — it confirms that the noise itself isn't constant.
Treat the nanosecond rows as a scale, not a guaranteed point.

## Reading those figures

Four things in that table are worth saying out loud, including the
unflattering one:

**Parsing a small message costs about 2.8 µs**, so a single core parses on
the order of 350,000 small ADTs a second. For essentially every real HL7®
interface, parsing is not the bottleneck — the network, the database, and
the downstream system are.

**Rendering is seven to eight times cheaper than parsing** (about 0.37 µs
against 2.81 µs on the small message), which is what "stored as sent,
decoded on demand" buys: writing back out is mostly copying bytes that
were never transformed.

**`get` is the cheap path and `tree` is the expensive one.** Reading two
fields from the large message costs about 3.6 µs; building its whole tree
costs 1.44 ms — nearly 400 times more. An integration that wants a handful
of fields should use paths and not walk the tree. This is the single most
useful thing in this document for someone writing against these crates.

**`tree` on the large message is the slowest thing here, and it is slower
than parsing the same message four times over.** It allocates a named node
for every value in a 600-segment message, so the cost is real work rather
than waste — but it has had no optimization attention, and it is the
obvious place to look first if a profile points here. Stating that is more
useful than omitting the row.

## What these numbers are not

- **Not a comparison against another library.** Nothing here has been
  benchmarked against HAPI, Mirth, Open Integration Engine, or another Rust
  crate. Doing that fairly means matching what each one actually does — and
  a parser that only splits on pipes is not doing the same work as one that
  resolves a dictionary — so until that comparison is built and published
  with its method, no claim is made. See
  [`spec/conformance/index.md`](../conformance/index.md) for what this
  project claims to do, which is the honest basis for any later comparison.
- **Not a guarantee.** They are one run, on one machine, on one day, on two
  synthetic messages.
- **Not a throughput figure for a system.** These measure a library call.
  MLLP framing, TCP, acknowledgement round trips, disk, and the database
  behind the interface are all outside them, and in a real deployment they
  are usually what sets the ceiling.
- **The historical table measures time.** The [local check](#local-regression-and-memory-check)
  reports peak resident memory separately.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
