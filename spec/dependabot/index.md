[hl7-rust](../../README.md) → spec → Dependabot

# Dependabot

Two independent Dependabot features, both enabled.

## Security updates

`dependabot_security_updates` is enabled at the repository level (via
GitHub's API, since it is a repository setting rather than a file).
Vulnerability alerts were already on, which that setting requires as a
prerequisite. This is what opens a PR automatically when a dependency
already in use gets a new advisory.

## Scheduled update PRs

[`.github/dependabot.yml`](../../.github/dependabot.yml) requests routine,
non-security version bumps on a weekly schedule, one entry per package
ecosystem this repository actually has:

| Ecosystem | Directory | Covers |
| --- | --- | --- |
| `cargo` | `/` | All nineteen workspace members, which share one root `Cargo.lock` |
| `github-actions` | `/` | The actions pinned in `.github/workflows/*.yml` |
| `github-actions` | `/hl7-rust.github.io` | The actions pinned in `hl7-rust.github.io/.github/workflows/deploy.yml` |
| `npm` | `/hl7-rust.github.io` | The website; GitHub's `npm` ecosystem handler reads `pnpm-lock.yaml` natively — there is no separate `pnpm` value |
| `docker` | `/` | `Containerfile` pinned base-image SHA-256 digests; GitHub's `docker` ecosystem handler parses `Containerfile` natively (see [`spec/containerization-with-podman/index.md`](../containerization-with-podman/index.md)) |

Weekly, not daily: [`SECURITY.md`](../../SECURITY.md) and
[`MAINTAINERS.md`](../../MAINTAINERS.md) are both explicit that one person
reads issues on a best-effort, roughly weekly cadence with no committed
response window. A daily PR cadence would just accumulate unread against
that same person; weekly matches the pace that already governs everything
else here.

## The `github-actions` `ignore:` rule

Every action is pinned to a commit hash with its release in a comment;
Dependabot updates both.

The `github-actions` entry ignores `dtolnay/rust-toolchain`. Its ref used to
be the toolchain itself — the MSRV floor
[`spec/rust-msrv-n-minus-2/index.md`](../rust-msrv-n-minus-2/index.md)
states, currently `1.98` — and Dependabot, unable to tell it from an ordinary
action version, proposed bumping it, which the `msrv` job correctly failed.
The toolchain is now the `toolchain:` input beside a pinned commit of the
action, but the exclusion stays: raising the MSRV is a deliberate, multi-step
change a maintainer makes by hand (that policy's Maintenance section), and the
action's own commit is moved by hand when needed.

## Status

Both halves are live, confirmed by real PRs rather than by configuration
alone: the first scheduled run opened ten PRs across all three ecosystems,
nine passed CI clean, and the tenth was the `dtolnay/rust-toolchain` bump
described above, caught by the `msrv` job before the `ignore:` rule was
added.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
