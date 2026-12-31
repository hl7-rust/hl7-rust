# Maintainers and access continuity

This file is the roster, and the honest answer to the question a
procurement review asks about any software that will touch patient data:
*what happens if the person who can ship a fix is unavailable?*

It is deliberately not aspirational. Everything below describes the project
as it is on the day you read it in git history, not a structure the project
hopes to grow into.

## Roster

| Person | GitHub | Contact | Role | Since |
|---|---|---|---|---|
| Joel Parker Henderson | [@joelparkerhenderson](https://github.com/joelparkerhenderson) | <joel@joelparkerhenderson.com> | Maintainer (sole) | 2026-08-19 |

ORCID: <https://orcid.org/0009-0000-4681-282X>. The date is when this
workspace was assembled and first published; the crates it absorbed are
older, and their histories are still walkable under their own directories.

**The bus factor of this project is one.** There is exactly one person who
can accept a pull request or change a repository setting, and whose
credential and authority stand behind every release, whoever types the
command. No second maintainer exists, no organisation stands behind the
project, and no legal entity is a party to it. The GitHub organisation
`hl7-rust` is an organisation in the GitHub sense only — it exists because
an organisation Pages site must be served from an org-owned repository, not
because there is a group behind it.

Everything else in this file follows from that sentence, and no wording
elsewhere in the repository should be read as softening it — including the
next section's note that an agentic tool may now execute a release: it
does so on the maintainer's own credential, on his own machine, never with
authority of its own. See
[`spec/release-process/index.md`](spec/release-process/index.md).

## Publishing identities and where they live

These are the credentials and configured identities that can put bytes in
front of a user. Naming them is the point: an inventory nobody has written
down is an inventory nobody can hand over.

| Identity | What it publishes | Held by | Recovery if the holder is unavailable |
|---|---|---|---|
| The GitHub organisation `hl7-rust` and its owner account | The repository, its issues, its settings | The maintainer's GitHub account, as sole owner | None. GitHub's account-recovery process is the only route, and it is between GitHub and the account holder. |
| A crates.io API token | All nineteen crates | The maintainer, on his own machine — since 2026-09-02, also used there by an agentic tool he runs, within [`spec/release-process/index.md`](spec/release-process/index.md)'s bounds; never a separate credential or a CI secret | The crates.io owner list is the recovery surface, and it is the maintainer's account. |
| An SSH key | Pushes to GitHub, GitLab, and CodeFloe, which `origin` fans out to on one `git push` | The maintainer, on his own hardware | None; the key is not escrowed. A successor would use their own. |
| The same SSH key, via `make publish` | <https://hl7-rust.github.io> — the website, pushed by `git subtree split` into the `hl7-rust.github.io` repository, which deploys it | The maintainer | As above. Deliberately *not* a CI credential: a workflow doing this would need a token able to write another repository's workflow file, and GitHub refuses that. |
| An OpenPGP signing key (`82BF111F447042D14B08AF68D2724C1A0E3153FD`, Ed25519, expires `2028-12-26`) | Signed flat Debian APT repository metadata (`InRelease`, `Release.gpg`, exporting `hl7.asc` and legacy `hl7-cli.asc`) in `hl7-rust/apt`, served at <https://hl7-rust.github.io/apt> (see [`spec/debian-apt-package/index.md`](spec/debian-apt-package/index.md)) | The maintainer, on his own hardware — never stored in CI secrets | None; the private key is not escrowed. A successor would republish `hl7-rust/apt` with a new key and update `/etc/apt/keyrings/hl7.asc`. |
| The GitHub Actions token (`GITHUB_TOKEN`), which GitHub issues to each workflow run | The GitHub Release for an `hl7-cli-v<version>` tag, and its files: `release-binaries.yml` and `release.yml` (`cargo-dist`) upload binaries, checksums, and installers, and `release-windows-packages.yml`, started by hand, uploads the `.nupkg` and `hl7.json` | Nobody holds it; whoever can push such a tag, or start those workflows, can use it | Goes with the GitHub organisation. |
| A Chocolatey API key (repository secret `CHOCOLATEY_API_KEY`) | The `hl7` package on the Chocolatey Community Repository, pushed by `release-windows-packages.yml` when started with `publish_choco` | The maintainer; a copy is a GitHub Actions secret | The maintainer's Chocolatey account. |
| The maintainer's GitHub login and SSH key, used on other repositories | The Homebrew tap `hl7-rust/homebrew-tap` (formula and bottles), the Scoop bucket `hl7-rust/scoop-bucket` (`bin/publish-scoop`), the APT repository `hl7-rust/apt`, and winget manifest submissions to `microsoft/winget-pkgs` | The maintainer, on his own machine | As for the GitHub account and SSH key above. |

**The honest reading of that table:** every publishing identity terminates
at one person's GitHub account, Chocolatey account, or hardware. There is no
signing key escrow and no second holder anywhere. That is the residual
risk, and it is stated rather than mitigated, because no mitigation is
available to a one-person project without a legal entity behind it.

**The crates.io API token is a long-lived credential, not Trusted
Publishing, and that is a deliberate wait rather than an oversight** —
[`spec/trusted-publishing/index.md`](spec/trusted-publishing/index.md)
states the intent: adopt it once it works the same way across every code
forge this project publishes from and every destination it publishes to,
not piecemeal per forge. Re-checked 2026-11-20 (previously 2026-09-01), so
the wait is against current fact rather than an old assumption:
crates.io's OIDC-based Trusted Publishing has been generally available
for GitHub Actions since July 2025; GitLab CI/CD support is still
GitLab.com-only beta (self-hosted GitLab is not supported); and
CodeFloe runs Forgejo, which still has no support on crates.io's side (Forgejo's
tracking issue `codeberg.org/forgejo/forgejo/issues/9939` was closed
2026-03-20 as awaiting crates.io). Since this project mirrors across
GitHub, GitLab, and CodeFloe, adopting it for GitHub alone would
mean the one credential this
table cannot yet retire staying long-lived regardless — a partial win, not
the one this project is holding out for. Revisit when Forgejo support
lands; `tasks.md` tracks it.

**Release tags use `<crate>-v<version>`; commits and tags are signed from 2026-08-27
onward.** Annotated `<crate>-v<version>` tags were backdated onto the
first three releases. The [December 29 audit](spec/release-process/index.md#december-29-2026-audit)
found missing tags for `hl7-2` and four converters from 2026-11-15.
Run `bin/check-release-tags --mirrors` from a full checkout to compare
the local annotations and commits with every push destination of `origin`.
A tag alone is not proof of anything by itself — anyone with
push access could retarget one — which is what signing adds.

This repository signs with SSH (`gpg.format ssh`, `commit.gpgsign` and
`tag.gpgsign` both `true`), keyed to a dedicated passphrase-protected
signing key created for exactly this — deliberately not the unattended
automation key already used to push, since a signature a script could
produce unattended would not mean anything. Local verification is wired
through `gpg.ssh.allowedSignersFile`, and both paths were exercised for
real, not merely configured: a commit and an annotated tag were each made,
verified (`Good "git" signature for joel@joelparkerhenderson.com`), and
discarded as a test before this paragraph was written.

**Commits and tags before 2026-08-27 are unsigned and stay that way** —
signing is not retroactive, and rewriting history to add it would cost more
than it is worth. Authorship for that period rests on the GitHub account
and the committer identity in the history, not on cryptography, and that
is said plainly because a reviewer will check.

The signing key is registered as a Signing Key on GitHub and GitLab, and
both show signed commits as verified via their own APIs — not just locally.
It is not registered on CodeFloe, which shows the same commits as
unverified (checked 2026-12-23).

## What is not here yet

Named rather than quietly omitted, because their absence is itself
information for an evaluation:

- **No committed response window for a security report.**
  [`SECURITY.md`](SECURITY.md) now exists and names the private channels,
  but it promises best effort rather than a deadline, because one person
  with no on-call rotation cannot meet a deadline. What it does give you is
  an escape hatch: no response in 14 days and you should publish.
- **No release automation for crates.io, in the CI-workflow sense.** Since 2026-08-26,
  `.github/workflows/ci.yml` runs the [`CONTRIBUTING.md`](CONTRIBUTING.md)
  gates — tests, lints, formatting, rustdoc, the MSRV floor — on every push
  and pull request. No workflow runs `cargo publish`, and a crates.io release
  still runs from one laptop — but since 2026-09-02 it is no longer necessarily
  typed by the person at that laptop: an agentic tool he directs may
  execute it, within
  [`spec/release-process/index.md`](spec/release-process/index.md)'s
  bounds. That is a narrower thing than "automation" — a scheduled or
  unattended crates.io publish is still exactly the gap this bullet names.
  Other things are published by workflow: the GitHub Release for an
  `hl7-cli` tag, its binaries and installers, the Windows packages, and, when
  asked, the Chocolatey push (see
  [Publishing identities](#publishing-identities-and-where-they-live)).
- **No release signing, no reproducible-build attestation.** A CycloneDX
  SBOM (one document per crate) generates in CI on every push and pull
  request since 2026-09-01 — see [`SECURITY.md`](SECURITY.md) — but it is
  a CI artifact, not something a release carries.

## Issue response expectation

**Issues are read within a week.** That is a best-effort target from one
person, not a contract, and it is the expectation the issue templates
(`.github/ISSUE_TEMPLATE/`) point at. A read is not a fix: triage says
what happens next, and [`CONTRIBUTING.md`](CONTRIBUTING.md) says which
kinds of report move fastest. Security reports do not go through issues at
all — [`SECURITY.md`](SECURITY.md) has the private channels, and its own
escalation path if nothing comes back within 14 days.

## If the maintainer is unavailable

There is no succession plan that a document can create. What exists
instead:

- **Nothing already published disappears.** Crates.io releases are
  immutable and cannot be unpublished, only yanked — which needs the owner
  anyway. A deployment already running is unaffected by maintainer
  availability, and these crates fetch nothing at run time, so nothing
  degrades on its own.
- **Nothing new ships.** No release, no fix, no dictionary coverage, no
  security patch.
- **The work is not lost.** The licence is seven-way permissive-or-copyleft
  at your option, the history is public and mirrored across code forges (GitHub, GitLab, and CodeFloe), every
  behavioral rule is written down in a numbered `spec/index.md`, and every
  claim the project makes about itself is in
  [`spec/conformance/index.md`](spec/conformance/index.md),
  [`spec/phi/index.md`](spec/phi/index.md), and
  [`spec/benchmark/index.md`](spec/benchmark/index.md). A fork is a
  complete and legitimate continuation, and the project's position is that
  it should be taken rather than waited on. The specs exist substantially
  so that a fork can be maintained by someone who never spoke to the
  author.

If you depend on this software in a clinical setting and that position is
not acceptable to you — it reasonably may not be — the mitigation is on
your side of the boundary: pin a version, keep a fork you can build, and
budget for maintaining it. That is a truthful answer, and more useful than
a continuity plan with nobody behind it.

## Onboarding checklist

For a new maintainer, in order:

1. Read [`AGENTS.md`](AGENTS.md), then every file under `spec/`.
2. Run the gates in [`CONTRIBUTING.md`](CONTRIBUTING.md) §Before you open a
   pull request.
3. Read [`spec/release-process/index.md`](spec/release-process/index.md),
   [`spec/threat-model/index.md`](spec/threat-model/index.md), and
   [`spec/architecture-decisions/index.md`](spec/architecture-decisions/index.md).
4. Set up SSH commit signing, and confirm a signed commit verifies.
5. Receive access only from the current maintainer: repository mirrors,
   crates.io ownership, and the security-report channel.

## Adding a maintainer

The route is in [`GOVERNANCE.md`](GOVERNANCE.md), and it is deliberately
informal: sustained, reviewed contributions until the maintainer trusts
your judgement on changes you did not write, then a conversation you are
welcome to start. Dictionary coverage and answering other people's issues
are the two clearest paths — see [`CONTRIBUTING.md`](CONTRIBUTING.md).

When someone takes it, this file gains a row, `CODEOWNERS` gains their
identity on the areas they own, the table above gains a second holder
wherever the identity permits one, and `GOVERNANCE.md` gains a section on
how two people decide when they disagree. Those are the whole mechanism.
