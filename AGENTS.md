# AGENTS.md

## Specification Driven Development

**The `spec/` directory is the source of truth.** 
- Before doing anything read all files inside the `spec/` directory using your file-reading tools.
- Treat all files inside `spec/` as strict requirements. Where any file disagrees with the spec, the spec wins: fix the file, or change the spec on purpose and bring the other files into line in the same commit. 
- Do not improvise structure, style, or citation practice.

## What this is

A Cargo workspace holding every crate in the HL7®-for-Rust project — see
`README.md` for the crate table and how they depend on each other. Most
crate directories are former standalone repositories, merged in with
`git subtree` so their commit history survived the move (`hl7-2-soap`,
`hl7-2-xml-lite-helper`, `hl7-2-from-xsd-into-json-dictionary`, `hl7-core`,
`hl7-3-derive`, `hl7-3-soap`, `serde-hl7`, `serde-hl7-v2`, `serde-hl7-v3`,
`hl7-fake`, and `hl7-cli` are the exceptions so far — born directly in this
workspace, no prior repo). Each crate has its own `README.md`, `AGENTS.md`,
`CLAUDE.md`, and `LICENSE.md`, and — for behavior that's normative rather
than incidental — a `spec/index.md` (the two `*-derive` crates and the two umbrella
crates, `hl7` and `serde-hl7`, don't have one; see each one's own
`AGENTS.md` for why), which
remains the single source of truth for that crate's behavior. **Read the
crate's own `AGENTS.md` before working in it**; this file only covers
workspace-wide concerns.

## Layout

```
Cargo.toml          The workspace: [workspace] members, shared rust-version,
                    checked-arithmetic lints, and release overflow checks.
<crate>/Cargo.toml   Each member's own package manifest — unchanged from
                     when it was a separate repo, except `repository` now
                     points here and there is no per-crate Cargo.lock.
```

There is one `Cargo.lock` at the workspace root, not one per crate. Don't
add one back inside a member directory.

Member crates still depend on each other by relative path
(`hl7-2-mllp/Cargo.toml`'s `hl7-core = { path = "../hl7-core" }`, for
example) exactly as they did as sibling repositories — the flat,
one-directory-per-crate layout was kept specifically so those paths did
not need to change.

## Agent Skills in this workspace

Two [Agent Skills](https://code.claude.com/docs/en/skills) live at the
workspace root, each self-contained in its own `SKILL.md`:

- [`hl7-skill/SKILL.md`](hl7-skill/SKILL.md) — HL7 concepts, terminology,
  and ideas for end users, with examples from this repo. Not about
  changing this repository.
- [`hl7-rust-maintainer-skill/SKILL.md`](hl7-rust-maintainer-skill/SKILL.md)
  — the fast-path version of *this* file: the pre-PR checklist, the
  spec-first rule, and the recipes contributors reach for most. This
  `AGENTS.md` family stays canonical; that skill distills it and should
  be updated alongside it when a convention here changes.

## Working conventions

- `cargo build` / `cargo test` from the workspace root builds and tests
  every member in one pass. Use `-p <crate>` to scope to one.
- Faster local runs, optional: `cargo nextest run` plus `cargo test --doc`
  (nextest skips doctests). Config is `.config/nextest.toml`; retries are off
  across `default`, `ci`, and `smoke`.
- Tiered local CI: run `bin/ci-local` (`--smoke` default, `--changed [BASE]`,
  `--fast`, `--full`, `--list`, `--keep-going`) or `make smoke` / `make test-changed`
  / `make ci-fast`. `bin/ci-changes` scopes `--changed` via reverse workspace
  dependencies and skips Cargo for docs/site-only diffs except for crate
  specs read by integration tests. Run
  `bin/install-hooks` (`make install-hooks`) once per clone so `.githooks/pre-push`
  runs `bin/ci-local` once across the three `origin` push mirrors using
  `$(git rev-parse --git-dir)/ci-local-pre-push.stamp`. See
  [`spec/tests/optimizations/index.md`](spec/tests/optimizations/index.md).
- Each crate keeps its own edition, feature set, and dependency list. The
  one deliberate exception is `rust-version`, below — everything else
  stays per-crate; there is still no shared `[workspace.dependencies]`
  table, and don't add one without discussion.
- **MSRV is current stable Rust minus two releases**, pinned once in the
  root `Cargo.toml`'s `[workspace.package]` and inherited by every member
  as `rust-version.workspace = true` — see
  [`spec/rust-msrv-n-minus-2/index.md`](spec/rust-msrv-n-minus-2/index.md),
  which also has the mechanical reason: nineteen crates that must always
  agree on one value are the case `[workspace.package]` inheritance exists
  for. Check a change against it with
  `cargo +1.98 check --workspace --all-targets`; raising the floor is a
  breaking change and belongs in a release allowed to break.
- **Workspace-wide claims live in `spec/`**, not in a crate: `conformance/`
  (what "supports 2.1-2.9" means, with the segment, type, and structure
  lists), `phi/` (what the crates do with patient data and where a value can
  escape into a log), `benchmark/` (how figures are measured and what the
  current ones are), `rust-msrv-n-minus-2/` (the MSRV policy). A change that
  widens dictionary coverage, adds a way for message content to reach an
  error string, or moves a published benchmark figure updates the
  corresponding one in the same change.
- Every crate, and the workspace root, has its own `LICENSE.md`. The 18
  crate copies are byte-for-byte identical to each other, matching each
  `Cargo.toml`'s `license` field; the root's `LICENSE.md` is a longer,
  expanded document (SPDX block, `LICENSES/` reference, per-file
  SPDX-marking section, trademark-scope section) and is not byte-identical
  to the crate copies. When adding a new crate, copy an *existing crate's*
  `LICENSE.md` — not the root's — and don't invent different license text.
- When a change spans crates (a shared type, a version bump one crate's
  `Cargo.toml` pins another to), update every affected crate's own
  `AGENTS.md`/`spec/index.md` in the same change, the same as when they
  were separate repos.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
