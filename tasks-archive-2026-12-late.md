# Tasks archive, late December 2026

Completed entries moved verbatim out of [`tasks.md`](tasks.md) on 2026-12-29 to keep it inside its size budget ([`spec/docs-budget-and-links/`](spec/docs-budget-and-links/index.md)). Earlier entries are in [`tasks-archive.md`](tasks-archive.md), [`tasks-archive-2026-11.md`](tasks-archive-2026-11.md), and [`tasks-archive-2026-12.md`](tasks-archive-2026-12.md).

### Other [December 26 audit](docs/audits/2026-12-26.md) follow-ups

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

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
