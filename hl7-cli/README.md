# hl7-cli

[![crates.io](https://img.shields.io/crates/v/hl7-cli.svg)](https://crates.io/crates/hl7-cli)
[![docs.rs](https://img.shields.io/docsrs/hl7-cli)](https://docs.rs/hl7-cli)
[![CI](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml)
[![license](https://img.shields.io/crates/l/hl7-cli.svg)](https://github.com/hl7-rust/hl7-rust/blob/main/LICENSE.md)

> HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
>
> This project uses the HL7® name in its package names, its organization
> name, and its domain, which is beyond fair use; we are requesting
> permission from HL7® for that.

The `hl7` command: read, query, check, modify, convert, and fake HL7®
v2 messages from a shell, over the HL7®-for-Rust libraries.

```sh
brew install hl7-rust/tap/hl7    # macOS and Linux, with Homebrew
sudo apt install hl7             # Debian and Ubuntu, with APT (see INSTALL.md for the signed source)
winget install hl7               # Windows, with winget
cargo install hl7-cli            # anywhere, with Rust 1.99 or later
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/hl7-rust/hl7-rust/releases/latest/download/hl7-cli-installer.sh | sh   # macOS and Linux (cargo-dist)
powershell -ExecutionPolicy ByPass -c "irm https://github.com/hl7-rust/hl7-rust/releases/latest/download/hl7-cli-installer.ps1 | iex"   # Windows (cargo-dist)
```

The winget package is not available yet: Microsoft has to accept it first. Until
then, Windows users can download `hl7-<version>-x86_64-pc-windows-msvc.zip` (or `aarch64` for
Arm) from the [releases page](https://github.com/hl7-rust/hl7-rust/releases).

Starting with 0.7.0, the binary calls `hl7_cli::run()`. The same function
is available as `hl7::cli::run()` with the umbrella's `cli` or `full` feature.
It reads the process's arguments, uses the command's files and streams, and
returns an exit code. Help, version, and usage errors exit the process.

From a clone of the repository, you can also build and run `hl7` in a static
`FROM scratch` OCI container via rootless Podman (no Docker or Google
dependencies):

```sh
./bin/container build            # build the static FROM scratch OCI image via rootless Podman
./bin/container run -- --help    # run non-root (65532:65532), read-only, with no network
```

See [INSTALL.md](https://github.com/hl7-rust/hl7-rust/blob/main/INSTALL.md) and
[spec/containerization-with-podman/index.md](https://github.com/hl7-rust/hl7-rust/blob/main/spec/containerization-with-podman/index.md)
for details, SBOM and provenance verification, and offline restoration.

```sh
hl7 v2 message.hl7                       # the message as a tree
hl7 v2 -q PID-5.1 message.hl7            # one value
hl7 v2 --check --redact message.hl7      # validation, with no message text printed
hl7 v2 --redact message.hl7              # the tree, with *** instead of patient data
hl7 v2 -s PID-8=F -e message.hl7         # edit, then write ER7 back out

hl7 fake --type ORU^R01 --count 1000 --seed 42 > test.hl7
hl7 fake --count 100 | hl7 v2 --check

hl7 convert er7-to-json message.hl7
hl7 convert er7-to-xml --flat message.hl7
hl7 convert json-to-er7 message.json
hl7 convert xml-to-er7 -t lf message.xml
hl7 convert xsd-to-dictionary --inherits 2.5 schemas/ -o site.json
```

| subcommand | library | what it does |
|---|---|---|
| `hl7 v2` | `hl7-core` | tree, query, check, and edit; batches; vendor dictionaries; `--strict`; `--redact` |
| `hl7 fake` | `hl7-fake` | synthetic test messages, marked as test traffic; new each run, or repeated with `--seed` |
| `hl7 convert er7-to-json` | `hl7-2-from-er7-into-json` | ER7 to typed JSON |
| `hl7 convert er7-to-xml` | `hl7-2-from-er7-into-xml` | ER7 to HL7 v2.xml |
| `hl7 convert json-to-er7` | `hl7-2-from-json-into-er7` | typed JSON back to ER7 |
| `hl7 convert xml-to-er7` | `hl7-2-from-xml-into-er7` | v2.xml back to ER7 |
| `hl7 convert xsd-to-dictionary` | `hl7-2-from-xsd-into-json-dictionary` | a site's XSDs into a dictionary `hl7 v2 -d` reads |

`hl7 <subcommand> --help` lists every option, with examples; `-h` is the
short form. [`EXAMPLES.md`](EXAMPLES.md) is a longer cookbook.

## Exit status

0 on success, including a bare `hl7`, which prints the help; 1 when reading,
parsing, converting, or writing fails; 2 on a usage error (clap's own
status), or when `hl7 v2 --check` finds an error. After edits, `--check`
validates the rendered message with the same release and dictionary options.
An unreadable MSH-12 fails parsing with status 1.

## Where the old commands went

Replace `cargo install hl7-2` and the five converter installs with one
`cargo install hl7-cli --locked`. The old `hl7-2` package supplied `hl7-v2`.
The converters used their package names as commands. In scripts, replace
the command prefix and keep the remaining arguments in order.

| before | now |
|---|---|
| `hl7-v2 …` | `hl7 v2 …` |
| `hl7-2-from-er7-into-json …` | `hl7 convert er7-to-json …` |
| `hl7-2-from-er7-into-xml …` | `hl7 convert er7-to-xml …` |
| `hl7-2-from-json-into-er7 …` | `hl7 convert json-to-er7 …` |
| `hl7-2-from-xml-into-er7 …` | `hl7 convert xml-to-er7 …` |
| `hl7-2-from-xsd-into-json-dictionary …` | `hl7 convert xsd-to-dictionary …` |

Update exit-status checks too. Usage errors now exit 2 and runtime
failures exit 1. `hl7 v2 --check` also exits 2 on validation errors.
Use `-o -` for standard output. To write a file named `-`, use `-o ./-`.

## Patient data

`hl7` reads the file you name or standard input and writes the file you
name or standard output; it reads no config file and no environment
variable, and keeps no history. A message passed on the command line lands
in your shell history — pipe it or name a file instead. See the workspace's
[`PHI.md`](../PHI.md).

## Specification

`spec/index.md` is the source of truth. If it and the README disagree, the
spec wins.

## License

Licensed under any of MIT, Apache-2.0, BSD-3-Clause, GPL-2.0-only, GPL-3.0-only, OGL-UK-3.0, or
CC-BY-SA-4.0, at your option.
