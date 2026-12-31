# hl7-core: HL7® v2 and v3

[![crates.io](https://img.shields.io/crates/v/hl7-core.svg)](https://crates.io/crates/hl7-core)
[![docs.rs](https://img.shields.io/docsrs/hl7-core)](https://docs.rs/hl7-core)
[![CI](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml)
[![license](https://img.shields.io/crates/l/hl7-core.svg)](https://github.com/hl7-rust/hl7-rust/blob/main/LICENSE.md)

> HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
>
> This project uses the HL7® name in its package names, its organization
> name, and its domain, which is beyond fair use; we are requesting
> permission from HL7® for that.

The logic behind the [`hl7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7) crate. It holds two
independent halves, each a feature, both on by default:

- `hl7_core::v2` — parse, navigate, validate, modify, and write Health Level
  Seven (HL7) version 2 messages. The rest of this README is its tour.
- `hl7_core::v3` — the HL7 v3 foundation: see [README-v3.md](README-v3.md).

It replaces the `hl7-2` and `hl7-3` crates.

HL7 v2 is the format most healthcare data still moves in, and the hard part
is not the syntax. That is pipes and carets, and the
[`er7`](https://crates.io/crates/er7) crate this one is built on already
handles it. The hard part is knowing what the pipes and carets *mean* in
the release the sender speaks. This crate owns that: the per-release
data-type tables, the message structures, and the three ways to apply them.

```
er7                      the ER7 encoding: delimiters, escapes, paths,
                         byte-for-byte rendering, batch splitting
  |
hl7-core                   this crate: the HL7 v2 dictionary — releases
                         2.1-2.9, data types, message structures; three
                         modes; mutation; validation
  |
  +-- hl7-2-mllp                  transport (MLLP over TCP)
  +-- hl7-2-from-er7-into-json    format conversions
  +-- hl7-2-from-er7-into-xml
  +-- hl7-2-from-json-into-er7
  +-- hl7-2-from-xml-into-er7
  +-- serde-hl7-v2                Serde for this crate's own types
```

Most users want the [`hl7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7) crate, which
re-exports these as `hl7::v2` and `hl7::v3`. The command-line tool, `hl7 v2`,
is in [`hl7-cli`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-cli); this crate has no binary.

This README is a tour. [`spec/v2/index.md`](spec/v2/index.md) is the normative,
section-by-section specification of every rule — the single source of truth
this crate implements against.

## Three modes

### Generic — for the vendor you have never seen

Parse anything into a navigable tree. Nothing is rejected, nothing is
dropped, and what the dictionary recognises gets a name from HL7's own
vocabulary.

```rust
let message = hl7_core::v2::parse(text)?;
let tree = message.tree();

assert_eq!(tree.name(), "ORU_R01");
assert_eq!(tree.find("XPN.1").unwrap().text(), "EVERYWOMAN");

// Every node knows the path that reads it back.
let second = tree.find_all("OBX").nth(1).unwrap();
assert_eq!(second.path(), "OBX[2]");
assert_eq!(message.get("OBX[2]-3.2")?.as_deref(), Some("HDL Cholesterol"));
```

Segments are grouped into the message structure when they fit it —
`ORU_R01.PATIENT_RESULT.ORDER_OBSERVATION.OBSERVATION` — and read flat when
they do not.

### Schema-based — for the vendor whose format is not frozen

Write the shape as JSON, load it at runtime, and adding a field is a
configuration change rather than a release.

```rust
let dictionary = hl7_core::v2::Dictionary::from_json(r#"{
  "inherits": "2.5",
  "segments": { "ZAC": ["SI", "XPN", "DT"] }
}"#, "acme")?;

let options = hl7_core::v2::Options::new().with_dictionary(std::sync::Arc::new(dictionary));

// A minimal message of our own, so this example stands on its own
// rather than depending on samples/vendor.hl7 (see the walkthrough below).
let text = "MSH|^~\\&|ACME|CLINIC|EHR|HOSP|20260814080000||ADT^A01^ADT_A01|VND0001|P|2.5\r\
ZAC|7|SMITH^JOHN|20260814\r";
let message = hl7_core::v2::parse_with_options(text, &options)?;

// The vendor's own segment now reads like any standard one.
assert_eq!(message.tree().find("XPN.2").unwrap().text(), "JOHN");
```

The same format describes the bundled releases, so a schema can inherit one
and state only its dialect. The loader reports misspelled settings by
path. For example, `segments.ZAC[0].repeat` should use `repeats`.
Vendor-defined segment and type names are still allowed.

### Struct-based — for the feed that does not change

```rust
use hl7_core::v2::{FromHl7, Raw};

#[derive(FromHl7)]
struct Admission {
    #[hl7("PID-3.1")]  patient_id: String,
    #[hl7("PID-7.1")]  birth_date: Option<String>,
    #[hl7("PID-3")]    all_identifiers: Vec<String>,
    #[hl7(raw)]        raw: Raw,
}

let admission: Admission = hl7_core::v2::parse(text)?.decode()?;
assert_eq!(admission.patient_id, "241900");

// The one vendor field no struct models — same object, no second parse.
assert_eq!(admission.raw.get("ZPD-1")?.as_deref(), Some("local"));
```

That last field is the point. Real feeds are stable until they are not, and
the usual choice at that moment is to re-parse the raw message or rewrite
the library. A `Raw` field keeps the whole parsed message beside the typed
data, so the fallback is a method call. Requires the `derive` feature:

```toml
hl7-core = { version = "0.3", features = ["derive"] }
```

## Walkthrough: from a message you have never seen to a typed struct

The three modes are not three libraries to choose between. They are three
stages of the same job, and a real integration walks through them in order.

**Stage 1 — look at it.** A vendor sends a message and nobody knows what is
in it. Start with the tool, not with code:

```sh
$ hl7 v2 --paths samples/vendor.hl7
ADT_A01
  MSH  [MSH[1]]
    ...
  ZAC  [ZAC[1]]
    ZAC.1 = 7           [ZAC[1]-1[1]]
    ZAC.2               [ZAC[1]-2[1]]
      ZAC.2.1 = SMITH   [ZAC[1]-2[1].1]
      ZAC.2.2 = JOHN    [ZAC[1]-2[1].2]
    ZAC.3 = 20260814    [ZAC[1]-3[1]]
```

Everything standard is already named — `PID.5` broke into `XPN.1`, `XPN.2`
— and the vendor's own `ZAC` is there positionally, nothing lost. The
bracketed paths are not decoration: each one is what reads that value back.

```sh
$ hl7 v2 --query 'ZAC-2.1' samples/vendor.hl7
SMITH
JONES
```

**Stage 2 — write down what you learned.** `ZAC.2` is clearly a name. Say
so, in JSON, without touching the code:

```json
{
  "inherits": "2.5",
  "segments": { "ZAC": ["SI", "XPN", "DT"] }
}
```

```sh
$ hl7 v2 --dictionary samples/acme.json --flat samples/vendor.hl7 | grep -A 2 'ZAC.2$'
    ZAC.2
      XPN.1 = SMITH
      XPN.2 = JOHN
```

`ZAC.2` now reads as an `XPN` like any standard name field — and when the
vendor adds `ZAC-4` next quarter it is one line in a file, not a release.

(Note the two vocabularies. `XPN.1` is a *node name*, which is what the tree
and the JSON and XML sibling crates call that component. `ZAC-2.1` is a
*path*, which is what `--query`, `get`, and `set` take. Names describe;
paths address.)

**Stage 3 — freeze what is stable.** Once the interface has held still long
enough to trust, move it into the type system and let the compiler carry it:

```rust
#[derive(FromHl7)]
struct AcmeAdmission {
    #[hl7("PID-3.1")]  patient_id: String,
    #[hl7("ZAC-2.1")]  clinician_family: String,
    #[hl7("ZAC-3")]    effective: Option<String>,
    #[hl7(raw)]        raw: Raw,
}
```

And keep the `raw` field, because stage 3 is never final — the day a message
arrives with something the struct does not model, you are back at stage 1 on
the same object, with no re-parse and no rewrite.

## Modify and build

A system that reads HL7 usually has to answer in it.

```rust
let mut message = hl7_core::v2::parse(text)?;
message.set("PID-5.2", "EVELYN")?;      // escapes delimiters in the value
message.append_segment("NTE")?;
message.set("NTE[2]-3", "Amended.")?;
let er7 = message.to_er7();             // valid ER7, ready to send
```

```rust
let ack = hl7_core::v2::builder::acknowledge(&message, "AA", "ACK00001", "20260814080100")?
    .build_valid()?;
assert_eq!(ack.get("MSA-2")?.as_deref(), Some("MSG00042"));
```

The acknowledgement uses the same dictionary and separators as the received
message and swaps the complete sending and receiving application and facility
fields. MSA-2 echoes the received MSH-10 as written; a message with no control
ID gets `Error::MissingField` instead of a reply that matches nothing. In schema
mode, `build_valid()` checks the reply against that dialect.

An unmodified message writes back byte for byte — that guarantee is `er7`'s,
and this crate does not weaken it. If `"` is a delimiter, two quotes in
an encoded leaf are data. In that case `set_null` returns `UnwritablePath`
and leaves the message unchanged.

Struct mode above is decode and encode of *your* structs. Serde for this
crate's own `Message`, `Node`, and `Diagnostic` is the opt-in
[`serde-hl7-v2`](https://github.com/hl7-rust/hl7-rust/tree/main/serde-hl7-v2)
crate (`serde_hl7::v2` through the `serde-hl7` umbrella), so `serde` never
enters this crate's dependency tree.

## Validate

`Builder::build_valid()` checks the final MSH-12 and uses the edited release
unless you forced a version. A custom dictionary stays in effect. A malformed
segment ID is an error even if the message structure is unknown.

Parsing stays lenient: unknown segments, unknown types, and structure
mismatches are never errors. Checking is a separate question with a
separate answer.

```rust
for diagnostic in message.validate() {
    println!("{diagnostic}");  // error: MSA[1]-4[1]: "many" is not a valid NM value
}
```

Diagnostics split by whose problem it is. **Errors** are the message
contradicting the dictionary it claims: a required segment missing, a
numeric field holding letters. **Warnings** are the dictionary not covering
the message: an unknown segment, a structure with no grammar yet. Strict
mode rejects the first and allows the second:

```rust
let options = hl7_core::v2::Options::new().strict();
match hl7_core::v2::parse_with_options(text, &options) {
    Err(hl7_core::v2::Error::Invalid(diagnostics)) => { /* every error-level finding */ }
    Ok(message) => { /* conformant */ }
    Err(other) => { /* not a message at all */ }
}
```

Strict mode allows extra local Z-segments when the rest of the message
fits. If a vendor structure names a Z-segment, its order and repetition
rules apply just as they do for standard segments.

## Versions

Releases 2.1 through 2.9, chosen from MSH-12 or forced with
`Options::with_version`. A release string this crate has no dictionary for
resolves to the nearest older one (`2.5.2` reads as `2.5.1`) rather than
failing. MSH-12 is always required: a message without a readable one fails
with `Error::MissingVersion` or `Error::BadVersion`, even when
`Options::with_version` is set, which only changes how a present MSH-12 is
read.

v2.5 is the complete base dictionary; every other release is a delta of it
covering the differences this crate models today — MSH-9 without a
message-structure component before v2.3.1, the one-field `ERR` before v2.5,
MSH-7 as a scalar timestamp from v2.6, and
`TS` withdrawn in favour of `DTM` from v2.7 — and inherits the rest. A
segment or field that a table lacks costs a typed name, not a value. A data
type that is wrong, rather than missing, can cost more: `validate()` reports an
error and strict mode rejects the message. Some v2.5 field types are still
unverified; a value that does not fit one of those is a warning. See
[`spec/v2/index.md` §3.4](spec/v2/index.md) for exactly what each release claims.

## Command line

```sh
# Look at a message you have never seen
hl7 v2 samples/oru_r01.hl7

# Pull out every result value
hl7 v2 --query OBX-5 samples/oru_r01.hl7

# Check it, with an exit status a shell can act on
hl7 v2 --check samples/adt_a01.hl7

# Read a vendor dialect
hl7 v2 --dictionary samples/acme.json samples/vendor.hl7

# Change something and write it back out
hl7 v2 --set 'PID-8=F' --er7 samples/orm_o01.hl7
```

These run through `hl7 v2`, from the
[`hl7-cli`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-cli) crate
(`cargo install hl7-cli`); this crate has no binary of its own.
`hl7 v2 --help` lists everything. Exit status is 0 on success; 1 on a parse
error, including a `--strict` validation failure, since strict mode turns a
validation problem into a parse error; and 2 on a usage error, or when
`--check` (without `--strict`) finds a problem while still parsing and
rendering successfully.

## Dependencies

Two by default, neither with dependencies of its own: [`er7-core`](https://crates.io/crates/er7-core)
for v2 and [`hl7-2-xml-lite-helper`](https://crates.io/crates/hl7-2-xml-lite-helper)
for v3. Turning off a feature drops its dependency. The
JSON reader that loads dictionaries is hand-written here for the same
reason the sibling crates hand-write their writers — in a domain where
dependency trees get audited, a small tree is worth a few hundred
lines. Enabling the `derive` feature adds `hl7-2-derive`, and with it
`syn` and `quote`, for callers who want the macros. There is no `serde`
feature: Serde support lives in the sibling `serde-hl7-v2` crate instead.

## Install

```sh
cargo add hl7-core                            # library
cargo add hl7-core --features derive          # library with the derive macros
cargo install hl7-cli                      # command-line tool, `hl7 v2`
```

Most users should instead depend on the [`hl7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7)
umbrella crate (`cargo add hl7`), which re-exports this crate as `hl7::v2`.

## See also

- [`spec/v2/index.md`](spec/v2/index.md) — the normative specification
- [`er7`](https://github.com/er7-rust/er7-rust) — the ER7 encoding layer
- [`hl7-2-derive`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-derive) — the derive macros
- [`serde-hl7-v2`](https://github.com/hl7-rust/hl7-rust/tree/main/serde-hl7-v2) — Serde
  support for this crate's `Message`, `Node`, and `Diagnostic`; reached as
  `serde_hl7::v2` through the
  [`serde-hl7`](https://github.com/hl7-rust/hl7-rust/tree/main/serde-hl7) umbrella
- [`hl7-2-mllp`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-mllp) — MLLP: sending and
  receiving these messages over TCP
- [`hl7-2-from-er7-into-json`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-json),
  [`-into-xml`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-xml),
  [`hl7-2-from-json-into-er7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-json-into-er7),
  [`hl7-2-from-xml-into-er7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-xml-into-er7)
  — format conversions

## License

MIT OR Apache-2.0 OR BSD-3-Clause OR GPL-2.0-only OR GPL-3.0-only OR OGL-UK-3.0 OR CC-BY-SA-4.0
