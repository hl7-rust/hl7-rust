[hl7-rust](../../../README.md) → spec → Testing and local CI optimizations

# Testing and local CI optimizations

This specification defines the tiered local verification workflow, dependency-aware change selection, and three-mirror pre-push deduplication for the HL7® for Rust workspace.

## 1. Goals and invariants

- **Never weaken a workspace gate.** Workspace Clippy checked-arithmetic lints (`-D warnings`), `overflow-checks = true` in `[profile.release]`, `retries = 0` across all `cargo-nextest` profiles, `bin/check-docs`, `bin/check-trademarks`, `bin/check-crypto`, `bin/check-container`, `bin/check-apt`, and the 100% distinct source line coverage requirement remain unchanged.
- **Cheap-first, fail-fast feedback.** Fast repository checks (`bin/check-docs`, `bin/check-trademarks`, `bin/check-crypto`, `bin/check-container`, `bin/check-apt`, `bin/test-ci-local`, `cargo fmt --check`) execute before compilation or tests and abort on the first failure unless `--keep-going` is passed. Both `--fast` and `--full` also run [`bin/check-arithmetic`](../../../bin/check-arithmetic) before compilation, as does stable CI. Its positive and negative controls exercise the [RCA-ENF-5](../../rust-checked-arithmetic/index.md) scan.
- **Clean-room environment by default.** `bin/ci-local` strips `RUSTC_WRAPPER`, `RUSTC_WORKSPACE_WRAPPER`, `CARGO_BUILD_RUSTDOC`, `HOST_CC`/`HOST_CXX` wrapper overrides, and `CARGO_TARGET_*_RUNNER` unless `CI_KEEP_CACHE=1` is explicitly set.

## 2. Nextest profiles

[`.config/nextest.toml`](../../../.config/nextest.toml) defines three profiles, each with `retries = 0` so flaky tests are never hidden:

- `[profile.default]`: `fail-fast = false`, `retries = 0`, `slow-timeout = { period = "60s" }`, `status-level = "pass"`, `final-status-level = "slow"`.
- `[profile.ci]`: `fail-fast = false`, `retries = 0`, `slow-timeout = { period = "60s" }`.
- `[profile.smoke]`: `fail-fast = true`, `retries = 0`, `slow-timeout = { period = "60s" }`, `status-level = "fail"`, `final-status-level = "slow"`.

## 3. Dependency-aware change selection (`bin/ci-changes`)

[`bin/ci-changes`](../../../bin/ci-changes) inspects changed paths (uncommitted worktree edits, unpublished commits, `HEAD~1..HEAD`, an explicit `[BASE]` ref, or `CI_CHANGED_FILES`) and resolves the reverse transitive dependency closure across the 19 workspace members via `cargo metadata --no-deps --format-version=1`:

- **Without a base**, take the unpublished commits and the working tree
  together, so that neither hides the other. Unpublished commits are those
  since the upstream branch, or those on no remote when the branch has no
  upstream, or `HEAD~1..HEAD` when there is no remote. With nothing
  unpublished and a clean tree, take `HEAD~1..HEAD`.
- **Comparison errors** fail the run. Resolve the requested base and merge
  base, and check every Git read before deduplicating paths. A valid empty
  comparison succeeds with no steps.
- **Crate changes** select the crate and its reverse dependents. The
  umbrella `hl7` is a leaf. A change to `hl7-2-redact` selects that crate,
  `hl7-cli`, and `hl7`. The shared source `hl7-2-from-json-into-er7/src/escape.rs`
  selects both reverse converters and their dependents. See the exact sets in
  [`bin/test-ci-local`](../../../bin/test-ci-local).
- **Root manifests and test config** (`Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.config/nextest.toml`, `.cargo/mutants.toml`) select the entire workspace (`--workspace`).
- **Documentation and website changes** skip Cargo, including metadata
  and nextest detection. The exception is a crate specification read
  by Rust tests. Changes to `hl7-core/spec/v2/index.md`, its
  `traceability.md`, or the `serde-hl7-v2` or `serde-hl7-v3` specifications
  run the owning package's integration and library tests without selecting
  reverse dependents. So do the crate READMEs and `hl7-cli/EXAMPLES.md`
  that tests read with `include_str!`. [`bin/test-gates`](../../../bin/test-gates)
  finds such documents in the sources and fails when one selects no test.

## 4. Tiered runner (`bin/ci-local`) and `Makefile` targets

[`bin/ci-local`](../../../bin/ci-local) provides four modes plus `--list`, `--keep-going`, `CARGO_NEXTEST=0` (fallback to `cargo test`), and `CI_KEEP_CACHE=1`:

| Mode / Make target | What runs | What stays deferred |
|---|---|---|
| `--smoke` (`make smoke`, default) | `bin/check-docs`, `bin/check-trademarks`, `bin/check-crypto`, `bin/check-container`, `bin/check-apt`, `bin/test-ci-local`, `cargo fmt --check`, single-pass `cargo clippy --locked --workspace -- -D warnings` (default features), `cargo nextest run --locked --profile smoke --workspace --lib` (fallback `cargo test --locked --workspace --lib`) | Integration tests (`tests/`), doctests, `--all-features`, `--all-targets`, `compare_fields` example, rustdoc, website build, MSRV/N-1, coverage, mutation testing, benchmarks, SBOM |
| `--changed [BASE]` (`make test-changed`) | Only the docs, trademark, crypto, self-test, site, and `--smoke`-level Rust checks matching `bin/ci-changes` (see §3 for specifications read by tests) | Unaffected crates, integration tests, doctests, `--all-features`, rustdoc, MSRV/N-1, coverage, mutation testing, benchmarks |
| `--fast` (`make ci-fast`) | Repo checks, `cargo fmt --check`, `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`, `cargo nextest run --locked --profile ci --workspace --all-features`, `cargo test --locked --doc --workspace --all-features`, `cargo test --locked -p hl7-2-mllp` (default features), `compare_fields` example, `RUSTDOCFLAGS="-D missing-docs -D warnings" cargo doc --locked --workspace --lib --all-features --no-deps`, and `hl7-rust.github.io` `pnpm run check && pnpm run build` when installed | MSRV (1.99) and N-1 (`1.100`) checks, 100% `cargo-llvm-cov` coverage, `cargo-mutants`, Criterion benchmarks, `cargo-deny`, CycloneDX SBOM, cross-OS interoperability |
| `--full` | Everything in `--fast`, plus every other repository script that hosted CI runs (`bin/test-bench-regression`, `bin/test-ci-disk`, `bin/test-mutant-reports`, `bin/test-release-tags`, `bin/test-windows-packages`, `bin/build-site-parser --check`), [`bin/make-ci-minimum-supported-rust-version`](../../../bin/make-ci-minimum-supported-rust-version) and [`bin/test-coverage`](../../../bin/test-coverage) | `cargo-mutants` (`make test-mutants`), Criterion benchmarks (`make test-benchmarks`), `cargo-deny` (`security.yml`), CycloneDX SBOM, and macOS/Windows matrix runs in [`.github/workflows/ci.yml`](../../../.github/workflows/ci.yml) |

Stable CI, `--fast` and `--full` also run [bin/test-v25-pilot](../../../bin/test-v25-pilot)
after the comparison example's unit tests. Use synthetic schemas for
the end-to-end checks of the local review record.

A tier that cannot run a check, such as the site check without `pnpm` or
`node_modules`, MUST say so, and MUST name it again in the closing summary.
`all features` turns on `hl7-2-mllp`'s `noncompliance`, so hosted CI,
`--fast`, and `--full` also test that crate with its default features.
In changed mode, a selection with no unit tests, such as `hl7` alone,
passes (`--no-tests=pass`).

In changed mode, run binary unit tests when the CLI is selected. Omit
`--lib` entirely for a CLI-only selection. Test both runners with CLI-only,
library-only, and mixed selections.

## 5. Mirror pre-push deduplication

`origin` pushes to three mirrors (`github.com`, `gitlab.com`, and `codefloe.com`), so Git invokes [`.githooks/pre-push`](../../../.githooks/pre-push) three times per `git push origin main`. [`bin/install-hooks`](../../../bin/install-hooks) (`make install-hooks`) sets `core.hooksPath = .githooks`. On the first mirror push, the hook runs `bin/ci-local --$CI_PRE_PUSH_MODE` (default `smoke`; allowed values `smoke`, `changed`, `fast`, `full`, `off`) and records `mode=<mode>;refs=<sorted local_ref=local_oid>` in `$(git rev-parse --git-dir)/ci-local-pre-push.stamp`. Later mirrors match that stamp and skip re-running. The checks read the
working tree, so the hook MUST refuse a push unless every pushed commit is
the checked out `HEAD`, or holds exactly one of its top-level directories (as
`git subtree` publishes the website), and `git status` reports no tracked
change and no untracked file, both before and after the run. A failed run blocks the push
and records no stamp. `CI_PRE_PUSH_NO_CACHE=1` bypasses stamp lookup, and `CI_PRE_PUSH_DRY_RUN=1` prints the planned invocation without running or stamping. [`bin/test-ci-local`](../../../bin/test-ci-local) (`make test-ci-local`) verifies change selection, `--list`, docs-only zero-Cargo skips, and isolated four-mirror stamp deduplication.

[`bin/test-gates`](../../../bin/test-gates), run by `bin/test-ci-local`,
holds the negative controls: each gate fails when what it guards is broken.

The mirror test clears repository-local Git variables before creating its
temporary repositories. A linked worktree's absolute Git directory must
never reach those commands. Verify the parent configuration, refs, and
index are unchanged.

## 6. Measured timings (2026-12-19, Apple Silicon warm target)

Measured with `/usr/bin/time -p` on Rust 1.100.1 (`cargo-nextest` 0.9.149):

| Command | Real | User | Sys | Notes |
|---|---|---|---|---|
| Baseline `cargo test --locked --workspace --all-features` | 7.72s | 6.92s | 2.62s | Full workspace tests + doctests |
| Baseline `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings` | 5.23s | 4.02s | 1.54s | Full workspace all-targets/all-features lint |
| `bin/ci-local --smoke` | 6.91s | 4.50s | 3.99s | Includes all 3 repo Python checks, `bin/test-ci-local`, `fmt`, workspace `clippy`, and 460 unit tests (0.295s in nextest) |
| `CI_CHANGED_FILES=hl7-2-mllp/src/lib.rs bin/ci-local --changed` | 1.17s | 0.91s | 0.43s | Leaf-crate clippy + 42 unit tests (0.026s in nextest) |
| `CI_CHANGED_FILES=README.md bin/ci-local --changed` | 0.61s | 0.39s | 0.20s | Docs/trademark checks only; 0 Cargo invocations |

## 7. Hosted CI disk pilot (2026-12-29)

The [CI workflow](../../../.github/workflows/ci.yml) checks free space
before installing Rust. The [sampler](../../../.github/workflows/disk-samples.sh)
records the workspace volume after cleanup, once a second during the job
and at the report step. Peak use is starting free space minus the lowest
sample. Brief spikes and work after the report can escape sampling.
Missing or malformed readings cannot authorize cleanup. Stop reclaiming
space once the free-space target is met. Report the peak only when
there is at least one intermediate sample and all readings are numeric.

### Measurements

Five consecutive successful main pushes on December 27–28 restored both
tools. Each cell below gives **start / minimum / final free KiB** from the
job logs. The extra December 24 run had no installed `cargo-cyclonedx`.
Its installation took 59 seconds. All 24 jobs skipped cleanup.

| Run | Stable | MSRV | Coverage | SBOM |
|---|---|---|---|---|
| [52163059328](https://github.com/hl7-rust/hl7-rust/actions/runs/52163059328) | 90040188 / 88238392 / 88238392 | 90023528 / 88372336 / 88372336 | 90030032 / 88373240 / 88373240 | 90020516 / 89018096 / 89091336 |
| [52172928398](https://github.com/hl7-rust/hl7-rust/actions/runs/52172928398) | 90040184 / 88238396 / 88238396 | 93611500 / 91960244 / 91960244 | 90030012 / 88373228 / 88373228 | 90019316 / 89016920 / 89090128 |
| [52294379760](https://github.com/hl7-rust/hl7-rust/actions/runs/52294379760) | 90040228 / 88238456 / 88238456 | 90040260 / 88388924 / 88388924 | 90030100 / 88373272 / 88373272 | 90020648 / 89049564 / 89091460 |
| [52370326508](https://github.com/hl7-rust/hl7-rust/actions/runs/52370326508) | 90040324 / 88226924 / 88226924 | 90040252 / 88388784 / 88388784 | 90030084 / 88361212 / 88361212 | 90020668 / 89091472 / 89091472 |
| [52374481727](https://github.com/hl7-rust/hl7-rust/actions/runs/52374481727) | 90040232 / 88226760 / 88226760 | 90040308 / 88388844 / 88388844 | 90013448 / 88344452 / 88344452 | 90003948 / 89032860 / 89074748 |
| [51627785352](https://github.com/hl7-rust/hl7-rust/actions/runs/51627785352) | 90040820 / 88248916 / 88248916 | 90040828 / 88394252 / 88394252 | 90030672 / 88388504 / 88388504 | 90021136 / 88687432 / 89044544 |
| [52646449601](https://github.com/hl7-rust/hl7-rust/actions/runs/52646449601) (`7b5502f`, warm) | 93610992 / 91714168 / 91714168 | 90039648 / 88409468 / 88409468 | 90024376 / 88392992 / 88392992 | 90019988 / 89109724 / 89109724 |
| [52648826133](https://github.com/hl7-rust/hl7-rust/actions/runs/52648826133) (`7b5502f`, cold) | 90039680 / 88142856 / 88142856 | 90034472 / 88404336 / 88404336 | 90029512 / 88365560 / 88365560 | 89998080 / 88718516 / 89040424 |

For each run, elapsed time goes from workflow creation to the last CI job
completion. Runner-seconds sum the job durations, including parallel jobs.
Cleanup sums the four cleanup step durations. These are raw GitHub Actions
timestamps with one-second resolution. The baseline uses the exact five
pushes from the [December 7 audit](https://github.com/hl7-rust/hl7-rust/blob/7defb14/docs/audits/codex/testing.md).

| Run | Elapsed (s) | Runner-seconds | Stable (s) | Cleanup (s) |
|---|---:|---:|---:|---:|
| [47622826221](https://github.com/hl7-rust/hl7-rust/actions/runs/47622826221) | 185 | 738 | 152 | 440 |
| [47622892679](https://github.com/hl7-rust/hl7-rust/actions/runs/47622892679) | 162 | 637 | 159 | 334 |
| [47623116259](https://github.com/hl7-rust/hl7-rust/actions/runs/47623116259) | 180 | 753 | 176 | 438 |
| [47638892748](https://github.com/hl7-rust/hl7-rust/actions/runs/47638892748) | 187 | 753 | 177 | 452 |
| [47639212840](https://github.com/hl7-rust/hl7-rust/actions/runs/47639212840) | 164 | 634 | 160 | 360 |
| **Dec 6 median** | 180 | 738 | 160 | 438 |
| [52163059328](https://github.com/hl7-rust/hl7-rust/actions/runs/52163059328) | 243 | 580 | 77 | 0 |
| [52172928398](https://github.com/hl7-rust/hl7-rust/actions/runs/52172928398) | 87 | 417 | 79 | 1 |
| [52294379760](https://github.com/hl7-rust/hl7-rust/actions/runs/52294379760) | 145 | 457 | 59 | 0 |
| [52370326508](https://github.com/hl7-rust/hl7-rust/actions/runs/52370326508) | 435 | 459 | 74 | 0 |
| [52374481727](https://github.com/hl7-rust/hl7-rust/actions/runs/52374481727) | 150 | 488 | 67 | 0 |
| **Dec 27–28 median** | 150 | 459 | 74 | 0 |

Total runner-seconds across five runs went from 3,515 to 2,401. All ten
runs finished without disk failures. The later workflow ran twelve jobs
instead of ten, changed its rustdoc command and sometimes waited on the
macOS interoperability job. The differences cannot be attributed to
cleanup alone.

### Cleanup thresholds

Use three times the largest measured peak rounded up to whole GiB,
allowing two more peaks of headroom for growth and sampling gaps. Compute
from KiB before rounding. Stable and MSRV have no Rust cache restore.
Coverage and SBOM need both warm and cold tool measurements.

| Job | Peak GiB | Free space target |
|---|---:|---:|
| Stable | 1.809 (with WASM inspector) | 6 GiB |
| MSRV | 1.575 | 5 GiB |
| SBOM | 1.272 cold, 0.956 warm | 4 GiB |
| Coverage | 1.587 cold, 1.592 warm | 5 GiB |

The mutation workflow keeps its separate 40 GiB default. On 2026-12-30,
cold run `52648826133` on `7b5502f` confirmed both `cargo-llvm-cov` and
`cargo-cyclonedx` absent before installation and confirmed the stable job
with the WebAssembly inspector build (`1.809 GiB`, matching warm run
`52646449601`), replacing the provisional 40 GiB coverage target with
5 GiB.

For a cold run, dispatch `ci.yml` with `cold_tools=true`. Only the
coverage and SBOM Rust cache actions are skipped. All checks still run.
Use the installation step's explicit `absent before installation` line
to confirm a cold tool. A slow workflow or a missed primary cache key
alone cannot establish this. Compare a normal run on the same revision.
Run `bin/test-ci-disk` to exercise the sampler and cleanup decisions locally.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
