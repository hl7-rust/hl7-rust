[hl7-rust](../../README.md) → spec → Documentation budget and link integrity

# Documentation budget and link integrity

This policy binds every markdown document git tracks in this repository,
adopted 2026-08-26 from the `snomed-rust` sibling's convention so the
family converges on one posture. Its first run here earned its keep
immediately: it exposed nine broken relative links in a divergent
`AI_STATEMENT.md` draft that had sat unnoticed in
`spec/special-files-for-public-repos/`, now resolved to a pointer at the
root document.

## Rules

1. **Every tracked markdown document is at most 40 KB** (40,960 bytes).
   The budget exists for readers and for agents: a document that must be
   read in one sitting, or loaded into one context, has to have a ceiling.
   The largest document here is `tasks.md`, which reached 40,917 bytes —
   43 bytes under the 40,960-byte limit — before its oldest entries moved
   verbatim to `tasks-archive.md` on 2026-09-02, so the budget is already
   binding close to the edge, not with room to spare. When a document
   outgrows it, split it by topic with any rule numbers kept in one file,
   or archive the older entries verbatim — never meet the budget by
   deleting the record. **One exception class:** specs rsynced verbatim
   from an external source (currently only
   `spec/rust-checked-arithmetic/index.md`, from the sixarm
   `ai-agents-tips` rules) are exempt from the size check via the
   `SYNCED_EXTERNAL` allowlist in `bin/check-docs`, because their size is
   owned by the source and a local edit or split would be overwritten by
   the next sync. Their links are still checked. Add to the allowlist only
   with a comment naming the source.
2. **Every relative link in a tracked markdown document resolves** to a
   file or directory that exists in the repository. External URLs
   (`http:`, `https:`, `mailto:`) are out of scope — availability of other
   people's servers is not this repository's claim to make. `#fragment`
   anchors are stripped before the path is checked, so a wrong fragment on
   a correct path is **not** caught; that is a stated limitation, not an
   oversight.
3. **`bin/check-docs` enforces rules 1, 2, 4, 5, 6, and 7 and runs in CI** (the `docs`
   job in `.github/workflows/ci.yml`) on every push and pull request, per
   rule 4 of [`spec/professionalization/index.md`](../professionalization/index.md):
   a laptop-only check is a claim, not a guarantee. The checker scans the
   files `git ls-files` reports, so untracked and generated trees are out
   of scope by construction; symlinked documents are skipped, since their
   target is scanned once already.
4. **Catalog, dependency snippets, and citation versions stay in sync with Cargo manifests.**
   Every workspace member listed in the root `Cargo.toml` must appear in
   `hl7-rust.github.io/src/lib/data/crates.ts` with the same `version` as
   its `<crate>/Cargo.toml` and a `spec` boolean matching whether
   `<crate>/spec/index.md` exists, and `CITATION.cff` must match
   `hl7/Cargo.toml`'s `version`. Any `[dependencies]` snippet (`<crate> = "<ver>"`
   or `<crate> = { version = "<ver>"`) in `README.md`, `INSTALL.md`,
   `*/README.md`, `*/spec/`, Agent Skill files, the doc comments of each crate's `src/`,
   and non-news pages under `hl7-rust.github.io/src/` must match the workspace manifest's `X.Y.Z`
   or `X.Y` version. Keeping version sync mechanical prevents drift
   between the workspace, examples, the documentation site, and citation
   metadata.
5. **Benchmark publications match the canonical run record.**
   [`spec/benchmark/index.md`](../benchmark/index.md),
   [`BENCHMARKS.md`](../../BENCHMARKS.md), and
   [`hl7-rust.github.io/src/routes/docs/benchmarks/+page.svelte`](../../hl7-rust.github.io/src/routes/docs/benchmarks/+page.svelte)
   must agree with [`spec/benchmark/record.json`](../benchmark/record.json) on
   the measured date, package names and versions, input byte sizes, point
   estimates, confidence intervals, and measured throughputs. The historical
   pair is `hl7-2` and `er7`. New measurements use `hl7-core` and `er7-core`.
6. **The workspace specification index stays complete and accurate.**
   Every `index.md` under `spec/` must be linked from the workspace specs
   section of
   [`hl7-rust.github.io/src/routes/spec/+page.svelte`](../../hl7-rust.github.io/src/routes/spec/+page.svelte),
   and the page's stated total and subgroup counts must match the listed
   entries.
7. **LLM guides and GitHub repository links stay valid and in sync.**
   [`llms.txt`](../../llms.txt), [`llms.json`](../../llms.json),
   [`hl7-rust.github.io/static/llms.txt`](../../hl7-rust.github.io/static/llms.txt),
   and [`hl7-rust.github.io/static/llms.json`](../../hl7-rust.github.io/static/llms.json)
   must stay under the 40,960-byte budget, parse cleanly, keep matching
   sections (`Specifications (normative)` on the site copies includes the
   `/spec/` index link), and resolve every repo-relative path, website
   route, and `github.com/hl7-rust/hl7-rust/(blob|tree)/main/<path>` link.
   Every `github.com/hl7-rust/hl7-rust/(blob|tree)/main/<path>` (or
   `${REPO}/(blob|tree)/main/<path>`) reference across workspace docs and
   website source must likewise resolve to an existing file or directory.

## What the checker deliberately does not do

- It does not fetch external URLs (rule 2's scope).
- It does not verify `#fragment` anchors (rule 2's stated limitation).
- It does not lint prose, headings, or style — `bin/check-trademarks`
  covers the one prose rule that is enforced, and
  [`spec/serial-comma/`](../serial-comma/index.md) is a convention
  reviewers apply, not a machine gate.
- Links inside code fences and inline code spans are masked before
  scanning, the same way `bin/check-trademarks` masks them: an example of
  a broken link is not a broken link.
