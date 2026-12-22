# Changelog

Notable changes to this workspace, newest first.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
loosely, with one deliberate departure: **this workspace has no single
version number.** Nineteen crates version independently on crates.io, so
each entry below is dated and lists the crate versions that carried it.
`cargo` resolves per crate; a date here is what a person needs to line up
"the release where X changed" with what is in their `Cargo.lock`.

Every crate follows [Semantic Versioning](https://semver.org/). While a
crate is `0.x`, a minor bump is the one allowed to break — including a
raised minimum supported Rust version, which is always a breaking change
and never lands in a patch
([`spec/rust-msrv-n-minus-2/index.md`](spec/rust-msrv-n-minus-2/index.md)).
The full release runbook — the inter-crate version-requirement check, the
tag-and-sign step, and who may decide a release is warranted — is
[`spec/release-process/index.md`](spec/release-process/index.md).

## 2026-12-22 — `hl7-core`, `hl7` by feature, and `hl7 fake`

### Added

- `hl7-core` 0.1.0: the code of `hl7-2` and `hl7-3`, as the `v2` and `v3`
  modules and features, both on by default.
- `hl7` 0.7.0 can include every library crate through features: `derive`,
  `fake`, `mllp`, `soap-v2`, `soap-v3`, `convert`, `dictionary`, `serde`,
  and `full`.
- `hl7-fake` 0.1.0: seeded synthetic messages.

### Changed

- **Breaking:** `hl7-2` and `hl7-3` are replaced by `hl7-core`. Change
  `hl7_2::` to `hl7_core::v2::` and `hl7_3::` to `hl7_core::v3::`. The old
  crates stay on crates.io and receive no further releases. Code using
  `hl7::v2` or `hl7::v3` needs no change.
- **Breaking:** `hl7`'s `v2` and `v3` are now features, on by default; with
  `default-features = false` they are off.
- **Breaking:** `hl7-cli` 0.2.0 replaces `hl7 generate` with `hl7 fake`,
  with no alias. Messages now name `HL7-FAKE` as the sending application.
- **Breaking** (their public types now come from `hl7-core`):
  `hl7-2-derive` 0.4.0, `hl7-3-derive` 0.4.0, `hl7-2-mllp` 0.7.0,
  `hl7-2-from-er7-into-json` 0.10.0, `hl7-2-from-er7-into-xml` 0.12.0,
  `serde-hl7-v2` 0.6.0, `serde-hl7-v3` 0.4.0, `serde-hl7` 0.6.0.
- `hl7-random` is renamed `hl7-fake`; `hl7-random` 0.1.0 stays on crates.io.

### Fixed

- A fake `ORU^R01` no longer dates a result after the message reporting it.

## 2026-12-21, nineteenth release

Two new crates, and patch releases for the six crates whose binaries moved
into one of them (the remaining eleven crates are unchanged).

| Crate | Version |
|---|---|
| `hl7-cli` | 0.1.0 (new) |
| `hl7-random` | 0.1.0 (new) |
| `hl7-2` | 0.7.3 |
| `hl7-2-from-er7-into-json` | 0.9.4 |
| `hl7-2-from-er7-into-xml` | 0.11.3 |
| `hl7-2-from-json-into-er7` | 0.8.3 |
| `hl7-2-from-xml-into-er7` | 0.10.3 |
| `hl7-2-from-xsd-into-json-dictionary` | 0.2.6 |

### Added

- **`hl7-cli`**: the workspace's one binary, `hl7`, with `hl7 v2` (the
  former `hl7-v2`: tree, query, check, edit, `--strict`, `--redact`),
  `hl7 generate`, and `hl7 convert er7-to-json | er7-to-xml | json-to-er7 |
  xml-to-er7 | xsd-to-dictionary` (the five former converter binaries).
  Arguments are parsed with `clap`; every `--help` has an Examples
  section, and `EXAMPLES.md` is a cookbook. Exit status: 0 success, 1
  failure, 2 usage error or a problem `hl7 v2 --check` found
  (`hl7-cli/spec/index.md`).
- **`hl7-random`**: seeded, synthetic `ADT^A01`, `ADT^A04`, `ADT^A08`,
  `ORM^O01`, and `ORU^R01` messages for testing an interface without
  patient data. Deterministic per seed (ChaCha8), MSH-11 `T`, `SYNTHETIC`
  facilities and assigning authority, word-list names and addresses,
  555-01xx telephone numbers; every kind validates under every release
  2.1–2.9. `Generator::{new, message, messages, count, seed, version}`, and
  three runnable examples (`hl7-random/spec/index.md`).

### Removed

- **The binaries of `hl7-2` (`hl7-v2`) and the five conversion crates**,
  with their argument parsing and CLI tests, which moved to `hl7-cli`. The
  library APIs are unchanged, so no dependent's `Cargo.toml` or code
  breaks, which is why these are patch releases; `cargo install hl7-2` (or a
  converter) now has nothing to install, and `cargo install hl7-cli` is
  the replacement. `hl7-2-from-xsd-into-json-dictionary` drops the
  `command-line-utilities` category.

### Changed

- **Documentation and website** follow the move: every command example
  uses `hl7 v2` / `hl7 convert`, install instructions name `hl7-cli`, crate
  counts read nineteen, new crate pages and a news post. `spec/phi/index.md`
  names the new dependencies (`clap` in `hl7-cli`; `fake` and `rand`, which
  links `getrandom`, in `hl7-random`) and states that generated messages
  are synthetic by construction; `spec/post-quantum-cryptography/inventory.md`
  lists `chacha20` and `getrandom` as runtime in `hl7-random`. CI's
  interoperability job runs the moved file-and-stdin test from `hl7-cli`.

## 2026-12-20, eighteenth release

Patch releases for the nine crates with dependency updates or local CI /
packaging updates since the seventeenth release (the remaining eight
crates — `hl7`, `hl7-3`, `hl7-2-derive`, `hl7-3-derive`,
`hl7-2-xml-lite-helper`, `serde-hl7`, `serde-hl7-v2`, and `serde-hl7-v3`
— are unchanged).

| Crate | Version |
|---|---|
| `hl7-2` | 0.7.2 |
| `hl7-2-mllp` | 0.6.2 |
| `hl7-2-soap` | 0.3.2 |
| `hl7-3-soap` | 0.4.2 |
| `hl7-2-from-er7-into-json` | 0.9.3 |
| `hl7-2-from-er7-into-xml` | 0.11.2 |
| `hl7-2-from-json-into-er7` | 0.8.2 |
| `hl7-2-from-xml-into-er7` | 0.10.2 |
| `hl7-2-from-xsd-into-json-dictionary` | 0.2.5 |

### Added

- **Testing and local CI optimizations** ([`spec/tests/optimizations/index.md`](spec/tests/optimizations/index.md)):
  added `bin/ci-changes` (reverse-dependency crate selection across the
  17 workspace members and zero-Cargo skip for docs/site-only edits),
  `bin/ci-local` (`--smoke`, `--changed [BASE]`, `--fast`, `--full`,
  `--list`, `--keep-going`, `CARGO_NEXTEST=0` fallback, and clean-room
  wrapper sanitization unless `CI_KEEP_CACHE=1`), `bin/test-ci-local`,
  `.githooks/pre-push` (4-mirror stamp deduplication with
  `CI_PRE_PUSH_MODE`, `CI_PRE_PUSH_NO_CACHE`, and `CI_PRE_PUSH_DRY_RUN`),
  `bin/install-hooks`, `[profile.smoke]` and explicit `retries = 0` in
  `[profile.default]` in `.config/nextest.toml`, and `Makefile` targets
  `smoke`, `test-changed`, `ci-fast`, `test-ci-local`, and `install-hooks`.
  Default `--smoke` defers integration tests, doctests, `--all-features`,
  `compare_fields`, rustdoc, website build, MSRV/N-1, coverage, mutation
  testing, benchmarks, and hosted CI matrix/SBOM jobs to `--fast`,
  `--full`, or `.github/workflows/ci.yml`.
- **Root `CLAUDE.md`** pointing to `AGENTS.md`, `spec/`, and both Agent
  Skills, matching the seventeen crate-level `CLAUDE.md` pointers.
- **Website Schema.org JSON-LD** (`hl7-rust.github.io`): added
  `src/lib/data/json-ld.ts` and structured `WebSite` / `Person` /
  `SoftwareSourceCode` / `FAQPage` markup on the home page, crate pages,
  and `/help/faq/`.

### Changed

- **Dependencies and lockfiles**: raised `er7` to `0.5.3` across `hl7-2`,
  all four ER7 converters, and their two fuzz workspaces (picking up
  `split_messages` / `read_messages` bare-`MSH` field-separator
  retirement); raised `jiff` to `1.1.1` in `hl7-2-mllp`; raised
  `hl7-2-xml-lite-helper` to `0.2.3` in `hl7-2-soap`, `hl7-3-soap`, and
  `hl7-2-from-xsd-into-json-dictionary`; aligned `hl7-2-derive` (`0.3.1`)
  and `hl7-2` (`0.7.1`) pins in `Cargo.toml`; updated `Cargo.lock`
  (`serde` `1.0.230`, `rand` `0.10.5`, `cc` `1.14.0`, `autocfg` `1.5.2`,
  `cpufeatures` `0.3.2`, `find-msvc-tools` `0.1.18`) and all nine fuzz
  lockfiles.
- **Website (`hl7-rust.github.io`)**: upgraded
  `@lilydesignsystem/svelte-headless` (`0.23.0`),
  `@lilydesignsystem/svelte-share-picker` (`0.3.3`),
  `@lilydesignsystem/svelte-text-size-picker` (`0.4.1`),
  `@lilydesignsystem/svelte-theme-picker` (`0.6.1`), `@sveltejs/kit`
  (`3.5.3`), `svelte` (`5.61.1`), `svelte-check` (`4.8.1`), and `vite`
  (`8.4.4`); kept `typescript` at `6.0.3` because `svelte-check` 4.8.1's
  TypeScript 7 support is experimental and requires an extra
  `@sveltejs/ts-content-mapper` package. Synced `static/lily-light.css`
  and `static/lily-dark.css` with Lily Design System and added
  out-of-flow tooltip positioning in `+layout.svelte`. Refreshed
  `static/.well-known/security.txt` expiry to `2027-12-20`.
- **Governance and doc harmonization**: kept Contributor Covenant 3.0 in
  `CODE_OF_CONDUCT.md` while restoring the project-specific
  claim-accuracy clause, private reporting email, single-maintainer
  escalation note, HL7® spaces scope note, and trademark disclaimer;
  updated `spec/professionalization/index.md`,
  `spec/special-files-for-public-repos/index.md`, `CONTRIBUTING.md`,
  `GOVERNANCE.md`, `spec/release-process/index.md`,
  `hl7-rust-maintainer-skill/SKILL.md`, `plan.md`, and `tasks.md`.

### Fixed

- **Website text accuracy**: corrected `"synjiffus"` to `"synchronous"`
  in `hl7-rust.github.io/src/routes/help/faq/+page.svelte` and updated
  stale "seventh release / 0.1.0" Serde version prose in
  `hl7-rust.github.io/src/routes/docs/versions/+page.svelte`.

## 2026-12-15, seventeenth release

Patch releases for the twelve crates with source, CLI, documentation, or
test updates since the fifteenth/sixteenth releases (the remaining five
crates — `hl7`, `hl7-2-derive`, `hl7-3-derive`, `hl7-2-xml-lite-helper`,
and `serde-hl7` — are unchanged).

| Crate | Version |
|---|---|
| `hl7-2` | 0.7.1 |
| `hl7-3` | 0.4.1 |
| `hl7-2-mllp` | 0.6.1 |
| `hl7-2-soap` | 0.3.1 |
| `hl7-3-soap` | 0.4.1 |
| `hl7-2-from-er7-into-json` | 0.9.2 |
| `hl7-2-from-er7-into-xml` | 0.11.1 |
| `hl7-2-from-json-into-er7` | 0.8.1 |
| `hl7-2-from-xml-into-er7` | 0.10.1 |
| `hl7-2-from-xsd-into-json-dictionary` | 0.2.4 |
| `serde-hl7-v2` | 0.5.1 |
| `serde-hl7-v3` | 0.3.1 |

### Changed

- **`hl7-2-from-er7-into-xml` 0.11.1**: reuses the cached bundled v2.5
  `Arc<hl7_2::Dictionary>` in the CLI and looks up `OBX-2` variable
  types on demand in `convert_with_dictionary` without per-segment
  heap allocation (matching `hl7-2-from-er7-into-json` 0.9.1). The
  public API and XML mapping are unchanged.
- **CLI `--help` & `docs.rs` rustdoc across released crates**: added
  `HL7®` first-use marks and the verbatim trademark disclaimer to all
  six binaries' `--help` `USAGE` output (`hl7-2` 0.7.1,
  `hl7-2-from-er7-into-json` 0.9.2, `hl7-2-from-er7-into-xml` 0.11.1,
  `hl7-2-from-json-into-er7` 0.8.1, `hl7-2-from-xml-into-er7` 0.10.1,
  and `hl7-2-from-xsd-into-json-dictionary` 0.2.4), and added `HL7®`
  first-use marks in non-root module rustdoc across all twelve released
  crates.

### Fixed

- **`hl7-2-mllp` 0.6.1**: replaced `saturating_sub` with `checked_sub` in
  `Framer` (`RCA-INT-4`) and aligned `Error::TooLarge` display/rustdoc,
  `hl7-2-mllp/spec/index.md`, and `spec/threat-model/index.md` with the
  complete- and incomplete-frame byte limit.
- **CI disk sampler & mutation workflow**: `.github/workflows/disk-samples.sh`
  now detaches the background sampler from `RUNNER_TRACKING_ID` and
  synchronizes shutdown before writing the final sample;
  `.github/workflows/mutation.yml` pins `toolchain: "1.100.1"` and sets
  `cache-targets: false`.

### Added

- **Specifications and checks**: added `spec/architecture-decisions/`
  (ADR-001 through ADR-009) and `spec/benchmark/record.json`; widened
  `bin/check-trademarks` to per-route website pages, `llms.{txt,json}`,
  all `.rs` doc comments, and all six binaries' `--help` `USAGE` output;
  extended `bin/check-docs` to enforce dependency snippets (Rule 4),
  three-way benchmark table consistency (Rule 5), `/spec/` index
  completeness (Rule 6), and `llms.{txt,json}` plus GitHub
  `main/<path>` links (Rule 7); linked `spec/architecture-decisions/` in
  `llms.{txt,json}`; and updated `Makefile` `help`.

## 2026-12-15, sixteenth release

### Changed

- **`hl7-2-from-er7-into-json` 0.9.1** reuses the cached bundled dictionary
  in the CLI and looks up variable types only for populated fields that
  need them. This avoids copying the entire dictionary and decoding field
  2 on unrelated segments. The public API and JSON mapping are unchanged.

### Added

- The workspace-only example `compare_fields` compares v2.5 field types
  from a local XSD directory with the bundled dictionary. It is available
  in the repository checkout.

## 2026-12-10, fifteenth release

Fixes from the 7 December audit, `er7` 0.5, and the JSON converter reading
its dictionary from `hl7-2`. Output changes for MRG-6 and MRG-7, and some
input that parsed before is now refused (see each crate below).

| Crate | Version |
|---|---|
| `hl7` | 0.6.0 |
| `hl7-2` | 0.7.0 |
| `hl7-2-derive` | 0.3.1 |
| `hl7-2-from-er7-into-json` | 0.9.0 |
| `hl7-2-from-er7-into-xml` | 0.11.0 |
| `hl7-2-from-json-into-er7` | 0.8.0 |
| `hl7-2-from-xml-into-er7` | 0.10.0 |
| `hl7-2-from-xsd-into-json-dictionary` | 0.2.3 |
| `hl7-2-mllp` | 0.6.0 |
| `hl7-3` | 0.4.0 |
| `hl7-3-derive` | 0.3.1 |
| `hl7-3-soap` | 0.4.0 |
| `serde-hl7` | 0.5.0 |
| `serde-hl7-v2` | 0.5.0 |
| `serde-hl7-v3` | 0.3.0 |

Minor bumps for every crate whose public API carries `er7`, `hl7-2`,
`hl7-3`, or a Serde crate's types; `hl7-2-derive` and `hl7-3-derive` (README) and
`hl7-2-from-xsd-into-json-dictionary` (internal `hl7-2` use) are patches.

- **`hl7-2`**: fixed `MRG-6` (`CX`) and `MRG-7` (`XPN`) in `schemas/v2.5.json`;
  preflighted field, component, subcomponent, length, and surplus-repetition
  positions in `Vec<T>::to_hl7_value` before mutating so a rejected write leaves
  the message untouched; updated `hl7-v2` CLI argument parsing to allow at most
  one input operand including `-`, and changed `--strict` post-edit checking to
  re-parse the emitted ER7 text (`parse_with_options`) so header and release
  edits are revalidated cleanly.
- **`hl7-2-from-er7-into-json`**: replaced the crate's hand-carried v2.5 type
  and grammar tables (`src/types.rs` and `THIRD-PARTY-NOTICES.md` removed) with
  `hl7-2` (`hl7_2::Dictionary`), matching `hl7-2-from-er7-into-xml`; added
  `Hl7Error::Dictionary`, `convert_with_dictionary`,
  `convert_preserving_order_with_dictionary`,
  `preserves_segment_order_with_dictionary`, and CLI `--dictionary <FILE>`.
- **`hl7-3`**: raised `hl7-2-xml-lite-helper` dependency to `0.2.3` and
  switched `hl7_3::message::parse` to `parse_single` so trailing text and
  multiple root elements are rejected.
- **`hl7-3-soap`**: added `Evidence::control_id_root` and
  `evaluate_correlated_with_root` so correlated control-ID evaluation can
  check both `@extension` and `@root` (including root-only identifiers such as
  IHE ITI-55).
- **`er7` 0.5**: `hl7-2`, `hl7-2-from-er7-into-json`,
  `hl7-2-from-er7-into-xml`, `hl7-2-from-json-into-er7`, and
  `hl7-2-from-xml-into-er7` require `er7 = "0.5.1"` (was `0.4.0`). `hl7-2`
  re-exports `er7` types, so its dependents move together. `er7` 0.5
  bounds the header name an `Error::MissingHeader` carries to 8 characters
  and fixes batch splitting of local segments such as `BTS-LOCAL`.
- **Dependencies**: `serde_json` 1.0.157 (RUSTSEC-2026-0649, -0650, -0659)
  and `serde` 1.0.228 (1.0.229 was yanked; 1.0.230 is under the two-day
  publish-age floor), both in the lockfile only; `getrandom` 0.4.4,
  `r-efi` 7.2.0; CI `actions/download-artifact` v8.0.2; site
  `@sveltejs/kit` 3.5.2 and `vite` 8.4.2.
- **CI, test automation, website, and docs**: added a 40 GiB free-space guard
  to `.github/workflows/free-disk-space.sh`, consolidated CI rustdoc into one
  `cargo doc` call, sharded `.github/workflows/mutation.yml` across two matrix
  runners with artifact aggregation, pinned GitHub Actions to commit SHAs in
  `hl7-rust.github.io/.github/workflows/deploy.yml` with matching Dependabot
  tracking, and synced `spec/conformance/index.md`, `plan.md`, `BENCHMARKS.md`,
  `llms.json`, `hl7-rust-maintainer-skill/SKILL.md`, and website pages.

## 2026-12-05, fourteenth release

Thirteen more v2.5 segments are typed. Output and validation change for
messages that carry them.

| Crate | Version |
|---|---|
| `hl7` | 0.5.0 |
| `hl7-2` | 0.6.0 |
| `hl7-2-from-er7-into-json` | 0.8.0 |
| `hl7-2-from-er7-into-xml` | 0.10.0 |
| `hl7-2-mllp` | 0.5.0 |
| `serde-hl7` | 0.4.0 |
| `serde-hl7-v2` | 0.4.0 |

### Changed

- `hl7`, `hl7-2-mllp`, `serde-hl7`, `serde-hl7-v2`: require `hl7-2` 0.6.
  Their public APIs carry its types, so each takes a minor bump.
- `hl7-2`, `hl7-2-from-er7-into-json`, and so `hl7-2-from-er7-into-xml`: the
  v2.5 tables now define ACC, CTD, DB1, DRG, FT1, GT1, IN2, IN3, PDA, TQ1,
  TQ2, UB1, and UB2. **Output changes** for messages carrying them: keys and
  element names use data types (`CE.1`) instead of positions (`ACC.2.1`).
  Validation no longer warns that these segments are unknown, and checks their
  `SI`, `NM`, `DT`, `TM`, and `DTM` values, so strict mode can refuse a
  message it accepted before. The types come from a third-party dictionary
  and are not checked against HL7®'s schemas
  ([provenance](spec/schema-data-provenance/index.md)).

## 2026-12-05, thirteenth release

Fixes from the 2026-12-03 audit and the open items of the 2026-11-30 audit.
Some input that was accepted is now refused, and some output has changed.

| Crate | Version |
|---|---|
| `hl7` | 0.4.0 |
| `hl7-2` | 0.5.0 |
| `hl7-2-from-er7-into-json` | 0.7.0 |
| `hl7-2-from-er7-into-xml` | 0.9.0 |
| `hl7-2-from-json-into-er7` | 0.7.0 |
| `hl7-2-from-xml-into-er7` | 0.9.0 |
| `hl7-2-mllp` | 0.4.0 |
| `hl7-2-soap` | 0.3.0 |
| `hl7-2-xml-lite-helper` | 0.2.3 |
| `hl7-3-soap` | 0.3.0 |
| `serde-hl7` | 0.3.0 |
| `serde-hl7-v2` | 0.3.0 |

`hl7-2-derive`, `hl7-2-from-xsd-into-json-dictionary`, `hl7-3`,
`hl7-3-derive`, and `serde-hl7-v3` do not release.

### Changes

- `hl7-2`: `set_er7` refuses a delimiter at or above the level written; a
  refused write no longer grows the message; a vector can no longer clear
  `MSH-1` or `MSH-2`; `hl7-v2 --strict` also validates edits.
- `hl7-2` (breaking): `append_segment` returns `Result`; it, `insert_segment`,
  and `Builder::segment` refuse a name that is not three capitals or digits
  starting with a capital.
- `hl7-2-from-er7-into-json` (output change): a segment with no fields is
  `[]`, not `null`. `hl7-2-from-json-into-er7` reads `[]` back as that
  segment, so upgrade it first or together.
- `hl7-2-soap`, `hl7-3-soap` (wire change): `faultcode` is written
  `soapenv:…`; a 403 no longer lists the accepted assigning authorities.
- `hl7-3-soap`: new `response::success_with_root` and
  `message::control_id_root`.
- `hl7-2-from-xml-into-er7`: input holding more than one document is an error
  instead of converting only the first.
- `hl7-2-from-er7-into-xml`: literal `""` data stays distinct from the
  explicit null, and control bytes use the message's escape character.
- `hl7-2-xml-lite-helper`: new `parse_single`, which the XML reverse
  converter now requires.
- `hl7-2`: typed writes refuse non-finite floats (new defaulted
  `ToHl7Text::check_hl7_text`).
- `hl7-2`, `hl7-2-from-er7-into-json`: a required group is no longer matched
  empty.
- `hl7-2-mllp`: the lenient size limit no longer depends on how reads split.
- `hl7-2-soap`, `hl7-3-soap`: `evaluate` rejects an envelope with two `Body`
  elements.
- `serde-hl7-v2`: `Message` deserialization errors no longer quote message
  text.
- `hl7-2-from-er7-into-json`: new `convert_preserving_order`;
  `--require-order` now parses each message once.
- The lab sample and quickstart keep only lipid results under the lipid-panel
  order (not yet reviewed by a laboratory informatician).
- Six new fuzz targets, for nine fuzzed crates in all.
- CI: actions are pinned to commit hashes and installed tools to versions.

Also a cryptographic inventory
(`spec/post-quantum-cryptography/inventory.md`), a CI check that keeps it
current (`bin/check-crypto`), `cargo deny` bans, and deployment guidance on
TLS in the threat model.

## 2026-12-03, twelfth release

All seventeen crates release. This release also carries everything listed
under the eleventh release below, which was prepared but never published.

| Crate | Version |
|---|---|
| `hl7` | 0.3.0 |
| `hl7-2` | 0.4.0 |
| `hl7-2-derive` | 0.3.0 |
| `hl7-2-from-er7-into-json` | 0.6.0 |
| `hl7-2-from-er7-into-xml` | 0.8.0 |
| `hl7-2-from-json-into-er7` | 0.6.0 |
| `hl7-2-from-xml-into-er7` | 0.8.0 |
| `hl7-2-from-xsd-into-json-dictionary` | 0.2.2 |
| `hl7-2-mllp` | 0.3.0 |
| `hl7-2-soap` | 0.2.2 |
| `hl7-2-xml-lite-helper` | 0.2.2 |
| `hl7-3` | 0.3.0 |
| `hl7-3-derive` | 0.3.0 |
| `hl7-3-soap` | 0.2.2 |
| `serde-hl7` | 0.2.0 |
| `serde-hl7-v2` | 0.2.0 |
| `serde-hl7-v3` | 0.2.0 |

### Security

Upgrade is recommended for anything that handles input from another system.

- Redacted diagnostics could repeat message text from a malformed segment
  name.
- The JSON and XML to ER7 converters could let a value or name add fields
  or segments to their output.
- `hl7-2` writers, MLLP acknowledgements, and SOAP response evaluation now
  reject input that could inject delimiters or frame bytes, or be read as
  accepted when it is ambiguous.
- Allocation and recursion limits were added to the dictionary, XSD, XML,
  MLLP, and Serde readers.

### Changed (breaking)

- **`hl7-2`** reads and validates MSH-7 as a scalar `DTM` from v2.6.
  Strict parsing now rejects invalid message timestamps and legacy
  precision components in those releases. Through v2.5.1 MSH-7 remains
  a composite `TS`.

- **`hl7-2`** plain-text setters now preserve a value of exactly two
  quotation marks across an ER7 round trip. Use `set_null` or pass the
  bare null marker to `set_er7` to request an explicit null.

- **`hl7-2`** acknowledgements now use the received message's dictionary
  to resolve the reply's structure ID and validate its segments. Callers
  using a vendor schema can add any segments it requires before `build_valid()`.

- **`hl7-2`** strict validation now enforces the order and repetition
  rules for Z-segments named in a vendor's message structure. Additional
  Z-segments outside that structure still produce only a warning when
  the rest of the message fits.

- **`hl7-2`** now directs `Builder::set` and `Builder::set_er7` to the
  just-appended segment when its name matches an unindexed path. When
  building repeated observations, use `OBX[1]-5` to edit the first one
  explicitly. Whole-message `encode` ends the segment selection.

- **`hl7-2-from-json-into-er7` and `hl7-2-from-xml-into-er7`** now return
  `BadMshHeader` if the opening header declares a field separator other
  than one character, or its encoding text contains a field separator,
  carriage return, or line feed. These declarations could shift later
  values into a different field or segment when the output was read back.

- **`hl7-2`** now removes stale values when writing a shorter or empty
  `Vec<T>` to an existing message. Component and subcomponent mappings
  preserve sibling data in every repetition. Vector mappings must leave
  the repetition index open (for example, `PID-3` or `PID-3.1`).

- **`hl7-2`** now checks the whole release number in MSH-12.1 before
  selecting a dictionary. Declarations such as `2.5beta`, `2.5.`, and
  `2.5.1.0` return `Error::BadVersion`, including with a version override.
  Numeric releases such as `2.5.2` still use the nearest older dictionary.

- **`hl7-2`** now provides `FromHl7Value` for types that implement
  `FromHl7Text`, and `ToHl7Value` for types that implement `ToHl7Text`.
  Derived structs can use these types in required, optional, and repeating
  fields. If your type implements both traits for the same direction, keep
  the text implementation for scalar conversion or the value implementation
  for custom message access.

- **`hl7-2`, `hl7-2-from-er7-into-json`, `hl7-2-from-er7-into-xml`,
  `hl7-2-from-json-into-er7`, `hl7-2-from-xml-into-er7`**: the `er7`
  requirement moves from 0.2.2 to 0.4.0. Each crate re-exports `er7` or
  exposes its types, so each takes a minor bump, as does any crate that
  re-exports one of them. From `er7` 0.4.0, text that is exactly two
  quotation marks is escaped as `\X2222\` rather than written as an explicit
  null, and an MSH-2 with more than five encoding characters is rejected.

- **`hl7-2-derive`** rejects a malformed `#[hl7("...")]` path at compile
  time, and **`serde-hl7-v3`** takes `hl7-3` 0.3.0.

- **`hl7-3`**: `FromElement::from_element` now returns
  `Result<Self, Error>`, and `FromElementValue::from_attribute` /
  `from_child_text` take the field name and return `Result<Self, Error>`.
  A number that is unparseable or out of range, and a boolean that is not
  `true`/`false`/`1`/`0`, are the new `Error::InvalidValue`; they used to read
  as `0` / `false`. An absent value still reads as the type's default.
  `bool` now also accepts `1`/`0`. `#[derive(FromElement)]` (`hl7-3-derive`)
  generates the fallible form.

### Changed

- **`hl7-2`** now initializes delimiter fields when inserting or appending
  an MSH, FHS, or BHS segment, including through `Builder::segment`.

- **`hl7-2`** acknowledgements now copy MSH-11 in full, preserving the
  incoming processing mode (MSH-11.2) alongside the processing ID.

- **`hl7-2`** now replaces the entire MSH-9 field when
  `Builder::message_type` changes a message type. This clears stale
  repetitions and components, including a previous structure ID on v2.3
  and earlier messages.

- **`hl7-2-from-json-into-er7` and `hl7-2-from-xml-into-er7`** preserve
  unnumbered values after out-of-order fields, components, and subcomponents.
  Each such value follows the highest sibling position seen so far.

- **`hl7-2-mllp`**: the optional `jiff` dependency (feature `clock`) moves from
  0.2 to 1.0; `now()` uses the renamed `jiff::ZonedDateTime`. No `jiff` type is
  in the public API and output is unchanged, so this is a patch-level change.

### Fixed

- **`hl7-2-from-xsd-into-json-dictionary`** preserves component numbers
  when a schema skips or reorders them. Regenerate dictionaries from
  affected schemas to place each component type at its declared position.

- **`hl7-2-from-er7-into-xml`** keeps subcomponent separators as text
  inside schema-declared primitives. For example, `--schema-shape` writes
  `A&B` as `<CX.1>A&amp;B</CX.1>` for an identifier's text component.

- **`hl7-2-from-er7-into-xml`** preserves carriage returns in field text
  when the generated XML is read by a parser. Previously both CR and CRLF
  were read back as a single LF.

- The typed JSON converters preserve a pair of literal quotation marks
  through an ER7 round trip, including in repetitions and composite fields.
  Previously the converters could turn that text into an explicit null.

- **`hl7-2-from-er7-into-json`** now detects segment reordering in grouped
  messages, including ADT_A01 roles on either side of PV1. The library and
  `--require-order` also check local segment names using their emitted JSON keys.

## 2026-11-25, eleventh release

**Prepared but not published.** These changes ship in the twelfth release.

Eleven crates release. `hl7-2` takes a minor bump to 0.4.0 because it carries
the breaking changes listed below. Every crate that raises its `hl7-2`
requirement to 0.4.0 *and* exposes an `hl7_2` type in its public API
(`hl7-2-mllp`'s re-export and `v2::Message` returns,
`hl7-2-from-er7-into-xml`'s `&hl7_2::Dictionary` parameter,
`serde-hl7-v2`'s public wrapper fields, `hl7`'s `v2` re-export) takes a
minor bump too: a downstream crate still on `hl7-2` 0.3 would otherwise stop
compiling on a `cargo update`, because its `hl7_2::Message` is no longer the
type these crates take and return. `serde-hl7` re-exports `serde-hl7-v2` and
follows it to a minor bump. `hl7-2-from-xsd-into-json-dictionary` exposes no
`hl7_2` type and stays a patch. The remaining additive work ships as patch
bumps.

| Crate | Version |
|---|---|
| `hl7-2` | 0.4.0 |
| `serde-hl7-v2` | 0.2.0 |
| `serde-hl7-v3` | 0.1.2 |
| `serde-hl7` | 0.2.0 |
| `hl7-2-soap` | 0.2.2 |
| `hl7-3-soap` | 0.2.2 |
| `hl7-2-from-er7-into-json` | 0.5.3 |
| `hl7` | 0.3.0 |
| `hl7-2-mllp` | 0.3.0 |
| `hl7-2-from-er7-into-xml` | 0.8.0 |
| `hl7-2-from-xsd-into-json-dictionary` | 0.2.2 |

`hl7-3` and its breaking `FromElement` change are not part of this release.

### Changed

- **`hl7-2` (breaking)**: `Builder::new`, `Builder::with_dictionary`,
  `builder::acknowledge` and `Version::dictionary` now return `Result` instead
  of panicking if the builder's own header, a bundled dictionary file, or a
  message's MSH header were ever unusable. A caller adds `?`:
  `Builder::new(Version::V2_5)?`, `acknowledge(&message, "AA", id, ts)?.build()?`,
  `Version::V2_5.dictionary()?`. These failures cannot happen with the shipped
  files (tests load every one), but a library for clinical traffic reports
  them rather than aborting the caller (`spec/rust-checked-arithmetic` RCA-P-1).
- **`hl7-2-from-er7-into-xml` (breaking)**: `Hl7Error` gains a `Dictionary`
  variant for the bundled-dictionary failure above.
- **Workspace**: every crate now inherits the checked-arithmetic Clippy lint set
  in the root `Cargo.toml` (`[workspace.lints]`, RCA-ENF-1). Byte-offset
  arithmetic in the XML and JSON readers was replaced by reading from the
  unread remainder of the text; behaviour is unchanged.

- **License**: the license option `CC-BY-NC-SA-4.0` is replaced by
  `CC-BY-SA-4.0` in every crate, the workspace `LICENSE.md`, and
  `LICENSES/` (now `LICENSES/cc-by-sa-4.0/`). The other six licenses are
  unchanged.

### Fixed

- **`hl7-2`**: validation is stricter, so a message that passed `--strict`
  before can now fail it.
  - OBX-5 is checked when OBX-2 names `SI`, `NM`, `DT`, `TM` or `DTM`; an `NM`
    result holding `NOT_NUMERIC` used to pass.
  - `DT`, `TM` and `DTM` values are checked for calendar and clock validity
    (`20250230`, month 13, hour 24, and a fraction without seconds such as
    `2025.1` are errors).
- **`hl7-2`**: `Builder::message_type`, and so `builder::acknowledge` and
  `hl7-2-mllp`'s ACKs, no longer write MSH-9.3 for 2.1, 2.2, and 2.3, whose
  MSH-9 has no structure component; those replies used to fail the crate's
  own validation.
- **`serde-hl7-v2`**: `RedactedDiagnostic`'s `Debug` no longer prints the
  wrapped finding's detail and segment name; it writes the redacted fields, and
  a new `Display` writes `hl7_2::Diagnostic::redacted`.
- **`hl7-2-soap`, `hl7-3-soap`**: `evidence()` and `evaluate_correlated()`
  read the code and the control ID from one acknowledgement inside the SOAP
  `Body`; a split, header-only, or duplicated acknowledgement is no evidence.
  `evaluate_correlated()`'s rejection reasons are fixed strings and no longer
  quote the peer's fault or status text.
- **`serde-hl7-v2`, `serde-hl7-v3`**: every struct wrapper now deserializes
  from a non-self-describing format (`bincode`, `postcard`) as well as from
  JSON; before, such a format serialized successfully and failed to read back
  (`serde-hl7-v2` rule S17; `serde-hl7-v3` rule S14).
- **`hl7-2-from-xsd-into-json-dictionary`**: a segment field reference whose
  number is above 10,000 (`PID.99999999999`) is skipped like one with no
  number, instead of sizing the field list from it (spec §3.3).
- **`hl7-2`**: `Cardinality::UNSTATED`, the named fallback for a field the
  dictionary says nothing about (equal to `Cardinality::default()`).
- **`hl7-2`**: a dictionary's sparse position override must be a number from
  1 to 10,000 (`dictionary::MAX_POSITION`); a larger one is a
  `dictionary::Error`, where it used to size the field table from the number
  (spec §3.2).
- **`hl7-2-mllp`**: `IoTransport::receive` returns an `io::Error` instead of
  panicking when the stream's `Read` reports more bytes than the buffer it
  was given.

### Added

- **`serde-hl7-v2`**: `RedactedDiagnostic`, a serialize-only log-safe view of a
  finding (`severity`, `kind`, masked `path`, no `detail`; rule S16). It needs
  the new `hl7_2::Diagnostic::redacted_path`, so its `hl7-2` requirement is
  now 0.4.0.
- **`hl7-2`**: `hl7-v2 --redact` (`-R`) keeps message text out of `--check`
  output, `--strict` failures and other parse errors.
- **`hl7-2-soap`, `hl7-3-soap`**: `response::evaluate_correlated()`, `evidence()`,
  `AckCode` and `Evidence`. A sender can require a positive acknowledgement
  that names the control ID it sent, and tell `CA` from `AA`; `evaluate` is
  unchanged and still believes a bare 2xx.
- **`hl7-2-from-er7-into-json`**: `preserves_segment_order()` and the CLI's
  `--require-order` report, or refuse, a conversion whose JSON cannot keep
  segments in their original order (flat output, or a message with a local
  segment, where an `NTE` can move to the wrong `OBX`).
- **`hl7-2`**: `Diagnostic::redacted()` and `Kind::as_str()`, a log-safe form
  of a diagnostic that never contains text from the message
  (`spec/phi/index.md`).

### Changed (breaking)

Input that is supplied but malformed is now rejected instead of replaced by a
default or clamped (`spec/rust-checked-arithmetic`, RCA-IN-2, RCA-IN-3).

- **`hl7-2`**: `Message::insert_segment` returns `Result<&mut Segment, Error>`
  and fails with `Error::UnwritablePath` for index `0` or past the end of the
  segment list; it used to clamp to the end.
- **`hl7-2`**: a message whose MSH-12 is absent, empty, unreadable, or older
  than 2.1 is now rejected by `parse` / `parse_with_options` instead of being
  read as v2.5. New `Error::MissingVersion` and `Error::BadVersion(String)`
  (the `Error` enum is not `#[non_exhaustive]`, so exhaustive matches must
  add them). MSH-12 is required even when `Options::version` is set:
  the option only overrides which release a present, readable MSH-12 is read
  as, and never lets a message without one parse. Callers that relied on the
  v2.5 default must add MSH-12 to the message.

## 2026-11-19, tenth release

Two additive patch releases complete generic-tree round trips without changing
an existing wire shape or parser behavior.

### Added

- **`hl7-2` 0.3.3**: `Node::new` constructs an explicitly detached generic
  tree snapshot from its six public parts. The constructor preserves those
  parts verbatim and does not invent a dictionary or message attachment.
- **`serde-hl7-v2` 0.1.2**: `Node` now deserializes its documented six-key
  shape recursively. Default mode ignores unknown keys, while `Strict<Node>`
  rejects them at every depth; both require every documented field and reject
  duplicates.

### Released

`hl7-2` 0.3.3 · `serde-hl7-v2` 0.1.2

## 2026-11-15, ninth release

Maintenance release. `hl7-2` (0.3.2), `hl7-2-from-er7-into-json` (0.5.2),
`hl7-2-from-er7-into-xml` (0.7.2), `hl7-2-from-json-into-er7` (0.5.2) and
`hl7-2-from-xml-into-er7` (0.7.2) now require `er7` 0.2.2. Dependencies
refreshed; site toolchain bumped (TypeScript held at 6). No API changes.

## 2026-10-16, eighth release

Maintenance release; every crate takes a patch bump. `hl7-2-from-json-into-er7`
and `hl7-2-from-xml-into-er7` now require `er7` 0.2 (was 0.1). Dependencies
refreshed with `cargo update`, CI actions and the site toolchain bumped
(Dependabot #11-#21). No API changes.

## 2026-09-10, seventh release

Three new crates, each at its first version. Nothing already published
changes: `hl7-2` 0.3.0 and `hl7-3` 0.2.0 are the versions the new crates
depend on, and no other crate's manifest was touched.

### Added

- **`serde-hl7-v2`**: Serde support for `hl7-2`. A same-named wrapper per
  public type — `Message` (serialized as `{"version", "er7"}`: the release
  it was read as plus its ER7 text, re-parsed through `hl7-2` on the way
  back so the dictionary is resolved, never shipped), `Node` (the
  dictionary-named tree, six keys per node, `Serialize` only),
  `Diagnostic`, `Version`, `NodeKind`, `Severity`, `DiagnosticKind` —
  plus `Strict<T>` for fixture typos and `Message::seed(&options)` for
  schema mode. Two runtime dependencies, `serde` and `hl7-2`; every impl
  hand-written; `spec/` with fifteen S-numbered rules checked by
  `cargo test` against its own coverage table.
- **`serde-hl7-v3`**: Serde support for `hl7-3`. Wrappers for `Message`,
  `ControlAct`, `Element`, `Ii`, `Cd`, `Ivl`, `Pq`, `Ed`, `NullFlavor`, and
  the six RIM classes; keys are the lowerCamelCase field names, which are
  HL7® v3's own XML names wherever a field has one; `Strict<T>` nests to
  any depth. The fourteen object types are written by one `macro_rules!`
  so their shapes and strictness cannot drift. Two runtime dependencies,
  `serde` and `hl7-3`.
- **`serde-hl7`**: the umbrella. `serde_hl7::v2` and `serde_hl7::v3`, each
  behind a feature of the same name, both on by default — the shape of
  the `hl7` crate, one layer up.
- **Why these exist** — evaluated first, then built at the maintainer's
  direction: [`serde-hl7/plan.md`](serde-hl7/plan.md). The workspace's
  "no serialization framework" property (`spec/phi/index.md`) is
  unchanged for the fourteen existing crates; these three are the opt-in
  bridge, the same pattern `serde-er7` uses over `er7`.

### Released

`serde-hl7` 0.1.0 · `serde-hl7-v2` 0.1.0 · `serde-hl7-v3` 0.1.0

## 2026-09-09, sixth release

Two **patch** bumps of the `hl7` umbrella crate alone, three minutes
apart, carrying no code change. Recorded here after the fact, on
2026-09-10, when the accuracy sweep that followed the seventh release
found them on crates.io with no changelog entry and no tag: the runbook
in [`spec/release-process/index.md`](spec/release-process/index.md)
requires both; this entry closes the first half of that gap, and the
tags `hl7-v0.2.1` (on `8c622b2`) and `hl7-v0.2.2` (on `dc80f52`), cut
2026-09-13 after verifying each published package's `Cargo.toml`,
`src/lib.rs`, and `README.md` byte-identical to that commit's, close the
second.

### Changed

- **`hl7`'s crates.io description wording**, from "HL7® implementation
  using Rust" to "HL7® message tooling implementation using Rust", so
  the umbrella's listing reads as tooling for HL7 messages rather than as
  an implementation of HL7 itself — commit `dc80f52`, "Improve name
  distinction", which also aligned `hl7/README.md` and the root
  `README.md` title.

### Released

`hl7` 0.2.1 · `hl7` 0.2.2

## 2026-08-29, fifth release

Every crate takes a **minor** bump, not a patch — the MSRV change below is,
by this document's own rule two paragraphs up, always a breaking change.

### Changed

- **MSRV raised from N-3 to N-2**: current stable is 1.98.0, so the floor
  moves from 1.95 to 1.96 —
  [`spec/rust-msrv-n-minus-2/index.md`](spec/rust-msrv-n-minus-2/index.md).
  The mechanism changed with the number: `rust-version` now lives once, in
  the root `Cargo.toml`'s `[workspace.package]`, and every member inherits
  it as `rust-version.workspace = true` instead of declaring its own
  literal value. Verified rather than assumed: `cargo metadata` confirms
  all fourteen crates resolve to `1.96`, `cargo package` confirms the
  published manifest carries a literal `rust-version = "1.96"` (not the
  workspace reference, which would be meaningless outside this repository),
  and `cargo +1.96 check --workspace --all-targets` is clean with no code
  changes needed.

### Fixed

- **A `BrokenPipe` race in `hl7-2`'s own test suite**, which ships inside
  the published package. The integration test helper wrote a message to
  the CLI's stdin and unwrapped the result; the specific test that hit it
  passes deliberately bad usage, which makes the CLI exit before reading
  stdin at all, so the write raced the child closing its end of the pipe.
  Whether it failed was decided by process scheduling, not by anything the
  test controlled — which is why it passed locally every time and only
  once, in CI. The fix stops treating that write's failure as fatal: a
  `BrokenPipe` there means the child didn't want the input, which is the
  exact scenario under test, not an infrastructure failure.

### Released

`hl7` 0.2.0 · `hl7-2` 0.3.0 · `hl7-3` 0.2.0 · `hl7-2-derive` 0.2.0 ·
`hl7-3-derive` 0.2.0 · `hl7-2-mllp` 0.2.0 · `hl7-2-soap` 0.2.0 ·
`hl7-3-soap` 0.2.0 · `hl7-2-xml-lite-helper` 0.2.0 ·
`hl7-2-from-er7-into-xml` 0.7.0 · `hl7-2-from-xml-into-er7` 0.7.0 ·
`hl7-2-from-er7-into-json` 0.5.0 · `hl7-2-from-json-into-er7` 0.5.0 ·
`hl7-2-from-xsd-into-json-dictionary` 0.2.0

## August 2026 and earlier

The fourth release back to the workspace's founding are in
[`CHANGELOG-2026-08.md`](CHANGELOG-2026-08.md).

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
