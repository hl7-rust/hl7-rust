[`hl7-rust`](../../../README.md) → spec → Lessons from FerroTERM

# Lessons from FerroTERM

**Start with the open v2.5 dictionary comparison.** A wrong field type can give a component the wrong name in both XML and JSON even when the ER7 round trip succeeds. FerroTERM offers a way to investigate disagreements: give both implementations the same release, compare one observable result at a time, and publish the evidence for each decision. This would advance item B10 in the existing backlog. [Workspace tasks](../../../tasks.md) · [Converter behavior](../../conformance/index.md#format-conversions)

Reviewed on 2026-12-08 at FerroTERM commit `396eb77`. FerroTERM serves code systems through the HL7® FHIR® standard. This workspace parses, validates, and converts v2 messages and provides a v3 foundation. A terminology lookup answers whether a code belongs to a system. Here, an OBX field can be parsed and preserved even when its code system is unknown. Keep any terminology lookup in the consuming application, where the caller chooses the vocabulary, release, and service. This review examined source and published run records. The measurements below are FerroTERM's own. [FerroTERM overview](https://github.com/FerroHEALTH/FerroTERM/blob/396eb77ca3317917210a8b916db68ffb1565c765/README.md) · [Workspace conformance scope](../../conformance/index.md)

## 1. Resolve dictionary disagreements against a named release

FerroTERM's differential harness checks the terminology release before comparing responses and selects the relevant part of each answer, such as the set of expanded codes. Its September run identified two FerroTERM defects. In December, 26 of 30 comparisons agreed, and the authors cited the specification to explain the four differences. A raw agreement percentage would hide which implementation needed a fix. [Method and run history](https://github.com/FerroHEALTH/FerroTERM/blob/396eb77ca3317917210a8b916db68ffb1565c765/conformance/differential/README.md) · [December findings](https://github.com/FerroHEALTH/FerroTERM/blob/396eb77ca3317917210a8b916db68ffb1565c765/conformance/differential/runs/2026-12-07-snowstorm-lite-int-20261101.md)

Use the existing XSD converter on a maintainer-supplied v2.5 schema set. Compare field types by segment and position. Start with `SPM-22` and `SPM-25`: the bundled and third-party dictionaries give opposite assignments of `CQ` and `CWE`. Use the already source-checked `MRG-6` and `MRG-7` as controls. Inspect the source declaration before changing a type, because the generator itself can misread a schema. Agreement adds evidence about accuracy while the original tables' authorship history remains a separate question. [B10 and the control fields](../../../tasks.md) · [Generator mapping](../../../hl7-2-from-xsd-into-json-dictionary/spec/index.md) · [Dictionary provenance](../../schema-data-provenance/index.md)

## 2. Tell readers which release and case a result covers

FerroTERM pins its external terminology suite and records passing case names by version and mode. Its runner detects both a previously passing case that regresses and a changed case count. The records distinguish CI runs, manual runs with licensed inputs, and cases excluded for a stated reason. [Suite method and per-version results](https://github.com/FerroHEALTH/FerroTERM/blob/396eb77ca3317917210a8b916db68ffb1565c765/conformance/tx-ecosystem/README.md)

Here, the v2 parser already traces spec sections to tests. For example, one test exercises MSH-7 across all bundled releases, including the transition from composite `TS` in 2.5.1 to scalar `DTM` in 2.6. Link that specific result beside the release claim. For the B10 pilot, name the fields independently checked, any discrepancies still open, and the release checked. A green round-trip test and an independent type check answer different questions. A single conformance percentage would obscure that distinction. [Release claims](../../conformance/index.md#hl7-v2-releases) · [Rule-to-test traceability](../../../hl7-core/spec/v2/traceability.md) · [Release test](../../../hl7-core/tests/main/integration.rs)

## 3. Publish benchmark figures from one measured record

FerroTERM keeps dated benchmark records with the machine conditions and measurement method. Its table checker renders each publication from the records and detects a stale copy. The transferable part is that a reader can trace a published figure to its run. The server's HTTP latency measures a different operation from an in-process library call. [Run conditions](https://github.com/FerroHEALTH/FerroTERM/blob/396eb77ca3317917210a8b916db68ffb1565c765/bench/records/2026-09-23-apple-m2/README.md) · [Table checker](https://github.com/FerroHEALTH/FerroTERM/blob/396eb77ca3317917210a8b916db68ffb1565c765/scripts/checks/bench-table.sh)

The workspace publishes the same Criterion measurements in its specification, root summary, and website. The displayed run used `hl7-2` 0.3.0 and is marked historical. Use the next planned idle-machine run to capture the estimates, confidence intervals, and environment once. CI can compare the published values with that record without timing shared runners. [Benchmark policy](../../benchmark/index.md) · [Root summary](../../../BENCHMARKS.md) · [Website table](../../../hl7-rust.github.io/src/routes/docs/benchmarks/+page.svelte)

The [tasks](tasks.md) give acceptance criteria. The [plan](plan.md) identifies what can proceed before licensed schemas or an idle benchmark machine are available.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
