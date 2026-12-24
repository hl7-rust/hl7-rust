# hl7-fake

[![crates.io](https://img.shields.io/crates/v/hl7-fake.svg)](https://crates.io/crates/hl7-fake)
[![docs.rs](https://img.shields.io/docsrs/hl7-fake)](https://docs.rs/hl7-fake)
[![CI](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml)
[![license](https://img.shields.io/crates/l/hl7-fake.svg)](https://github.com/hl7-rust/hl7-rust/blob/main/LICENSE.md)

> HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
>
> This project uses the HL7® name in its package names, its organization
> name, and its domain, which is beyond fair use; we are requesting
> permission from HL7® for that.

Synthetic HL7® v2 test messages: seeded, repeatable, marked as test
traffic, and with every name and identifier made up — for testing an
interface without patient data.

```rust
use hl7_fake::{Generator, Kind};

let mut generator = Generator::new(42, hl7_core::v2::Version::V2_5);
let message = generator.message(Kind::OruR01)?;
assert_eq!(message.get("MSH-11")?.as_deref(), Some("T"));      // test traffic
assert_eq!(message.get("PID-3.4")?.as_deref(), Some("SYNTHETIC"));
println!("{}", message.to_er7());
# Ok::<(), hl7_core::v2::Error>(())
```

From the command line, the same messages come from `hl7 fake` in
[`hl7-cli`](../hl7-cli):

```sh
hl7 fake --type ADT^A01 --type ORU^R01 --count 1000 --seed 42 > test.hl7
hl7 fake --count 100 | hl7 v2 --check
```

Without `--seed`, `hl7 fake` picks a random seed and prints it on standard
error. This library never does: it always takes the seed from you.

## Many messages, and reproducing a failure

`Generator::messages` takes a list of kinds in turn for as long as you
take from it; `seed()` and `count()` say how to make a message again.

```rust
use hl7_fake::{Generator, Kind};

let mut generator = Generator::new(7, hl7_core::v2::Version::V2_5);
for message in generator.messages(&[Kind::AdtA01, Kind::OruR01]).take(1000) {
    let er7 = message?.to_er7();
    // send er7 to the interface under test …
}
assert_eq!(generator.count(), 1000);
# Ok::<(), hl7_core::v2::Error>(())
```

## Examples

Runnable programs in [`examples/`](examples):

| example | what it shows |
|---|---|
| `one_of_each` | one message of every kind, a segment per line, to read what is made |
| `write_a_test_file` | a mixed feed of a given size to a file, streamed, as `hl7 fake` writes it |
| `test_an_interface` | many seeds, every release, every kind through the code under test, reporting the seed that fails |

```sh
cargo run -p hl7-fake --example one_of_each -- 42
cargo run -p hl7-fake --example write_a_test_file -- test.hl7 1000 42
cargo run -p hl7-fake --example test_an_interface -- 1000
```

## What you get

| kind | segments |
|---|---|
| `ADT^A01`, `ADT^A04`, `ADT^A08` | `MSH EVN PID PV1` |
| `ORM^O01` | `MSH PID PV1 ORC OBR` — a lipid, basic metabolic, or blood count panel order |
| `ORU^R01` | `MSH PID PV1 OBR OBX…` — that panel's results, with LOINC codes, units, reference ranges, and `L`/`N`/`H` flags |

Every message, for every release from 2.1 to 2.9, parses and validates
with no error under `hl7-core`.

## Repeatable

The same seed gives the same messages from the same build, so a failing
test can be reproduced from its seed. Nothing reads the clock, the
environment, or the operating system's random source. The generator is
ChaCha8, whose output for a seed is fixed; `fake`'s word lists can change
between its releases, which is why the promise is per build (your
`Cargo.lock` pins them).

## Never mistakable for real data

- MSH-11 is `T`, the HL7 processing ID for test traffic, and the sending
  and receiving facilities are `SYNTHETIC`.
- Control IDs are `SYN00000001`, `SYN00000002`, …
- Names and addresses come from `fake`'s English word lists, combined at
  random. Medical record numbers belong to an assigning authority called
  `SYNTHETIC`. Telephone numbers are 555-0100 to 555-0199, the range
  reserved for fiction.

## Dependencies

`hl7-core`, plus `fake` (names and addresses) and `rand` (the seeded
generator), both with default features off. They reach only crates that
depend on this one.

## Specification

`spec/index.md` is the source of truth. If it and the README disagree, the
spec wins.

## License

Licensed under any of MIT, Apache-2.0, BSD-3-Clause, GPL-2.0-only, GPL-3.0-only, OGL-UK-3.0, or
CC-BY-SA-4.0, at your option.
