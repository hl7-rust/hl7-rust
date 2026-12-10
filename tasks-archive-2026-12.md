# Tasks archive, December 2026

Completed entries moved verbatim out of [`tasks.md`](tasks.md) on 2026-12-04 and 2026-12-07 to keep it inside its size budget. Earlier entries are in [`tasks-archive.md`](tasks-archive.md) and [`tasks-archive-2026-11.md`](tasks-archive-2026-11.md).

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

## Trademarks

HL7®, and FHIR® are the registered trademarks of Health Level Seven
International and their use of these trademarks does not constitute an
endorsement by HL7.
