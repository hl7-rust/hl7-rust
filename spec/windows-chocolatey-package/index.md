[hl7-rust](../../README.md) → spec → Windows Chocolatey package

# Windows Chocolatey (`choco`) package

Goal: publish the `hl7` CLI (`hl7-cli`) as a verified Windows Chocolatey
package (`hl7`) backed by the statically linked Windows release archives
produced by [`.github/workflows/release-binaries.yml`](../../.github/workflows/release-binaries.yml).

## 1. Package identity and source archives

- **Chocolatey package ID:** `hl7`
- **Source manifest:** `hl7-cli/Cargo.toml` (`version`, `license`)
- **Upstream archives:** attached to each `hl7-cli-v<version>` GitHub release
  with `SHA256SUMS`:
  - `hl7-<version>-x86_64-pc-windows-msvc.zip` (64-bit x64)
  - `hl7-<version>-aarch64-pc-windows-msvc.zip` (64-bit ARM64)
- **Static CRT:** both Windows binaries are compiled with
  `-C target-feature=+crt-static` so `hl7.exe` runs without requiring the
  Visual C++ redistributable.

## 2. Generated package layout (`bin/choco-package`)

[`bin/choco-package`](../../bin/choco-package) generates the four files
required to pack `hl7.<version>.nupkg`:

```text
<outdir>/
  hl7.nuspec
  tools/
    chocolateyinstall.ps1
    VERIFICATION.txt
    LICENSE.txt
```

- **`hl7.nuspec`** carries the package ID (`hl7`), version, authors,
  owners, project URL (`https://hl7-rust.github.io/`), repository URL,
  license URL (`hl7-cli/LICENSE.md` at tag `hl7-cli-v<version>`), release
  notes URL, tags (`hl7 hl7v2 er7 healthcare cli`), summary, and
  description including the verbatim HL7® trademark disclaimer.
- **`tools/chocolateyinstall.ps1`** selects the ARM64 archive when
  `$env:PROCESSOR_ARCHITECTURE -eq 'ARM64'` and the x64 archive otherwise,
  and installs via `Install-ChocolateyZipPackage` with `-Checksum64` and
  `-ChecksumType64 'sha256'`. Chocolatey automatically shims `hl7.exe` onto
  `PATH`.
- **`tools/VERIFICATION.txt`** lists both GitHub Release URLs, their
  SHA-256 checksums, and instructions to verify them against `SHA256SUMS`.
- **`tools/LICENSE.txt`** is a verbatim copy of `hl7-cli/LICENSE.md`.

## 3. Packing, verification, and publishing

[`.github/workflows/release-windows-packages.yml`](../../.github/workflows/release-windows-packages.yml)
runs on `windows-latest` for a given `hl7-cli-v<version>` tag:

1. Downloads both Windows `.zip` archives and `SHA256SUMS` from the GitHub
   Release and verifies both checksums before generating package metadata.
2. Runs `bin/choco-package` and packs `hl7.<version>.nupkg` with `choco pack`.
3. Installs `hl7` locally from the `.nupkg` with `choco install`, verifies
   `hl7 --version` prints `hl7 <version>`, and uninstalls cleanly with
   `choco uninstall hl7 -y`.
4. Attaches `hl7.<version>.nupkg` to the `hl7-cli-v<version>` GitHub
   Release.
5. When dispatched with `publish_choco=true` and the `CHOCOLATEY_API_KEY`
   repository secret is set (or locally on Windows via
   `choco push hl7.<version>.nupkg --source https://push.chocolatey.org/ --api-key "$CHOCOLATEY_API_KEY"`),
   pushes the package to the Chocolatey Community Repository.

## 4. Client installation

Once published to the Chocolatey Community Repository (or directly from a
downloaded GitHub Release `.nupkg`):

```powershell
choco install hl7
```

## 5. Automated self-test

[`bin/test-windows-packages`](../../bin/test-windows-packages) runs in CI
(`ci.yml` `docs` job) on every push and pull request. It builds synthetic
Windows `.zip` archives, runs `bin/choco-package`, parses `hl7.nuspec` as
XML, validates URLs, SHA-256 checksums, PowerShell installer arguments,
`VERIFICATION.txt`, `LICENSE.txt`, and trademark notice compliance.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
