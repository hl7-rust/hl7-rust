# Plan — `hl7` Rust workspace

Goal: a production-grade, spec-driven Rust workspace for the HL7® v2 and v3
standards — 19 crates covering messages, derives, MLLP, SOAP, Serde, and
the ER7/XML/JSON conversions — professionalized for its real audience:
healthcare professionals and the engineers who serve them, worldwide, in
settings where a wrong claim has clinical cost.

Method: **specification-driven development.** Behavior is written down in the
per-crate `spec/` directories before it is implemented, and repository-level
policy lives in the workspace `spec/` (30 workspace specifications, including
[`spec/hl7-trademarks-fair-use/`](spec/hl7-trademarks-fair-use/index.md),
[`spec/phi/`](spec/phi/index.md),
[`spec/containerization-with-podman/`](spec/containerization-with-podman/index.md),
and [`spec/debian-apt-package/`](spec/debian-apt-package/index.md)). Nothing in this file is a claim of what
works — that is what the crates' specs and tests are for. Day-to-day execution
items live in [`tasks.md`](tasks.md), where a `[x]` means verified, not
intended.

## Where the workspace stands (2026-12-30)

The [thirty-first release](CHANGELOG.md#2026-12-29-thirty-first-release)
shipped all 19 workspace crates (`hl7` 0.12.0, `hl7-cli` 0.7.0, `hl7-core`
0.3.0, and siblings) on Rust `1.101.0` with MSRV raised to `1.99` (N-2),
rebuilt `inspector.wasm` with cross-host JSON parity verification, and
deployed `hl7-rust.github.io` (`a8ed6be`). All 260 release tags now match
across local, GitHub, GitLab, and CodeFloe (`bin/check-release-tags
--mirrors`). The [CI disk measurements](spec/tests/optimizations/index.md#7-hosted-ci-disk-pilot-2026-12-29)
completed the cold coverage run (`52648826133`) and set cleanup targets
for all four jobs (Stable 6 GiB, MSRV 5 GiB, Coverage 5 GiB, SBOM 4 GiB).
The December 30 [mutation run](spec/mutation-testing/index.md#december-30-2026-hosted-comparison-across-all-17-crates)
(`52648843617`) verified all 17 crates on `7b5502f` at **99.7%** (1,910
caught, 6 accepted missed, 13 timed out, 332 unviable) with all 2,261
outcomes identical between serial and sharded strategies. Remaining open
items in [`tasks.md`](tasks.md) are maintainer-gated or external (APT GPG
passphrase publish for `hl7-cli-v0.7.0`, winget PR review, HL7 trademark
reply, maintainer-supplied v2.5 XSD schemas for B10, clinical review, and
an idle-host Criterion benchmark capture).

The twentieth release (2026-12-22) moved `hl7-2` and `hl7-3` into
`hl7-core`, made `hl7` include every library crate by feature, renamed
`hl7-random` to `hl7-fake`, and made `hl7 generate` `hl7 fake`. The
nineteenth release
(`CHANGELOG.md`, 2026-12-21, `486890a`) added `hl7-cli` 0.1.0 — the one
binary, `hl7`, with `hl7 v2`, `hl7 fake`, and `hl7 convert` — and
`hl7-fake` 0.1.0 (seeded synthetic test messages), and shipped patch
releases of `hl7-2` and the five conversion crates, which no longer carry
binaries. Before it, the eighteenth release
(`CHANGELOG.md`, 2026-12-20) shipped nine patch releases (`2192bc6`) aligning `er7`
`0.5.3`, `jiff` `1.1.1`, `hl7-2-xml-lite-helper` `0.2.3`, tiered local CI
(`spec/tests/optimizations/`), `CODE_OF_CONDUCT.md` 3.0 harmonization, root
`CLAUDE.md`, and website upgrades (Lily Design System 0.23, Schema.org
JSON-LD, `security.txt` refreshed to `2027-12-20`, FAQ typo fix) after the
seventeenth release (twelve patch releases, `3ac1a6e`, 2026-12-15).
Fuzz targets exist in 10 of 19 crates (`spec/rust-fuzz/index.md`), and Criterion
benches in 7. The root document set is nearly
complete: GOVERNANCE, SECURITY, LICENSE, CONTRIBUTING, MAINTAINERS,
AI_STATEMENT, RFC, CODEOWNERS, CITATION.cff, NEWS, COMPARISONS, BENCHMARKS,
INSTALL, CHANGELOG, and `.github/FUNDING.yml` all exist and are substantive.
Two Agent Skills (`hl7-skill/`, `hl7-rust-maintainer-skill/`) and root
`llms.txt`/`llms.json` were added 2026-08-30, per `spec/agent-skills/`
and `spec/llms-json-and-llms-txt/`.
The honest part of that document set is that it *names its own gaps* —
originally unsigned commits, no tags, no SBOM, no committed response window
— rather than implying they are covered. This plan exists to close those
gaps deliberately instead of leaving them as standing confessions; three of
the four have since closed (see workstream 3 below), and this file is
re-verified against current state each time it's revisited rather than
trusted from its last edit date.

## Workstreams — professionalization (2026-08 onward)

Six workstreams, shared with the sibling repositories (`er7-rust`,
`fhir-rust`, `snomed-rust`, `openehr-rust`) so the family converges on one
posture. Open items for each are in `tasks.md`.

1. **Governance.** GOVERNANCE.md, MAINTAINERS.md, and RFC.md exist and are
   candid about the single-maintainer model. Conduct closed 2026-08-26:
   root `CODE_OF_CONDUCT.md` (Contributor Covenant 3.0, plus the
   claim-accuracy clause this project takes as seriously as harassment,
   single-maintainer escalation note, and trademark footer), with
   `CONTRIBUTING.md` §Conduct pointing to it and carrying the reporting path. This paragraph said the opposite —
   "there is no `CODE_OF_CONDUCT.md`" — ever since, stale from before this
   file's own three comprehensive sweeps (all 2026-08-30, four days after
   the file it was contradicting existed); none of them caught it because
   none re-read this workstream's own prose against the file it was
   talking about, only against `tasks.md`'s log, and this file's own
   summary was the thing that had drifted. A genuinely new decision landed
   in this workstream 2026-09-02: `spec/release-process/index.md`
   authorizes an agentic tool to decide, on its own judgment, that a
   change warrants a crates.io release and execute it, within stated
   bounds — see `AI_STATEMENT.md` §5's new `autonomous` row. "One person
   decides" (this file's own governance framing, and GOVERNANCE.md's) is
   unaffected in substance: the decision to grant that scope, and every
   bound the tool operates inside, is still the maintainer's alone.

2. **Compliance — licensing and trademarks.** The fair-use work is done for
   the word marks (® on first use per page, the disclaimer footer, per
   `spec/hl7-trademarks-fair-use/`), but one thing remains: the org name,
   crate names, and domain use the HL7 mark beyond fair use, and the written
   permission request (sent 2026-08-25) has no answer yet. Both provable
   compliance artifacts a legal review asks for are now present:
   `LICENSES/` with all seven full license texts, and
   `spec/schema-data-provenance/index.md` for the bundled
   `hl7-core/schemas/v2.*.json` table data (2026-08-27), which traces the
   tables through the `git subtree`-preserved history of the two former
   standalone repositories to their founding commit and states plainly that
   the commit cites no source. The trademark rules are checked by
   `bin/check-trademarks` in CI as of 2026-08-26.

3. **Security and supply chain.** SECURITY.md is substantive and honest. Its
   declared gaps have been the work list; closed entries include:
   `#![forbid(unsafe_code)]` is in all 20 library and binary roots; CI exists as of
   2026-08-26 — `.github/workflows/ci.yml` runs the CONTRIBUTING.md gates
   (fmt, clippy, test, rustdoc, MSRV) on every push and pull request, plus
   a `site` job (added 2026-08-29) that actually builds
   `hl7-rust.github.io`, closing a gap where Dependabot's green checkmark
   on a site PR used to prove nothing; `.github/workflows/security.yml`
   runs `cargo deny` (advisories, licenses, bans, sources per `deny.toml`)
   on push plus a weekly cron. Release tags use `<crate>-v<version>`.
   The [December 29 audit](spec/release-process/index.md#december-29-2026-audit)
   identified five missing November 15 tags and 94 missing tags on CodeFloe,
   all restored and verified on 2026-12-30 (`260` matching tags across all
   three mirrors). Commits and tags
   are SSH-signed as of 2026-08-27, verified
   `verification.verified: true` on GitHub and GitLab alike;
   and a CycloneDX SBOM (one document per crate) generates in CI on every
   push and pull request as of 2026-09-01, though only as a workflow
   artifact — no release carries one. CI was the keystone — every other
   check (trademarks, doc links, dependency audit, the SBOM, the website
   itself) now has a place to run. The published threat model landed
   2026-11-19; it names complete-input resource exhaustion as a residual risk
   instead of mistaking JSON/XML depth limits or the MLLP frame
   limit for universal byte limits.

4. **Privacy and patient data.** `spec/phi/index.md` is a real PHI analysis
   (9 sections, grep-checkable claims, an honest "what is not defended
   against" list), and it is now fronted by a root `PHI.md` (2026-08-26) in
   the family's Q&A-table shape, for the hospital-privacy-officer reader
   who won't go looking under `spec/`.

5. **Outreach.** `help/outreach/index.md` (2026-08-25) is the campaign plan,
   and it gates itself correctly: issue templates and a stated response
   expectation landed 2026-08-26, and the trademark request was sent
   2026-08-25 — but the gate is on HL7's answer, not on the sending, so
   trademark resolution remains the unmet prerequisite: no promotion until
   the request is answered. NEWS.md's press posture is ready.

6. **Audit and harmonization.** This file and `tasks.md` are the ongoing
   findings register and plan/tasks history. Four comprehensive sweeps have
   run — three on 2026-08-30, a fourth on 2026-09-03 with an explicit
   per-surface checklist and six parallel audits — all prompted by the same
   plain "update, upgrade, harmonize, annotate, audit, fix" instruction
   repeated. The fourth found the exact failure mode the family exists to
   guard against, recurring: the `/spec/` page's miscount (third sweep
   fixed it once; it drifted back after two more specs landed) and a
   prior sweep's `hl7-rust-maintainer-skill/SKILL.md` fix that never
   reached its own website mirror. It also found one genuine code-vs-doc
   question — a `--strict` CLI exit-code claim wrong in three docs —
   resolved by tracing the real control flow rather than guessing which
   side to trust. The second,
   after the two Agent Skills and `llms.txt`/`llms.json` were added,
   caught an unsigned-commits claim in `SECURITY.md`/`CODEOWNERS` left
   stale since signing landed 2026-08-27, `hl7-3/AGENTS.md` never updated
   for its 2026-08-19 struct-mode feature, and the benchmark
   re-measurement's own `er7` version transcribed wrong. The third caught
   something the first two didn't check for at all: local `main` was 11
   commits ahead of every remote the whole time, so the second sweep's own
   fixes never reached GitHub, GitLab, or Codeberg — plus a scatter of
   single-line drift (a false filesystem-access claim repeated in two
   files, stale benchmark figures in `NEWS.md` alone, the website's
   `/spec/` page undercounting again after two new specs landed, malformed
   YAML frontmatter in `hl7-skill/SKILL.md`, and `llms.txt`/`llms.json`
   inheriting a consumer-count bug already fixed elsewhere before those
   two files existed) — `tasks-archive.md` has the full account of all
   three, moved there 2026-09-01 when `tasks.md` outgrew its 40 KB budget.
   The family conventions to converge on: the canonical
   special-files list (the local
   `spec/special-files-for-public-repos/index.md` was re-synced from the
   `fhir-rust` copy 2026-08-26, typos fixed), MSRV N−2 (raised from N−3
   2026-08-29, per `spec/rust-msrv-n-minus-2/index.md`), `AGENTS.md`-style
   playbooks, and automated doc gates.

## Production interoperability review (2026-11-19)

The first priority is fidelity at an interface boundary. The typed JSON
converter accepted a lone surrogate as the replacement character and
accepted malformed numbers as observation text. The converter now returns
a JSON error for these cases. A valid large number keeps its source
spelling, and literal and escaped multilingual text render identically.
The public converter tests exercise all three outcomes.
[JSON reader contract](hl7-2-from-json-into-er7/spec/index.md#2-json-parsing-srcjsonrs)

The acknowledgement builder now swaps the full application and facility
fields using the received ER7 separators. A framed regression covers an
empty namespace, escaped data, and the echoed control ID.
[MLLP acknowledgement contract](hl7-2-mllp/spec/index.md#51-what-is-generated)

The runnable Latin-1 example decodes a synthetic frame in the caller,
sets the reply's MSH-18, and checks the exact encoded reply frame.
[Encoding contract](spec/conformance/index.md#hl7-v2-encoding)

The cross-platform CI job passed on Windows and macOS. It covers file and
stdin conversion, CR and CRLF rendering, and a loopback MLLP exchange with
default features. The installation guide records only those tested surfaces.

Workspace line coverage is now enforced at 100% distinct shipped source lines
with all features enabled from a clean instrumented target; tests, benches,
and examples are excluded from the denominator by path.
[Coverage contract](spec/test-coverage/index.md)

## Open decisions (awaiting a call, not code)

- **HL7 written permission.** The request was sent 2026-08-25; the reply is
  pending. If HL7 declines, the org/crate/domain naming question reopens —
  which is why outreach stays gated on the answer, not on the sending.
- ~~**Schema data provenance.**~~ Written 2026-08-27:
  `spec/schema-data-provenance/index.md` traces the tables through the
  `git subtree`-preserved history of the former standalone repositories to
  their founding commit, states that no HL7® file is vendored anywhere in
  this workspace, and states plainly that the founding commit itself cites
  no source. Whether that is *sufficient* for a given legal review is now
  RFC.md §12's question, not an undocumented gap.
- ~~**CI hosting shape.**~~ Decided 2026-08-26: one workflow at the root
  covering the whole workspace (`.github/workflows/ci.yml`, the `fhir-rust`
  pattern). Nothing here needs engine containers.
- ~~**Zenodo DOI, and Open Collective.**~~ Decided 2026-09-02: both
  deferred by the owner's own choice, not blocked on anything this file
  or `tasks.md` can close — each needs the owner's own account, and
  neither is happening right now. `tasks.md`'s Outreach and Funding
  sections carry the full reasoning; revisit only if the owner raises
  either again.

## Non-goals (for now)

- No interface-engine ambitions (routing, transformation pipelines, UIs).
- No new crates until the professionalization workstreams are closed; the
  workspace grows trust before it grows surface. Overridden once, by the
  maintainer's explicit direction on 2026-09-10, for the three `serde-hl7`
  crates — see [`serde-hl7/plan.md`](serde-hl7/plan.md) for the evaluation
  and the decision. The same direction stood in for `GOVERNANCE.md`'s
  issue-first step for a new crate. The rule stands for anything else.

## Risks & watch items

- The document set's self-declared gaps are now promises. "No CI" fell
  2026-08-26, "no dependency audit" fell the same day (`cargo deny` in
  `security.yml`), "zero git tags" fell 2026-08-27 (70 tags, backfilled and
  ongoing), "unsigned commits" fell 2026-08-27 too (SSH signing, verified
  on GitHub and GitLab), and "no SBOM" fell 2026-09-01 (a `sbom` job in
  `ci.yml` generates one CycloneDX document per crate on every push and
  pull request). That last one closes only the generation half, not the
  distribution half: nothing attaches these documents to a crates.io
  release, since publishing and tagging are separate manual steps — a
  narrower claim than the sibling `fhir-rust`'s SBOM-per-release, stated
  that way rather than implied to be the same thing.
- BENCHMARKS.md's watch item made good on itself, once: it was re-measured
  2026-08-26 against `hl7-2` 0.2.6, but `hl7-2` released twice more since
  (0.2.7, then 0.3.0 on 2026-08-29) without a re-measurement, and the
  figures went stale — the exact failure mode the watch item predicted.
  Caught and re-measured 2026-08-30 against `hl7-2` 0.3.0 / `er7` 0.2.1
  (`tasks-archive.md` has the full account, moved there 2026-09-01). The
  watch item itself doesn't close:
  a claims-accuracy culture has to keep re-checking this every time a
  release moves past the measured version, not just once.
- ~~`CODEOWNERS` asserts the repo has no `.github/` directory; it has one.~~
  Fixed 2026-08-26. The general watch item stands: small falsehoods in
  governance files are the failure mode this family exists to avoid.
- **New watch item, 2026-09-02.** `spec/release-process/index.md`
  authorized an agentic tool to decide, on its own judgment, that a change
  warrants a crates.io release. The bounds are written down and gate-
  checked (pushed and CI-green, semver and inter-crate requirements
  verified, a real landed change, a record left behind), but the first
  time this authority is actually exercised is the real test of whether
  the bounds hold in practice, not just on paper — this line should be
  updated with that first instance's outcome, not left describing only
  the policy.

## Trademarks

HL7®, and FHIR® are the registered trademarks of Health Level Seven
International and their use of these trademarks does not constitute an
endorsement by HL7.
