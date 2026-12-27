[hl7-rust](../../README.md) → spec → Debian APT package

# Debian APT package

Normative contract for the Debian `.deb` packages and GPG-signed APT
repository for `hl7`, the workspace's sole command-line binary (built from
[`hl7-cli`](../../hl7-cli/spec/index.md)).

## 1. `.deb` package contract

- **Package names**: `hl7_<version>_amd64.deb` and `hl7_<version>_arm64.deb`,
  built from the static musl release binaries (`x86_64-unknown-linux-musl` and
  `aarch64-unknown-linux-musl`).
- **Format and compression**: Debian binary package format `2.0` (Unix `ar`
  archive containing `debian-binary` with `2.0\n`, `control.tar.xz`, and
  `data.tar.xz`). Both tar members use `xz` compression (never `zstd`) so
  older Debian and Ubuntu `dpkg` releases unpack the package cleanly.
- **Ownership and timestamps**: all tar entries use `root:root` (`0:0`),
  `tarfile.GNU_FORMAT`, explicit directory entries (`0755`), and deterministic
  `SOURCE_DATE_EPOCH` timestamps (defaulting to the release tag or latest
  commit timestamp). Compressed gzip headers use `mtime=0`.
- **Static linkage**: before packaging, `bin/deb-package` validates ELF64
  little-endian headers, checks `e_machine` (`62` for `amd64`, `183` for
  `arm64`), and rejects any binary carrying a `PT_INTERP` program header.
  Because the binary is fully static musl with zero shared library
  dependencies, `Depends:` is omitted.
- **Installed paths**:
  - `/usr/bin/hl7` (`0755`)
  - `/usr/share/doc/hl7/copyright` (`0644`, Debian copyright format `1.0`
    listing the seven-way SPDX license choice and verbatim HL7® trademark
    disclaimer)
  - `/usr/share/doc/hl7/changelog.Debian.gz` (`0644`, deterministic gzip)
- **Control archive**:
  - `./control` (`0644`): `Package: hl7`, `Version: <version>`,
    `Section: utils`, `Priority: optional`, `Architecture: <amd64|arm64>`,
    `Installed-Size`, `Maintainer: Joel Parker Henderson <joel@joelparkerhenderson.com>`,
    `Homepage: https://hl7-rust.github.io/`, and `Description` carrying
    first-use `®` and the verbatim trademark disclaimer.
  - `./md5sums` (`0644`): sorted MD5 checksums for all three installed files.

## 2. Signed APT repository contract

- **URL**: `https://hl7-rust.github.io/apt` (served from
  [`hl7-rust.github.io`](../monorepo-github-pages/index.md)).
- **Suite and layout**: suite `stable`, codename `stable`, component `main`,
  architectures `amd64` and `arm64`:
  - `hl7-rust-archive-keyring.gpg` (binary OpenPGP public key for direct
    `/etc/apt/keyrings/hl7-rust-archive-keyring.gpg` installation without
    requiring `gnupg`)
  - `hl7-rust-archive-keyring.asc` (ASCII-armored OpenPGP public key for
    inspection)
  - `dists/stable/Release`, `dists/stable/InRelease` (clearsigned, SHA-512),
    and `dists/stable/Release.gpg` (detached armored signature, SHA-512)
  - `dists/stable/main/binary-amd64/Packages` and `Packages.gz`
  - `dists/stable/main/binary-arm64/Packages` and `Packages.gz`
  - `pool/main/h/hl7/hl7_<version>_<arch>.deb` (assembled at Pages build time;
    never committed to git)
- **Signing key**: OpenPGP Ed25519 key
  `82BF111F447042D14B08AF68D2724C1A0E3153FD`, UID
  `Joel Parker Henderson <joel@joelparkerhenderson.com>`, expiring
  `2028-12-26`. The private key stays solely on the maintainer's hardware;
  it is never stored in CI secrets or run unattended.
- **Expiration and timestamps**: `Release` omits `Valid-Until` so metadata
  stays valid between CLI releases, and sets `Date` to an RFC 2822 UTC
  timestamp that is never in the future.
- **Binary distribution**: `.deb` files are uploaded as assets on each
  `hl7-cli-v<version>` GitHub Release alongside the `.tar.gz`, `.zip`, and
  `SHA256SUMS` files. The `hl7-rust.github.io` deployment workflow verifies
  `InRelease` and `Release.gpg` with `gpgv`, downloads the `.deb` files
  referenced by `Packages` from GitHub Releases, checks exact byte size,
  `SHA256`, and `SHA512` against the signed `Packages` index, and writes them
  to `build/apt/pool/main/h/hl7/`. Zero `.deb` blobs are tracked in git.

## 3. Client configuration contract

Clients use the modern DEB822 source format scoped with `Signed-By` rather
than deprecated `apt-key` or global `/etc/apt/trusted.gpg`:

```sh
sudo install -d -m 0755 /etc/apt/keyrings
sudo curl -fsSL https://hl7-rust.github.io/apt/hl7-rust-archive-keyring.gpg \
  -o /etc/apt/keyrings/hl7-rust-archive-keyring.gpg
sudo chmod 0644 /etc/apt/keyrings/hl7-rust-archive-keyring.gpg

cat <<'EOF' | sudo tee /etc/apt/sources.list.d/hl7-rust.sources > /dev/null
Types: deb
URIs: https://hl7-rust.github.io/apt
Suites: stable
Components: main
Signed-By: /etc/apt/keyrings/hl7-rust-archive-keyring.gpg
EOF

sudo apt-get update
sudo apt-get install -y hl7
```

Users who prefer not to add an APT source may download
`hl7_<version>_amd64.deb` or `hl7_<version>_arm64.deb` from the
[releases page](https://github.com/hl7-rust/hl7-rust/releases), verify it
against `SHA256SUMS`, and install it with `sudo apt-get install ./hl7_<version>_<arch>.deb`.

## 4. Automated verification gates

- [`bin/deb-package`](../../bin/deb-package) builds reproducible, static-ELF
  validated `.deb` packages on macOS and Linux without `fakeroot`.
- [`bin/apt-repo`](../../bin/apt-repo) provides `index`, `sign`, `export-key`,
  and `assemble` subcommands to maintain and verify the repository.
- [`bin/check-apt`](../../bin/check-apt) runs locally (`make apt-check`,
  `bin/ci-local`) and in CI (`.github/workflows/ci.yml` `apt-policy` job). It
  verifies the OpenPGP keyring fingerprint and algorithm, confirms no `.deb`
  blobs are tracked in git, validates `Release`/`InRelease`/`Release.gpg`
  signatures and `Packages` checksums, checks trademark rules on `Description`,
  confirms `deploy.yml` verifies signatures and hashes, and runs offline
  reproducibility, invalid-ELF, and tamper-detection self-tests.
- [`.github/workflows/apt-test.yml`](../../.github/workflows/apt-test.yml)
  assembles the signed repository against the published release `.deb` files
  and verifies `apt-get update`, `apt-get install`, `hl7 --version`,
  `hl7 fake` / `hl7 v2`, and `apt-get purge` on Ubuntu.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
