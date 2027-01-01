# Changelog

The 19 crates version independently. Entries list dates and versions,
newest first, following
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

For `0.x`, only minor releases may break compatibility, including raising
the [MSRV](spec/rust-msrv-n-minus-2/index.md). See
[Semantic Versioning](https://semver.org/) and the
[release process](spec/release-process/index.md) for authorization,
dependency checks, tagging, and signing.

## 2027-01-01, thirty-third release

`hl7-cli` 0.9.0, and `hl7` 0.14.0, whose `cli` feature re-exports it. The
other 17 crates are unchanged.

### Changed

- `hl7-cli`: `hl7` with no arguments now prints what `hl7 --help` prints, on
  standard output, and exits 0. It used to print the help to standard error and
  exit 2. A subcommand that is missing its own subcommand, such as `hl7
  convert`, is still a usage error.

## 2026-12-31, thirty-second release

Fixes for the [audit of 2026-12-31](docs/audits/2026-12-31.md). Several change
behavior. All 19 workspace crates are released: `hl7` 0.13.0, `hl7-core`
0.4.0, `hl7-cli` 0.8.0, `hl7-fake` 0.4.0, `hl7-2-mllp` 0.10.0,
`hl7-2-redact` 0.4.0, `hl7-2-soap` 0.6.0, `hl7-3-soap` 0.7.0,
`hl7-2-derive` 0.5.1, `hl7-3-derive` 0.6.0, `hl7-2-xml-lite-helper` 0.3.1,
`hl7-2-from-er7-into-json` 0.13.0, `hl7-2-from-er7-into-xml` 0.15.0,
`hl7-2-from-json-into-er7` 0.12.0, `hl7-2-from-xml-into-er7` 0.13.0,
`hl7-2-from-xsd-into-json-dictionary` 0.3.1, `serde-hl7` 0.9.0,
`serde-hl7-v2` 0.9.0, and `serde-hl7-v3` 0.7.0.

**To move over:** raise the version requirements, and read the breaking
changes below. `hl7-core` types in public APIs are now those of 0.4.

### Changed (breaking)

- `hl7-core`: struct mode reads a scalar only from the position that it writes
  to. A later segment or repetition is no longer read in its place.
- `hl7-core`: v3 text that holds markup is not read with words missing.
  Readers give `None`, and struct mode (with `hl7-3-derive`) gives
  `Error::InvalidValue`.
- `hl7-core`: `builder::acknowledge`, and so `hl7-2-mllp`, returns
  `Error::MissingField` for a message with no MSH-10. MSA-2 echoes MSH-10 as
  received.
- `hl7-2-from-json-into-er7`: a plain value where a segment or group belongs
  is an error, instead of being lost.
- `hl7-2-from-xml-into-er7`: text that conversion would drop is an error, with
  its byte offset.
- `hl7-2-soap`, `hl7-3-soap`: a response that begins as markup and is not
  well-formed XML is rejected, not accepted.
- `hl7-cli`: an unknown `--inherits` release is a usage error.
- `hl7-2-redact`: `MSH-7`, `MSH-9`, `MSH-11`, and `MSH-12` are masked when they
  do not have their type's form, so that a separator too many or too few after
  `MSH-3` no longer publishes a neighboring field. A sender's nonstandard date,
  type, processing ID, or version in these fields now shows as `***`.

### Changed

- `hl7-core`: writing back values read through struct mode keeps their
  spelling, and an explicit null. Value-format findings on v2.5 fields with
  unverified types are warnings; dictionaries accept an `unverified` member.
- `hl7-2-redact`: a header whose delimiters cannot be trusted, or whose line
  holds a control character or line separator, is masked whole, with
  `Refusal::ControlCharacterInHeader` for the latter. A field that runs into
  another segment, and the rest of its line, is masked.
- `serde-hl7-v2`: serializing a `Message` whose header could not be read back
  is an error.
- `serde-hl7-v2`, `serde-hl7-v3`: struct fields may be keyed by field index.
- `hl7-cli`: `er7-to-json` and `er7-to-xml` warn when they leave out batch
  segments.

### Fixed

- `serde-hl7-v2`, `serde-hl7-v3`: errors withhold quoted values also for error
  types that escape or wrap their text.
- `hl7-2-mllp`: the `Debug` forms of `Framer` and `IoTransport`, and the
  listener example's log, hold no message bytes.
- `hl7-2-from-er7-into-json`, `-xml`: white-space characters that the header
  declares as encoding characters are kept.
- `hl7-2-from-xsd-into-json-dictionary`: the published v2.xml file layout is
  read, a passed limit is named, and control characters are escaped in errors.
- `hl7-core`: a required segment missing inside a group is reported as
  missing, and dictionary loading time stays proportional to the document.
- `hl7-2-xml-lite-helper`: nesting uses no call stack.
- `hl7-cli`: a leftover temporary file no longer blocks a write, a new one is
  owner-only until it gets the target's permissions, and file names are escaped
  on standard error.

### Project checks

- The minimum-Rust checks use the minimum compiler. CI tests `hl7-2-mllp` with
  its default features, and an interoperability step fails if its test does not
  run.
- The pre-push hook refuses commits that differ from the tree it tested,
  other than one of its directories.
  Changed mode keeps unpushed commits.
- The container, mutation, inspector, docs, and release checks are stricter, and
  fuzz targets start from committed seeds.

## 2026-12-29, thirty-first release

All 19 workspace crates take a breaking `0.x` minor bump for the raised MSRV
floor (`hl7` 0.12.0, `hl7-core` 0.3.0, `hl7-cli` 0.7.0, `hl7-fake` 0.3.0,
`hl7-2-mllp` 0.9.0, `hl7-2-redact` 0.3.0, `hl7-2-soap` 0.5.0, `hl7-3-soap`
0.6.0, `hl7-2-derive` 0.5.0, `hl7-3-derive` 0.5.0, `hl7-2-xml-lite-helper`
0.3.0, `hl7-2-from-er7-into-json` 0.12.0, `hl7-2-from-er7-into-xml` 0.14.0,
`hl7-2-from-json-into-er7` 0.11.0, `hl7-2-from-xml-into-er7` 0.12.0,
`hl7-2-from-xsd-into-json-dictionary` 0.3.0, `serde-hl7` 0.8.0,
`serde-hl7-v2` 0.8.0, and `serde-hl7-v3` 0.6.0).

### Added

- `hl7` 0.12.0 exposes `hl7-cli` 0.7.0 as `hl7::cli` via the `cli` or `full`
  feature; `hl7-cli` now ships a library target (`hl7_cli::run`) alongside
  the `hl7` binary.
- Browser message inspector at `/docs/inspector/` with reproducible
  `wasm32-wasip1` builds (`bin/build-site-parser`).

### Changed

- **Breaking (MSRV):** raised the workspace MSRV floor from Rust `1.98` to
  `1.99` (current stable `1.101.0` minus two releases, per
  [`spec/rust-msrv-n-minus-2/index.md`](spec/rust-msrv-n-minus-2/index.md))
  and pinned development, CI, and container toolchains to Rust `1.101.0`.
- APT uses `hl7_*` and `hl7.asc`, retaining `hl7-cli.asc`.
- `serde-hl7-v3` rejects duplicate attribute names.
- `hl7-core` rejects unknown dictionary settings and duplicate sparse
  positions. Remove extra metadata outside the documented dictionary
  format and correct the member at the reported path.

### Fixed

- `hl7-2-from-xsd-into-json-dictionary` leaves cyclic and unresolved dotted
  types unstated. It skips field and component references that name a
  different segment or composite.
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

## Earlier releases

The twelfth through nineteenth releases are in
[`CHANGELOG-2026-12-early.md`](CHANGELOG-2026-12-early.md), the eighth to eleventh in
[`CHANGELOG-2026-11.md`](CHANGELOG-2026-11.md), the sixth and seventh in
[`CHANGELOG-2026-09.md`](CHANGELOG-2026-09.md), and the fifth back to the
workspace's founding in [`CHANGELOG-2026-08.md`](CHANGELOG-2026-08.md).

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
