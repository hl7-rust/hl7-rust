# Specification: workspace test coverage

This document defines the reproducible workspace-wide test-coverage gate.
It measures whether tests execute shipped Rust source; it does not claim that
coverage alone proves correctness.

## 1. Required threshold

Workspace line coverage MUST be at least **99.5%** with every workspace feature
enabled, as measured by `cargo-tarpaulin`. CI MUST fail below that floor.

The floor was 100% under `cargo-llvm-cov` until 2026-12-03, when the maintainer
directed the move to `cargo-tarpaulin`. The first tarpaulin measurement covered
5,455 of 5,479 lines: **99.56%**. Tarpaulin counts lines differently, and it
reports procedural-macro code, which runs at compile time, as uncovered. The two
figures are therefore not comparable. The history below is llvm-cov history.

The first conforming measurement, on 2026-11-19, covered 8,529 of 8,964
lines: **95.15%**.

After the detached-node constructor and recursive `serde-hl7-v2` node
deserializer landed later that day, the same clean measurement covered 8,737
of 9,173 lines: **95.25%**.

After the workspace-wide backlog of untested error, fallback, CLI I/O, and
macro-generated paths was closed on 2026-11-20, the same clean measurement
covered 9,540 of 9,540 lines: **100.00%**.

## 2. Denominator

The denominator is every line `cargo-tarpaulin` instruments in the workspace,
including libraries, binaries, and procedural macros. Files below a `tests/`,
`benches/`, `examples/`, or `fuzz/` directory are excluded by path. Unit-test
modules written inside a `src/` file are handled as tarpaulin handles them by
default.

The gate measures lines, not regions, functions, or branches.

## 3. Reproducible command

Use `cargo-tarpaulin` 0.37.6 with the LLVM engine and the toolchain pinned in
`rust-toolchain.toml`:

```sh
./bin/test-coverage   # or: make test-coverage
```

The script pins its own target directory and disables compiler-cache wrappers,
which can remap source paths. CI runs the same script on every push and pull
request. The LCOV report is written to `target/tarpaulin/lcov.info`.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
