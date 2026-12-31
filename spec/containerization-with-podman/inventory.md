[hl7-rust](../../README.md) → spec → [Containerization with Podman](index.md) → Inventory

# Containerization inventory and independence record

[`index.md`](index.md) applied to this repository. Measured 2026-12-25 and
updated 2026-12-26 against `hl7` `0.6.0`
([`hl7-cli`](../../hl7-cli/README.md)), the workspace's sole executable, with
rootless Podman `6.2.1` on `macOS-27.2.1-arm64`.

This document records the `FROM scratch` runtime contents, every build and
verification dependency, how to replace each external service without Docker or
Google, runtime privilege limits, operational runbooks, and the measured
independence test results.

## 1. Runtime footprint (`FROM scratch`)

The [`Containerfile`](../../Containerfile) uses three stages: `toolchain`
(AlmaLinux 10.3 Minimal, GCC, `binutils`, `ca-certificates`, `tzdata`, and
SHA-256-verified `rustup-init` `1.29.4` installing Rust `1.101.0`), `builder`
(compiles `hl7-cli` with `RUSTFLAGS="-C target-feature=+crt-static --remap-path-prefix=/src=."` and
`--locked` against the musl target, verifies static linkage with `readelf`, and
generates the embedded CycloneDX 1.5 SBOM), and `FROM scratch AS runtime`.

| Architecture | Rust target | Static binary bytes | Linkage check | OCI archive size |
| --- | --- | ---: | --- | ---: |
| `arm64` | `aarch64-unknown-linux-musl` | `3,427,160` | Static ELF64 (no `PT_INTERP`, no `DT_NEEDED`) | `1,742,336` B (~1.7 MB) |
| `amd64` | `x86_64-unknown-linux-musl` | `3,586,184` | Static ELF64 (no `PT_INTERP`, no `DT_NEEDED`) | `1,797,120` B (~1.7 MB) |

Static linkage is enforced twice: inside the `builder` stage (`readelf -l`
rejecting `INTERP` and `readelf -d` rejecting `NEEDED`), and again by
`elf_is_static` in [`bin/container`](../../bin/container) during `attest` and
`verify`.

### Runtime filesystem inventory

| Path | Source | Purpose | Mode / permissions |
| --- | --- | --- | --- |
| `/usr/bin/hl7` | `target/<musl>/release/hl7` | Sole HL7® command-line executable (`hl7` `0.6.1`, baseline measured at `0.6.0` in §5) | `0555` |
| `/etc/ssl/certs/ca-certificates.crt` | AlmaLinux `ca-certificates` (`2026.2.92_v9.0.319-100.3.el10_2`) | Public root CA bundle for TLS if needed | `0444` |
| `/usr/share/zoneinfo/` | AlmaLinux `tzdata` (`2026f-1.el10_3`) | IANA time zone database (`UTC` verified present) | Read-only copy |
| `/etc/passwd` | Generated in `builder` | Single `hl7` entry (`65532:65532`, `/nonexistent`, `/sbin/nologin`) | `0444` |
| `/etc/group` | Generated in `builder` | Single `hl7` group (`65532`) | `0444` |
| `/etc/nsswitch.conf` | Generated in `builder` | `hosts: files dns` | `0444` |
| `/usr/share/licenses/hl7/LICENSE.md` | Root [`LICENSE.md`](../../LICENSE.md) (workspace copy; see also [`hl7-cli/LICENSE.md`](../../hl7-cli/LICENSE.md)) | Full licensing and SPDX notices | `0444` |
| `/usr/share/sbom/hl7.cdx.json` | Generated in `builder` | Embedded CycloneDX 1.5 SBOM (AlmaLinux OS + RPMs + Cargo crates) | `0444` |
| `/tmp` | Created in `builder` | Empty writable scratch directory when `--read-only-tmpfs=false` or `--tmpfs` is used | `1777` |

- **Excluded tools**: `inspect_runtime_layers` in
  [`bin/container`](../../bin/container) fails if any of `/bin/sh`,
  `/usr/bin/sh`, `/bin/bash`, `/usr/bin/bash`, `/bin/dash`, `/usr/bin/env`,
  `/usr/bin/curl`, `/usr/bin/microdnf`, `/usr/bin/dnf`, or `/usr/bin/rpm`
  appears in the runtime layers. No compiler, linker, or package manager is
  copied from `toolchain` or `builder`.
- **Entrypoint**: executable-form `ENTRYPOINT ["/usr/bin/hl7"]` and
  `CMD ["--help"]`, working without a shell.
- **Security-update owner**: the repository maintainer
  ([`MAINTAINERS.md`](../../MAINTAINERS.md)), supported by Dependabot and the
  weekly scheduled workflow in
  [`.github/workflows/container.yml`](../../.github/workflows/container.yml).
- **Shared-base alternative (not currently needed)**: `hl7` is fully static
  and uses `FROM scratch`. If a future workspace binary ever needs dynamic
  libraries, build a minimal shared filesystem under version control using
  Buildah or Debian's `mmdebstrap` with an explicit package list, signed
  packages, a verified mirror, versioned tests, and rebuild instructions.

## 2. Supply-chain dependency inventory and replacements

All build, scan, signing, and verification logic lives in
[`Containerfile`](../../Containerfile), [`.containerignore`](../../.containerignore),
[`bin/container`](../../bin/container), and
[`bin/check-container`](../../bin/check-container), so any CI provider can
run the same commands. Public contributors need **no registry credentials** to
build, test, or scan; publishing is restricted to authorized maintainers or
release jobs.

| Component | Current pinned source / version | Docker or Google? | Replacement recipe |
| --- | --- | --- | --- |
| Builder base image | `quay.io/almalinuxorg/10-minimal:10.3@sha256:37494fde965664316a6ce8579baec3bd9830ce150278ac1d39a94a06fbd35243` (multi-arch: `amd64`, `arm64`, `ppc64le`, `s390x`) | No | Mirror to a self-hosted `zot` registry or pass `--build-arg BUILDER_BASE=<local-image>` to `podman build` / `./bin/container build`. AlmaLinux 10 Minimal was chosen over Fedora because Trivy `0.77.0` supports `alma` RPM advisory detection while skipping Fedora (`Unsupported os family="fedora"`). |
| Builder and runtime OS packages | AlmaLinux 10 GPG-signed RPM repositories (`gpgcheck=0` explicitly rejected before `microdnf install`). Runtime data: `ca-certificates` `2026.2.92_v9.0.319-100.3.el10_2` and `tzdata` `2026f-1.el10_3`. | No | Point `/etc/yum.repos.d/` at an internal GPG-signed AlmaLinux mirror, cache the `toolchain` image with `./bin/container cache`, or replace the rootfs inputs with Debian `mmdebstrap`. |
| Rust bootstrap (`rustup-init`) | `https://static.rust-lang.org/rustup/archive/1.29.4/<gnu_target>/rustup-init` verified by SHA-256: `x86_64` `dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13`; `aarch64` `62688ed6e38d7331725d3d7d6029811188350be85d74f07f6edf22929a8a9125` | No | Cache `localhost/hl7-rust-toolchain:<arch>-cached` via `./bin/container cache`, or install Rust `1.101.0` from a standalone offline Rust release tarball. |
| Rust toolchain | Rust `1.101.0` (`minimal` profile + `x86_64-unknown-linux-musl` or `aarch64-unknown-linux-musl`) | No | Set `RUST_VERSION` build arg and provide the matching offline toolchain image via `BUILDER_BASE`. |
| Rust crates | `crates.io`, locked by SHA-256 in [`Cargo.lock`](../../Cargo.lock) (`30` crates in `arm64` SBOM, `31` in `amd64` SBOM including `cpufeatures` `0.3.2`) | No | Run `./bin/container cache --arch <arch>` (pre-fetches locked dependencies into `CARGO_HOME` inside `localhost/hl7-rust-toolchain:<arch>-cached`), or vendor crates with `cargo vendor` and build with `--build-arg CARGO_OFFLINE=true`. |
| Policy and license check | `cargo-deny` with [`deny.toml`](../../deny.toml) and the RustSec `advisory-db` git repository | No | Mirror the RustSec git repository locally and run `cargo deny --offline --all-features check` (already used by `./bin/container scan --offline`). |
| Vulnerability scanner (Trivy) | Trivy `0.77.0` release archives verified by SHA-256: `trivy_0.77.0_Linux-64bit.tar.gz` `c9504e6ff8184b91e8e7266c84ad8538f76347f1e5488e07cb083855883cd9a6`; `trivy_0.77.0_Linux-ARM64.tar.gz` `fd74c0251b136a68532f1cdbe38c3a52c2da1b4f11b0b81f643babfbc36ca595` | **Upstream default uses Google (`mirror.gcr.io`) — overridden** | See warning below. Override to `ghcr.io/aquasecurity/*` or a self-hosted `zot` OCI mirror, run offline with a cached DB, or substitute Grype or OSV-Scanner with an offline database. |
| Release signing | OpenSSH `ssh-keygen -Y sign` / `verify` (Ed25519 keys, namespace `hl7-rust-container-release`, independent `allowed_signers`) | No | Standard OpenSSH is self-contained with no external CA, OIDC provider, or hosted transparency log (avoids Cosign/Fulcio/Google OIDC). |
| Artifact transport and registry | Portable OCI archives (`oci-archive`, `.oci.tar`) plus replaceable registries (`zot`, `quay.io`, CodeFloe, GitLab, GHCR) | No | Self-host `zot` on `127.0.0.1:5000` (see section 4) or import `.oci.tar` directly with `podman load` without any registry. `docker.io`, `gcr.io`, and `pkg.dev` are blocked in both `bin/container` and CI. |
| Git hosting and CI | `github.com/hl7-rust/hl7-rust` and [`.github/workflows/container.yml`](../../.github/workflows/container.yml) (all actions pinned by SHA) | No | Repository is mirrored on GitLab and CodeFloe. Every CI step wraps `./bin/check-container` and `./bin/container`, so any Linux runner with rootless Podman can reproduce the pipeline. |

### Flagged upstream Google default: Trivy

Trivy `0.77.0` defaults `--db-repository` to
`mirror.gcr.io/aquasec/trivy-db:2` and `--checks-bundle-repository` to
`mirror.gcr.io/aquasec/trivy-checks:2`. Both hosts belong to Google
(`mirror.gcr.io`). A mirror alone would not establish independence if
rebuilding the database required Google services.

To remove Google from normal scanning and keep a workable exit path:

1. Both [`bin/container`](../../bin/container) and
   [`.github/workflows/container.yml`](../../.github/workflows/container.yml)
   explicitly pass `ghcr.io/aquasecurity/trivy-db:2`,
   `ghcr.io/aquasecurity/trivy-java-db:1`, and
   `ghcr.io/aquasecurity/trivy-checks:2`.
2. `./bin/container scan --offline` uses `--skip-db-update --skip-java-db-update`
   against a pre-fetched local Trivy cache with zero network access.
3. Because Trivy accepts OCI database artifacts, operators can mirror the DB
   into a self-hosted `zot` registry, or replace Trivy entirely with Grype or
   an offline advisory scanner fed from the generated CycloneDX 1.5 SBOM
   (`hl7-<version>-<arch>.cdx.json`) and `cargo-deny` / RustSec.

Note: `trivy image --input` expects an extracted OCI Image Layout directory
(`index.json`, `oci-layout`, and `blobs/sha256/*`), not an `oci-archive`
tarball. `bin/container scan` extracts `.oci.tar` to a temporary directory
before running both `trivy image --input <dir>` (secrets and embedded SBOM)
and `trivy sbom <external-cdx.json>` (AlmaLinux RPMs and locked Cargo crates).

## 3. Privilege limits and workload permissions

Rootless Podman and the user inside the container are separate controls. Both
are enforced by default in [`bin/container`](../../bin/container):

| Control | Default setting | Reason |
| --- | --- | --- |
| Engine privilege | Rootless Podman (`Host.Security.Rootless == true`) | Refuses to run under a rootful daemon. |
| Container user | `--user=65532:65532` (`USER 65532:65532` in `Containerfile`) | Non-root numeric UID and GID inside the namespace. |
| Root filesystem | `--read-only` | Prevents writing anywhere in the image layers (verified by writing to `/forbidden.hl7`). |
| Linux capabilities | `--cap-drop=ALL` | Drops every capability; `hl7` binds no privileged ports and changes no UIDs. |
| Privilege escalation | `--security-opt=no-new-privileges` | Blocks `setuid`/`setgid` or file-capability escalation. |
| Network | `--network=none` | `hl7` processes stdin/stdout and files locally without network access. |
| Resource limits | `--cpus=1`, `--memory=128m`, `--memory-swap=128m`, `--pids-limit=32` | Bounds CPU, RAM, swap, and process/thread exhaustion. |
| Port binding (if wrapped) | Loopback only (`127.0.0.1:<port>:<port>`) | Keeps local development listeners off public interfaces. |
| Secrets | `--secret` mounts only (never `ARG`, `ENV`, build context, layers, or logs) | `hl7` needs no runtime secrets; `.containerignore` excludes local keys and `.env` files. |
| Privileged mode / sockets | Forbidden | No `--privileged` and no host container engine socket mounts. |

[`bin/check-container`](../../bin/check-container) MUST fail when the flags
that `bin/container` runs the image with lack any control above from
`--user` through the resource limits, hold one twice with different values,
or share a host namespace. No line of `bin/container`, the `Makefile`, or a
workflow may add a host namespace, a writable root, or unconfined seccomp. It MUST also fail when `COPY --from`,
`ADD --from`, or `RUN --mount=from=` in the `Containerfile` names anything
but an earlier stage. [`bin/test-gates`](../../bin/test-gates) checks both.

### Documented extra permissions

- **Scratch writes (`/tmp`)**: add an explicit
  `--tmpfs /tmp:rw,noexec,nosuid,nodev,size=16m,mode=1777` only when a workload needs
  temporary files.
- **Persistent output files (`-o`)**: `v2` and `convert` replace existing
  regular files by renaming a sibling temporary file. They write new
  paths directly. `fake` creates or truncates the file and streams to it. Mount only the target directory, for example
  `-v ./work:/work:rw,Z`, and pass `-o /work/out.hl7`.
- `./bin/container test` writes to `/tmp`, reads PID-8 on the volume,
  changes it, and checks the new value on a fresh mount.

## 4. Verification, signing, publishing, and maintenance

Run these commands from the repository root (no registry credentials needed
for policy checks, building, testing, scanning, or offline restoration):

```sh
# Static policy checks and offline self-tests
./bin/check-container

# Build, attest (CycloneDX 1.5 SBOM + SLSA v1.0 provenance), and smoke-test
./bin/container build --arch arm64
./bin/container test --arch arm64

# Scan extracted OCI layout and external SBOM. If installed, cargo-deny
# also checks the current workspace. CI runs it separately in security.yml.
./bin/container scan --offline --arch arm64

# Sign release manifest with an independently controlled Ed25519 SSH key
./bin/container sign --arch arm64 --key /path/to/release_ed25519 --identity release@example.org

# Verify signature, SHA-256 hashes, OCI blobs, static ELF, and SLSA v1.0 provenance
./bin/container verify --arch arm64 --allowed-signers /path/to/allowed_signers --identity release@example.org

# Run all 4 independence-test steps (blocked build, offline rebuild, restore, record)
./bin/container test-independence --arch arm64

# Check whether quay.io/almalinuxorg/10-minimal:10.3 has a newer digest
./bin/container check-digests --fail-on-outdated

# Scan every retained version of both architectures with its own SBOM.
# Default is native. No matching archive is an error. This never builds.
./bin/container rescan --dir dist/container --arch all
```

### Vulnerability gates and exceptions

- **Coverage check before trusting zero findings**: `bin/container scan`
  requires both AlmaLinux RPMs (`ca-certificates` and `tzdata`) and at least
  `25` Cargo crates (`EXPECTED_CARGO_PACKAGES` includes `clap`, `er7-core`,
  `hl7-core`, `hl7-fake`, and `hl7-2-redact`) in the scanner output.
- **Blocking policy**: fixable `HIGH`/`CRITICAL` findings and known exploited
  vulnerabilities block release. Any accepted temporary exception must be
  recorded in [`exceptions.json`](exceptions.json) with `id`, `package`,
  `reason`, `owner`, `mitigation`, and an ISO-8601 `expires` date. Expired
  exceptions fail both `./bin/check-container` and `./bin/container scan`.
  Current exceptions: `0` (`{"schema_version": 1, "exceptions": []}`).

### Self-hosted `zot` publishing and offline restoration

To publish to a replaceable local `zot` registry on loopback:

```sh
# 1. Start rootless zot bound to loopback only (with local storage volume)
podman run -d --name hl7-zot -p 127.0.0.1:5000:5000 \
  --read-only --cap-drop=ALL --security-opt=no-new-privileges \
  -v zot-data:/var/lib/registry:rw,Z <pinned-zot-image>

# 2. Verify and push the signed OCI archive (appends :<version>-<arch>;
#    docker.io, gcr.io, and pkg.dev are refused)
./bin/container publish --arch arm64 \
  --registry 127.0.0.1:5000/hl7-rust/hl7 \
  --allowed-signers /path/to/allowed_signers \
  --identity release@example.org

# 3. Restore on another host from archive + verification material with no registry
./bin/container restore --dir transfer \
  --allowed-signers /path/to/independently-trusted/allowed_signers \
  --identity release@example.org \
  --arch arm64
```

### Digest updates and scheduled rescans

- [`.github/dependabot.yml`](../../.github/dependabot.yml) monitors
  [`Containerfile`](../../Containerfile) under the `docker` ecosystem for base
  image digest update proposals.
- [`.github/workflows/container.yml`](../../.github/workflows/container.yml)
  runs weekly (Monday 03:00 UTC) and on demand to check the pinned AlmaLinux
  digest (`./bin/container check-digests --fail-on-outdated`) and rebuild and
  rescan `amd64` against fresh advisory databases. A separate step fetches
  retained CLI release archives, digests, and SBOMs for both architectures.
  It reports a skip until the first OCI release. Digest checks identify the
  scanned images. Deployment still requires signature verification.
- CI sends each ephemeral verification key through a build job output,
  separately from the transferred files. This tests cross-host transfer
  within one workflow run. Release signers need independent authorization.

## 5. Measured independence test record (2026-12-26)

`arm64` measured locally on `macOS-27.2.1-arm64` with rootless
`podman version 6.2.1` at source revision
`69f905612b49bba9dd9a00d92667d7a92cb43f9f` for `hl7` `0.6.0` on AlmaLinux
`10.3` (`quay.io/almalinuxorg/10-minimal:10.3@sha256:37494fde965664316a6ce8579baec3bd9830ce150278ac1d39a94a06fbd35243`,
from `dist/container/independence-report.json`), with deterministic
`podman build --timestamp=<SOURCE_DATE_EPOCH>`,
`RUSTFLAGS="-C target-feature=+crt-static --remap-path-prefix=/src=."`, and
`LC_ALL=C sort -u` enabled in [`Containerfile`](../../Containerfile) and
[`bin/container`](../../bin/container). `amd64` figures in the summary table
below were measured locally on 2026-12-25 (AlmaLinux `10.1`,
`4c5254ec15e2b03bf52c232e8fa7ab04a9c85e7c`); hosted CI run `51932447429`
(`69f9056`) passed `amd64` and `arm64` build, 4-step independence, Trivy scan,
and cross-host restore, and [`.github/workflows/container.yml`](../../.github/workflows/container.yml)
re-verifies `amd64` and `arm64` on AlmaLinux `10.3` on push.

### Step-by-step results (`arm64` 4-step independence test)

| Step | Result | Measured artifact / digest | Notes |
| --- | --- | --- | --- |
| 1. Blocked Docker/Google build and test | Passed | `sha256:87d9c7bcc8f22fa132b81adee292d08501437846c0cb6454a7aaf0d5f07d7fe8` | Built with Docker and Google hosts mapped to `127.0.0.1` and registries blocked. `3,427,160` B static ELF64 (no `PT_INTERP`). All 5 hardened smoke tests passed (`startup_readiness`, `normal_operation`, `privilege_and_no_shell`, `tmpfs_and_persistent_volume`, `graceful_shutdown_broken_pipe`). |
| 2. Offline cached rebuild (`--network=none`) | Passed | `sha256:87d9c7bcc8f22fa132b81adee292d08501437846c0cb6454a7aaf0d5f07d7fe8` | Rebuilt from `localhost/hl7-rust-toolchain:arm64-cached` with `--network=none --no-cache --pull=never`. Exact same OCI manifest digest as Step 1 (`reproducible_digest_match: true`). `3,427,160` B static ELF64 (no `PT_INTERP`). |
| 3. Transfer, verify, load, and smoke-test | Passed | `sha256:87d9c7bcc8f22fa132b81adee292d08501437846c0cb6454a7aaf0d5f07d7fe8` | Verified OpenSSH Ed25519 signature, archive/SBOM/provenance SHA-256s, OCI blobs, and SLSA v1.0 provenance; loaded via `podman load` without any registry; all 5 hardened smoke tests passed. |
| 4. Record results | Passed | `dist/container/independence-report.json` | Recorded passed checks, `reproducible_digest_match: true`, local skip note, and remaining providers. |

### Architecture verification summary

| Check | `arm64` | `amd64` |
| --- | --- | --- |
| Final tested OCI manifest digest | `sha256:87d9c7bcc8f22fa132b81adee292d08501437846c0cb6454a7aaf0d5f07d7fe8` | `sha256:3ca3c36d0c911afeaf6994cd9637b1610235a7172df50de0173d6671e0831e2c` (local `10.1`, 2026-12-25) |
| Static musl binary bytes | `3,427,160` | `3,586,184` |
| Hardened smoke tests (5/5) | Passed | Passed |
| Trivy image scan (embedded SBOM + secrets) | Passed (`30` Cargo pkgs, `0` violations) | Passed (`31` Cargo pkgs, `0` violations) |
| Trivy SBOM scan (external CycloneDX 1.5) | Passed (`2` AlmaLinux RPMs + `30` Cargo pkgs, `0` violations) | Passed (`2` AlmaLinux RPMs + `31` Cargo pkgs, `0` violations) |
| `cargo deny --offline --all-features check` | Passed | Passed |
| `./bin/container check-digests` | Passed (`quay.io/almalinuxorg/10-minimal:10.3` up to date) | Same base manifest list |

### Skipped checks and local limitations

- **Physical cross-host transfer (local run)**: simulated locally in an
  isolated transfer directory on the same Podman VM without pulling from a
  registry. The CI job `verify-cross-host-transfer` in
  [`.github/workflows/container.yml`](../../.github/workflows/container.yml)
  runs step 3 on a separate clean runner host with `quay.io`, `ghcr.io`,
  `docker.io`, `gcr.io`, and `pkg.dev` blocked.
- **Deterministic OCI manifest digests**: `SOURCE_DATE_EPOCH` (defaulting to
  the latest git commit timestamp) is passed to `podman build --timestamp`,
  matching Steps 1 and 2 bit-for-bit on `arm64`
  (`reproducible_digest_match: true`). On hosted Ubuntu Linux (`21051be`),
  `amd64` passed build, 4-step independence, smoke tests, and Trivy scan;
  `arm64` exposed a native-Linux Podman `EPIPE` exit `126` during smoke test 5
  (`graceful_shutdown_broken_pipe`), now handled in
  [`bin/container`](../../bin/container).

### Remaining provider dependencies

1. `quay.io` — hosts `almalinuxorg/10-minimal:10.3` (replaceable via
   `BUILDER_BASE` or a self-hosted `zot` mirror).
2. `almalinux.org` — hosts GPG-signed RPM mirrors (replaceable via a local
   RPM mirror or Debian `mmdebstrap`).
3. `static.rust-lang.org` — hosts `rustup-init` `1.29.4` and Rust `1.101.0`
   (replaceable via a cached toolchain image or offline Rust tarball).
4. `crates.io` — hosts locked crates verified by SHA-256 in `Cargo.lock`
   (replaceable via `./bin/container cache` or `cargo vendor`).
5. `ghcr.io/aquasecurity/` — hosts `trivy-db:2`, `trivy-java-db:1`, and
   `trivy-checks:2` (overrides Trivy's Google `mirror.gcr.io` default;
   replaceable via a self-hosted OCI mirror or alternative offline scanner).
6. `github.com/hl7-rust/hl7-rust` — primary git host and optional CI runner
   (mirrored on GitLab and CodeFloe).

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven
International and their use of these trademarks does not constitute an
endorsement by HL7.
