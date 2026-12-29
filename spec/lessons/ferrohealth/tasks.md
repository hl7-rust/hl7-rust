[Lessons from FerroTERM](index.md) → Tasks

# Proposed tasks

## Independent v2.5 dictionary check

- [x] **Check the release throughout the input directory.** On 2026-12-29,
  adding a second synthetic structure that included `2_5_1_segments.xsd`
  left all four matches intact and exited 0. The comparison now exits 2
  before reporting rows. [bin/test-v25-pilot](../../../bin/test-v25-pilot)
  checks mixed releases, digest stability, and the distinction between
  failed controls and disputed SPM types.
- [x] **Check the field name as well as its position.** On 2026-12-29,
  a synthetic `MRG.CONTENT` referencing `ZED.6` incorrectly confirmed MRG-6
  and exited 0. After the fix the [pilot](../../../hl7-2-from-xsd-into-json-dictionary/spec/index.md#71-comparing-field-types)
  reported MRG-6 missing and three matches, with exit 1. Both `MRG.6` and
  `h:MRG.6` still matched. `pilot_needs_a_reference_to_the_actual_field`
  changes only the ref. `foreign_refs_cannot_replace_or_extend_fields_and_components`
  checks type, list length, and cardinality.
- [x] **Keep unresolved types out of the pilot evidence.** On 2026-12-29,
  a synthetic `CX` → `LOOP` → `CX` extension chain produced a false
  MRG-6 match and exit 0. The [converter](../../../hl7-2-from-xsd-into-json-dictionary/spec/index.md#32-data-types-types--schematypes)
  now leaves the type unstated. The same pilot reported MRG-6 missing,
  three matches, and exit 1. `cyclic_types_cannot_confirm_a_pilot_control`
  covers that control. `unresolved_wrappers_preserve_positions_and_cardinality`
  checks fields and components after loading the generated JSON.
- [x] **Exercise the comparison on the synthetic schemas.** Generate a dictionary with the existing converter and compare field types by segment and numeric position. An identical pair produces zero differences. Changing one type and omitting a second field in a disposable copy reports exactly those two positions and distinguishes a missing field from a type mismatch. Reordering JSON object keys leaves the result identical. [Converter specification and fixtures](../../../hl7-2-from-xsd-into-json-dictionary/spec/index.md) · [Synthetic schema directory](../../../hl7-2-from-xsd-into-json-dictionary/samples/example/)
  Verified 2026-12-15 with `cargo test --locked -p hl7-2-from-xsd-into-json-dictionary --example compare_fields`. Both tests passed. The synthetic changes reported only MSH-3 (HD to IS) and MSH-10 (missing), even with reordered keys. The sample lacks all four pilot declarations. With disposable synthetic XSDs, the pilot exited 0 on agreement, 1 on a missing or changed type, and 2 on a different release. These checks leave the bundled types unverified.
- [ ] **Run the B10 pilot when v2.5 schemas are available.** Record the schema release and input digest, workspace revision, generator options, command, and four comparisons. Check the two MRG controls first. For each SPM field, record the bundled type, generated type, source declaration reference, and disposition. Mark an unresolved row open. Keep licensed XSDs and their generated dictionary local and publish the checked scope and findings under the existing provenance policy. [B10](../../../tasks.md) · [Schema provenance](../../schema-data-provenance/index.md)
  Run [`bin/record-v25-pilot "$SCHEMA_DIR"`](plan.md#local-pilot-record) from the workspace root with the reviewed v2.5 directory. The [comparison](../../../hl7-2-from-xsd-into-json-dictionary/spec/index.md#71-comparing-field-types) uses default generator options and keeps the generated dictionary in memory.
- [ ] **Follow each confirmed discrepancy to its consumer.** For a bundled type error, update the dictionary, the applicable spec, and the public-API test with synthetic data. Check the affected XML element and JSON key on the same fixture. For a generator error, reduce it to a synthetic schema and test the converter there. Link the decision and test from B10 before extending the comparison to its remaining entries. [Shared dictionary contract](../../../hl7-core/AGENTS.md) · [Traceability](../../../hl7-core/spec/v2/traceability.md)

## Evidence beside release claims

- [x] **Make the MSH-7 release boundary reproducible from the conformance page.** Link its existing traceability row and give the focused command `cargo test -p hl7-core message_timestamp_follows_the_declared_release`. Verify that it executes the named test and that the page describes the precision component's strict-parse outcome for both 2.5.1 and 2.6. [Release table](../../conformance/index.md#hl7-v2-releases) · [Test implementation](../../../hl7-core/tests/main/integration.rs)
- [ ] **Identify the independently checked subset.** Once the pilot has results, link the dated B10 record from the dictionary coverage section. A reader should be able to find the exact release, field positions, unresolved rows, and evidence for each correction. Keep field-level evidence distinct from counts of supported segments and structures. [Dictionary coverage](../../conformance/index.md#hl7-v2-the-dictionary-exactly)

## Benchmark publication

- [x] **Validate a candidate against the saved samples.** On 2026-12-29
  the [capture procedure](../../benchmark/index.md#capturing-a-run-for-review)
  verified nine linear cases and one flat case under load. The seven
  `bin/test-bench-regression` tests include changed bounds, mismatched
  samples, input sizes, and revision metadata. No public figures changed.

- [ ] **Capture the next idle Criterion run.** Save a compact record of the ten group/input pairs with the measured revisions, machine, OS, Rust toolchain, date, input sizes, units, point estimates, confidence bounds, and throughput where measured. Validate each row against that run's Criterion output. [Benchmark method](../../benchmark/index.md) · [Pending remeasurement](../../../tasks.md)
- [x] **Check all three published tables against the record.** Include the measured versions and date in the check. Changing one displayed confidence bound or measured version in a disposable checkout should fail the check and identify the stale publication. Restoring it should pass without rerunning a benchmark. [Root summary](../../../BENCHMARKS.md) · [Benchmark specification](../../benchmark/index.md) · [Website source](../../../hl7-rust.github.io/src/routes/docs/benchmarks/+page.svelte)
  Verified 2026-12-15 with [`spec/benchmark/record.json`](../../benchmark/record.json) enforced by [`bin/check-docs`](../../../bin/check-docs) (Rule 5 of [`spec/docs-budget-and-links/index.md`](../../docs-budget-and-links/index.md)). Plant-testing a perturbed confidence interval (`2.79 – 2.82 µs` to `2.79 – 9.99 µs`) in `hl7-rust.github.io/src/routes/docs/benchmarks/+page.svelte` and a perturbed crate version (`hl7-2` `0.3.0` to `0.7.0`) in `BENCHMARKS.md` failed `bin/check-docs` naming both files; restoring them passed cleanly without rerunning a benchmark.
