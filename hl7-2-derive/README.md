# HL7® v2 derive

[![crates.io](https://img.shields.io/crates/v/hl7-2-derive.svg)](https://crates.io/crates/hl7-2-derive)
[![docs.rs](https://img.shields.io/docsrs/hl7-2-derive)](https://docs.rs/hl7-2-derive)
[![CI](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml)
[![license](https://img.shields.io/crates/l/hl7-2-derive.svg)](https://github.com/hl7-rust/hl7-rust/blob/main/LICENSE.md)

> HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
>
> This project uses the HL7® name in its package names, its organization
> name, and its domain, which is beyond fair use; we are requesting
> permission from HL7® for that.

Derive macros for [`hl7-core`](https://crates.io/crates/hl7-core): map a
struct's fields to HL7 v2 message paths once, in the type definition,
instead of writing the same accessor calls at every call site.

You do not depend on this crate directly. `hl7-core` re-exports both macros
behind its `derive` feature:

```toml
hl7-core = { version = "0.1", features = ["derive"] }
```

Keeping the macros in a crate of their own is what lets the default build of
`hl7-core` keep its two small dependencies: `syn` and `quote` are compiled only
for callers who ask for the macros.

## Usage

```rust
use hl7_core::v2::{FromHl7, ToHl7, Raw};

#[derive(FromHl7, ToHl7)]
struct Admission {
    #[hl7("PID-1")]      sequence: u32,
    #[hl7("PID-3")]      identifiers: Vec<String>,
    #[hl7("PID-5.1.1")]  family_name: String,
    #[hl7("PID-8")]      sex: Option<String>,
    #[hl7(nested)]       visit: Visit,   // its own FromHl7 / ToHl7
    #[hl7(raw)]          raw: Raw,       // the whole message, kept alongside
}

let admission: Admission = hl7_core::v2::parse(text)?.decode()?;
assert_eq!(admission.family_name, "EVERYWOMAN");

// The one vendor field no struct models — same object, no second parse.
assert_eq!(admission.raw.get("ZPD-1")?.as_deref(), Some("local"));
```

One attribute per field:

| attribute | on read | on write |
|---|---|---|
| `#[hl7("PID-5.1")]` | read the path | write the path |
| `#[hl7(nested)]` | the field's own `FromHl7` | the field's own `ToHl7` |
| `#[hl7(raw)]` | the whole message, as a `Raw` | skipped |
| none | `Default::default()` | skipped |

Field types convert through `hl7_core::v2::FromHl7Value` / `ToHl7Value`:
`String`, `bool`, the integer and floating-point types, and `Option<T>` and
`Vec<T>` of those — `Option` for a value that may be absent, `Vec` for one
that repeats. Use `Vec<Option<T>>` for a repeating component such as
`PID-3.1` that you will write back: it keeps the repetitions with no value,
which `Vec<T>` leaves out. A plain type is required, and a path that names nothing is
`Error::MissingField`. Implement `hl7_core::v2::FromHl7Text` for a domain type of
your own and `Option` and `Vec` of it follow.

Writing needs the segments to exist already; build the message with
`hl7_core::v2::Builder` (whose `encode` method takes a `ToHl7`) or add them with
`Message::append_segment`.

## See also

- [`hl7-core`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-core) — the library these macros
  are for; [its `spec/index.md` §6](https://github.com/hl7-rust/hl7-rust/blob/main/hl7-core/spec/v2/index.md)
  is the normative description of struct mode
- [`er7`](https://github.com/er7-rust/er7-rust) — the ER7 encoding layer

## License

MIT OR Apache-2.0 OR BSD-3-Clause OR GPL-2.0-only OR GPL-3.0-only OR OGL-UK-3.0 OR CC-BY-SA-4.0
