[Lessons from FerroTERM](index.md) → Tasks

# Proposed tasks

## Independent v2.5 dictionary check

- [ ] **Exercise the comparison on the synthetic schemas.** Generate a dictionary with the existing converter and compare field types by segment and numeric position. An identical pair produces zero differences. Changing one type and omitting a second field in a disposable copy reports exactly those two positions and distinguishes a missing field from a type mismatch. Reordering JSON object keys leaves the result identical. [Converter specification and fixtures](../../../hl7-2-from-xsd-into-json-dictionary/spec/index.md) · [Synthetic schema directory](../../../hl7-2-from-xsd-into-json-dictionary/samples/example/)
- [ ] **Run the B10 pilot when v2.5 schemas are available.** Record the schema release and input digest, workspace revision, generator options, command, and four comparisons. Check the two MRG controls first. For each SPM field, record the bundled type, generated type, source declaration reference, and disposition. Mark an unresolved row open. Keep licensed XSDs and their generated dictionary local and publish the checked scope and findings under the existing provenance policy. [B10](../../../tasks.md) · [Schema provenance](../../schema-data-provenance/index.md)
- [ ] **Follow each confirmed discrepancy to its consumer.** For a bundled type error, update the dictionary, the applicable spec, and the public-API test with synthetic data. Check the affected XML element and JSON key on the same fixture. For a generator error, reduce it to a synthetic schema and test the converter there. Link the decision and test from B10 before extending the comparison to its remaining entries. [Shared dictionary contract](../../../hl7-2/AGENTS.md) · [Traceability](../../../hl7-2/spec/traceability.md)

## Evidence beside release claims

- [x] **Make the MSH-7 release boundary reproducible from the conformance page.** Link its existing traceability row and give the focused command `cargo test -p hl7-2 message_timestamp_follows_the_declared_release`. Verify that it executes the named test and that the page describes the precision component's strict-parse outcome for both 2.5.1 and 2.6. [Release table](../../conformance/index.md#hl7-v2-releases) · [Test implementation](../../../hl7-2/tests/main/integration.rs)
- [ ] **Identify the independently checked subset.** Once the pilot has results, link the dated B10 record from the dictionary coverage section. A reader should be able to find the exact release, field positions, unresolved rows, and evidence for each correction. Keep field-level evidence distinct from counts of supported segments and structures. [Dictionary coverage](../../conformance/index.md#hl7-v2-the-dictionary-exactly)

## Benchmark publication

- [ ] **Capture the next idle Criterion run.** Save a compact record of the ten group/input pairs with the measured revisions, machine, OS, Rust toolchain, date, input sizes, units, point estimates, confidence bounds, and throughput where measured. Validate each row against that run's Criterion output. [Benchmark method](../../benchmark/index.md) · [Pending remeasurement](../../../tasks.md)
- [ ] **Check all three published tables against the record.** Include the measured versions and date in the check. Changing one displayed confidence bound or measured version in a disposable checkout should fail the check and identify the stale publication. Restoring it should pass without rerunning a benchmark. [Root summary](../../../BENCHMARKS.md) · [Benchmark specification](../../benchmark/index.md) · [Website source](../../../hl7-rust.github.io/src/routes/docs/benchmarks/+page.svelte)
