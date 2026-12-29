# HL7® message tooling implementation using Rust

A Cargo workspace: parse, navigate, validate, modify, and render Health
Level Seven (HL7) messages in Rust. One crate per layer, one module per
standard.

> HL7® and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
>
> This project uses the HL7® name in its package names, its organization name, and its domain, which is beyond fair use; we are requesting permission from HL7® for ways forward. The written-permission request was sent on 2026-08-25; the reply is pending.

```
er7                                    the ER7 encoding: delimiters,
                                       escapes, paths, byte-for-byte
                                       rendering, batch splitting
  |
hl7-core                               the logic, one feature per standard
  |  v2                                releases 2.1-2.9, three parsing
  |                                    modes, mutation, validation
  |  v3                                RIM backbone classes and the message
  |                                    envelope; a foundation
  |
  +-- hl7-2-derive, hl7-3-derive       struct mode (behind `derive`)
  +-- hl7-2-mllp                       transport: HL7 v2 over TCP (MLLP)
  +-- hl7-2-from-er7-into-json         format conversions
  +-- hl7-2-from-er7-into-xml
  +-- hl7-fake                         synthetic test messages
  +-- serde-hl7-v2, serde-hl7-v3       Serde support

hl7-2-xml-lite-helper                  shared minimal XML reader, used by v3,
                                       the SOAP transports (hl7-2-soap,
                                       hl7-3-soap), the reverse XML
                                       conversion, and the dictionary builder
hl7-2-from-json-into-er7, -from-xml-into-er7    reverse conversions
hl7-2-from-xsd-into-json-dictionary    v2.xml XSDs to a dictionary
hl7-2-redact                           masks a message before it is logged

hl7                                    the crate to add: all of the above
                                       libraries, by feature
serde-hl7                              serde-hl7-v2 and -v3 by feature

hl7-cli                                the one binary, hl7: hl7 v2,
                                       hl7 fake, hl7 convert
```

`er7` is [its own crate](https://crates.io/crates/er7), outside this
workspace. Everything else above is a member here.

## Crates

| crate                                                                        | what it does                                                                                                           |
| ---------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| [`hl7`](hl7) | The crate to add: `hl7::v2` and `hl7::v3` by default, everything else by feature. |
| [`hl7-core`](hl7-core) | The logic: HL7 v2 (parse, navigate, validate, modify, render) and the HL7 v3 foundation. |
| [`hl7-2-derive`](hl7-2-derive)                                               | `#[derive(FromHl7)]` / `#[derive(ToHl7)]`, behind `hl7-core`'s `derive` feature.                                          |
| [`hl7-3-derive`](hl7-3-derive)                                               | `#[derive(FromElement)]`, behind `hl7-core`'s `derive` feature.                                                           |
| [`hl7-2-mllp`](hl7-2-mllp)                                                   | MLLP: HL7 v2 framed on a TCP stream.                                                                                   |
| [`hl7-2-soap`](hl7-2-soap)                                                   | HL7 v2 carried in a SOAP envelope over HTTP.                                                                           |
| [`hl7-3-soap`](hl7-3-soap)                                                   | HL7 v3 carried in a SOAP envelope over HTTP — v3's own dominant transport.                                             |
| [`hl7-2-redact`](hl7-2-redact)                                               | Masks an HL7 v2 message before it is logged: keeps its shape and routing fields.                                       |
| [`hl7-2-from-er7-into-json`](hl7-2-from-er7-into-json)                       | ER7 → typed JSON                                                                                                       |
| [`hl7-2-from-json-into-er7`](hl7-2-from-json-into-er7)                       | typed JSON → ER7                                                                                                       |
| [`hl7-2-from-er7-into-xml`](hl7-2-from-er7-into-xml)                         | ER7 → v2.xml XML                                                                                                       |
| [`hl7-2-from-xml-into-er7`](hl7-2-from-xml-into-er7)                         | v2.xml XML → ER7                                                                                                       |
| [`hl7-2-from-xsd-into-json-dictionary`](hl7-2-from-xsd-into-json-dictionary) | HL7 v2.xml XSDs → the JSON dictionary `hl7-core` reads                                                                    |
| [`hl7-2-xml-lite-helper`](hl7-2-xml-lite-helper)                             | Minimal XML reader shared by the v2.xml crates and `hl7-core`                                                             |
| [`hl7-fake`](hl7-fake)                                                   | Seeded, synthetic HL7 v2 test messages: test traffic (MSH-11 `T`), every name and identifier made up.                  |
| [`hl7-cli`](hl7-cli)                                                         | The `hl7` binary runs `v2`, `fake`, and `convert`. Its Rust entry point is `hl7_cli::run()`.                         |
| [`serde-hl7`](serde-hl7)                                                     | Serde umbrella. `serde_hl7::v2` and `serde_hl7::v3`, each behind a feature of the same name, both on by default.       |
| [`serde-hl7-v2`](serde-hl7-v2)                                               | Serde for `hl7-core`: the message (as ER7 text plus release), the dictionary-named tree, validation findings.             |
| [`serde-hl7-v3`](serde-hl7-v3)                                               | Serde for `hl7-core`: the envelope, the six RIM classes, the data types, and the XML element tree.                        |

Each crate has its own `README.md` (user-facing tour) and, where behavior
is normative, a `spec/index.md` (single source of truth for that crate).

Serde is opt-in: the three `serde-hl7` crates are the only place it
appears, and no parser, transport, or converter depends on them, so JSON,
YAML, or any other Serde format is one added crate away rather than a
dependency everyone carries.

## Install the command

```sh
brew install hl7-rust/tap/hl7    # macOS and Linux, with Homebrew
sudo apt install hl7             # Debian and Ubuntu (after adding the APT source in INSTALL.md)
winget install hl7               # Windows, with winget
cargo install hl7-cli            # anywhere, with Rust 1.99 or later
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/hl7-rust/hl7-rust/releases/latest/download/hl7-cli-installer.sh | sh   # macOS and Linux (cargo-dist)
powershell -ExecutionPolicy ByPass -c "irm https://github.com/hl7-rust/hl7-rust/releases/latest/download/hl7-cli-installer.ps1 | iex"   # Windows (cargo-dist)
./bin/container build && ./bin/container run -- --version   # rootless Podman (FROM scratch)
```

The winget package is not available yet: Microsoft has to accept it first. Until
then, Windows users can download `hl7-<version>-x86_64-pc-windows-msvc.zip` (or `aarch64` for
Arm) from the [releases page](https://github.com/hl7-rust/hl7-rust/releases).
[`INSTALL.md`](INSTALL.md),
[`spec/debian-apt-package/index.md`](spec/debian-apt-package/index.md), and
[`spec/containerization-with-podman/index.md`](spec/containerization-with-podman/index.md)
cover the libraries, the GPG-signed Debian APT repository, and the `FROM scratch` OCI container.

## Agent skills

Two [Agent Skills](https://code.claude.com/docs/en/skills) for Claude
Code (and any other tool that reads a `SKILL.md`), each in its own
top-level folder:

| skill                                                     | for                          | covers                                                                                                                                                                  |
| --------------------------------------------------------- | ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`hl7-skill/`](hl7-skill)                                 | end users                    | HL7 concepts, terminology, and ideas — segments, fields, ER7, the HL7 null, and how v2 and v3 differ from the HL7® FHIR® standard — with worked examples from this repo |
| [`hl7-rust-maintainer-skill/`](hl7-rust-maintainer-skill) | maintainers and contributors | The technical, implementation-level conventions for changing this workspace's own code, specs, and docs                                                                 |

Point an agent at this repository and it picks up whichever one matches
the task on its own; see each folder's `SKILL.md` to read it directly.

## Build

```sh
cargo build
cargo test
```

One `Cargo.lock` at the workspace root covers all members; a crate does not
carry its own.

## Workspace documents

Each crate carries its own `README.md` and, where behavior is normative, a
`spec/index.md`. These sit above them and are true of the workspace rather
than of one member.

**Start here:**

| document                                          | what it answers                                                                                                                                             |
| ------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`INSTALL.md`](INSTALL.md)                        | How to install and use it, as a command line or as a library                                                                                                |
| [`CHANGELOG.md`](CHANGELOG.md)                    | What changed, change by change, with the crate versions that carried it                                                                                     |
| [`NEWS.md`](NEWS.md)                              | Announcements, project status, where updates appear, and press contacts                                                                                     |
| [`COMPARISONS.md`](COMPARISONS.md)                | Interface engines, HAPI, the other Rust crates — and when this project is the wrong answer                                                                  |
| [`BENCHMARKS.md`](BENCHMARKS.md)                  | Measured figures and the method that produced them                                                                                                          |
| [`llms.txt`](llms.txt) / [`llms.json`](llms.json) | A curated map of this workspace's most important content, for AI tools — see [`spec/llms-json-and-llms-txt/index.md`](spec/llms-json-and-llms-txt/index.md) |

**Before you adopt it, or review it:**

| document                                                                 | what it settles                                                                                                                                                                                                                                                                               |
| ------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [`spec/conformance/index.md`](spec/conformance/index.md)                 | What "supports HL7 v2 releases 2.1-2.9" means, exactly — segments, types, and structures by name, and what happens outside them                                                                                                                                                               |
| [`spec/phi/index.md`](spec/phi/index.md)                                 | What these crates do with protected health information, what they never do, and where a value can escape into a log                                                                                                                                                                           |
| [`spec/threat-model/index.md`](spec/threat-model/index.md)               | The assets, trust boundaries, credible attackers, controls, and residual risks for the libraries, tools, transports, and release process                                                                                                                                                      |
| [`spec/containerization-with-podman/index.md`](spec/containerization-with-podman/index.md) | How the static `FROM scratch` OCI image is built, scanned, signed, verified, and restored with rootless Podman and no Docker or Google dependencies — plus the measured record in [`inventory.md`](spec/containerization-with-podman/inventory.md) |
| [`spec/debian-apt-package/index.md`](spec/debian-apt-package/index.md) | How the `amd64` and `arm64` `.deb` packages and GPG-signed flat APT repository (`hl7-rust/apt`, `https://hl7-rust.github.io/apt`, key `82BF111F447042D14B08AF68D2724C1A0E3153FD`) are built and signed with `bin/cargo-dist-apt` |
| [`spec/architecture-decisions/index.md`](spec/architecture-decisions/index.md) | Architecture Decision Records (ADRs) for the workspace's major cross-cutting design choices                                                                                                                                                                                                |
| [`spec/benchmark/index.md`](spec/benchmark/index.md)                     | The rules that govern how performance figures are produced and published                                                                                                                                                                                                                      |
| [`spec/rust-msrv-n-minus-2/index.md`](spec/rust-msrv-n-minus-2/index.md) | The minimum supported Rust version policy every member pins to                                                                                                                                                                                                                                |
| [`spec/professionalization/index.md`](spec/professionalization/index.md) | What "professional" means here — the rules that bind the maintainer, and an honest status against each                                                                                                                                                                                        |
| [`spec/trusted-publishing/index.md`](spec/trusted-publishing/index.md)   | Why crates.io releases still use a long-lived API token, and what has to be true before that changes                                                                                                                                                                                          |
| [`spec/release-process/index.md`](spec/release-process/index.md)         | The release runbook, and the bounds under which an agentic AI tool may decide to execute one                                                                                                                                                                                                  |
| [`MAINTAINERS.md`](MAINTAINERS.md)                                       | Who maintains this, what the bus factor is, and what happens if that person is unavailable                                                                                                                                                                                                    |
| [`GOVERNANCE.md`](GOVERNANCE.md)                                         | Who decides, what binds them, what is in scope, and how to become a maintainer                                                                                                                                                                                                                |
| [`SECURITY.md`](SECURITY.md)                                             | How to report a vulnerability, what counts as one, and the known gaps                                                                                                                                                                                                                         |
| [`AI_STATEMENT.md`](AI_STATEMENT.md)                                     | How AI tools are used to build this, who is accountable, and the limits that survive it — including that an agentic AI tool may now decide, on its own judgment, that a specific change is ready to release, within [`spec/release-process/index.md`](spec/release-process/index.md)'s bounds |
| [`LICENSE.md`](LICENSE.md)                                               | The seven-way license choice, its SPDX expression, and what it does not cover                                                                                                                                                                                                                  |

**If you want to contribute:** [`CONTRIBUTING.md`](CONTRIBUTING.md) — time,
code, a report from your own feed, or money, and never pasting patient data.

**If you have an opinion:** [`RFC.md`](RFC.md) — the twelve things this
project is genuinely unsure about, and what evidence would settle each.

**If you want to cite it:** `CITATION.cff` carries the metadata, including
an ORCID.

Run the benchmarks with `cargo bench`, or `cargo bench -p hl7-core` for the
five core operations.

## Website

[`hl7-rust.github.io/`](hl7-rust.github.io) is the source of
<https://hl7-rust.github.io> — documentation, guides, tutorials, examples, and
a reference page for each crate above. It is a SvelteKit site; see its own
[`README.md`](hl7-rust.github.io/README.md) to run it locally.

```sh
make publish
```

An organization GitHub Pages site is only ever served from a repository
named `hl7-rust.github.io`, so the site cannot deploy from this workspace;
`make publish` splits that directory out of this history and pushes it to
[that repository](https://github.com/hl7-rust/hl7-rust.github.io), which
deploys it. The `Makefile` also provides convenience targets for workspace
coverage, mutation testing, benchmarks, and MSRV checks alongside Cargo.

## History

This workspace was assembled from what were previously separate
repositories (`hl7-rust/hl7`, `hl7-rust/hl7-v2`, `hl7-rust/hl7-v2-mllp`,
and so on), merged in with `git subtree` so each crate's commit history is
still walkable under its own directory. Every `hl7-v2*` crate was later
renamed to `hl7-2*` — `hl7-v2` itself because the name was already an
unrelated crate on crates.io, and the rest for consistency with it — but
the archived repos those directories came from still carry their original
`hl7-v2*` names.

## License

MIT OR Apache-2.0 OR BSD-3-Clause OR GPL-2.0-only OR GPL-3.0-only OR OGL-UK-3.0 OR CC-BY-SA-4.0
