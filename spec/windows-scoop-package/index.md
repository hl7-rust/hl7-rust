[hl7-rust](../../README.md) → spec → Windows Scoop package

# Windows Scoop (`scoop`) package

Goal: publish the `hl7` CLI (`hl7-cli`) in a dedicated Windows Scoop bucket
([`hl7-rust/scoop-bucket`](https://github.com/hl7-rust/scoop-bucket)) backed
by the statically linked Windows release archives produced by
[`.github/workflows/release-binaries.yml`](../../.github/workflows/release-binaries.yml).

## 1. Bucket and manifest layout

- **Bucket repository:** `https://github.com/hl7-rust/scoop-bucket`
- **Manifest path:** `bucket/hl7.json`
- **Source manifest:** `hl7-cli/Cargo.toml` (`version`, `license`)
- **Upstream archives:** attached to each `hl7-cli-v<version>` GitHub release
  with `SHA256SUMS`:
  - `hl7-<version>-x86_64-pc-windows-msvc.zip` (`architecture.64bit`)
  - `hl7-<version>-aarch64-pc-windows-msvc.zip` (`architecture.arm64`)

## 2. Generated manifest (`bin/scoop-manifest`)

[`bin/scoop-manifest`](../../bin/scoop-manifest) writes `bucket/hl7.json`
containing:

- `version`: exact `hl7-cli` version from `hl7-cli/Cargo.toml`.
- `description`: summary with `HL7®` mark.
- `homepage`: `https://hl7-rust.github.io/`.
- `license`: SPDX identifier + `hl7-cli/LICENSE.md` URL at `hl7-cli-v<version>`.
- `architecture`: `64bit` and `arm64` entries with exact GitHub Release
  `.zip` URLs and lowercase 64-hex SHA-256 checksums.
- `bin`: `"hl7.exe"`.
- `checkver`: GitHub release tracker matching `hl7-cli-v([\d.]+)`.
- `autoupdate`: URL templates and `hash.url` pointing to `$baseurl/SHA256SUMS`.

## 3. Publishing runbook (`bin/publish-scoop`)

After `release-binaries.yml` attaches the Windows `.zip` archives and
`SHA256SUMS` to `hl7-cli-v<version>`:

```sh
./bin/publish-scoop --tag hl7-cli-v<version>
```

`bin/publish-scoop` downloads both Windows archives and `SHA256SUMS` from
the GitHub Release, verifies both SHA-256 checksums, generates
`bucket/hl7.json` with `bin/scoop-manifest`, updates `README.md` and
`LICENSE.md` in a local clone of `git@github.com:hl7-rust/scoop-bucket.git`,
creates an SSH-signed commit (`git commit -S`), and pushes to `main`.

[`.github/workflows/release-windows-packages.yml`](../../.github/workflows/release-windows-packages.yml)
also generates and attaches `hl7.json` to each `hl7-cli-v<version>` GitHub
Release.

## 4. Client installation

```powershell
scoop bucket add hl7-rust https://github.com/hl7-rust/scoop-bucket
scoop install hl7-rust/hl7
```

Upgrade with `scoop update hl7-rust/hl7`, and uninstall with
`scoop uninstall hl7`.

## 5. Automated self-test

[`bin/test-windows-packages`](../../bin/test-windows-packages) runs in CI
(`ci.yml` `docs` job) on every push and pull request. It builds synthetic
Windows `.zip` archives, runs `bin/scoop-manifest`, parses the generated
JSON, and verifies version, URLs, lowercase SHA-256 hashes, `bin`,
`checkver`, `autoupdate`, and error handling on missing archives.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
