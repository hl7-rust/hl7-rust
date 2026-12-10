# Faster test automation

On the five successful GitHub Actions runs sampled on 6 December 2026, four Linux jobs each deleted preinstalled software before doing any Rust work. Together those deletions consumed **334–452 runner-seconds per run** (median **438 seconds**). In the latest run, the stable checks job spent **100 of its 160 seconds** on cleanup and **17 seconds** on `cargo test`. Make cleanup conditional first. That change can shorten several parallel jobs while preserving every test.

## 1. Reclaim disk only when the job needs it

| Job | Median cleanup | Median total job | Latest run before cleanup |
| --- | ---: | ---: | ---: |
| Stable formatting, Clippy, tests, and rustdoc | 100 s | 160 s | 91 GiB free |
| Clean workspace coverage | 84 s | 125 s | 87 GiB free |
| MSRV check | 99 s | 133 s | — |
| CycloneDX SBOM | 107 s | 128 s | 87 GiB free |

The coverage and SBOM jobs each freed another 28 GiB. Both restored their pinned tools from cache, and the install steps reported that the binaries were already installed. Coverage then took 20 seconds and reported 13,304/13,304 lines. Replacing those tool installers has little upside on a cache hit. [Coverage job log](https://github.com/hl7-rust/hl7-rust/actions/runs/47639212840/job/146049469882) · [SBOM job log](https://github.com/hl7-rust/hl7-rust/actions/runs/47639212840/job/146049469676) · [Stable checks job log](https://github.com/hl7-rust/hl7-rust/actions/runs/47639212840/job/146049470005)

Add a free-space check to the existing cleanup script. Pilot it in SBOM, then coverage, MSRV, and stable checks. During the pilot, record starting space, minimum free space during each build, and final space on both warm- and cold-cache runs. Set each job's threshold from its measured peak requirement plus headroom. Below that threshold, reclaim one directory at a time and stop once the job has enough space. Keep coverage's separate clean instrumented target and 100% distinct-line gate. [Cleanup script](../../../.github/workflows/free-disk-space.sh) · [Coverage contract](../../../spec/test-coverage/index.md)

The four jobs run concurrently. On the latest run, subtracting only cleanup from each job leaves the longest job at about **60 seconds**, compared with **160 seconds** observed. That is an estimate of potential job time. Runner assignment, queueing, cache misses, and disk use on future images can change the result. Compare the median time from workflow creation to the last required check across five comparable runs after the pilot. Also record total runner-seconds and any disk-space failures.

## 2. Use one Cargo invocation for the rustdoc gate

The stable job removes the test target and then runs 17 serial `cargo rustdoc` commands, cleaning each package in turn. The documentation step took 9–12 seconds in the sample. The following candidate command completed locally with all 17 library index pages and both warning gates enabled. Cargo reported 3.93 seconds using a fresh documentation target and the existing compiler-cache configuration. [Stable workflow](../../../.github/workflows/ci.yml)

```sh
RUSTDOCFLAGS='-D missing-docs -D warnings' \
  cargo doc --locked --workspace --lib --all-features --no-deps
```

Pilot this after the disk measurement. Compare both commands on the same Linux runner image, verify all member libraries are present, and check that a deliberately undocumented public item still fails the candidate gate in a disposable checkout. One invocation also discovers future members automatically. The local run establishes that the command builds the current workspace. The hosted speedup still needs measurement.

## 3. Use a focused Cargo command during development

These are elapsed wall-clock seconds measured with a monotonic timer on 7 December 2026, on an Apple M4 Max MacBook Pro with 128 GB RAM, macOS 27.2.1 arm64, Rust 1.100.1, nextest 0.9.149, and the configured kache runner. The workspace target already held build artifacts. Each command ran twice, sequentially, with full Cargo first in the first trial and last in the second. All commands exited successfully.

| Command scope | Trial 1 | Trial 2 |
| --- | ---: | ---: |
| Cargo, all workspace tests and doctests | 14.19 s | 13.07 s |
| nextest, all workspace tests | 13.90 s | 14.51 s |
| Cargo, workspace doctests only | 10.56 s | 9.43 s |
| nextest plus doctests, combined | 24.46 s | 23.94 s |
| One exact integration test in `hl7-2` | 7.55 s | 0.32 s |

For the full check on this setup, keep `cargo test --locked --workspace --all-features`. The nextest trials ran 715 tests each and required a separate doctest pass for equivalent scope. Recheck on the intended runner before changing CI. For an edit-test loop, selecting the package, test binary, and exact test made the warm repeat subsecond. The first focused invocation compiled dependencies for that package selection and spent 7.19 seconds building. [Local runner configuration](../../../.config/nextest.toml) · [Contributor test example](../../../CONTRIBUTING.md#working-in-vs-code)

```sh
cargo test --locked --all-features -p hl7-2 --test main \
  integration::a_release_difference_changes_how_a_field_reads -- --exact
```

Both focused runs reported one test passed. Substitute the test's full module path and check that count when using an exact filter. For timing comparisons, use `cargo nextest run --locked --workspace --all-features` followed by `cargo test --doc --locked --workspace --all-features`.

## 4. Split weekly mutation testing into two jobs if earlier results matter

The 6 December mutation run took **27 min 44 s** from workflow creation to completion. Its script processes 15 crates in sequence with four mutation workers per crate. The final crate, `hl7-2`, occupied **11 min 50 s** between the preceding crate's summary and its own. The script already accepts a list of crates. Start one job for `hl7-2` and a second for the other 14. This can overlap almost twelve minutes of crate work before allowing for runner availability and the second setup. It primarily improves weekly feedback time and can cost more runner-minutes. [Mutation run](https://github.com/hl7-rust/hl7-rust/actions/runs/47644099507) · [Crate runner](../../../bin/test-mutants)

Upload outputs from both jobs and aggregate once. Require results from all 15 crates, compare the combined misses and timeouts against the existing workspace thresholds, and retain each crate's reports. Compare elapsed time, billed runner-minutes, and per-crate outcomes with the serial run. Keep this job on its weekly and manual triggers. [Mutation workflow](../../../.github/workflows/mutation.yml) · [Mutation-testing specification](../../../spec/mutation-testing/index.md)

## Measurement sources

The CI sample covers five successful push runs on 6 December, spanning branch and tag pushes. Durations come from each job's and step's start and completion timestamps. Some runs use the same commit, so the sample captures runner variability on similar code. The local command trials used the code at `a02a5d7`. The hosted recommendations are proposals derived from existing runs. [Run 47639212840](https://github.com/hl7-rust/hl7-rust/actions/runs/47639212840) · [Run 47638892748](https://github.com/hl7-rust/hl7-rust/actions/runs/47638892748) · [Run 47623116259](https://github.com/hl7-rust/hl7-rust/actions/runs/47623116259) · [Run 47622892679](https://github.com/hl7-rust/hl7-rust/actions/runs/47622892679) · [Run 47622826221](https://github.com/hl7-rust/hl7-rust/actions/runs/47622826221)
