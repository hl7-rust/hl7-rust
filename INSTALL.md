# Install

Three ways in, depending on what you are doing. If you only want to look at
a message and get on with your day, start with the command line — it needs
no Rust knowledge at all.

- [The command line](#the-command-line)
- [As a library](#as-a-library)
- [From source](#from-source)
- [Requirements](#requirements)
- [Feature flags](#feature-flags)
- [Verifying the install](#verifying-the-install)
- [Uninstalling](#uninstalling)

Full documentation is at <https://hl7-rust.github.io>; the
[install page](https://hl7-rust.github.io/docs/install/) there covers the
same ground with more examples.

## The command line

One binary ships in this workspace: `hl7`, from the `hl7-cli` crate. It
is a single self-contained executable with no runtime to install alongside
it — no JVM, no interpreter, no service.

```sh
brew install hl7-rust/tap/hl7    # macOS and Linux, with Homebrew
sudo apt install hl7             # Debian and Ubuntu (after adding the APT source below)
winget install hl7               # Windows, with winget
cargo install hl7-cli            # anywhere, with Rust 1.99 or later
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/hl7-rust/hl7-rust/releases/latest/download/hl7-cli-installer.sh | sh   # macOS and Linux (cargo-dist)
powershell -ExecutionPolicy ByPass -c "irm https://github.com/hl7-rust/hl7-rust/releases/latest/download/hl7-cli-installer.ps1 | iex"   # Windows (cargo-dist)
```

The winget package is not available yet: Microsoft has to accept it first. Until
then, Windows users can use the PowerShell installer above or download
`hl7-<version>-x86_64-pc-windows-msvc.zip` (or `aarch64` for
Arm) from the [releases page](https://github.com/hl7-rust/hl7-rust/releases).

Homebrew, APT, `cargo-dist`, and winget install a prebuilt binary, so they need no Rust. Upgrade
with `brew upgrade hl7`, `sudo apt update && sudo apt install --only-upgrade hl7`,
`winget upgrade hl7`, re-running the `cargo-dist` installer, or the same `cargo install`.

### Debian and Ubuntu (APT)

Add the GPG-signed flat APT repository (`https://hl7-rust.github.io/apt`,
hosted in `hl7-rust/apt` and scoped via DEB822 `Signed-By` — never `apt-key` or
`/etc/apt/trusted.gpg`), then install `hl7`:

```sh
sudo install -d -m 0755 /etc/apt/keyrings
curl -fsSL https://hl7-rust.github.io/apt/hl7.asc \
  | sudo tee /etc/apt/keyrings/hl7.asc >/dev/null
sudo chmod 644 /etc/apt/keyrings/hl7.asc

# Optional: verify the signing key fingerprint (82BF111F447042D14B08AF68D2724C1A0E3153FD)
gpg --show-keys /etc/apt/keyrings/hl7.asc

cat <<SOURCES | sudo tee /etc/apt/sources.list.d/hl7.sources >/dev/null
Types: deb
URIs: https://hl7-rust.github.io/apt
Suites: ./
Signed-By: /etc/apt/keyrings/hl7.asc
SOURCES

sudo apt update
sudo apt install hl7
```

Both `amd64` and `arm64` packages are built from `cargo-dist`'s `dist`
profile binaries (`x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu`)
with `bin/cargo-dist-apt`, declare `Depends: libc6`, and remain available in
the multi-version index. See
[`spec/debian-apt-package/index.md`](spec/debian-apt-package/index.md) for the
repository contract and verification checks.

On Windows with [Scoop](https://scoop.sh/) (x64 and ARM64):

```powershell
scoop bucket add hl7-rust https://github.com/hl7-rust/scoop-bucket
scoop install hl7-rust/hl7
```

See [`spec/windows-scoop-package/index.md`](spec/windows-scoop-package/index.md).

On Windows with [Chocolatey](https://chocolatey.org/) (x64 and ARM64; the
`hl7` package is on the Chocolatey Community Repository, and each GitHub
Release also carries the `.nupkg`):

```powershell
choco install hl7
```

See [`spec/windows-chocolatey-package/index.md`](spec/windows-chocolatey-package/index.md).

`hl7 v2` reads, queries, checks, and edits; `hl7 fake` writes
synthetic test messages; `hl7 convert` runs the five conversions
(`er7-to-json`, `er7-to-xml`, `json-to-er7`, `xml-to-er7`,
`xsd-to-dictionary`). Before `hl7-cli`, `hl7-2` shipped `hl7-v2` and each
conversion crate shipped its own binary; those libraries no longer have a
command line — see [`hl7-cli/README.md`](hl7-cli/README.md) for the
old-to-new table. Replace the six installation steps with one
`cargo install hl7-cli --locked` and update command prefixes in scripts.

`cargo install` puts them in `~/.cargo/bin`, which Rust's installer adds to
your `PATH`.

```sh
hl7 v2 --tree --paths message.hl7   # every node, its value, and its path
hl7 v2 --check message.hl7          # validate, and report
hl7 v2 --query PID-5.1 message.hl7  # read one field
hl7 v2 --er7 message.hl7            # parse and render back out
hl7 fake --count 100 --seed 42  # synthetic test messages, no patient data
hl7 convert er7-to-json message.hl7 # ER7 to JSON
```

Reading is from a named file or standard input, writing to standard output
or a named file with `-o`. Nothing else is read or written — no config file
is searched for and no environment variable is consulted. See
[`spec/phi/index.md`](spec/phi/index.md) before piping patient data around.

Every flag of every subcommand is documented at
<https://hl7-rust.github.io/docs/cli/>.

## As a library

For HL7® v2, one line is usually enough:

```sh
cargo add hl7
```

That is the umbrella crate: `hl7::v2` is `hl7-core` and `hl7::v3` is `hl7-core`.

```rust
let message = hl7::v2::parse(text)?;
let family_name = message.get("PID-5.1")?;
```

Or take the layer you want directly, and skip what you do not:

```sh
cargo add hl7-core                                  # HL7 v2 alone
cargo add hl7-2-mllp                             # MLLP framing over TCP
cargo add hl7-2-soap                             # SOAP envelopes over HTTP
cargo add hl7-2-redact                           # mask a message before logging it
cargo add hl7-2-from-er7-into-json               # one conversion direction
cargo add hl7-core                                  # the HL7 v3 foundation
cargo add serde-hl7                              # Serde for v2 and v3, opt-in
```

Nothing forces you to take the whole workspace. `hl7-core` depends on
`er7-core` (v2) and `hl7-2-xml-lite-helper` (v3), neither of which depends on
anything — that is the entire tree, which matters where dependency trees get
audited. `serde` enters only through the three
`serde-hl7` crates, and only for the caller who adds them.

## From source

```sh
git clone https://github.com/hl7-rust/hl7-rust.git
cd hl7-rust
cargo build
cargo test
```

One `Cargo.lock` at the workspace root covers every member; a crate does
not carry its own. Use `-p <crate>` to scope a command to one member:

```sh
cargo test -p hl7-core
cargo run -p hl7-cli --bin hl7 -- v2 --tree message.hl7
cargo bench -p hl7-core
```

Mirrors of the repository are on
[GitLab](https://gitlab.com/hl7-rust) and
[CodeFloe](https://codefloe.com/hl7-rust); issues live on GitHub.

## With rootless Podman

Build and run `hl7` inside a minimal `FROM scratch` OCI container using
rootless Podman (no Docker or Google services required; see
[`spec/containerization-with-podman/index.md`](spec/containerization-with-podman/index.md)):

```sh
./bin/container build
printf 'MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000||ADT^A08|MSG1|P|2.5\r' \
  | ./bin/container run -- v2 --tree
```

`bin/container run` applies `--read-only`, `--cap-drop=ALL`,
`--security-opt=no-new-privileges`, `--network=none`, `--user=65532:65532`,
and CPU/memory/PID limits by default.

## Requirements

| | |
|---|---|
| Rust | Current stable minus two releases. Today that is **1.99**. |
| Edition | 2024, which needs 1.85 — no longer the binding constraint. |
| Platform | Workspace gates run on Linux. File/stdin conversion, CR/CRLF rendering, and loopback MLLP also run on macOS x86-64 (Intel) and Windows x86-64 with default features. |
| Network | Cargo needs access to dependencies on the first build unless they are cached or vendored. Bundled release dictionaries are compiled into the binary and require no runtime download. |

The Rust floor is a rolling window, and the policy behind it is
[`spec/rust-msrv-n-minus-2/index.md`](spec/rust-msrv-n-minus-2/index.md).
It exists because healthcare toolchains are approved on a cycle measured in
quarters, so a library demanding the compiler released this month is a
library that cannot be adopted.

Check a build against the floor with:

```sh
cargo +1.99 check --workspace --all-targets
```

If you do not have Rust: <https://rustup.rs>.

## Feature flags

Almost everything is off by default, so the dependency-free build stays
dependency-free; the defaults marked **on** below are the ones a crate's
ordinary use expects.

| Crate | Feature | Default | Effect |
|---|---|---|---|
| `hl7` | `derive` | off | Forwards to `hl7-core`'s `derive` |
| `hl7-core` | `derive` | off | `#[derive(FromHl7)]` and `#[derive(ToHl7)]`; pulls in `syn` and `quote` at compile time |
| `hl7-core` | `derive` | off | `#[derive(FromElement)]` |
| `hl7-2-mllp` | `ack` | **on** | Turn a received message into the acknowledgement HL7 expects; pulls in `hl7-core` |
| `hl7-2-mllp` | `clock` | off | `acknowledge_now`: take the timestamp from the system clock. Implies `ack`; pulls in `jiff` |
| `hl7-2-mllp` | `noncompliance` | off | Accept the two framing sins real senders commit: a missing carriage return after the end block, and bytes between frames |
| `serde-hl7` | `v2` | **on** | `serde_hl7::v2`, the `serde-hl7-v2` crate |
| `serde-hl7` | `v3` | **on** | `serde_hl7::v3`, the `serde-hl7-v3` crate. Turn either off with `default-features = false` and the other's dependency tree is skipped entirely |

```sh
cargo add hl7-core --features derive
cargo add hl7-2-mllp --no-default-features   # framing only, zero dependencies
cargo add serde-hl7 --no-default-features --features v2   # Serde for v2 alone
```

## Verifying the install

```sh
hl7 v2 --version
printf 'MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000||ADT^A08|MSG1|P|2.5\r' | hl7 v2 --tree
```

The second prints a tree rooted at `ADT_A01` — the structure that
`ADT^A08` resolves to. If it does, the dictionary loaded and you are done.

## Uninstalling

```sh
brew uninstall hl7
sudo apt remove hl7
winget uninstall hl7
cargo uninstall hl7-cli
```

Nothing is left behind: no config directory is created, no cache is
written, no service is registered.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
