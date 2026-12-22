[Lessons from FerroTERM](index.md) → Plan

# Suggested order of work

## First change — establish what the comparison can detect

Start B10 with the synthetic XSD directory already used by the generator tests. Restrict the first comparison to field types. A whole-document JSON diff also includes names, structures, and metadata supplied through generator options, making it hard to see whether two dictionaries disagree on a field. Review the matching, changed, and missing-field results before using the comparison on a licensed input. This step can run in ordinary CI. [Generator contract](../../../hl7-2-from-xsd-into-json-dictionary/spec/index.md) · [Acceptance criteria](tasks.md#independent-v25-dictionary-check)

## Second change — decide two open field types

The maintainer's existing B10 task covers obtaining the v2.5 schemas. Once available, run the four-field pilot locally. If a control disagrees, inspect the input release, numeric positions, and generator mapping before interpreting the SPM rows. For each confirmed error, fix the responsible component and capture a synthetic regression. For an inconclusive comparison, record the missing evidence. Expand to the other B10 fields, composites, and field counts once the pilot distinguishes these outcomes. [Existing task and discrepancies](../../../tasks.md) · [Provenance policy](../../schema-data-provenance/index.md)

## While waiting for schemas — make one release claim easier to verify

Add the test reference at the MSH-7 transition in the existing conformance table. A reader should be able to run the linked test and see why the same timestamp with a precision component has different outcomes across the boundary. Once B10 produces a reviewed result, link it beside the dictionary coverage claim. Extend this approach where a reader needs to distinguish tested behavior from independently checked dictionary content. [Release table](../../conformance/index.md#hl7-v2-releases) · [Traceability](../../../hl7-core/spec/v2/traceability.md)

## At the next idle benchmark run — publish once

Use the existing Criterion workload, synthetic inputs, and default settings. Review one compact run record alongside the three published tables. Add the consistency check to the existing documentation checks when all three views can be reproduced from that record. Historical measurements keep their original date and versions until the new run is ready. The evidence for this change is a reproducible publication and a check that catches a stale figure. [Benchmark rules](../../benchmark/index.md#the-rules) · [Documentation checks](../../docs-budget-and-links/index.md)
