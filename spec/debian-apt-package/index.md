[hl7-rust](../../README.md) → spec → Debian APT package

# Debian APT package

Normative contract for the Debian `.deb` packages and GPG-signed flat APT
repository for `hl7`, the workspace's sole command-line binary (built from
[`hl7-cli`](../../hl7-cli/spec/index.md)), built and published with
[`bin/cargo-dist-apt`](../../bin/cargo-dist-apt).

## 1. `.deb` package contract

- **Cargo metadata**: [`hl7-cli/Cargo.toml`](../../hl7-cli/Cargo.toml)
  declares `[package.metadata.deb]` with `name = "hl7"`, `section = "utils"`,
  `priority = "optional"`, `depends = "libc6"`,
  `license-file = ["LICENSE.md", "0"]`, and a trademark-compliant
  `extended-description` alongside `[package].description` carrying first-use
  `®` and the verbatim HL7® trademark disclaimer.
- **Target triples and filenames**: [`dist-workspace.toml`](../../dist-workspace.toml)
  includes `x86_64-unknown-linux-gnu` (`amd64`) and `aarch64-unknown-linux-gnu`
  (`arm64`) with native Ubuntu runners under `[dist.github-custom-runners]`.
  `bin/cargo-dist-apt` builds both Linux GNU binaries via
  `cargo dist build --artifacts=local` using `[profile.dist]`
  (`inherits = "release"`, `lto = "thin"`, keeping `overflow-checks = true`),
  then packages those exact unstripped binaries via
  `cargo deb --no-build --no-strip --profile dist --package hl7-cli`, naming the
  files for the Debian package: `hl7_<version>_amd64.deb` and
  `hl7_<version>_arm64.deb` (`Package: hl7`, installing `/usr/bin/hl7`).
- **Explicit runtime dependency**: because cross-compiled builds (and builds on
  macOS) do not resolve shared-library dependencies automatically via
  `dpkg-shlibdeps`, `hl7-cli/Cargo.toml` explicitly declares
  `depends = "libc6"`.

## 2. Signed flat APT repository contract

- **Repository and URL**: dedicated Git repository
  `github.com/hl7-rust/apt` (`git@github.com:hl7-rust/apt.git`), served by
  GitHub Pages (`main` branch, root `/`, `.nojekyll`) at
  `https://hl7-rust.github.io/apt`. The website repository
  [`hl7-rust.github.io`](../monorepo-github-pages/index.md) does not carry a
  `static/apt/` directory so it never shadows `/apt`.
- **Flat multi-version layout**:
  - `hl7.asc` (ASCII-armored OpenPGP public key)
  - `hl7-cli.asc`, the same key under the name first published, kept up to date
    so that existing client setup keeps working
  - `hl7_<version>_amd64.deb` and `hl7_<version>_arm64.deb` (previous releases,
    including `hl7-cli_0.6.2` files, restored automatically from
    `origin/main` unless the same version is republished under `hl7`)
  - `Packages` and `Packages.gz` generated with
    `dpkg-scanpackages --multiversion . /dev/null`
  - `Release`, `Release.gpg` (detached armored signature), and `InRelease`
    (clearsigned inline signature)
  - `README.md`, `index.html`, and `.nojekyll`
- **`Release` headers**: `Origin: hl7-rust`, `Label: hl7-rust`,
  `Suite: stable`, `Codename: stable`, `Architectures: amd64 arm64`,
  `Components: main`, `Date` in RFC 2822 UTC, and `SHA256:` entries for
  `Packages` and `Packages.gz`. `Valid-Until` is omitted so repository metadata
  remains valid between CLI releases.
- **Signing key and commits**: metadata is signed with OpenPGP Ed25519 key
  `82BF111F447042D14B08AF68D2724C1A0E3153FD`, UID
  `Joel Parker Henderson <joel@joelparkerhenderson.com>`, expiring
  `2028-12-26`. The private key remains solely on the maintainer's hardware and
  is never committed to git or stored in CI secrets. Each repository update is
  committed with `git commit -S` and pushed to `main`. Zero `.deb` blobs or
  private keys are tracked in `hl7-rust`.

## 3. Client configuration contract

Clients configure the flat DEB822 source scoped with `Signed-By` (never
deprecated `apt-key` or global `/etc/apt/trusted.gpg`):

```sh
sudo install -d -m 0755 /etc/apt/keyrings
curl -fsSL https://hl7-rust.github.io/apt/hl7-cli.asc \
  | sudo tee /etc/apt/keyrings/hl7-cli.asc >/dev/null
sudo chmod 644 /etc/apt/keyrings/hl7-cli.asc

# Verify fingerprint: 82BF111F447042D14B08AF68D2724C1A0E3153FD
gpg --show-keys /etc/apt/keyrings/hl7-cli.asc

cat <<SOURCES | sudo tee /etc/apt/sources.list.d/hl7-cli.sources >/dev/null
Types: deb
URIs: https://hl7-rust.github.io/apt
Suites: ./
Signed-By: /etc/apt/keyrings/hl7-cli.asc
SOURCES

sudo apt update
sudo apt install hl7
```

Upgrade with `sudo apt update && sudo apt install --only-upgrade hl7`, and
remove with `sudo apt remove hl7` (or `sudo apt purge hl7`).

## 4. Publishing runbook and automated verification gates

### Publishing a version

1. One-time setup: create `hl7-rust/apt` on GitHub and enable GitHub Pages
   deploying from branch `main`, root folder `/`.
2. Ensure rustup's `~/.cargo/bin` precedes any Homebrew `rustc` on `PATH`,
   confirm `x86_64-unknown-linux-gnu` and `aarch64-unknown-linux-gnu` targets
   are installed, and unlock both the SSH commit-signing key and GPG key
   `82BF111F447042D14B08AF68D2724C1A0E3153FD`.
3. Build, sign, commit, and push from the workspace root:

   ```sh
   PATH="$HOME/.cargo/bin:$PATH" ./bin/cargo-dist-apt \
     --gpg-key-id 82BF111F447042D14B08AF68D2724C1A0E3153FD \
     --tag hl7-cli-v<version>
   ```

4. Verify the staged repository directory:

   ```sh
   ./bin/check-apt --verify-repo target/apt
   ```

### Automated verification gates

- [`bin/cargo-dist-apt`](../../bin/cargo-dist-apt) is the verbatim upstream
  tool for building, restoring prior `.deb` files, indexing, signing, and
  pushing `hl7-rust/apt`.
- [`bin/check-apt`](../../bin/check-apt) runs locally (`make apt-check`,
  `bin/ci-local`) and in CI (`.github/workflows/ci.yml` `apt-policy` job).
  Default mode validates `bin/cargo-dist-apt`, retired-path absence, zero
  tracked `.deb` files, `[profile.dist]`, `dist-workspace.toml` targets, and
  `hl7-cli/Cargo.toml` `[package.metadata.deb]` and trademark rules.
  `--verify-repo DIR` verifies flat repository files, `Packages`/`Packages.gz`,
  `Release` metadata and `SHA256` digests, `InRelease` and `Release.gpg`
  signatures via `gpgv` against the expected fingerprint, `Depends: libc6`,
  absence of `PRIVATE KEY` markers, and `.deb` sizes and checksums.
- [`bin/apt-selftest`](../../bin/apt-selftest) tests static negative mutations,
  CLI/preflight exit code `69`, and an end-to-end two-version publish +
  verify cycle covering the legacy key URL and using an ephemeral OpenPGP Ed25519 key and local bare Git remote
  (enforced with `--require-gpg-agent` in CI).
- [`.github/workflows/apt-test.yml`](../../.github/workflows/apt-test.yml)
  installs `hl7` from `https://hl7-rust.github.io/apt` on Ubuntu using the
  DEB822 instructions above, verifies the key fingerprint, checks
  `hl7 --version`, runs `hl7 fake` and `hl7 v2 --query MSH-9`, and verifies
  `apt-get purge -y hl7`.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.