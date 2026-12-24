[hl7-rust](../../README.md) → spec → Architecture decisions

# Architecture decision records

This document records the cross-cutting architectural decisions that govern the
HL7® for Rust workspace. Each entry states the context, the decision, and the
consequences. Per-crate `spec/index.md` files and workspace policy specs under
[`spec/`](../) remain normative for exact behavioral rules.

## Contents

- [ADR-001: Layered single-purpose crates with per-crate manifests](#adr-001-layered-single-purpose-crates-with-per-crate-manifests)
- [ADR-002: Degrade to positional names rather than rejecting unmodelled HL7® v2 content](#adr-002-degrade-to-positional-names-rather-than-rejecting-unmodelled-hl7-v2-content)
- [ADR-003: Asymmetric forward and reverse format converters](#adr-003-asymmetric-forward-and-reverse-format-converters)
- [ADR-004: Zero-loss on-demand ER7 storage, distinct null, and line trimming](#adr-004-zero-loss-on-demand-er7-storage-distinct-null-and-line-trimming)
- [ADR-005: Opt-in, format-agnostic Serde bridges without Serde in core crates](#adr-005-opt-in-format-agnostic-serde-bridges-without-serde-in-core-crates)
- [ADR-006: I/O-free and runtime-free MLLP and SOAP transport crates](#adr-006-io-free-and-runtime-free-mllp-and-soap-transport-crates)
- [ADR-007: Diagnostic detail by default paired with log-safe redaction APIs](#adr-007-diagnostic-detail-by-default-paired-with-log-safe-redaction-apis)
- [ADR-008: Standalone fuzz workspaces outside the main Cargo workspace](#adr-008-standalone-fuzz-workspaces-outside-the-main-cargo-workspace)
- [ADR-009: Defense-in-depth verification via 100% coverage, mutation tracking, and checked arithmetic](#adr-009-defense-in-depth-verification-via-100-coverage-mutation-tracking-and-checked-arithmetic)
- [ADR-010: Whole-message redaction in a crate of its own that masks by default](#adr-010-whole-message-redaction-in-a-crate-of-its-own-that-masks-by-default)

## ADR-001: Layered single-purpose crates with per-crate manifests

- **Context.** Healthcare adopters audit dependency trees line by line, and most
  deployments only need one layer (ER7 syntax, v2 parsing, MLLP framing, one
  conversion direction, or opt-in Serde serialization). Meanwhile, all nineteen
  workspace members share one Minimum Supported Rust Version (MSRV) floor.
- **Decision.** Keep one flat directory per crate with per-crate editions,
  feature sets, and dependency lists, and share no `[workspace.dependencies]`
  table. Inherit only `[workspace.package] rust-version` (current stable minus
  two releases) and `[workspace.lints.clippy]` across all members. Keep
  [`hl7`](../../hl7/Cargo.toml) and [`serde-hl7`](../../serde-hl7/Cargo.toml)
  as thin re-export umbrellas with separate `v2` and `v3` modules.
- **Consequences.** Consumers pull only the layer they ask for (`hl7-core` depends
  only on `er7-core`, and `hl7-2-mllp` with `--no-default-features` has zero
  dependencies). Bumping the MSRV updates one line in the root `Cargo.toml` and
  the CI `msrv` job, while per-crate releases remain independent. See
  [`spec/rust-msrv-n-minus-2/index.md`](../rust-msrv-n-minus-2/index.md) and
  [`AGENTS.md`](../../AGENTS.md).

## ADR-002: Degrade to positional names rather than rejecting unmodelled HL7® v2 content

- **Context.** HL7® v2 defines well over a hundred segments and roughly eighty
  message structures, and real hospital feeds routinely add vendor Z-segments
  and local field extensions. Rejecting unrecognized segments or structures by
  default would drop clinical messages.
- **Decision.** An unmodelled segment, field, data type, structure, or release
  difference costs a *name* (falling back to positional names such as `PID.34` or
  a flat segment list with a warning diagnostic), never a *value*. Callers that
  require schema-validated input opt in to `Options::strict`, which turns
  error-severity validation findings into parse failures while still treating
  coverage warnings as non-fatal.
- **Consequences.** Every syntactically valid ER7 message with a usable MSH
  header parses, exposes every value by path, and round-trips byte for byte.
  Conforming feeds can enforce error-level rules with `Options::strict`, while
  [`RFC.md`](../../RFC.md) §2 keeps open whether a stricter unknown-segment mode
  is ever warranted. See [`spec/conformance/index.md`](../conformance/index.md)
  and [`hl7-core/spec/v2/index.md`](../../hl7-core/spec/v2/index.md).

## ADR-003: Asymmetric forward and reverse format converters

- **Context.** The workspace converts ER7 to and from both v2.xml and typed
  JSON. Duplicating v2.5 data-type and structure tables across four crates
  invites drift, whereas dropping position suffixes breaks round-tripping.
- **Decision.** The forward converters
  ([`hl7-2-from-er7-into-xml`](../../hl7-2-from-er7-into-xml/spec/index.md) and
  [`hl7-2-from-er7-into-json`](../../hl7-2-from-er7-into-json/spec/index.md))
  read segment field types, composite components, and message-structure grammars
  from `hl7_core::v2::Dictionary` and emit element or key names ending in the 1-based
  numeric position (such as `XPN.1` or `PID.5`). The reverse converters
  ([`hl7-2-from-xml-into-er7`](../../hl7-2-from-xml-into-er7/spec/index.md) and
  [`hl7-2-from-json-into-er7`](../../hl7-2-from-json-into-er7/spec/index.md))
  carry no dictionary and rebuild ER7 solely from the number after each name's
  last `.` (identifying groups by the `.` inside `{structure}.{group}` names,
  while forward converters strip `.` from segment keys).
- **Consequences.** Forward converters support custom vendor dictionaries and
  XML schema mode with zero duplicated tables, and reverse converters stay small
  and dictionary-free. The naming invariant is coupled across the forward and
  reverse pairs and verified by round-trip tests.

## ADR-004: Zero-loss on-demand ER7 storage, distinct null, and line trimming

- **Context.** HL7® v2 distinguishes an absent field (`||`, meaning "not sent")
  from an explicit null (`""`, meaning "delete the value on file"), and real
  feeds vary in trailing whitespace, BOMs, and line endings (`\r`, `\n`, `\r\n`).
- **Decision.** `hl7-core` delegates ER7 encoding to
  [`er7-core`](https://crates.io/crates/er7-core), named `er7` in code,
  which retains segment bytes as sent and decodes escape sequences on demand so
  unmodified messages round-trip byte for byte and `Repetition::is_null` stays
  distinct from empty fields and literal `\X2222\` data. Before parsing, `hl7-core`
  and the forward converters strip a leading UTF-8 BOM, normalize line endings to
  `\r`, trim Unicode `White_Space` around each segment line, and drop blank
  lines.
- **Consequences.** Rendering an unmodified message is largely a byte copy, the
  explicit null survives every parser, builder, and converter boundary, and
  indented or `\n`-separated inputs parse cleanly. Callers that need exact
  leading or trailing segment-line whitespace preserved can call `er7-core` directly.
  See [`hl7-core/spec/v2/index.md`](../../hl7-core/spec/v2/index.md) §2.1 and
  [`spec/conformance/index.md`](../conformance/index.md#hl7-v2-encoding).

## ADR-005: Opt-in, format-agnostic Serde bridges without Serde in core crates

- **Context.** Some downstream callers serialize parsed HL7® values to JSON,
  YAML, or CBOR through Serde, while other callers forbid serialization
  frameworks or proc-macro dependencies in their audited parser dependency tree.
- **Decision.** Keep `serde` out of all fourteen parsing, transport, and
  conversion crates, and provide Serde support in three separate bridge crates
  ([`serde-hl7`](../../serde-hl7/Cargo.toml),
  [`serde-hl7-v2`](../../serde-hl7-v2/spec/index.md), and
  [`serde-hl7-v3`](../../serde-hl7-v3/spec/index.md)). Each bridge crate has
  only two runtime dependencies (`serde` with `default-features = false` and
  the wrapped crate), hand-writes `Serialize`/`Deserialize` without
  `serde_derive`, and enforces that constraint with a manifest-reading test.
- **Consequences.** Callers who do not add `serde-hl7*` never pull in `serde`,
  while Serde users can switch formats freely and use `Strict<T>` to reject
  typos in fixtures. See [`spec/phi/index.md`](../phi/index.md).

## ADR-006: I/O-free and runtime-free MLLP and SOAP transport crates

- **Context.** Hospital interfaces differ on sockets, TLS providers (such as
  `rustls` with `X25519MLKEM768` per
  [`spec/post-quantum-cryptography/inventory.md`](../post-quantum-cryptography/inventory.md)),
  HTTP stacks, and async vs. blocking runtimes.
- **Decision.** Keep MLLP and SOAP strictly at the framing and envelope layers
  with no sockets, no HTTP client or server, no TLS library, and no async
  runtime. `hl7_2_mllp::Framer` operates over caller-pushed byte slices,
  `IoTransport<S>` wraps any caller-supplied `S: Read + Write`, and
  [`hl7-2-soap`](../../hl7-2-soap/spec/index.md) /
  [`hl7-3-soap`](../../hl7-3-soap/spec/index.md) parse and emit SOAP 1.1 text
  only.
- **Consequences.** Transport crates stay small, synchronous, and composable with
  any TLS or HTTP stack the deploying organization approves, while the caller
  owns TLS, peer authentication, timeouts, retries, and connection pooling. See
  [`hl7-2-mllp/spec/index.md`](../../hl7-2-mllp/spec/index.md) and
  [`spec/threat-model/index.md`](../threat-model/index.md).

## ADR-007: Diagnostic detail by default paired with log-safe redaction APIs

- **Context.** Errors such as `BadValue` and validation diagnostics such as
  `ValueFormat`, `SegmentUnknown`, and `StructureUnknown` can quote message
  content, creating a path for protected health information (PHI) to enter logs
  if callers format errors verbatim.
- **Decision.** Retain offending text in default `Error` and `Diagnostic`
  variants for feed debugging, and provide explicit log-safe redaction APIs
  (`Diagnostic::redacted()`, `hl7 v2 --check --redact`,
  `serde_hl7_v2::RedactedDiagnostic`, and `response::evaluate_correlated` /
  `evaluate_correlated_with_root` in the SOAP crates) alongside a complete
  inventory of every escaping error variant.
- **Consequences.** Debugging malformed feeds keeps concrete context when run
  interactively, while production log pipelines have documented, tested
  redacted paths. See [`spec/phi/index.md`](../phi/index.md) and
  [`RFC.md`](../../RFC.md) §3.

## ADR-008: Standalone fuzz workspaces outside the main Cargo workspace

- **Context.** `cargo-fuzz` and `libfuzzer-sys` require nightly sanitizer
  instrumentation, whereas the main Cargo workspace enforces a stable N−2 MSRV
  floor via `cargo check --workspace --all-targets`.
- **Decision.** Place every fuzz target in its own `<crate>/fuzz/` directory
  with an empty `[workspace]` table in its `Cargo.toml`, excluded from the root
  `Cargo.toml` `members` list.
- **Consequences.** Workspace MSRV, Clippy, test, and coverage commands remain
  100% stable-toolchain compatible while ten untrusted-input crates maintain
  standalone `cargo-fuzz` targets. See [`spec/rust-fuzz/index.md`](../rust-fuzz/index.md)
  and [`spec/rust-msrv-n-minus-2/index.md`](../rust-msrv-n-minus-2/index.md).

## ADR-009: Defense-in-depth verification via 100% coverage, mutation tracking, and checked arithmetic

- **Context.** In clinical messaging, silent arithmetic wrap, truncation,
  untested error paths, or unverified test assertions can misroute or alter a
  patient record without crashing.
- **Decision.** Enforce four complementary layers across the workspace:
  `#![forbid(unsafe_code)]` in every library, binary, and workspace example;
  workspace Clippy lints banning plain operators, `as` conversions, panicking
  methods, and `#[allow]` in production code plus `overflow-checks = true` in
  release builds; 100% distinct shipped source line coverage on every push and
  pull request; and scheduled weekly `cargo-mutants` runs bounded by an explicit
  accepted-survivor list.
- **Consequences.** Regressions in error paths, bounds checks, or test
  assertions fail CI mechanically, while each accepted equivalent mutant or
  checked-arithmetic exception is documented by name and reason. See
  [`spec/rust-checked-arithmetic/index.md`](../rust-checked-arithmetic/index.md),
  [`spec/test-coverage/index.md`](../test-coverage/index.md), and
  [`spec/mutation-testing/index.md`](../mutation-testing/index.md).

## ADR-010: Whole-message redaction in a crate of its own that masks by default

- **Context.** People log whole messages, and several projects had each written
  a redactor for that. Most of them trusted text for where it stood in the
  message, so a line break in a note could put patient details in a log.
- **Decision.** Bring `hl7-2-redact` into the workspace as the one place this
  is done. It masks every value that a policy does not name, keeps a segment
  name only if HL7 defines it or the policy names it, and masks a message whole
  if its header is damaged. It depends on nothing, not even `er7`, because it
  has to handle text that a parser would reject.
- **Consequences.** The workspace now has a redaction function, which
  [`spec/phi/index.md`](../phi/index.md) had ruled out. It is for logs only:
  de-identification remains out of scope, because whether a data set is
  anonymous is a judgement and not a property of code. See
  [`hl7-2-redact/spec/index.md`](../../hl7-2-redact/spec/index.md).

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
