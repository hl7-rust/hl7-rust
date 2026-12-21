# Tasks

Execution checklist; rationale and workstreams live in [`plan.md`](plan.md).
A `[x]` here means the work is **verified done**, not intended — check items
off in the same change that completes them, with the evidence named.

## Done (verified 2026-08-26, the state this file starts from)

- [x] All 14 crates published to crates.io; release recorded in
      `CHANGELOG.md` with per-crate versions.
- [x] Root document set exists and is substantive: GOVERNANCE.md, SECURITY.md,
      LICENSE.md, CONTRIBUTING.md, MAINTAINERS.md, AI_STATEMENT.md, RFC.md,
      CODEOWNERS, CITATION.cff, NEWS.md, COMPARISONS.md, BENCHMARKS.md,
      INSTALL.md, CHANGELOG.md, `.github/FUNDING.yml`.
- [x] Trademark fair-use rules implemented in prose per
      `spec/hl7-trademarks-fair-use/index.md`: ® after first use per page and
      the disclaimer footer in README.md, LICENSE.md, SECURITY.md,
      GOVERNANCE.md, CONTRIBUTING.md; site footer per CHANGELOG.
- [x] PHI analysis exists at `spec/phi/index.md` (9 sections, checkable
      claims, explicit non-defenses).
- [x] Outreach research exists at `help/outreach/index.md` (audiences,
      channels, 90-day sequence, prerequisites) and correctly gates promotion
      on trademark resolution and issue-response readiness.
- [x] BENCHMARKS.md is measured (Criterion, machine/toolchain/date recorded),
      not written.

## Next up

Grouped by `plan.md` workstream. Order within a group is priority order.

### Security and supply chain

- [ ] Adopt Trusted Publishing for crates.io releases, in place of the
      long-lived API token, once it is production-ready across GitHub,
      GitLab, and Codeberg — the policy in
      `spec/trusted-publishing/index.md`. Re-checked 2026-11-20 (previously
      2026-09-01), so this is against current fact, not a stale one: GitHub
      Actions has been GA since July 2025; GitLab CI/CD support is still
      GitLab.com-only beta (self-hosted GitLab unsupported, per the Rust
      blog's 2026-01-21 development update); Codeberg/Forgejo still has no
      support on crates.io's side, and the wait got no closer this check —
      Forgejo's own tracking issue
      (`codeberg.org/forgejo/forgejo/issues/9939`) was closed 2026-03-20 as
      "not actionable," a maintainer stating plainly that trust has to be
      established from crates.io's side first, which hasn't happened; the
      "Forgejo has done OIDC token-issuance work on its own side" framing
      this line carried before is now stale and dropped rather than
      repeated. Adopting it for GitHub alone would leave the token this
      project is trying to retire long-lived regardless, since the
      workflow still has to exist for the other two mirrors — a partial
      win the stated policy declines. MAINTAINERS.md's
      publishing-identities section and RFC.md §8 both state this now;
      revisit when Codeberg lands.
- [x] Consciously accept, here, the declared gaps closing the SBOM and
      fuzzing items above left standing — `spec/professionalization/index.md`
      rule 3 requires every gap `SECURITY.md` or `MAINTAINERS.md` names be
      "closed or consciously accepted in `tasks.md`," and naming them in a
      spec-file status paragraph (which rule 3 itself now does, dated
      2026-09-01) is not the same as this file doing the accepting. Doing
      that now rather than leaving the rule's own audit trail with a
      hole one level deeper than the one this session already closed
      twice today:
      - **`er7`'s unfuzzed ER7 parsing surface.** Out of this repository's
        control — `er7` is a dependency this workspace does not publish,
        so there is no code here to add a fuzz target to. Would close if
        `er7` grew its own, or if this project ever vendored the parsing
        layer, neither planned.
      - **No release signing (of the crates.io artifact), no
        reproducible-build attestation.** No mechanism identified.
        `cargo publish` has no first-party signing story as of this
        writing; revisit if one appears (Sigstore-for-crates and similar
        efforts exist but are not something a single-maintainer project
        can adopt unilaterally — it needs crates.io's side to exist first,
        the same shape of wait as the Trusted Publishing item above).
      - **No published threat model — closed 2026-11-19.**
        [`spec/threat-model/index.md`](spec/threat-model/index.md) now names
        the assets, trust boundaries, attackers, controls, and residual risks.
        It records that recursive JSON/XML depth and incomplete
        MLLP buffering are bounded while complete inputs have no universal
        byte limit, and gives the deployment controls that therefore remain
        the caller's responsibility. `SECURITY.md` and the public repository
        maps link to it in the same change.
      - **No release automation (`MAINTAINERS.md`), in the CI-workflow
        sense.** A crates.io release is still `cargo publish` from the
        maintainer's own laptop for all fourteen crates — 2026-09-02's
        `spec/release-process/index.md` widened *who on that laptop* may
        decide to run it (an agentic tool, within its bounds), not *where*
        it runs from; a scheduled or CI-triggered publish is still exactly
        this gap. Automating that (a tag-triggered workflow) is real
        engineering, not a documentation fix, and per
        `spec/trusted-publishing/index.md`'s policy it would have to carry
        Trusted Publishing's OIDC flow rather than a workflow-embedded
        long-lived token, so it is blocked on the same Codeberg wait as
        that item, not merely deferred alongside it.
      - **No committed security-response window (`MAINTAINERS.md`).**
        The one gap on this list that is not awaiting a mechanism: a
        deliberate stance, stated where it is declared — one person, no
        on-call rotation, a 14-day escape hatch to publish instead of a
        deadline nobody could keep. Revisit only if the maintainer model
        changes (a second maintainer, per `GOVERNANCE.md`'s succession
        section).

### Governance

Completed — archived verbatim in
[`tasks-archive-2026-12.md`](tasks-archive-2026-12.md#governance).

### Compliance — licensing and trademarks

- [x] **Record the status of the HL7® written-permission request** (org name,
      crate names, domain — all beyond fair use per
      `spec/hl7-trademarks-fair-use/index.md`) — sent half done: the request
      was sent 2026-08-25 and that date is now recorded (README,
      `TRADEMARKS.md`, `plan.md`, the trademark spec, the outreach gate).
      The outcome is the remaining half, tracked by the next item.
- [ ] **Record the outcome of the HL7 written-permission request** when the
      reply arrives (pending as of 2026-08-26). Outreach stays gated on the
      answer, not on the sending, per `help/outreach/index.md`; if HL7
      declines, the org/crate/domain naming question reopens.
- [x] Restore an automated trademark checker — done 2026-08-26:
      `er7-rust/bin/check-trademarks` ported as `bin/check-trademarks`,
      running in CI (`.github/workflows/ci.yml`, trademarks job) and
      exiting 0 across the workspace after 28 in-scope fixes. Scope is
      deliberate and documented in the script header and the trademark
      spec's Assurance section: markdown, crate-root rustdoc, and the site
      footer were covered first, and the deferred remainder closed on 2026-12-15
      (per-route site source, `Cargo.toml` descriptions, `llms.{txt,json}`,
      non-root `.rs` rustdoc, and all six binaries' `--help` output).
      (The orphaned `__pycache__/tm.cpython-311.pyc` is gone and
      `__pycache__/` is now ignored; it was a stray from an ad-hoc helper
      script, not a checker worth restoring.)
- [x] State the provenance and terms of the bundled
      `hl7-2/schemas/v2.1–2.9.json` table data — done 2026-08-27:
      `spec/schema-data-provenance/index.md`. Traced through the `git
      subtree`-preserved history of the two former standalone repositories
      (one hop further than "sibling crates' copies," which is where
      `hl7-2/spec/index.md:43` had left it) to the founding commit
      `6afe87f`, which cites no source for the table content — stated as a
      real gap rather than filled with a guess. States the idea/expression
      legal reasoning, the terms (project license, no HL7® file vendored
      anywhere in the workspace), and what would close the sourcing gap.
      Linked from `hl7-2/spec/index.md` §0, the website `/spec/` page,
      RFC.md §12, and `plan.md`'s open-decisions list, all updated in the
      same change. The website `/spec/` page's own count of workspace specs
      was stale before this ("Four specs" naming only four of what were
      already ten `spec/` subdirectories); corrected to list five with
      pages and name the other five as not yet paged — a smaller, adjacent
      but real gap, not fully closed here.
- [x] Add `LICENSES/` with the full text of all five licenses in the SPDX
      expression (REUSE convention; `fhir-rust/LICENSES/` is the model) —
      done 2026-08-26: five files copied from the `fhir-rust` model,
      `LICENSE.md`'s table now links each local text alongside the URL.
- [x] Consolidate the trademark position into a root `TRADEMARKS.md`
      (the `er7-rust` file is the model: verbatim notice, mark-by-mark table,
      what is and is not claimed) — done 2026-08-26, adapted honestly for
      this repo's difference from `er7-rust`: the names here *do* use the
      HL7® mark beyond fair use, and the file states the pending-permission
      status plainly. Passes `bin/check-trademarks`.

### Privacy and patient data

- [x] Add root `PHI.md` fronting `spec/phi/index.md` for a privacy-officer
      reader — done 2026-08-26, in the `fhir-rust` Q&A-table shape. Every
      row was re-verified against the spec or the code; the verification
      caught and fixed one overbroad spec claim (`std::fs` does appear in
      one library source — the XSD-dictionary generator, whose purpose is
      reading the schema files you name; spec/phi table row corrected in
      the same commit).

### Outreach

- [ ] Blocked until the trademark item above is done (issue templates landed
      2026-08-26) — then execute `help/outreach/index.md`'s phase 1. Its
      stale note that the trademark notice "is not yet carried on the
      website" was corrected 2026-08-26 (site footer, crate rustdoc, and —
      later the same day — every Cargo.toml description carry it).
- [x] Add `version` and `date-released` to `CITATION.cff` — done
      2026-08-26: cites the umbrella `hl7` crate, 0.1.4, released
      2026-08-26 per CHANGELOG.md, with a comment saying the workspace
      versions independently.
- [ ] Add a DOI to `CITATION.cff` once a Zenodo deposit exists.
      **Deliberately deferred, 2026-09-02** — the owner's decision, not a
      stalled blocker: the deposit needs the owner's own account, the same
      shape of call as Open Collective below, not happening right now by
      choice. Revisit only when the owner raises it again.

### Funding

Per `spec/free-open-source-funding/index.md`.

- [x] Set up GitHub Sponsors — already live (re-verified 2026-08-28:
      `github.com/sponsors/joelparkerhenderson` returns a real sponsor
      page, not a "not accepting sponsors" state).
- [ ] Set up Open Collective. **Deliberately deferred, 2026-08-28** — the
      owner's decision, not a stalled blocker: creating a collective and
      choosing a fiscal host is an identity/financial step nobody should do
      but the owner, and it is not happening right now by choice. Checked
      before deferring, so the deferral is informed rather than an excuse:
      no collective exists yet at any plausible slug —
      `opencollective.com/{hl7-rust,hl7rust,hl7-for-rust,hl7-2,er7-rust,
      joel-parker-henderson,joelparkerhenderson}` all resolve to the site's
      generic search shell (`<title>Search</title>`), not a real
      collective. `.github/FUNDING.yml`, `CONTRIBUTING.md`, and `NEWS.md`
      say so plainly rather than pointing at a slug that does not exist —
      the last thing a funding page should be is broken. Revisit only when
      the owner raises it again. **Reaffirmed 2026-09-02** alongside the
      Zenodo deferral above.
- [x] Add `.github/FUNDING.yml` — already present (`github:
      joelparkerhenderson`), and now comments that an `open_collective:`
      line will be added once the item above is unblocked.
- [x] Update `CONTRIBUTING.md`'s Money section to match — done 2026-08-28,
      names GitHub Sponsors as live and Open Collective as not yet set up
      rather than staying silent about the gap.
- [x] Update `NEWS.md` to match — done 2026-08-28, adds a `## Funding`
      section with the same two facts.
- [x] Refresh BENCHMARKS.md against the released crate versions or mark its
      figures as historical (it cited `hl7-2` 0.2.3; released is 0.2.6) —
      done 2026-08-26: the Criterion suite was re-run on `hl7-2` 0.2.6
      (`cargo bench -p hl7-2`, same machine and toolchain), and
      BENCHMARKS.md, `spec/benchmark/index.md`, and the website page all
      carry the new figures. The re-run also caught and corrected a wrong
      claim: the old table said the figures were over `er7` 0.1.2, but
      `Cargo.lock` has pinned 0.1.1 in every revision — the measurement was
      of 0.1.1.

### Audit and harmonization, and Serde support

All done; the entries are in
[`tasks-archive-2026-12.md`](tasks-archive-2026-12.md).

### Audits of 2026-11-25

Distilled from three audits of revision `249fd38` (VS Code engineering,
clinical interoperability, and a generic quality-improvement list); the audit
files themselves were removed after this was written. Checkboxes below track subsequent work.
Reproduce each finding before fixing it; the observed results were measured
on the audited revision.

#### Clinical interoperability (high priority)

- [x] **Fix the lab example that teaches what `ok` means** (2026-12-04): the
      blood-group result under the lipid panel is now a second lipid result
      (HDL, LOINC 2085-9), the fasting note follows the order, and a fixture
      test pins order, note, and code pairs. Inline strings in tests that
      exercise mechanics still carry the old mix.
- [ ] **Informatician review of that example,** including the codes chosen
      (the first-message tutorial adds triglycerides, 2571-8).
- [ ] **Qualify one clinical interface end to end** — start with a lab-result
      feed and a patient-identity feed: A40 merge (MRG-1/PID-3, same local
      number from two authorities), A08 omit/null/replace, preliminary →
      final → corrected result, local codes/units/`SN` comparators. Note
      the built-in dictionary gives a structure warning and exit 0 for
      synthetic `ADT^A40^ADT_A39`. Expected outcomes agreed with a domain
      specialist first; pin guide, dictionary, and terminology versions; run
      the relevant NIST suite if the feed adopts that profile. Synthetic
      fixtures only.
- [ ] **Independent dictionary comparison** for the entries a pilot uses
      (version-matched, independently sourced); publish checked subset and
      discrepancies per `spec/schema-data-provenance/index.md`.

#### Release-readiness audit (2026-11-26, findings verified against the code)

Taken from a third-party audit of `e63ec51` (the eleventh-release prep,
not yet published: crates.io still serves `hl7-2` 0.3.3). Each finding
below was re-checked against the source before being listed here; the
audit file itself was removed once its content lived here.

- [x] **Release evidence gaps the audit could not close** (closed
      2026-12-03, see Twelfth release) — record
      hosted-CI status and `cargo package --workspace` verification (offline
      verification hit a temporary-registry hash error) in the release
      record before publishing.

#### Contributor checks and editor support

All done; the entries are in
[`tasks-archive-2026-11.md`](tasks-archive-2026-11.md).

#### Generic quality list (condensed; skip anything already done)

The third audit predates current state in places (it cites 95.25% coverage;
coverage is 100%, and fuzzing, Dependabot, and the threat model already
exist). Items not already covered above or elsewhere in this file:

- [x] Property-based round-trip tests (proptest) for the v2 parser
      (2026-11-26: `hl7-2/tests/main/properties.rs`, `proptest` as a
      dev-dependency with default features off, cargo-deny and MSRV 1.98 clean;
      four properties in spec §13 — set/get returns the text written, rendered
      ER7 is a fixed point, reading arbitrary text never panics, redacted
      diagnostics carry no message text. The first run found the item below.)
- [x] **Decide whether parsing should keep a segment's trailing spaces**
      (decided 2026-11-27 by the maintainer: keep trimming each line of
      leading and trailing whitespace, all Unicode `White_Space`, after
      research found HL7 v2 treats trailing blanks as insignificant — ST/ID/IS
      "trailing blanks optional", TX "Trailing spaces should be removed", v2.5
      2.A.74/2.A.78. Spec §2.1 states the rule and the mid-segment asymmetry;
      `normalizes_before_parsing` covers non-ASCII whitespace; the
      round-trip properties now generate tab, no-break and ideographic spaces
      and assert equality up to trailing whitespace.)
- [x] Mutation testing (`cargo-mutants`) baseline and score tracking
      (2026-11-26: `.cargo/mutants.toml`, `bin/test-mutants`,
      `make test-mutants`; method, score definition, and the baseline —
      1,247 caught, 81 missed, **93.9%** — in
      [`spec/mutation-testing/index.md`](spec/mutation-testing/index.md)).
- [x] **Close or accept the 81 surviving mutants** (2026-11-27: 73 closed with
      tests — CLI unknown-option messages, pretty-printer and boundary
      cases, `clock`-feature paths, schema-mode shapes, validator date and
      value checks, sibling-depth tests for every reader — and the other 8
      accepted by name, with reasons, in `spec/mutation-testing/index.md`.
      Workspace score 99.4% (1,322 caught, 8 missed). `--all-features` is now
      part of the mutation run so feature-gated code is measured.)
- [x] **Add mutation testing to CI as a non-blocking report, or on a schedule**
      (2026-11-27: `.github/workflows/mutation.yml`, weekly and on demand,
      uploads every crate's `mutants.out` and fails if more than the 8
      accepted mutants survive. See the December comparison below for the
      subsequent runs and updated limit.)
- [x] Snapshot tests for message rendering and cross-version compatibility
      (2026-11-28). `the_cli_renders_a_v26_acknowledgement` checks the full
      tree and edited ER7 output. `message_timestamp_follows_the_declared_release`
      checks MSH-7 type, validation, and round trips across all 14 releases.
- [ ] Performance regression tests and memory-usage benchmarks (record in
      `spec/benchmark/`).
- [x] Security review checklist for new features (2026-12-03,
      `CONTRIBUTING.md`). (`cargo-deny` and SBOM
      generation already run in CI; `security.txt` landed 2026-11-27 at
      `hl7-rust.github.io/static/.well-known/security.txt`, **expiring
      2027-12-20 — refreshed 2026-12-20** — and verified served on
      2026-12-03.)
- [x] **Website selection guide and FAQ.** On 2026-12-15, linked the existing
      concepts glossary from `/docs/#which-crate`, organized the choices by
      input and task, and expanded `/help/faq/#formats` with the JSON order
      check and XML-only schema shape flag. Site check and build passed.
      Verified local links and anchors on all six changed pages.
- [ ] Website demo to paste a synthetic message and inspect the parse in the browser.
- [x] README badges (CI, crates.io, docs.rs, license) on each crate
      (2026-12-03).
- [x] Maintainer onboarding checklist (2026-12-03, `MAINTAINERS.md`).
- [x] ADRs for major design choices (2026-12-15,
      [`spec/architecture-decisions/index.md`](spec/architecture-decisions/index.md):
      ADR-001 through ADR-009).
- [ ] Async MLLP and WebAssembly exploration (low priority).
- Promotion items (outreach, curated lists, Show HN, etc.) stay gated on
  trademark resolution per `help/outreach/index.md`; not re-listed here.

### Follow-ups from the 2026-11-30 audit and 2026-12-03 update

The audit's findings are fixed and released in the twelfth release. Left:

- [ ] Redesign the SOAP WSDL wire contracts (maintainer sign-off).
- [ ] Clinical review of `oru_r01` samples and
      `request-prpa-in201305uv02.xml`.
- [x] Fuzz targets for the MLLP framer, `hl7_2::parse`/`validate`, both SOAP
      crates, and the Serde crates (2026-12-04; each ran clean for one to four
      minutes).
- [ ] Longer fuzz campaigns, and a scheduled CI job for them if wanted.
- [x] Move `hl7-2-from-er7-into-json` onto `hl7_2::Dictionary` (2026-12-07;
      reads v2.5 types and grammars from `hl7-2`, removes `src/types.rs` and
      `THIRD-PARTY-NOTICES.md`, adds `Hl7Error::Dictionary`,
      `convert_with_dictionary`, `convert_preserving_order_with_dictionary`,
      `preserves_segment_order_with_dictionary`, and CLI `--dictionary`).
- [ ] Re-measure `BENCHMARKS.md` on an idle machine. The 2026-12-03
      `make test-benchmarks` run passed, but under load, so no figure moved.
- [ ] Four converter versions published 2026-11-15 have no tags.
- [ ] Move to TypeScript 7 on the site once `svelte-check` supports it
      without experimental opt-in (re-checked 2026-12-20: `svelte-check`
      4.8.1 still reports TypeScript 7.1.2 support as experimental and
      requires `@sveltejs/ts-content-mapper` + `contentMappers` in
      `tsconfig.json`; pinned `typescript` at `6.0.3`).

### Twelfth release (2026-12-03)

- [x] All 17 crates published from commit `8c6b8ed` (CI and security green),
      at the maintainer's direction; versions in `CHANGELOG.md`.
      `cargo publish --workspace --dry-run` verified every package first.
      17 signed `<crate>-v<version>` tags pushed. Site deployed.
- [ ] This release changed PHI-handling code (diagnostic redaction). The
      maintainer directed the release; review that change after the fact, per
      `spec/release-process/index.md`.
- [x] Advisory or yank (2026-12-05, maintainer): yank older versions.
- [x] Yank the superseded versions — skipped by the maintainer on 2026-12-06;
      the token has no yank scope (see Fourteenth release).
- [x] Decide the fate of the untracked `doc/audits/antigravity.md`
      (2026-12-04, maintainer: assess it into this file, then delete it). See
      "Audit of 2026-11-30, rechecked".
- [x] `make test-mutants` run 2026-12-05 on the working tree (released code
      plus the uncommitted audit fixes): 45 survivors cut to 11, all
      equivalent; score and list in `spec/mutation-testing/index.md`.

### Nineteenth release (2026-12-21)

- [x] Eight crates published from `486890a` in one `cargo publish --locked`
      (`hl7-cli` 0.1.0 and `hl7-random` 0.1.0, first releases, directed by the
      maintainer in session; `hl7-2` 0.7.3 and the five conversion crates as
      patches) after local gates (`12,978/12,978` coverage, MSRV `1.98`,
      literal `rust-version = "1.98"` packaged manifests, no `src/main.rs` in
      the six libraries, dry run),
      [CI](https://github.com/hl7-rust/hl7-rust/actions/runs/50878025646), and
      [security](https://github.com/hl7-rust/hl7-rust/actions/runs/50878025662)
      passed; versions in `CHANGELOG.md`.
- [x] Pushed eight SSH-signed `<crate>-v<version>` tags (`486890a`) to GitHub,
      GitLab, and CodeFloe (Codeberg still returns `Cannot find repository`).
- [x] [GitHub Pages deployed](https://github.com/hl7-rust/hl7-rust.github.io/actions/runs/50879009340)
      subtree `9f985d0` via `make github-pages`; `/crates/hl7-cli/` and the
      news post verified live.
- [ ] `bin/test-ci-local` inside the pre-push hook fails on this machine
      when `kache`'s Cargo shim recurses through the test's own shim; it
      passes with `KACHE_REAL_CARGO` set. Not a code fault; fix the hook or
      the shim lookup.
- [ ] Decide whether `hl7-cli` and `hl7-random` join the mutation-testing
      crate lists (`bin/test-mutants`, `.github/workflows/mutation.yml`).

### Eighteenth release (2026-12-20)

- [x] Nine crates published in dependency order (`cargo publish --locked`) from
      `2192bc6` after local gates (`13,018/13,018` coverage, MSRV `1.98`/`1.99`
      and all nine fuzz checks, `make test-benchmarks`, literal
      `rust-version = "1.98"` packaged manifests, dry run),
      [CI](https://github.com/hl7-rust/hl7-rust/actions/runs/50597588047), and
      [security](https://github.com/hl7-rust/hl7-rust/actions/runs/50597588062)
      passed; versions in `CHANGELOG.md`.
- [x] Pushed nine SSH-signed `<crate>-v<version>` tags (`2192bc6`) to GitHub,
      GitLab, and CodeFloe (Codeberg still returns `Cannot find repository`).
- [x] [GitHub Pages deployed](https://github.com/hl7-rust/hl7-rust.github.io/actions/runs/50602077128)
      subtree `0f846c6` via `make github-pages`. Closed Dependabot PRs
      `#39`–`#46`, cleared 10 notification threads, enabled vulnerability
      alerts on both repos (`0` open alerts), and enabled private
      vulnerability reporting on `hl7-rust.github.io`.

### Seventeenth release (2026-12-15)

- [x] Twelve crates published in one `cargo publish --locked` run from
      `3ac1a6e` after local gates (`13,018/13,018` coverage, `rust-version = "1.98"`
      packaged manifests, dry run), [CI](https://github.com/hl7-rust/hl7-rust/actions/runs/49640227143),
      and [security](https://github.com/hl7-rust/hl7-rust/actions/runs/49640227177)
      passed (`macos-latest` required one targeted rerun after GitHub capacity
      timeout); versions in `CHANGELOG.md`.
- [x] Pushed twelve SSH-signed `<crate>-v<version>` tags (`3ac1a6e`) to
      GitHub, GitLab, and CodeFloe (Codeberg mirror still 404).
- [x] [GitHub Pages deployed](https://github.com/hl7-rust/hl7-rust.github.io/actions/runs/49694449201)
      subtree `68a634b` via `make github-pages`.

### Sixteenth release (2026-12-15)

- [x] The maintainer reviewed and approved the JSON converter's dictionary
      reuse and on-demand variable type lookup before publication.
      Published [`hl7-2-from-er7-into-json` 0.9.1](https://crates.io/crates/hl7-2-from-er7-into-json/0.9.1)
      from `4b8f902` after the local gates, [CI](https://github.com/hl7-rust/hl7-rust/actions/runs/49435545499),
      and [security](https://github.com/hl7-rust/hl7-rust/actions/runs/49435545250)
      passed. Coverage was 13,022/13,022. Checked the packaged manifest
      (Rust 1.98), verified the publish dry run, and compared the downloaded archive
      byte for byte with the local package.
- [x] Pushed the signed `hl7-2-from-er7-into-json-v0.9.1` tag to GitHub,
      GitLab, and CodeFloe. GitHub verified the signature on the tag
      pointing to `4b8f902`.
- [x] [GitHub Pages deployed](https://github.com/hl7-rust/hl7-rust.github.io/actions/runs/49529395358)
      the site subtree as `82ab32a` via `make github-pages`. Verified
      0.9.1 on the live converter page.
- [ ] Resolve the Codeberg mirror. Its repository and organization returned
      404 on 2026-12-15. The main branch and 0.9.1 tag could not be pushed there.

### Fifteenth release (2026-12-10)

Completed — archived verbatim in
[`tasks-archive-2026-12.md`](tasks-archive-2026-12.md#fifteenth-release-2026-12-10).

### Fourteenth release (2026-12-06)

Completed items — archived verbatim in
[`tasks-archive-2026-12.md`](tasks-archive-2026-12.md#fourteenth-release-2026-12-06).

- [ ] The 13 segments' field types come from `hl7-dictionary` (MIT) and its
      data's origin is unstated; B10 below lists the differences to check
      against HL7's v2.5 XML schemas.

### Thirteenth release (2026-12-05)

Completed items — archived verbatim in
[`tasks-archive-2026-12.md`](tasks-archive-2026-12.md#thirteenth-release-2026-12-05).

- [ ] CodeFloe lacks some tags from before this release.

### Audit of 2026-12-03

Completed (A1–A11) — archived verbatim in
[`tasks-archive-2026-12.md`](tasks-archive-2026-12.md#audit-of-2026-12-03).

### Audit and test automation of 2026-12-07

Audit of `98b3654` (`docs/audits/codex/2026-12-07.md`, 7 findings) and
test-automation recommendations (`docs/audits/codex/testing.md`).

**Progress & verification (2026-12-07 / 2026-12-08).** Passed: `cargo fmt --check`,
`cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`,
`cargo test --locked --workspace --all-features --exclude hl7-2-mllp`,
`hl7-2-mllp` socket tests (44 unit + 8 integration) plus MSRV `1.98`/`1.99`
workspace/fuzz checks, `RUSTDOCFLAGS="-D missing-docs -D warnings" cargo doc --locked --workspace --lib --all-features --no-deps`,
`./bin/check-trademarks`, `./bin/check-crypto` (11 lockfiles),
`./bin/check-docs` (173 docs), `./bin/test-coverage` (`13,027/13,027`,
`100.00%`), `./bin/test-mutants` (`hl7-2` `496`/`7`/`6`/`79`,
`hl7-2-from-er7-into-json` `92`/`0`/`0`/`17`, `hl7-3` `55`/`0`/`0`/`6`,
`hl7-3-soap` `97`/`0`/`0`/`12`), XML/JSON CLI round trips on
`hl7-2/samples/oru_r01.hl7`, and `hl7-rust.github.io` `pnpm run check && pnpm run build`.
Release notes (`CHANGELOG.md`, `## Unreleased`): minor bumps for `hl7-2`,
`hl7-2-from-er7-into-json`, `hl7-3`, and `hl7-3-soap`; raise
`hl7-2-from-er7-into-json`'s (and `hl7-2-from-er7-into-xml`'s, if republished)
`hl7-2` requirement to the new `hl7-2` minor (`hl7-3` already pins
`hl7-2-xml-lite-helper` `0.2.3`).

- [x] **Finding 1.** Swapped `MRG-6` (`CX`) and `MRG-7` (`XPN`) fixed in
      `hl7-2/schemas/v2.5.json` (`hl7-2` and forward converters); verified by
      `mrg_6_and_mrg_7_use_their_v25_types` (`hl7-2/tests/main/integration.rs`)
      and `mrg_6_is_cx_and_mrg_7_is_xpn`
      (`hl7-2-from-er7-into-xml/tests/main.rs`,
      `hl7-2-from-er7-into-json/tests/main.rs`).
- [x] **Finding 2.** `hl7-v2 --strict` post-edit validation re-parses emitted
      ER7 text via `parse_with_options`, and `hl7-2` CLI tracks at most one
      input operand including `-`; verified by
      `strict_mode_revalidates_header_and_release_edits` and
      `the_cli_rejects_a_second_input_when_one_is_stdin`
      (`hl7-2/tests/main/integration.rs`).
- [x] **Finding 3.** `Vec<T>::to_hl7_value` preflights field, component,
      subcomponent, length, and surplus-clearing positions before mutating
      the message; verified by `a_rejected_vector_write_leaves_every_byte_alone`
      (`hl7-2/tests/main/integration.rs`).
- [x] **Finding 4.** `hl7_3::message::parse` switched to `parse_single`
      (requiring `hl7-2-xml-lite-helper` `0.2.3`); verified by
      `rejects_multiple_documents_and_trailing_text` (`hl7-3/src/message.rs`).
- [x] **Finding 5.** `hl7-3-soap` adds `Evidence::control_id_root` and
      `evaluate_correlated_with_root` (covers multi-root and root-only IHE
      ITI-55 IDs); verified by `hl7-3-soap/src/response.rs` unit tests and
      updated `hl7-3-soap/fuzz/fuzz_targets/soap.rs`.
- [x] **Finding 6 & 7 + doc drift.** Removed redundant `&& other.len() > 1`
      in `hl7-2/src/main.rs` and updated `spec/conformance/index.md`,
      `hl7-rust-maintainer-skill/SKILL.md`, `spec/release-process/index.md`,
      `llms.json`, `plan.md`, `BENCHMARKS.md`, and website pages.
- [x] **Test automation (`testing.md`).** Added 40 GiB threshold guard to
      `.github/workflows/free-disk-space.sh`, consolidated `ci.yml` rustdoc to
      one `cargo doc` call, noted `--all-features` in `CONTRIBUTING.md`,
      sharded `.github/workflows/mutation.yml` across `hl7-2` and `other`, and
      lowered `ACCEPTED_MISSED` from 11 to 10 (`1,516` caught / `10` missed /
      `99.3%`; workspace line coverage `13,027/13,027`, `100.00%`).

Follow-ups (the audit files were deleted once their content lived here;
priority order):

- [ ] **Measure the disk-space pilot.** Over five comparable CI runs, record
      starting, minimum, and final free space for the SBOM, coverage, MSRV,
      and stable jobs, warm and cold cache; set each job's threshold from its
      measured peak plus headroom (40 GiB is the starting guess). Compare the
      median time to the last required check, total runner-seconds, and any
      disk-space failure against the 6 December sample (median cleanup 438 s
      per run; stable job 160 s).
      Three 10 December runs (`48523613575`, `48526254798`, `48540944942`)
      skipped cleanup in all four jobs. Stable took 57, 59, and 47 s.
      Locally verified start, minimum, final, and stop behaviour.
      Instrumented run `49640227143` (1 of 5, 1s sampling): `checks`
      91,070,192 → min 89,362,052 KiB (46 samples, 1.63 GiB peak); `msrv`
      91,070,208 → min 89,443,148 KiB (41 samples, 1.55 GiB peak); `coverage`
      94,642,556 → min 93,059,544 KiB (47 samples, 1.51 GiB peak); `sbom`
      94,633,060 → min 93,643,296 KiB (18 samples, 0.94 GiB peak).
      Keep 40 GiB until five instrumented runs exist.
- [x] **Prove the one-call rustdoc gate still fails.** On 2026-12-15 a
      disposable checkout of `612682a` built all 17 library indexes. Adding
      `pub fn undocumented_probe() {}` to `hl7/src/lib.rs` failed the same
      CI command with “missing documentation for a function”.
      [Linux CI](https://github.com/hl7-rust/hl7-rust/actions/runs/48540944942)
      logged all 17 libraries and the index plus 16 other outputs.
- [x] **Compare the sharded mutation run with the serial one.** All 15
      reports present, 14 min 28 s versus 27 min 44 s. Three crates changed
      across revisions. [Timings and outcomes](spec/mutation-testing/index.md#first-hosted-run-across-two-shards).
- [ ] Verify identical outcomes for both strategies on the same revision.
- [x] **Exercise the synthetic field comparison.** Both example tests passed
      on 2026-12-15. [Evidence and pilot command](spec/lessons/ferrohealth/tasks.md).
- [ ] **Lessons from FerroTERM.** Run the B10 four-field pilot (MRG-6/7
      controls, SPM-22/25) once v2.5 schemas are available, and capture the
      next idle Criterion run. The MSH-7 evidence link (2026-12-10,
      `spec/conformance/index.md`) and three-table benchmark record check
      (`spec/benchmark/record.json` via `bin/check-docs`, 2026-12-15) are done.

### Audit of 2026-11-30, rechecked

An audit of `8053cde`: 2 critical, 18 high, 18 medium, and 6 low finding
groups, with its own log saying all were fixed. Rechecked on 2026-12-04 at
`ee0d789`, by running probes for most and reading code or tests for others;
a few low items were not rechecked. The file was then removed.

**Assessment.** Most fixes hold, including both critical ones (redaction
leak; structural injection in the JSON and XML reverse converters). The log
overstates the rest: the items below, and A3, A7, and A8 above, which are
parts of its H6, H4, and M2 still open.

**For the advisory decision** (Twelfth release, above): the classes fixed
there were diagnostic redaction, message structure injection, missed date
validation, unbounded memory and recursion, SOAP acknowledgement spoofing,
XML parser disagreement, and MLLP framing.

**Advice.** Do B1 to B3 with the A-series high items. This file is public
once pushed, and B1 to B3 are in released crates: decide on the advisory
first, or hold these lines back.

High:

- [x] **B1. Segment names are not checked.** Fixed 2026-12-05 (maintainer
      approved the break): `append_segment` returns `Result`, and new segment
      names are checked. A further `MSH` stays allowed, being how a stream of
      messages is built (spec §7.3); refusing it is a separate decision. `Segment::name` is still writable through the returned
      reference. Release `hl7-2` as a minor bump.
- [x] **B2. SOAP `response::evaluate` accepts an envelope with two `Body` elements.** Fixed 2026-12-04.

Medium:

- [x] **B3. SOAP 403 faults echoed the accepted assigning authorities.**
      Fixed 2026-12-05 (maintainer): the sender's own value stays, the list
      is gone, structure and interaction faults still list theirs. (The other
      half, `serde-hl7-v2` errors quoting message text, was fixed 2026-12-04.)
- [x] **B4. CI actions use moving tags.** Fixed 2026-12-04: actions pinned to
      commit hashes, tools to versions. CI passed in run `48540944942`.

Low:

- [x] **B5. An empty segment converted to JSON `null`.** Fixed 2026-12-05
      (maintainer chose `[]`); the reverse converter reads `[]` back. Release
      the reverse converter first or together.
- [x] **B6. `v2.5.json` structures named 13 segments it did not define.**
      Added 2026-12-05 from `fernandojsg/hl7-dictionary` (maintainer's
      decision), not checked against HL7's schemas: see B10. Shipped in the fourteenth release.
      Privacy review of `6d8b4cd` approved by the maintainer, 2026-12-05; it
      covers that commit only, and is not approval to publish.
- [ ] **B10. Check the v2.5 types against HL7's v2.5 XML schemas** (maintainer
      downloads them, after reading the license terms). Check the 13 added
      segments and 11 composites, and these differences from hl7-dictionary,
      ours/theirs. Change nothing on that dictionary's word alone.
      Fields:
      AL1-6 TS/DT, DG1-10 NM/IS, DG1-11 XCN/CE, DG1-14 IS/ST, DG1-20 XCN/EI,
      DG1-21 EI/ID, IN1-22 IS/ST, IN1-23 ST/ID, IN1-25 ST/ID, IN1-52 IS/ST,
      MSA-5 ST/ID, NK1-17 CE/IS, NK1-25 ST/CE, NK1-35 IS/CE, NK1-36 ST/IS,
      NK1-37 IS/ST, NK1-39 CWE/IS, ORC-27 CWE/TS, PD1-18 CX/DT, PD1-20 TS/IS,
      PID-32 ID/IS, PID-37 CE/ST, PID-38 ST/CE, PID-39 CE/CWE, PR1-8 IS/XCN,
      PR1-9 NM/IS, PR1-10 XCN/NM, PR1-14 NM/ID, PR1-18 IS/CE, PR1-20 CE/ID,
      PV2-28 TS/DT, PV2-41 IS/CE, PV2-42 IS/CE, PV2-44 TS/IS, PV2-45 XCN/CE,
      PV2-46 TS/DT, PV2-49 TS/IS, ROL-10 XAD/CE, ROL-11 XTN/XAD,
      SPM-22 CQ/CWE, SPM-25 CWE/CQ
      Field counts, ours/theirs: OBR 50/49, ORC 31/30, ROL 11/12, SPM 27/29.
      Composite components differ: AD, CNN, PL, SPS, XCN, XON.
      (MRG-6 `CX` and MRG-7 `XPN` verified against HL7® v2.5 Chapter 3 and
      corrected 2026-12-07.)
- [x] **B7. SOAP details.** Fixed 2026-12-05 (maintainer): `faultcode` is
      written `soapenv:…`; `hl7-3-soap` gains `success_with_root` and
      `control_id_root`. `success` still writes no `root`.
- [x] **B8. Stale text.** Fixed 2026-12-04 (CDA® was missing on five site
      pages, not two). `bin/check-trademarks` widened to per-route site pages
      and `llms.txt` on 2026-12-15.
- [x] **B9. `--require-order` parses each message twice.** Fixed 2026-12-04.

Already tracked elsewhere here: the WSDL redesign, clinical sample review,
fuzz targets, and benchmark re-measurement.

### Post-quantum cryptography

Per `spec/post-quantum-cryptography/`.

- [x] Inventory, deployment guidance, `bin/check-crypto` with a CI job, and
      `cargo deny` bans (2026-12-04;
      [inventory](spec/post-quantum-cryptography/inventory.md)). The check
      passed here and failed on planted `ring`, `rustls`, and npm entries;
      `cargo deny --all-features check` passed. CI job not yet seen running.
- [ ] Answer the spec's open questions for this project: which dates and
      contracts apply, and who reviews (maintainer only).
- [x] Re-measured `github.com` and `registry.npmjs.org` (2026-12-04): still
      no hybrid.
- [ ] Try a second network for npm (TLS 1.2 seen).
- [x] Measured what `cargo`, `pnpm`, `curl`, and Node offer (2026-12-04):
      `cargo` and macOS `curl` offer no hybrid.
- [x] `cargo`'s classical-only key exchange: accepted (2026-12-05,
      maintainer). Publish with a narrowly scoped, short-lived token and
      revoke it afterwards. No custom libcurl build.
- [ ] Move commit and tag signing to a post-quantum algorithm when git, SSH,
      and all the forges can verify one.
- [ ] Review the inventory by 2027-12-04.

## Work in progress (handoff 2026-12-15)

- [x] The 2026-12-08 changes landed in `7defb14` and `80194c7` on 2026-12-10.
- [x] Reviewed the JSON converter's shared dictionary path. It retains the
      cached dictionary and resolves variable types on demand. Verified
      `--dictionary` with `--require-order` and error output in
      `converts_against_a_supplied_dictionary_and_cli_flag`. All-feature
      and default workspace tests, the JSON round trip on `oru_r01.hl7`,
      and `./bin/test-coverage` passed (13,022/13,022 lines).
- [x] Shipped the seventeenth release (`3ac1a6e`, 2026-12-15): `hl7-2-from-er7-into-xml`
      dictionary reuse & on-demand variable type lookup, `hl7-2-mllp` `RCA-INT-4`
      and limit docs, detached `disk-samples.sh` + `mutation.yml` `1.100.1`/cache fix,
      `spec/architecture-decisions/` (ADR-001–009), `spec/benchmark/record.json`,
      and full `bin/check-trademarks` + `bin/check-docs` Rules 4–7 (`13,018/13,018`
      lines, 100.00%).
- Next evidence needed for the audit follow-ups above includes instrumented
  CI runs, licensed v2.5 schemas from the maintainer, and an idle benchmark
  host. The [mutation record](spec/mutation-testing/index.md) distinguishes
  the hosted comparison from the local baseline.

## Trademarks

HL7®, and FHIR® are the registered trademarks of Health Level Seven
International and their use of these trademarks does not constitute an
endorsement by HL7.
