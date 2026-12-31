# Rust MSRV — current N-2

This workspace's **Minimum Supported Rust Version (MSRV)** is **the current
stable Rust release minus two**: if the current stable release is `1.N`, the
MSRV is `1.(N-2)`.

This is a project policy that governs the Rust
toolchain the code in this workspace may assume.

## The rule

- Let `1.N.0` be the latest stable Rust release published by the Rust project.
- The MSRV MUST be `1.(N-2).0`.
- Code, tests, benchmarks, and examples in the workspace MUST compile with
  the MSRV toolchain. A language or standard-library feature stabilized after
  the MSRV MUST NOT be used.
- Only the minor version is pinned. Patch releases of the MSRV minor version
  (`1.(N-2).x`) are all acceptable; the recorded value uses `.0`.
- Pre-release channels (beta, nightly) are never the MSRV and MUST NOT be
  required by any workspace target. Standalone fuzz crates live outside the
  workspace (see [rust-fuzz/index.md](../rust-fuzz/index.md)) because running
  `libfuzzer-sys` requires nightly sanitizer instrumentation.

## Where the MSRV is recorded

| Location                             | Form                                                   |
| ------------------------------------ | ------------------------------------------------------ |
| `Cargo.toml` (`[workspace.package]`) | `rust-version = "1.(N-2)"`                             |
| each member crate's `Cargo.toml`     | `rust-version.workspace = true`                        |
| `.github/workflows/ci.yml`           | an `msrv` job passing `toolchain: "1.(N-2)"`        |

`rust-version` is the single source of truth inside the workspace: `cargo`
refuses to build a crate with a toolchain older than it, and downstream
consumers see it in the published crate metadata. Every member crate inherits
it from `[workspace.package]`; a member MUST NOT declare its own value.

## Maintenance

When a new stable Rust release `1.N` appears, the MSRV becomes `1.(N-2)`
**in the same change** that observes the release:

1. Set `rust-version` in the root `Cargo.toml` to `1.(N-2)`.
2. Set the pinned toolchain in the CI `msrv` job to the same value.
3. Run `cargo +1.(N-2) check --all-targets --workspace` and fix anything that
   the older toolchain rejects — the MSRV is a floor the code must meet, not a
   ceiling on what the code may need.

Raising the MSRV is routine and expected — the maintainer should not be
reluctant to do it. It is still a breaking change in the semver sense
([`spec/release-process/index.md`](../release-process/index.md)'s runbook),
landing in every affected crate's minor version, never a patch; "routine and
expected" is about the policy stance, not the version-bump classification.
Lowering it below N-2 (to support an older consumer) is a design decision
for `plan.md`, not a convenience.

## CI enforcement

CI MUST verify the MSRV, not merely declare it. The `msrv` job installs the
exact pinned toolchain and runs `cargo check --all-targets --workspace` with
it. `cargo check` (not `cargo build`) is sufficient and fast: the MSRV question
is "does this compile", and the `test` job already answers "does this work" on
stable.

[`rust-toolchain.toml`](../../rust-toolchain.toml) outranks a toolchain that
a CI action installs. The job MUST therefore set `RUSTUP_TOOLCHAIN` to the
floor, and MUST fail before the check unless `rustc --version` reports that
minor version. Installing a toolchain does not select it.

The `msrv` job is separate from the `test` job so a failure names the cause
directly: `test` red means a behavior regression, `msrv` red means the code
started requiring a newer toolchain than the policy allows.

## Local verification

For a local check across both supported older minors, run
`make ci-minimum-supported-rust-version`. It reads the floor from the
root manifest, picks an installed native toolchain for each minor, and
checks all workspace targets and runs the workspace tests on both. It
also compile-checks the separate fuzz crates. The script MUST take `cargo`,
`rustc`, and `rustdoc` from the toolchain it names, whatever comes first on
`PATH`, and print the compiler it found. Running fuzz campaigns
uses their own nightly workflow.

## Current value

The repository pins Rust **1.101.0** for development and **1.99** as the
workspace MSRV. The release rule above determines when those pins need to
move. [Development toolchain](../../rust-toolchain.toml) · [Workspace manifest](../../Cargo.toml)
