# Tasks archive, late December 2026

Completed entries moved verbatim out of [`tasks.md`](tasks.md) on 2026-12-29 to keep it inside its size budget ([`spec/docs-budget-and-links/`](spec/docs-budget-and-links/index.md)). Earlier entries are in [`tasks-archive.md`](tasks-archive.md), [`tasks-archive-2026-11.md`](tasks-archive-2026-11.md), and [`tasks-archive-2026-12.md`](tasks-archive-2026-12.md).

### Other December 26 audit follow-ups

- [x] **A3–A6** (2026-12-28) `bin/check-container` and eight self-tests
      passed, including wrong signer, blob and provenance checks, archive
      selection, and failed writes. CI receives ephemeral public keys via
      job outputs. Offline Trivy rescans of 0.6.0 passed on both archives
      (31 Cargo packages on amd64, 30 on arm64). The arm64 Podman test
      wrote to tmpfs and verified a changed PID-8 after remounting.
- [x] **A9, A15** Documented XML fidelity limits and the tree API's
      `<escape>` precondition. `xml_round_trip_limitations` reproduces the
      blank repetition and literal hex collisions in grouped and flat XML.
- [x] **A10, A12–A14** Corrected the CLI diagnostics destination, framer
      EOF, file replacement, and optional cargo-deny guidance. The CLI
      file test checks status 2 and the MLLP examples exchanged an AA.

### Completed release and audit items (2026-12-27 to 2026-12-28)

- [x] **Thirtieth release** (2026-12-27, maintainer directed). Published
      the six crates in [the changelog](CHANGELOG.md#2026-12-27-thirtieth-release)
      from `3be6157` with signed tags on all three mirrors. CI `52036746748`,
      security `52036746735` and container `52036746783` passed. Verified each
      downloaded crate against its local archive. Updated `er7-core` to 0.1.1
      in the lockfile. The cooldown exception applied only to these commands.
- [x] **Debian APT package, GPG-signed repository, and `cargo-dist`**
      (2026-12-27): standardized on `bin/cargo-dist-apt`
      ([`spec/debian-apt-package/index.md`](spec/debian-apt-package/index.md)),
      `bin/check-apt`, `bin/apt-selftest`, `.github/workflows/apt-test.yml`,
      and the `apt-policy` CI job. Configured `[package.metadata.deb]`
      (`name = "hl7"`, `depends = "libc6"`) in `hl7-cli/Cargo.toml` and added
      `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu` (native
      runners) to `dist-workspace.toml`. Retired `bin/deb-package`,
      `bin/apt-repo`, and `hl7-rust.github.io/static/apt/` in favor of
      dedicated `hl7-rust/apt` (`https://hl7-rust.github.io/apt`, `Suites: ./`,
      `hl7-cli.asc`, signed with OpenPGP Ed25519 key
      `82BF111F447042D14B08AF68D2724C1A0E3153FD`).
- [x] Verified six CLI archives from `52037222070`, four Homebrew bottles
      and the macOS Arm install and formula tests (tap `fcafbf5`). Verified
      the live Pages deployment `52037781642` including the CLI examples.
- [x] Windows x64 validated, installed, ran and removed 0.6.2 in
      `52037635556`. Updated the open winget submission to 0.6.2 and
      verified all three submitted manifests against the tested files.
- [x] **A21 (December 22 audit)**. `attribute_errors_withhold_input`
      checks duplicate Serde v3 attribute names. The derive already
      rejects duplicate annotations. XML parsing keeps its §3.4 rule.
      `invalid_input_does_not_replace_output` checks dictionary typos and
      headerless batch fragments in all three ER7 commands. Splitting keeps
      malformed fragments for diagnosis (§9). `quote_delimiters_keep_literal_data`
      checks both conversion pairs and refused null edits.
- [x] **Audit of 2026-12-22**. All findings were fixed or tracked here before
      the file was deleted. B10, the fuzz job and remeasurement remain open.

---

## Generic quality list (archived 2026-12-30)

- [x] Property-based round-trip tests (proptest) for the v2 parser
      (2026-11-26: `hl7-2/tests/main/properties.rs`, `proptest` as a
      dev-dependency with default features off, cargo-deny and MSRV 1.98 clean;
      four properties in spec §13 — set/get returns the text written, rendered
      ER7 is a fixed point, reading arbitrary text never panics, redacted
      diagnostics carry no message text. The first run found the item below.)
- [x] **Decide whether parsing should keep a segment's trailing spaces**
      (decided 2026-11-27 by the maintainer: keep trimming each line of
      leading and trailing whitespace, all Unicode `White_Space`, after
      research found HL7® v2 treats trailing blanks as insignificant — ST/ID/IS
      "trailing blanks optional", TX "Trailing spaces should be removed", v2.5
      2.A.74/2.A.78. Spec §2.1 states the rule and the mid-segment asymmetry;
      `normalizes_before_parsing` covers non-ASCII whitespace; the
      round-trip properties now generate tab, no-break and ideographic spaces
      and assert equality up to trailing whitespace.)
- [x] Mutation testing (`cargo-mutants`) baseline and score tracking
      (2026-11-26: `.cargo/mutants.toml`, `bin/test-mutants`,
      `make test-mutants`; method, score definition, and the baseline —
      1,247 caught, 81 missed, **93.9%** — in
      [`spec/mutation-testing/index.md`](spec/mutation-testing/index.md)).
- [x] **Close or accept the 81 surviving mutants** (2026-11-27: 73 closed with
      tests — CLI unknown-option messages, pretty-printer and boundary
      cases, `clock`-feature paths, schema-mode shapes, validator date and
      value checks, sibling-depth tests for every reader — and the other 8
      accepted by name, with reasons, in `spec/mutation-testing/index.md`.
      Workspace score 99.4% (1,322 caught, 8 missed). `--all-features` is now
      part of the mutation run so feature-gated code is measured.)
- [x] **Add mutation testing to CI as a non-blocking report, or on a schedule**
      (2026-11-27: `.github/workflows/mutation.yml`, weekly and on demand,
      uploads every crate's `mutants.out` and fails if more than the 8
      accepted mutants survive. See the December comparison below for the
      subsequent runs and updated limit.)
- [x] Snapshot tests for message rendering and cross-version compatibility
      (2026-11-28). `the_cli_renders_a_v26_acknowledgement` checks the full
      tree and edited ER7 output. `message_timestamp_follows_the_declared_release`
      checks MSH-7 type, validation, and round trips across all 14 releases.
- [x] [Timing and peak memory](spec/benchmark/index.md#local-regression-and-memory-check).
      Ten cases compared under load on December 28. Seven self-tests
      and 25 Criterion smoke cases passed on December 29.
- [x] Security review checklist for new features (2026-12-03,
      `CONTRIBUTING.md`). (`cargo-deny` and SBOM
      generation already run in CI; `security.txt` landed 2026-11-27 at
      `hl7-rust.github.io/static/.well-known/security.txt`, **expiring
      2027-12-20 — refreshed 2026-12-20** — and verified served on
      2026-12-03.)
- [x] **Website selection guide and FAQ** (2026-12-15). Checked the build,
      links and anchors for `/docs/#which-crate`, the concepts glossary
      and `/help/faq/#formats` on JSON order and XML schema shape.
- [x] Browser inspector and WebAssembly pilot (2026-12-28).
      `pnpm run test:inspector` and desktop and mobile Chromium checks passed.
- [x] README badges (CI, crates.io, docs.rs, license) on each crate
      (2026-12-03).
- [x] Maintainer onboarding checklist (2026-12-03, `MAINTAINERS.md`).
- [x] ADRs for major design choices (2026-12-15,
      [`spec/architecture-decisions/index.md`](spec/architecture-decisions/index.md):
      ADR-001 through ADR-009).
- [x] Async MLLP exploration (2026-12-28). `async_receive` tests cancellation,
      interrupted reads and EOF without adding a runtime dependency.


## Thirty-first release and distribution (moved 2027-01-01)

- [x] Published the thirty-first release across all 19 workspace crates on
      2026-12-29 from `034bacb` (MSRV `1.99`, toolchain `1.101.0`,
      `CITATION.cff` `0.12.0` / `2026-12-29`) after green hosted `ci`
      (`52605573395`, all 12 jobs), `security` (`52605573327`), and
      `container` (`52605573364`): `hl7-2-xml-lite-helper` 0.3.0,
      `hl7-2-derive` 0.5.0, `hl7-3-derive` 0.5.0, `hl7-2-redact` 0.3.0,
      `hl7-2-from-json-into-er7` 0.11.0, `hl7-2-soap` 0.5.0,
      `hl7-3-soap` 0.6.0, `hl7-2-from-xml-into-er7` 0.12.0,
      `hl7-core` 0.3.0, `hl7-2-from-xsd-into-json-dictionary` 0.3.0,
      `hl7-fake` 0.3.0, `hl7-2-mllp` 0.9.0,
      `hl7-2-from-er7-into-json` 0.12.0, `hl7-2-from-er7-into-xml` 0.14.0,
      `serde-hl7-v2` 0.8.0, `serde-hl7-v3` 0.6.0, `serde-hl7` 0.8.0,
      `hl7-cli` 0.7.0, and `hl7` 0.12.0. Pushed all 19 SSH-signed
      `<crate>-v<version>` tags to GitHub, GitLab, and CodeFloe,
      dispatched `release-binaries.yml` (`52646039426`, succeeded) and
      `release.yml` (`52646057776`, succeeded) for `hl7-cli-v0.7.0`, and
      deployed `hl7-rust.github.io` (`a8ed6be`) via `make github-pages`.
- [x] Published APT for `hl7-cli-v0.7.0` on 2026-12-30 with
      `bin/cargo-dist-apt --gpg-key-id 82BF111F447042D14B08AF68D2724C1A0E3153FD --tag hl7-cli-v0.7.0`
      (`hl7-rust/apt` signed commit `855049b`: `hl7_0.7.0_amd64.deb`,
      `hl7_0.7.0_arm64.deb`, `hl7.asc`, and legacy `hl7-cli.asc`, 4 entries
      in `Packages`). Verified with `bin/check-apt --verify-repo target/apt`
      and confirmed `https://hl7-rust.github.io/apt/hl7.asc` live (`HTTP/2
      200`, Ed25519 fingerprint `82BF111F447042D14B08AF68D2724C1A0E3153FD`),
      then updated install docs (`INSTALL.md`, `SECURITY.md`,
      `MAINTAINERS.md`, `spec/debian-apt-package/index.md`, `llms.json`,
      and the website) from `hl7-cli.asc` to `hl7.asc`.
- [x] Added Windows Chocolatey (`choco`) and Scoop (`scoop`) package manager
      publishing on 2026-12-30:
      [`spec/windows-chocolatey-package/index.md`](spec/windows-chocolatey-package/index.md),
      [`spec/windows-scoop-package/index.md`](spec/windows-scoop-package/index.md),
      [`bin/choco-package`](bin/choco-package),
      [`bin/scoop-manifest`](bin/scoop-manifest),
      [`bin/publish-scoop`](bin/publish-scoop),
      [`bin/test-windows-packages`](bin/test-windows-packages) (wired into
      `ci.yml`), and
      [`.github/workflows/release-windows-packages.yml`](.github/workflows/release-windows-packages.yml).
      Created [`hl7-rust/scoop-bucket`](https://github.com/hl7-rust/scoop-bucket)
      and published signed commit `2aa7c62` (`bucket/hl7.json` for
      `hl7-cli-v0.7.0`, verified live).
- [x] Published `hl7` `0.7.0` to the Chocolatey Community Repository on
      2026-12-30 via `release-windows-packages.yml` (`52792291986`,
      `windows-latest`): verified Windows zip SHA-256 checksums, packed
      `hl7.0.7.0.nupkg`, smoke-tested `choco install` + `hl7 --version` +
      `choco uninstall`, attached `hl7.0.7.0.nupkg` and `hl7.json` to the
      `hl7-cli-v0.7.0` GitHub Release, and pushed `hl7.0.7.0.nupkg` to
      `https://push.chocolatey.org/`.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
