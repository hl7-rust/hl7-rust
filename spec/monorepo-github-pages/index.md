# Monorepo GitHub pages

Goal: publish Monorepo GitHub pages by using the monorepo git subtree to export a sibling read-only repo.

This project is a monorepo: `~/git/<organization>/<repo>`

This project contains a GitHub pages subproject: `~/git/<organization>/<repo>/<repo>.github.io`

The GitHub pages subproject uses:

- [GitHub Pages](https://pages.github.com/)
- [SvelteKit](https://svelte.dev/docs/kit/)
- [Lily Design System](https://github.com/LilyDesignSystem/lily-design-system)

## Browser message inspector

The static site includes a synthetic HL7® v2 inspector at
`/docs/inspector/`. Build its WebAssembly module with
`bin/build-site-parser` in the workspace. Keep the module in the site
subtree so the exported repository builds with Node and pnpm alone.
Rebuild it when the example, parser, dictionaries or node serialization
change. The build also writes [`bin/inspector.build`](../../bin/inspector.build):
the host and compiler that built the module, and the module's Git blob hash.
Commit the two together.

The workspace's stable CI job runs `bin/build-site-parser --check` with the
pinned Rust toolchain and the `wasm32-wasip1` target. Without replacing the
shipped module, the check MUST:

- refuse a module that the build record does not describe
- require a locked build to match byte for byte on the recorded host and
  compiler
- elsewhere (such as Linux CI for a module built on macOS), accept identical
  bytes, or identical inspection JSON across the parity corpus
- print which of the two comparisons passed

The second comparison covers only the corpus. It does not show that the
module was built from the current sources, so run the check on the build
host after changing anything the module contains.
Run `pnpm run test:inspector` in the site to test the shipped module.

The `serde-hl7-v2` example `v2_inspect` reads one UTF-8 message and
serializes the dictionary version and `tree_with_options(false)` through
the existing Node serializer. The inspector shows segment occurrences in
wire order, paths, decoded values and explicit nulls. It does not validate
conformance. Reject batches, inputs above 16 KiB, segment identifiers
longer than 16 bytes and trees above 1,024 nodes. Never truncate silently.
The limits apply to this demo only. See [patient data](../phi/index.md)
for the browser boundary.

## Publish

To publish the GitHub pages subproject, use git subtree to derive a sibling top-level read-only export project: `~/git/<organization>/<repo>.github.io`

## Maintenance

Always maintain the GitHub pages subproject: `~/git/<organization>/<repo>/<repo>.github.io`

To maintain the sibling top-level read-only export project, always use git subtree; never work directly in: `~/git/<organization>/<repo>.github.io`

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
