# HL7® v2 from ER7 into JSON

[![crates.io](https://img.shields.io/crates/v/hl7-2-from-er7-into-json.svg)](https://crates.io/crates/hl7-2-from-er7-into-json)
[![docs.rs](https://img.shields.io/docsrs/hl7-2-from-er7-into-json)](https://docs.rs/hl7-2-from-er7-into-json)
[![CI](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml)
[![license](https://img.shields.io/crates/l/hl7-2-from-er7-into-json.svg)](https://github.com/hl7-rust/hl7-rust/blob/main/LICENSE.md)

> HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
>
> This project uses the HL7® name in its package names, its organization
> name, and its domain, which is beyond fair use; we are requesting
> permission from HL7® for that.

Convert Health Level Seven (HL7) version 2.5 messages from the traditional
pipe-delimited Encoding Rules version 7 (ER7) encoding to a typed **JSON**
representation, as a Rust library and command-line tool.

The ER7 encoding itself comes from the
[`er7`](https://crates.io/crates/er7) crate, and the HL7 v2.5 data-type
tables and message-structure grammars come from
[`hl7-core`](https://crates.io/crates/hl7-core) (`hl7_core::v2::Dictionary`). This crate
is the JSON mapping layer above them: typed JSON key naming, message-structure
grouping, and the JSON renderer.

This is one of four sibling crates in the `hl7-rust` family — see
[Related crates](#related-crates) below. Its XML counterpart is
[`hl7-2-from-er7-into-xml`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-xml):
same ER7 parser (both read it through `er7`), same HL7 v2.5 data-type
tables, same message-structure grammars — rendered as JSON instead of the
official v2.xml XML. There is no official "v2.json" standard to target, so
this crate defines its own JSON mapping, designed to preserve everything
v2.xml preserves while using idiomatic JSON (real arrays, real `null`)
instead of XML's constructs. Its inverse is
[`hl7-2-from-json-into-er7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-json-into-er7),
which reads this crate's own JSON output back into ER7. This JSON is a
*format* — keyed by HL7 names, meant to be read and written by other
systems — and is not the shape
[`serde-hl7-v2`](https://github.com/hl7-rust/hl7-rust/tree/main/serde-hl7-v2)
gives `hl7-core`'s `Node` through Serde (a generic
`name`/`path`/`kind`/`text`/`null`/`children` object): the two share their
node names but are not interchangeable.

This README is a tour. [`spec/index.md`](spec/index.md) is the normative,
section-by-section specification of every conversion rule — the single
source of truth this crate implements against.

An ER7 fragment such as:

```
PID|1||241900||TEST^FOUAZ
```

converts to:

```json
{
  "PID": {
    "PID.1": "1",
    "PID.3": {
      "CX.1": "241900"
    },
    "PID.5": {
      "XPN.1": {
        "FN.1": "TEST"
      },
      "XPN.2": "FOUAZ"
    }
  }
}
```

## Usage

### Command line

The command is `hl7 convert er7-to-json`, from the
[`hl7-cli`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-cli) crate
(`cargo install hl7-cli`); this crate is a library and has no binary.

```sh
# From a file to stdout
hl7 convert er7-to-json samples/orm_o01.hl7

# From stdin, to a file
cat samples/oru_r01.hl7 | hl7 convert er7-to-json -o out.json

# Disable message-structure grouping
hl7 convert er7-to-json --flat samples/orm_o01.hl7

# Compact (single-line) JSON instead of pretty-printed
hl7 convert er7-to-json --compact samples/orm_o01.hl7

# Convert against a custom JSON schema dictionary instead of bundled v2.5
hl7 convert er7-to-json --dictionary my-dialect.json samples/orm_o01.hl7
```

Input may hold one message, several messages, or an HL7 batch file (FHS/BHS
envelopes are dropped); each message becomes one independent JSON document.

### Library

```rust
let er7 = "MSH|^~\\&|hphis||EPIC||20131011093851||ORM^O01|14AAACVDD|P|2.5\r\
           PID|1||241900||MEDIANO^FOUAZ\r\
           ORC|NW|ORD1";
let json = hl7_2_from_er7_into_json::convert(er7)?;
```

See also `convert_with_options`, `convert_with_dictionary` (for a custom
`hl7_core::v2::Dictionary`), `convert_preserving_order_with_dictionary`, and
`split_messages` for batch input:

```rust
use hl7_2_from_er7_into_json::{convert, split_messages};

let batch = "MSH|^~\\&|A||||1||ACK|1|P|2.5\rMSA|AA|1\r\
             MSH|^~\\&|B||||2||ACK|2|P|2.5\rMSA|AA|2";
for message in split_messages(batch) {
    match convert(&message) {
        Ok(json) => println!("{json}"),
        Err(e) => eprintln!("skipping malformed message: {e}"),
    }
}
```

The conversion functions return `Result<String, hl7_2_from_er7_into_json::Hl7Error>`.
An unusable MSH header fails conversion. Unknown fields get generic keys,
and an unmatched structure gets a flat layout. Functions that use the
bundled v2.5 dictionary can also return `Hl7Error::Dictionary` if it fails
to load. With `convert_with_dictionary`, the caller supplies an already
loaded dictionary.

## What it does

- **ER7 parsing** at every level: segments, fields, repetitions (`~`),
  components (`^`), and subcomponents (`&`).
- **Dynamic delimiters**: the separator set is read from MSH-1/MSH-2 rather
  than hardcoded.
- **Escape sequences**: `\F\ \S\ \T\ \R\ \E\` decode to the delimiter
  characters and `\Xhh..\` decodes hex bytes. Unlike XML, decoded text
  needs no further escaping for `&`, `<`, `>` in JSON.
- **Typed key names**: `hl7_core::v2::Dictionary` (bundled HL7 v2.5 tables by default,
  or a custom dictionary via `--dictionary` / `convert_with_dictionary`) maps each
  field of the 37 known v2.5 segments (MSH, SFT, EVN, PID, PD1, NK1, PV1, PV2,
  ROL, DG1, PR1, ORC, OBR, OBX, NTE, AL1, IN1, MRG, MSA, ERR, DSC, BLG, CTI,
  SPM, ACC, CTD, DB1, DRG, FT1, GT1, IN2, IN3, PDA, TQ1, TQ2, UB1, UB2) to its
  data type, and each composite type (CX, XPN, XCN, XAD, CE, CWE, EI, HD, TS,
  ...) to its component types — producing `"PID.5": {"XPN.1": {"FN.1":
  "TEST"}}` style nesting. Anything outside these tables (Z-segments,
  uncommon types) still converts, using positional generic keys instead
  (`spec/index.md` §4.2).
- **Repetition and repeating groups become JSON arrays**: a repeating
  field, repeating segment, or repeating group collapses same-named
  siblings into one array under one key — real JSON structure, not XML's
  repeated-sibling-tag trick (`spec/index.md` §4.3).
- **OBX-5 variable typing**: the value type declared in OBX-2 (CE, CX, SN,
  ...) names the OBX-5 keys.
- **HL7 null**: the explicit null `""` becomes JSON `null`; a field with no
  value at all is simply omitted. Blank repetitions beside a null stay
  in the array as empty strings. When `"` is a delimiter, a pair of
  quotes in a leaf is text.
- **All scalars are JSON strings**, never numbers or booleans — HL7 numeric
  text (leading zeros, explicit signs, trailing precision) is never
  silently coerced.
- **Message-structure groups**: for known structures the segments are
  nested into their official groups, e.g. `"ORM_O01.PATIENT"` or
  `"ORU_R01.ORDER_OBSERVATION"`. Grammars are included for ACK, ADT_A01
  (also used by ADT^A04/A08/A13), ORM_O01, and ORU_R01. The root key comes
  from MSH-9.3 when present, otherwise from MSH-9.1/9.2.

## Fallback behavior

Fidelity degrades gracefully instead of failing:

- A message whose segment sequence does not fit its declared structure
  (e.g. it contains Z-segments, or uses a structure without a built-in
  grammar) renders with all segments **flat** under the root key.
- Fields of unknown segments — and segment fields beyond the built-in
  tables — use positional generic keys: `"ZDS.1"`, `"ZDS.1.1"`, and so on.

## Limitations

- Not a validator: no schema validation, cardinality, or table checking is
  performed; the input is assumed to be sensible HL7 v2.5.
- Only the four message structures listed above are grouped; everything
  else renders flat (still valid JSON, and lossless for values).
- A segment name that repeats *non-adjacently* is grouped at its first
  occurrence, so segments that sat between the two occurrences lose their
  place in the sequence — a JSON object cannot carry the same key twice.
  This also applies to grouped messages. For example, ADT_A01 patient and
  visit roles can fall on opposite sides of PV1 and share one root-level
  `ROL` key. Use `--require-order` to reject a conversion that would move
  a segment (`spec/index.md` §3.1).
- ORM_O01 order detail supports the common OBR choice; RQD/RQ1/RXO/ODS/ODT
  detail segments cause a flat rendering.
- Formatting escape sequences are preserved as literal text rather than
  mapped to a dedicated JSON structure.
- A key that can repeat is a bare value when it occurs once, and an array
  only when it occurs more than once — consumers that need a uniform shape
  must normalize that themselves (`spec/index.md` §4.3, §6).

## Documentation

- [`spec/index.md`](spec/index.md) — the normative specification (source of
  truth for behavior).
- `cargo doc --no-deps --open` — rustdoc for the library API, including a
  runnable example in the crate-level docs (`src/lib.rs`).
- [`AGENTS.md`](AGENTS.md) — conventions and required checks for anyone
  (human or agent) changing this code; `CLAUDE.md` points here too.
- [`samples/`](samples/) — example ER7 input files (`orm_o01.hl7`,
  `oru_r01.hl7`) used by the commands above and by manual testing.

## Development

```sh
cargo test                                # unit + integration tests, incl. a golden ORM_O01 document
cargo clippy --all-targets -- -D warnings # lint-clean
cargo fmt --check                         # formatting
cargo rustdoc --lib -- -W missing-docs    # every public item is documented
cargo run -p hl7-cli --bin hl7 -- convert er7-to-json samples/orm_o01.hl7
```

## Related crates

Four small crates, built on the same [`er7`](https://crates.io/crates/er7)
encoding layer (with both forward crates sharing `hl7_core::v2::Dictionary` for
types and grammars), cover ER7's two directions against both target formats:

| Crate | Direction |
|---|---|
| [`hl7-2-from-er7-into-xml`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-xml) | ER7 → v2.xml XML |
| [`hl7-2-from-xml-into-er7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-xml-into-er7) | v2.xml XML → ER7 |
| **`hl7-2-from-er7-into-json`** (this crate) | ER7 → typed JSON |
| [`hl7-2-from-json-into-er7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-json-into-er7) | typed JSON → ER7 |

## Round trip with the reverse crate

Because [`hl7-2-from-json-into-er7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-json-into-er7)
reads back exactly what this crate writes, the two compose into a round
trip you can run from the shell — lossless for values, with the two
sequence caveats above — and both crates live in this workspace, so no
`cd` is needed:

```sh
cargo run -p hl7-cli --bin hl7 -- convert er7-to-json samples/orm_o01.hl7 \
  | cargo run -p hl7-cli --bin hl7 -- convert json-to-er7
```

The output is the original ER7 message, canonicalized (see
[`spec/index.md`](spec/index.md) §2.1) — a good smoke test after changing
either crate's naming rules, since a drift in one breaks the other's
assumptions (`AGENTS.md` explains why).

## References

- [HL7 v2.xml encoding](https://www.hl7.eu/refactored/encoding02xml.html) —
  the XML encoding this crate's JSON mapping is modeled on.
- [RFC 8259 — The JSON Data Interchange Format](https://www.rfc-editor.org/rfc/rfc8259)
- [XML schemas for HL7 v2.5 and earlier (Australian Digital Health Agency)](https://implementer.digitalhealth.gov.au/standards/v2-xml-xml-schemas-for-hl7-version-2-5-and-earlier)
- [`hl7-2-from-er7-into-xml`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-xml) — this crate's XML sibling.
- [`hl7-2-from-json-into-er7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-json-into-er7) — reads this crate's JSON output back into ER7.
