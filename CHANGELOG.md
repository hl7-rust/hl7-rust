# Changelog

The 19 crates version independently. Entries list dates and versions,
newest first, following
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

For `0.x`, only minor releases may break compatibility, including raising
the [MSRV](spec/rust-msrv-n-minus-2/index.md). See
[Semantic Versioning](https://semver.org/) and the
[release process](spec/release-process/index.md) for authorization,
dependency checks, tagging, and signing.

## Unreleased

- `hl7` 0.11.1 exposes `hl7-cli` 0.6.3 via `cli` or `full`.
- APT uses `hl7_*` and `hl7.asc`, retaining `hl7-cli.asc`.
- `serde-hl7-v3` rejects duplicate attribute names.
- `hl7-2-from-xsd-into-json-dictionary` leaves cyclic and unresolved dotted
  types unstated. It skips field and component references that name a
  different segment or composite.
- `hl7-core` rejects unknown dictionary settings and duplicate sparse
  positions. Remove extra metadata outside the documented dictionary
  format and correct the member at the reported path.
- `hl7-core` and the four converters respect quotation marks used as ER7
  delimiters. A literal quote pair in a leaf stays data. In these messages
  `set_null` and `hl7 v2 --null` refuse the edit.

## 2026-12-27, thirtieth release

### Changed

- **Breaking** in `hl7-2-from-json-into-er7` 0.10.0 and `hl7` 0.11.0.
  Add an arm for `Hl7Error::MisplacedValue` in exhaustive matches. The
  parsed-tree API rejects misplaced arrays and objects before they can
  become deletions. Text input still reports the offending byte offset.

### Fixed

- Both conversion pairs preserve nested nulls and blank repetitions
  beside nulls. Also affects `hl7-2-from-er7-into-json` 0.11.1,
  `hl7-2-from-er7-into-xml` 0.13.1, `hl7-2-from-xml-into-er7` 0.11.1
  and `hl7-cli` 0.6.2. The reverse converters share escape handling.
- The workspace lockfile now selects `er7-core` 0.1.1, which avoids
  rendering ordinary segments during blank-line validation.

## 2026-12-26, twenty-ninth release

`hl7-cli` 0.6.1.

### Added

- Rootless Podman `FROM scratch` OCI container packaging for the static musl
  `hl7` binary (`Containerfile`, `bin/container`, `bin/check-container`, and
  `spec/containerization-with-podman/`), running non-root (`65532:65532`) on a
  read-only root filesystem with no shell, no network, an embedded CycloneDX
  1.5 SBOM, SLSA v1.0 provenance, OpenSSH Ed25519 bundle signing and
  verification, deterministic `SOURCE_DATE_EPOCH` builds, and zero Docker or
  Google dependencies, now documented in `hl7-cli`'s packaged README and the
  website.

## 2026-12-25, twenty-eighth release

`hl7-core` 0.2.1 and `hl7-cli` 0.6.0.

### Changed

- **Breaking:** `hl7 v2 --check` reads the edited message again. Scripts that
  edit MSH-12 should handle exit 1 for a missing or unreadable release and
  exit 2 for validation errors under the edited release. Warnings alone
  still exit 0. Use `--hl7-version` to force a particular release.

### Fixed

- `Builder::build_valid` checks the final MSH-12 and uses its dictionary
  unless the caller supplied an override. Previously an edit could leave
  the builder validating against the original release.
- Validation reports malformed segment IDs as errors even without a
  structure grammar. Well-formed local Z-segments remain valid.
- Typed reads traverse repeated fields once. The CLI avoids copying the
  whole batch when selecting messages.
- Local CI includes binary tests, skips Cargo for documentation and site
  changes, and reports invalid comparisons. Mirror tests in a linked
  worktree leave the parent repository's Git settings alone.

## 2026-12-25, twenty-seventh release

`hl7-cli` 0.5.0.

### Security

- **Breaking:** `hl7 v2 --redact` hides patient data in every output. Before, the
  tree, `--query`, and `--er7` still printed it, and only `--check` and error
  messages were redacted. They now show the message as `hl7-2-redact` masks it:
  the header's sender, receiver, date, type, processing ID, and version are kept,
  and every other value is `***`. A message that cannot be masked safely is an
  error, and none of it is printed. **To move over:** a script that needs the
  values must drop `--redact`.

## 2026-12-24, twenty-sixth release

`hl7-core` 0.2.0, `hl7-fake` 0.2.0, `hl7-2-mllp` 0.8.0, `serde-hl7-v2` 0.7.0,
`serde-hl7-v3` 0.5.0, `serde-hl7` 0.7.0, `hl7-2-from-er7-into-json` 0.11.0,
`hl7-2-from-er7-into-xml` 0.13.0, `hl7-2-from-json-into-er7` 0.9.0,
`hl7-2-from-xml-into-er7` 0.11.0, `hl7` 0.10.0, `hl7-cli` 0.4.1,
`hl7-2-derive` 0.4.2, and `hl7-3-derive` 0.4.1.

### Changed

- **Breaking:** the ER7 layer is now [`er7-core`](https://crates.io/crates/er7-core)
  0.1 instead of `er7` 0.5. It is the same code, still re-exported as `er7`, and
  no function, message, or output changed. **To move over:** raise the versions.
  If you also depend on `er7` directly and pass its types to these crates, use
  `er7` 0.6 or later, or `er7-core` 0.1. The types are now also the ones that
  `er7-redact` 0.8 and `serde-er7` 0.7 and later use.
- Crates that expose `hl7-core` or `er7` types take a minor version for that
  reason alone. The two derive crates only name the new version in their
  documentation.

### Security

- `hl7`: a message can no longer control the terminal it is shown on. Control
  characters, and the Unicode characters that reorder text, are escaped, such as
  `\u{1b}`, in the tree, in `--check`, in error messages, and in everything else
  that goes to a terminal. Before, a crafted value could clear the screen, change
  its colors, or be shown as a different value. Files and pipes still get the
  exact text from `--query`, `--er7`, and `hl7 convert`.

### Fixed

- `hl7 v2 --redact`: the help says that it covers `--check` and error messages
  only. The tree, `--query`, and `--er7` still show message text.

## 2026-12-24, twenty-fifth release

`hl7-cli` 0.4.0.

### Changed

- **Breaking:** `hl7 fake` makes new messages each run. Before, every run
  without `--seed` used seed 0 and gave the same ones. It now takes a random
  seed and prints it on standard error; add `--seed` with that number, and the
  same options, to repeat the run exactly. For the old output, use `--seed 0`.

## 2026-12-24, twenty-fourth release

`hl7-2-soap` 0.4.0, `hl7-3-soap` 0.5.0, and `hl7` 0.9.0, which re-exports
them.

### Changed

- **Breaking:** both SOAP crates accept each message in one form, the one their
  WSDL describes. A v2.xml or v3 message goes directly in the `Body`; ER7 text
  goes in `SendHL7Message/hl7Message`. `Envelope::payload` refuses anything
  else with a 400 that says where the message belongs. Before, a v3 or v2.xml
  message in the wrapper the WSDL asked for was refused with an unclear
  reason, or acknowledged without being read. **To move over:** a client
  generated from the old WSDL to send ER7 text keeps working; generate any
  other again.
- **Breaking:** `wsdl::for_address` and `for_address_in` take what the interface
  accepts: `Carriage::Er7` or `Carriage::V2Xml(&structures)` for v2, and the
  list of interactions for v3. They return a `Result`: an empty list is an
  error.
- **Breaking:** `message::er7` no longer reads ER7 text in any other element,
  and `hl7_3_soap::wsdl::OPERATION` is gone.
- `message::wrap_er7` writes the namespace the WSDL names, and the new
  `wrap_er7_in` takes your own.

### Fixed

- Client generators can use both WSDLs. The v3 one named an acknowledgement it
  never declared, so .NET's `dotnet-svcutil` made no client from it. The v2 one
  put the reply's `Status` in the wrong namespace, so a .NET client read it as
  empty.

## 2026-12-23, twenty-third release

`hl7-core` 0.1.2, `hl7-2-from-json-into-er7` 0.8.6,
`hl7-2-from-xsd-into-json-dictionary` 0.2.7, and `hl7-cli` 0.3.1.

### Fixed

- Converting JSON to ER7 is an error when a list or object stands where one
  value belongs, such as `"PID.10": [["a", "b"], "c"]`. Before, the values
  were lost, and `""` in their place told the receiver to delete the field.
- A dictionary made from HL7® XML schemas keeps the segments of an
  `xsd:choice` or a nested `xsd:sequence`. Before, they were left out, so a
  valid order did not match its structure.
- A dictionary that states a name twice is an error naming it. Before, one of
  the two was used without a warning.

### Changed

- `er7` 0.5.4. The website uses TypeScript 7.1 and Svelte 5.63.

## 2026-12-23, twenty-second release

`hl7` 0.8.0, `hl7-cli` 0.3.0, `hl7-fake` 0.1.1, `hl7-2-from-json-into-er7` 0.8.5,
`hl7-2-from-xml-into-er7` 0.10.5, `hl7-2-soap` 0.3.4, `hl7-3-soap` 0.4.4,
`hl7-2-xml-lite-helper` 0.2.5, `hl7-core` 0.1.1, and `hl7-2-derive` 0.4.1.

### Changed

- **Breaking:** `hl7 fake` without `--type` takes every message type in turn,
  not only `ADT^A01`. For admissions alone, add `--type ADT^A01`.
- **Breaking:** `hl7`'s `full` no longer includes `mllp-noncompliance`, which
  made MLLP framing lenient by default. A stray end byte inside a message could
  then cut it short without an error. If a sender leaves out the final carriage
  return, use `Tolerance::lenient()` for it, or name the feature.
- `hl7` has a feature `derive-v3`, for `#[derive(FromElement)]`; `full`
  includes it.

### Fixed

- `hl7 fake`, `hl7 v2 --er7`, and the conversions to ER7 showed only each
  message's last segment in a terminal, because the carriage returns made the
  segments overwrite each other. A terminal now gets one segment per line;
  files and pipes get ER7 as before.
- Converting JSON or XML back to ER7 no longer refuses a long message, such as
  one of 40,000 observations. Only the empty values that fill gaps count
  toward the limit, now 1,000,000.
- SOAP faults and `hl7_2_soap::message::wrap_er7` always write well-formed XML.
  A character XML cannot carry becomes U+FFFD in a fault, and an HL7® hex escape
  in a wrapped message.
- Struct mode no longer flattens a value that has parts. A `String` for all of
  `PID-5`, read and written back, turned `SMITH^JOHN` into `SMITH\S\JOHN`. An
  unedited value now stays as it was, and an edit that would flatten the parts
  is refused.
- Validation and strict mode no longer refuse a message only because the
  dictionary lacks one of its segments, such as `RXO` in a v2.5 order. The
  mismatch is now a warning.
- `hl7 v2 --er7` warns when it leaves out batch segments.
- `-o` replaces an existing file whole or not at all, so editing a file in
  place cannot lose it when a write fails. This uses a brief temporary file
  beside it, with the same permissions.
- Converting XML to ER7 is an error when a value holds an `<escape>` element.
  Before, the whole value was lost.
- An apostrophe in a processing instruction inside a `DOCTYPE` no longer makes
  the document unreadable.
- `#[hl7("Z_1-1")]`, which always failed at run time, is a compile error.
- `hl7 convert er7-to-json` and `er7-to-xml` accept `-d`, which `--help`
  already showed.
- `hl7-fake` writes ZIP codes with all five digits.
- `hl7 … -o -` writes to standard output, not to a file named `-`, and a
  failure exits 1 even when standard error is closed.
- The Rust documentation, two specifications, and five website pages show the
  current crate versions; `bin/check-docs` now checks them.
- `bin/ci-local`, and so the pre-push hook, fails when a step fails.

## 2026-12-23, twenty-first release

`hl7-2-redact` 0.2.0, new to this workspace, and `hl7` 0.7.1.

### Added

- `hl7-2-redact` joins from its own repository, with its history. It masks an
  HL7® v2 message before it is logged. `hl7` includes it by the feature
  `redact`.
- `Policy::keep_segment_name`, `is_standard_segment_name`, and
  `Refusal::UnusableDelimiters`.

### Changed

- **Breaking:** `hl7-2-redact` masks `MSH-10` by default, because some senders
  build it from a patient's number. Add `.accept("MSH", [10])` to keep it.
- **Breaking:** Z-segment names are masked unless the policy names them.
- **Breaking:** `Refusal` is `#[non_exhaustive]`, and
  `ROUTING_METADATA_MSH_FIELDS` has nine fields.
- `hl7-2-redact` takes this workspace's seven licences.

### Security

- `hl7-2-redact` 0.1.0 could leave patient details in its result. Upgrade.
  - The first item on every line was kept, so a line break in a note let its
    next words through. Now it must be a segment name.
  - A stray character after `MSH` was taken as the separator, which could let
    whole segments through. Now the message is masked whole.
  - A line starting `MSH` inside a note kept its routing fields. Now only a
    batch may have a second header.
  - `Policy::accept_all()` with something rejected returned unreadable text
    unchanged. Now it is masked.

## 2026-12-23, twentieth release

New patch versions: `hl7-2-xml-lite-helper` 0.2.4, `hl7-2-soap` 0.3.3,
`hl7-3-soap` 0.4.3, `hl7-2-from-json-into-er7` 0.8.4, and
`hl7-2-from-xml-into-er7` 0.10.4. The other crates named here carry these
changes in the versions listed under 2026-12-22, which were published with
them.

### Changed

- **Breaking:** `hl7-core` refuses to write a `Vec<T>` where it would move a
  value to another repetition or segment. `Vec<Option<T>>` is new and keeps
  every position.
- **Breaking:** `hl7-2-from-er7-into-xml`'s `xml::segment_to_node` takes a
  padding limit and returns a `Result`; `Hl7Error` gains `TooMuchPadding`.
- `hl7-2-from-json-into-er7` and `hl7-2-from-xml-into-er7` refuse a later
  header segment that does not declare the message's field separator.
- `hl7-2-xml-lite-helper` deprecates `Error::Unclosed` and
  `Error::Mismatched`; both cases are now `Error::Malformed`.

### Fixed

- Converting JSON or XML back to ER7 keeps the delimiters of every `FHS`,
  `BHS`, and `MSH`, not only the first, and no longer changes a value whose
  literal escape character comes before a formatting sequence or spells a
  hex escape. A formatting sequence now wins over text that resembles one.

### Security

- `hl7-2-mllp` examines each byte of a frame once, however small the reads.
- `hl7-2-soap` and `hl7-3-soap` refuse anything after the envelope or
  response, treat a `Fault` anywhere as a rejection, and accept a correlated
  acknowledgement only when it names one message.
- `serde-hl7-v2`, `serde-hl7-v3`, and `hl7-2-xml-lite-helper` errors no longer
  quote the input.
- `hl7-core`'s structure matcher uses memory in proportion to the message,
  and `hl7-2-from-er7-into-xml` limits schema-mode padding.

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

## November 2026 and earlier

The eighth to eleventh releases are in
[`CHANGELOG-2026-11.md`](CHANGELOG-2026-11.md), the sixth and seventh in
[`CHANGELOG-2026-09.md`](CHANGELOG-2026-09.md), and the fifth back to the
workspace's founding in [`CHANGELOG-2026-08.md`](CHANGELOG-2026-08.md).

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
