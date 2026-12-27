# Tasks archive, December 2026

Completed entries moved verbatim out of [`tasks.md`](tasks.md) on 2026-12-04, 2026-12-07, 2026-12-10, 2026-12-15, 2026-12-20, 2026-12-21, 2026-12-25, 2026-12-26, and 2026-12-27 to keep it inside its size budget. Earlier entries are in [`tasks-archive.md`](tasks-archive.md) and [`tasks-archive-2026-11.md`](tasks-archive-2026-11.md).

### Fourteenth release (2026-12-06)

- [x] Seven crates published from commit `d1a1813` (CI and security green on
      `main`), at the maintainer's direction; versions in `CHANGELOG.md`.
      Dry run and manifest check passed first. Seven signed tags pushed to all
      four forges.
- [x] Privacy review of `6d8b4cd` (13 more v2.5 segments) approved by the
      maintainer, 2026-12-05; it covers that commit only.
- [x] crates.io rate-limited the sixth upload (429). The retry of
      `serde-hl7-v2` and `serde-hl7` then hit the two-day
      `global-min-publish-age` on `hl7-2` 0.6.0. The maintainer approved
      "hl7-2 0.6.0" for those two commands only, with `--locked`; the cargo
      config is unchanged.
- [x] Yank of the 143 superseded versions: skipped by the maintainer,
      2026-12-06. The token has no yank scope; nothing was yanked.

### Thirteenth release (2026-12-05)

- [x] Twelve crates published from commit `f2852ce` (CI and security green on
      `main`), at the maintainer's direction; versions in `CHANGELOG.md`.
      Dry run and manifest check passed first. Twelve signed tags pushed to
      all four forges. Site deployed.
- [x] PHI-handling changes (`serde-hl7-v2` error text, SOAP 403 faults):
      privacy review approved by the maintainer before publishing.
- [x] The maintainer approved using `hl7-2-derive` 0.3.0 before the two-day
      `global-min-publish-age` had passed; set for those commands only, with
      `--locked`.
- [x] The site's `deploy.yml` still uses actions by moving tag: audit item B4
      pinned `.github/workflows/` only (fixed 2026-12-07; all six actions
      SHA-pinned in `hl7-rust.github.io/.github/workflows/deploy.yml` and
      `/hl7-rust.github.io` added to `.github/dependabot.yml`).
- [x] `hl7-2-derive`'s published README still says `hl7-2 = "0.4"`; fixed in
      0.3.1 (fifteenth release).

### Audit and harmonization

- [x] **Preserve JSON scalar values or report a conversion error**
      (2026-11-19). Public converter regressions failed on a lone surrogate
      and a bare minus before the fix. Valid cases cover CJK, Arabic, a
      decomposed accent, a supplementary character, a literal replacement
      character, and exact decimal and exponent spellings.
      [Converter integration tests](hl7-2-from-json-into-er7/tests/main.rs)
- [x] **Restore the local compiler compatibility check** (2026-11-19).
      The Make target now invokes the existing script and accepts installed
      patch releases. On Apple Silicon, the target ran the workspace suite
      and compile-checked all four fuzz workspaces on Rust 1.98.1 and
      1.99.1. [MSRV verification](spec/rust-msrv-n-minus-2/index.md#local-verification)
- [x] **Return complete routing identities in acknowledgements** (2026-11-19).
      The framed regression first failed on a missing universal ID. It now
      verifies all four composite fields, an empty namespace, nondefault
      separators, escaped data, and the exact echoed control ID.
      [MLLP integration tests](hl7-2-mllp/tests/main.rs)
- [x] **Demonstrate a legacy-encoded MLLP exchange** (2026-11-19).
      The runnable example verified byte preservation, the UTF-8 helper's
      `NotText` error, and the exact Latin-1 reply frame with MSH-18 set
      to `8859/1`. [Runnable example and test](hl7-2-mllp/examples/latin1_ack.rs)
- [x] **Establish cross-platform evidence** (2026-11-19). The
      default-feature interoperability jobs passed file/stdin conversion,
      CR/CRLF rendering, and loopback MLLP on Rust 1.100.0. The runners
      were `macos-26-arm64` with host
      `aarch64-apple-darwin`, and Microsoft Windows Server 2025
      image `windows-2025-vs2026` with host
      `x86_64-pc-windows-msvc`.
      [GitHub Actions run](https://github.com/hl7-rust/hl7-rust/actions/runs/44510248558)

- [x] Re-sync `spec/special-files-for-public-repos/index.md` with the
      `fhir-rust` canonical version (it was missing CODE_OF_CONDUCT.md,
      PHI.md, LICENSES/, FUNDING.yml, and a status section, and carried two
      typos: "optimizaiton", "Prker") — done 2026-08-26: full canonical
      list plus a status section adapted to this repo, with those typos
      fixed (and a third, "summries"), and TRADEMARKS.md added to the list
      now that this repo carries one.
- [x] Adopt a repository-wide link check and document-size budget in CI, per
      the `snomed-rust` convention — done 2026-08-26: `bin/check-docs`
      ported, `spec/docs-budget-and-links/` adapted, `docs` job added to
      `ci.yml`. Its first run found nine broken links in a divergent
      `AI_STATEMENT.md` draft hiding in
      `spec/special-files-for-public-repos/`, resolved to a pointer at the
      root document (the `fhir-rust` precedent). Now green: 99 tracked
      documents, all within budget, zero broken relative links.
- [x] Raise MSRV from N-3 to N-2 (`spec/rust-msrv-n-minus-2/index.md`,
      committed by the owner as `e1352d0`) — implemented 2026-08-29: current
      stable is 1.98.0, so the floor moves to 1.96, installed and verified
      locally (`cargo +1.96 check --workspace --all-targets` — clean, no
      code needed to change). The mechanism changed along with the number:
      `rust-version` now lives once, in the root `Cargo.toml`'s
      `[workspace.package]`, and all fourteen members inherit it via
      `rust-version.workspace = true` instead of each declaring "1.95"
      individually — the spec's own stated reason (`cargo metadata`
      confirms all fourteen resolve to 1.96). That is new use of
      `[workspace.package]` inheritance, which `AGENTS.md`'s working
      conventions previously said not to add without discussion; corrected
      there to describe the narrow exception rather than left contradicting
      the code the moment this landed. Propagated everywhere the old value
      or the old spec path was live prose rather than a historical record —
      fourteen `Cargo.toml`s, `.github/workflows/ci.yml`, `AGENTS.md`,
      `README.md`, `RFC.md`, `INSTALL.md`, `CONTRIBUTING.md`,
      `AI_STATEMENT.md`, `NEWS.md`, `COMPARISONS.md`,
      `help/outreach/index.md`, `spec/professionalization/index.md`, and
      seven website pages (typechecked and built clean). Left alone,
      deliberately: mentions inside dated `CHANGELOG.md`, `NEWS.md`, and
      `tasks.md` entries that record what was true *at the time* — rewriting
      those would falsify history, not fix staleness. **Released
      2026-08-29, fifth release, as a minor bump on all fourteen** — caught
      before publishing, not after: the first attempt patch-bumped, which
      directly contradicted `CHANGELOG.md`'s own standing rule that a
      raised MSRV is always breaking and never lands in a patch. Reverted
      and redone as minor bumps, which meant twelve inter-crate version
      requirements needed raising too (a `0.x` minor bump fails Cargo's
      caret compatibility, unlike a patch), all twelve re-verified
      satisfied before publishing. `cargo package` was used to confirm the
      published manifest actually carries a literal `rust-version = "1.96"`
      rather than the workspace reference, which would mean nothing outside
      this repository. The BrokenPipe test fix, declined for its own
      release two turns earlier as not worth one alone, shipped bundled
      into this one instead.
- [x] Comprehensive accuracy sweep across every documentation surface —
      done 2026-08-30, prompted by a plain "update, upgrade, harmonize,
      annotate, audit, fix" instruction. Five parallel read-only audits
      found roughly 50 concrete, independently-confirmed problems (broken
      website code examples, contradicted specs, stale version pins, an
      undercounted consumer list, a stale re-measured benchmark); three
      parallel fix passes plus direct edits here closed all of them. Full
      account moved to [`tasks-archive.md`](tasks-archive.md) 2026-09-01
      when it pushed this file over the 40 KB budget.
- [x] Second comprehensive accuracy sweep — done 2026-08-30, same day,
      after the two Agent Skills and `llms.txt`/`llms.json` were added.
      Four parallel read-only audits found eight concrete problems,
      including two live contradictions between governance documents
      (`SECURITY.md`/`CODEOWNERS` still saying commits were unsigned after
      signing had landed; `hl7-3/AGENTS.md` never updated for struct mode)
      and a wrong `er7` version transcribed into the benchmark
      re-measurement. Full account moved to
      [`tasks-archive.md`](tasks-archive.md) 2026-09-01.
- [x] Third comprehensive accuracy sweep — done 2026-08-30, same day
      again. Found local `main` was 11 commits ahead of every remote the
      whole time the second sweep's fixes were reported "done" — flagged
      to the maintainer rather than pushed, and a new rule added: a sweep
      isn't done until `git status` shows nothing ahead of remote — plus
      eight single-line content defects (repeated stale claims, a
      malformed YAML frontmatter, a website spec-count undercount
      recurring after being fixed once already). Full account moved to
      [`tasks-archive.md`](tasks-archive.md) 2026-09-01.
- [x] Fourth comprehensive accuracy sweep — done 2026-09-03, run as six
      parallel read-only audits (spec/, AGENTS.md/CLAUDE.md, README/root
      docs, the website, llms.txt/llms.json + agent skills, plan/tasks)
      against an explicit checklist, then five parallel fix passes.
      **35 findings, one real code-vs-doc judgment call** (a CLI
      `--strict` exit-code claim was wrong in three places; traced the
      actual control flow and fixed the docs, not the already-published
      binary), **zero false positives**. Highlights: the `/spec/` page's
      recurring miscount drifted back after two new specs landed
      (a prior sweep had fixed the same failure mode once already); a
      README worked example that didn't reproduce when actually run
      against its own later sample; a prior sweep's `SKILL.md` fix that
      never reached its website mirror; a false "byte-for-byte identical"
      `LICENSE.md` claim in two files; `hl7::v3` still called "not yet
      implemented" in three places despite existing since the first
      release. Full account moved to
      [`tasks-archive.md`](tasks-archive.md) 2026-09-03. Verified: full
      gate set clean (`cargo test --workspace`, `clippy`, `fmt`, MSRV
      check, `rustdoc` per crate, `check-docs`, `check-trademarks`,
      the site's `pnpm run check`/`build`).

### Serde support

- [x] **Evaluate extracting code into a `serde-hl7` crate** — done
      2026-09-10. Finding: nothing to extract; no crate used Serde, and the
      code a reader might call serialization (struct mode, the converters)
      is not Serde. Recorded in [`serde-hl7/plan.md`](serde-hl7/plan.md).
- [x] **Build `serde-hl7`, `serde-hl7-v2`, `serde-hl7-v3`** — done
      2026-09-10 at the maintainer's direction, overriding the "no new
      crates" non-goal for these three. Each sub-crate mirrors `serde-er7`:
      an eleven-section `spec/` whose rule index and §7.1 coverage table
      are checked by `cargo test`, hand-written impls, two runtime
      dependencies, `Strict<T>`, examples. 41+12+10 tests in v2, 32+9+17
      in v3, the umbrella's doctest; clippy pedantic, fmt, rustdoc,
      `check-trademarks`, `check-docs` all clean. Checklist in
      [`serde-hl7/tasks.md`](serde-hl7/tasks.md).
- [x] **First release of the three** — the maintainer's call
      (`spec/release-process/index.md`), made explicitly 2026-09-10, and
      done the same day: `serde-hl7-v2` 0.1.0, `serde-hl7-v3` 0.1.0,
      `serde-hl7` 0.1.0 published in that order from commit `5e17a4e`
      (CI run 34452665459 green), packaged manifests checked for a literal
      `rust-version = "1.96"`, three signed `<crate>-v0.1.0` tags pushed.
      Runbook steps with evidence in
      [`serde-hl7/tasks.md`](serde-hl7/tasks.md). One loose end, not
      caused by this release: the GitLab mirror's `main` had diverged
      earlier (an amended commit) and rejected the push; tags landed
      there, the branch did not.
- [x] **Node round-trip patch release** — 2026-11-19: `hl7-2` 0.3.3 and
      `serde-hl7-v2` 0.1.2; evidence in
      [`serde-hl7/tasks.md`](serde-hl7/tasks.md).
- [x] **Tag `hl7` 0.2.1 and 0.2.2** — found 2026-09-10: both were
      published 2026-09-09 (crates.io 11:32 and 11:35 UTC) from the
      "Improve name distinction" change with no `CHANGELOG.md` entry and no
      tags. Entry written 2026-09-10 ("2026-09-09, sixth release"); tags
      cut 2026-09-13 — `hl7-v0.2.1` on `8c622b2`, `hl7-v0.2.2` on
      `dc80f52`, SSH-signed, pushed to all three remotes — after
      downloading both `.crate` files from static.crates.io and confirming
      `Cargo.toml`, `src/lib.rs`, and `README.md` byte-identical to each
      commit's.

### Audit of 2026-12-03

A third-party audit of `f6bb0c2`: eleven findings. All eleven were
reproduced on 2026-12-04 at `ee0d789` (1, 2, 5, 6 through the built
binaries; 3, 4, 7–10 through a scratch crate; 11 by byte count). The audit
file was removed once its content lived here.

**Progress.** All eleven are fixed, for the thirteenth release, each with
a regression test that failed first (A2's reverse half already passed).
Verified: the workspace tests, clippy, fmt, rustdoc, MSRV 1.98, doc gates, and
100% line coverage. A11's commands were run on the sample. See `CHANGELOG.md`, Unreleased. At release, raise
`hl7-2-from-xml-into-er7`'s requirement on `hl7-2-xml-lite-helper` (it needs
`parse_single`).

**Assessment.** The findings are sound. The serious ones change what a
receiver reads while the call succeeds. They are in published code, so
whether to file an advisory is the maintainer's call.

**Advice.** Fix in the order listed. For each: a failing test first, the
crate's `spec/index.md` in the same change, then the CONTRIBUTING gates.
3, 4, and 10 are one piece of work (check everything before the first
mutation); 2 and 5 are another. Newly rejected input changes behavior, so
plan minor version bumps.

High:

- [x] **A1. XML reverse conversion drops every message after the first.** Fixed 2026-12-04.
- [x] **A3. `set_er7` can create a sibling that appears only on reparse.** Fixed 2026-12-04.
- [x] **A6. `hl7-v2 --strict` validates before edits only.** Fixed 2026-12-04.
- [x] **A2. XML round trip turns literal quotes into the explicit null.** Fixed 2026-12-04.

Medium:

- [x] **A4. An empty `Vec` written to whole `MSH-2` erases the delimiters** Fixed 2026-12-04.
- [x] **A10. A rejected write still changes the message.** Fixed 2026-12-04.
- [x] **A5. XML conversion writes control bytes with a hard-coded `\`.** Fixed 2026-12-04.
- [x] **A7. Typed writes accept `NaN` and infinity.** Fixed 2026-12-04.
- [x] **A8. Structure matching accepts an empty required group.** Fixed 2026-12-04.
- [x] **A9. Lenient MLLP size limit depends on how reads split.** Fixed 2026-12-04.

Low:

- [x] **A11. The round-trip tutorial's checks can pass or fail falsely.** Fixed 2026-12-04.

Not covered by the audit: live TCP (its sandbox refused the bind).

### Governance

- [x] **Add `CODE_OF_CONDUCT.md`** — done 2026-08-26: Contributor Covenant
      2.1 plus the claim-accuracy clause, adapted from `fhir-rust` with the
      sibling-specific references replaced (the clause now cites this repo's
      `spec/` culture; Scope names HL7® International's own spaces).
      CONTRIBUTING.md §Conduct now points to it and carries the private
      reporting path.
- [x] Fix `CODEOWNERS`'s stale header claiming the repo has no `.github/`
      directory — done 2026-08-26; the same pass reworded "commit
      signatures" to "committer identity", since MAINTAINERS.md says
      plainly that nothing is cryptographically signed.
- [x] **Authorize an agentic tool to decide, on its own judgment, that a
      change warrants a crates.io release and execute `cargo publish`** —
      done 2026-09-02, at the maintainer's explicit direction. Before this,
      `AI_STATEMENT.md` §5 put "what ships in a release" at level `none`
      and §6 said flatly "no commit or release is automated"; this is the
      first time `autonomous` (per the document's own §3 vocabulary) has
      applied to anything in this workspace.

      New `spec/release-process/index.md` does two things at once: it
      formalizes the release runbook four prior releases followed ad hoc
      (semver-per-crate, the inter-crate version-requirement check the
      fifth release needed on twelve dependencies, `CHANGELOG.md`-entry-
      first, tag-and-sign, `cargo package` as a manifest sanity check —
      never written down before, reconstructed from `tasks.md`'s own log),
      and states the new authorization's bounds on top of it: only inside
      a live interactive session on the maintainer's own machine, never
      scheduled or unattended; only the credential already configured
      there; every precondition (pushed and CI-green, a real landed
      change, semver and inter-crate requirements verified, a
      `CHANGELOG.md` entry, a `tasks.md` record) gates the action
      regardless of who decided it; and a closed list stays exclusively
      the maintainer's — a new crate's first release, an MSRV bump,
      anything touching license/trademark/PHI-handling code, or yanking a
      version.

      Scope was asked directly, not assumed; the maintainer chose the
      broader of two offered options ("on its own judgment," not "only
      when told to publish this specifically"), named `autonomous` as
      such rather than softened.

      Updated in the same change, cross-referencing the new spec
      rather than restating its bounds independently:
      `AI_STATEMENT.md` (§1, §5's table split into two rows plus a new
      `autonomous` one, §6, §12 twice, Annex A, Annex B — version bumped
      **1.2.0 → 2.0.0**, major rather than minor, because this is the
      first practice change to cross a vocabulary tier the document has
      had since 1.0.0, not a factual correction like the two prior minor
      bumps), `MAINTAINERS.md` (the bus-factor sentence, the crates.io
      token's table row, and the "no release automation" gap reworded to
      distinguish CI-workflow automation, still absent, from this),
      `GOVERNANCE.md` ("who decides"), `RFC.md` §8, and `SECURITY.md`
      (a new bullet under Known gaps naming exactly what widened and what
      did not, for a supply-chain reviewer specifically).

      Verified: `./bin/check-docs`/`./bin/check-trademarks` clean across
      the new spec file and every edited document; Annex B's YAML
      re-parsed with PyYAML after `release-decisions` split into
      `release-scope`/`release-execution`, and `autonomous-use` renamed to
      the one scoped activity plus a pointer to the bounding spec.
- [x] **Make `AI_STATEMENT.md` §4/§10 precise about the `Co-Authored-By:`
      trailer** — done 2026-09-02, same day, flagged directly: the two
      sections risked being read as "a tool is never named anywhere,"
      when actual practice (every commit in this history) literally uses
      git's own co-authorship trailer convention to name the model. Fixed
      to say so plainly — the trailer names the tool, deliberately; the
      `Author:`/`Committer:` fields and any signature stay the
      maintainer's alone, and that narrower claim is the one that
      actually matters. Also documented the `Claude-Session:` trailer
      (added to practice 2026-08-30, never described here until now) and
      that the disclosed model name varies by session (`Sonnet 5`,
      `Opus 5`, `Fable 5` all appear in history). `CONTRIBUTING.md` gained
      a "Using AI tools" section stating the same thing — missing
      entirely before this, though `fhir-rust`'s copy already has one.
      `AI_STATEMENT.md` version bumped **2.0.0 → 2.1.0** (a clarifying
      fix, not a new practice, so minor rather than major again).
      Verified: `./bin/check-docs`/`./bin/check-trademarks` clean; Annex
      B's YAML re-parsed after the version bump; `git log --format='%an/%cn'`
      re-checked before writing the accountability claim rather than
      assumed — it also surfaced Dependabot's automated commits as the
      one other non-maintainer actor in this history, out of this
      document's scope and named as such rather than silently excluded.
      Freed room for this entry by moving the "Sign commits and tags"
      entry above to `tasks-archive.md`, its own budget pressure from
      today's earlier entries.

### Fifteenth release (2026-12-10)

- [x] Fifteen crates published from commit `f84738e` (CI and security green
      on `main`), at the maintainer's direction; all but
      `hl7-2-xml-lite-helper` and `hl7-2-soap`. Versions in `CHANGELOG.md`.
      One `cargo publish --locked` call for all fifteen (cargo ordered them;
      no rate limit or publish-age stop). Gates passed first: fmt, clippy,
      tests, rustdoc, `cargo +1.98`/`+1.99.1`/`+1.100.1`, trademarks, docs,
      crypto, `cargo deny`, coverage 100%, site check and build, dry run.
- [x] Privacy review approved by the maintainer before publishing
      (2026-12-10): MRG-7 retyped `XPN`, `hl7-3-soap`'s
      `evaluate_correlated_with_root`, and the JSON converter's
      `--dictionary` input.
- [x] Fifteen signed `<crate>-v<version>` tags pushed to all four forges.
      Site deployed with `make github-pages`.
- [x] `hl7-2-derive`'s README fix from the thirteenth release ships in 0.3.1.
- [x] Before release, `security` failed on `main`: RUSTSEC-2026-0649, -0650,
      -0659 (`serde_json` < 1.0.157) and yanked `serde` 1.0.229. Fixed in
      `f84738e` with `--precise` pins. Lesson: a manifest edit re-resolves
      under the two-day publish-age floor and can silently roll a lockfile
      update back, so check `Cargo.lock` after editing a manifest.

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
- [x] `bin/test-ci-local` inside the pre-push hook under `kache`'s Cargo shim:
      verified fixed (passes in `.githooks/pre-push` during `git push origin
      main` and standalone `./bin/test-ci-local`; checked 2026-12-26).
- [x] `hl7-cli` and `hl7-fake` (formerly `hl7-random`) added to
      `bin/test-mutants` and `.github/workflows/mutation.yml` (verified
      2026-12-26).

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

## Trademarks

HL7®, and FHIR® are the registered trademarks of Health Level Seven
International and their use of these trademarks does not constitute an
endorsement by HL7.

## Work in progress, handoff 2026-12-15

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

## Audit of 2026-11-30, finished items

Moved verbatim from `tasks.md` on 2026-12-23.

- [x] **B1. Segment names are not checked.** Fixed 2026-12-05 (maintainer
      approved the break): `append_segment` returns `Result`, and new segment
      names are checked. A further `MSH` stays allowed, being how a stream of
      messages is built (spec §7.3); refusing it is a separate decision. `Segment::name` is still writable through the returned
      reference. Release `hl7-2` as a minor bump.
- [x] **B2. SOAP `response::evaluate` accepts an envelope with two `Body` elements.** Fixed 2026-12-04.
- [x] **B3. SOAP 403 faults echoed the accepted assigning authorities.**
      Fixed 2026-12-05 (maintainer): the sender's own value stays, the list
      is gone, structure and interaction faults still list theirs. (The other
      half, `serde-hl7-v2` errors quoting message text, was fixed 2026-12-04.)
- [x] **B4. CI actions use moving tags.** Fixed 2026-12-04: actions pinned to
      commit hashes, tools to versions. CI passed in run `48540944942`.
- [x] **B5. An empty segment converted to JSON `null`.** Fixed 2026-12-05
      (maintainer chose `[]`); the reverse converter reads `[]` back. Release
      the reverse converter first or together.
- [x] **B6. `v2.5.json` structures named 13 segments it did not define.**
      Added 2026-12-05 from `fernandojsg/hl7-dictionary` (maintainer's
      decision), not checked against HL7's schemas: see B10. Shipped in the fourteenth release.
      Privacy review of `6d8b4cd` approved by the maintainer, 2026-12-05; it
      covers that commit only, and is not approval to publish.
- [x] **B7. SOAP details.** Fixed 2026-12-05 (maintainer): `faultcode` is
      written `soapenv:…`; `hl7-3-soap` gains `success_with_root` and
      `control_id_root`. `success` still writes no `root`.
- [x] **B8. Stale text.** Fixed 2026-12-04 (CDA® was missing on five site
      pages, not two). `bin/check-trademarks` widened to per-route site pages
      and `llms.txt` on 2026-12-15.
- [x] **B9. `--require-order` parses each message twice.** Fixed 2026-12-04.

### Audit and test automation of 2026-12-07 (completed items)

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
- [x] **Prove the one-call rustdoc gate still fails.** On 2026-12-15 a
      disposable checkout of `612682a` built all 17 library indexes. Adding
      `pub fn undocumented_probe() {}` to `hl7/src/lib.rs` failed the same
      CI command with “missing documentation for a function”.
      [Linux CI](https://github.com/hl7-rust/hl7-rust/actions/runs/48540944942)
      logged all 17 libraries and the index plus 16 other outputs.
- [x] **Compare the sharded mutation run with the serial one.** All 15
      reports present, 14 min 28 s versus 27 min 44 s. Three crates changed
      across revisions. [Timings and outcomes](spec/mutation-testing/index.md#first-hosted-run-across-two-shards).
- [x] **Exercise the synthetic field comparison.** Both example tests passed
      on 2026-12-15. [Evidence and pilot command](spec/lessons/ferrohealth/tasks.md).

### Releases 21–29 (2026-12-23 to 2026-12-26)

- [x] **Twenty-first release**: `hl7-2-redact` 0.2.0, joined from its own
      repository with its leaks fixed, and `hl7` 0.7.1, published and tagged
      from `54cfb70`, website deployed (2026-12-23, maintainer directed).
- [x] Archive the old `hl7-2-redact` repository (2026-12-23).
- [x] **Twenty-second release**: ten crates, with `hl7` 0.8.0 and `hl7-cli`
      0.3.0, published and tagged from `853b402`; programs, tap, and website
      updated (2026-12-23, maintainer directed).
- [x] **Twenty-third release**: `hl7-core` 0.1.2, `hl7-2-from-json-into-er7`
      0.8.6, `hl7-2-from-xsd-into-json-dictionary` 0.2.7, and `hl7-cli` 0.3.1,
      published and tagged from `3487c80`; programs, tap, and website updated
      (2026-12-23, maintainer directed).
- [x] **Twenty-fourth release**: `hl7-2-soap` 0.4.0, `hl7-3-soap` 0.5.0, and
      `hl7` 0.9.0, published and tagged from `2dedfab`, website deployed
      (2026-12-24, maintainer directed, with one exception to the age floor).
- [x] **Twenty-fifth release**: `hl7-cli` 0.4.0, published and tagged from
      `cae9516`; programs, tap, and website updated (2026-12-24, maintainer
      directed, with one exception to the age floor).
- [x] **Twenty-sixth release**: 14 crates on `er7-core`, with `hl7` 0.10.0 and
      `hl7-cli` 0.4.1, published and tagged from `9128642`; programs, tap, and
      website updated (2026-12-25, maintainer directed, with one exception to the
      age floor).
- [x] **Twenty-seventh release**: `hl7-cli` 0.5.0 (`--redact` masks every
      output), published and tagged from `311e85a`; programs, tap, and website
      updated (2026-12-25, maintainer directed, with one exception to the age
      floor).
- [x] **Twenty-eighth release**: `hl7-core` 0.2.1 and `hl7-cli` 0.6.0
      fix edited-release and segment ID validation. Published and tagged from
      `68db553` after CI and security passed. Six archives, the Homebrew tap
      and the website are live. Winget manifests prepared for Windows testing.
      Maintainer directed on 2026-12-25 after review of diagnostic privacy
      and the command-only age exception. Both packaged lockfiles matched
      the tested versions.
- [x] **Twenty-ninth release**: `hl7-cli` 0.6.1 documents rootless Podman
      `FROM scratch` OCI container builds and execution in the packaged
      README and website. Published and tagged (`hl7-cli-v0.6.1`) from
      `86b1788` after `ci` (`51947463835`), `container` (`51947463777`),
      `security` (`51947463846`), and GitHub Pages (`51947566193`) passed.
      Verified literal `rust-version = "1.98"` and exact `Cargo.lock`
      parity (`32` packages) in the packaged crate; maintainer directed
      `cargo publish` on 2026-12-26 with the command-only age exception.
      Six release archives (`51959566832`), the Homebrew tap (`hl7-0.6.1`
      bottles and formula), and the website are live; winget `0.6.1`
      manifests prepared for Windows testing.

### Completed handoff items through December 26

- [x] **`hl7-random` renamed `hl7-fake`; `hl7 generate` is now `hl7 fake`**
      (maintainer's direction, 2026-12-21). Also fixed: results dated after
      their message, a `saturating_add`, both crates missing from mutation
      testing (now 0 missed), and `bin/test-ci-local` under a Cargo wrapper.
      Coverage 12,992/12,992.
- [x] **`hl7-2`/`hl7-3` moved into `hl7-core`; `hl7` includes every library
      by feature** (maintainer's direction, 2026-12-22).
- [x] **Twentieth release** (maintainer directed, 2026-12-22): 15 crates
      published in one command on 2026-12-23 from `3111c3d` (CI and security
      green) and tagged. Two derive crates were under two days old, so the
      maintainer allowed one exception to the age floor.
- [x] Website for that release deployed (2026-12-23).
- [x] Submit `hl7` to winget after a test on Windows (2026-12-26:
      `bin/winget-manifest` and `.github/workflows/winget-test.yml` validated,
      installed, ran, and uninstalled `hl7-rust.hl7` `0.6.1` on Windows x64
      in run `51989215126`; submitted as
      [microsoft/winget-pkgs#518260](https://github.com/microsoft/winget-pkgs/pull/518260)).

### Conversion audit and December 12–26 code review (2026-12-27)

The [December 26 audit](docs/audits/2026-12-26.md) gives reproductions
for A1 and A2. Both also reproduced with the December 20 converters.

- [x] **P0 · A1** Preserved explicit nulls at field, repetition, component
      and subcomponent level in both conversion pairs. Verified grouped and
      flat output, alternate delimiters, blank repetitions and the second
      forward conversion with `cargo test -p hl7-cli nested_nulls`.
- [x] **P0 · A2** Completed the partial fix in `f88dca0`. Both JSON entry
      points reject misplaced lists and objects before building the message.
      `cargo test -p hl7-2-from-json-into-er7 misplaced_values` checked six
      invalid shapes and exact byte offsets for text input.
- [x] **Release** Documented the new exhaustive match arm
      for `Hl7Error::MisplacedValue` in `hl7-2-from-json-into-er7` 0.10.0
      and `hl7` 0.11.0. Checked dependent requirements with Cargo and
      the re-export with `json_tree_errors_are_reexported`.
- [x] **High** Documented migration of the six commands removed in
      `486890a`. Ran all six replacements on sample inputs and checked
      the table with `migration_table_commands_run`. Added binary targets
      and required features to the release checklist.
- [x] **High** Consolidated escape handling from `c6d701f` in `escape.rs`.
      Both reverse converters passed the shared tests and their own hex
      and quote cases. Verified each extracted Cargo package builds alone.
- [x] **Medium · A7** Replaced saturation in XML offsets (`89828a6`)
      and both padding calculations (`66f4f00`). Stable CI and local
      fast/full runs invoke `bin/check-arithmetic`. It passed on workspace
      sources and rejected all three forbidden families in a test crate.
- [x] **Medium · A11** Restored December 5–7 mutation results and paths
      for `hl7-2` and `hl7-3`. Compared with the record before `86fa560`.
- [x] **Medium · A8** Fixed the Bash build example from `486890a`.
      `build_example_propagates_failures` verified exit 0 for valid input
      and 1 for producer and validation failures.
- [x] **Low** Checked the bundled dictionary path (`54f40ab`) with
      `default_dictionary_names_v25_components`. Documented why a valid
      build cannot exercise the embedded dictionary error callback in
      [the coverage spec](spec/test-coverage/index.md#2-denominator).

## Trademarks

HL7®, and FHIR® are the registered trademarks of Health Level Seven
International and their use of these trademarks does not constitute an
endorsement by HL7.
