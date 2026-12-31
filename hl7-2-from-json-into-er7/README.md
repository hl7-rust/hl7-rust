# HL7® v2 from JSON into ER7

[![crates.io](https://img.shields.io/crates/v/hl7-2-from-json-into-er7.svg)](https://crates.io/crates/hl7-2-from-json-into-er7)
[![docs.rs](https://img.shields.io/docsrs/hl7-2-from-json-into-er7)](https://docs.rs/hl7-2-from-json-into-er7)
[![CI](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml)
[![license](https://img.shields.io/crates/l/hl7-2-from-json-into-er7.svg)](https://github.com/hl7-rust/hl7-rust/blob/main/LICENSE.md)

> HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
>
> This project uses the HL7® name in its package names, its organization
> name, and its domain, which is beyond fair use; we are requesting
> permission from HL7® for that.

Convert Health Level Seven (HL7) version 2.5 messages from the typed JSON
representation the sibling
[`hl7-2-from-er7-into-json`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-json)
crate produces back to the traditional pipe-delimited Encoding Rules
version 7 (ER7) encoding, as a Rust library and command-line tool.

This is one of four sibling crates in the `hl7-rust` family — see
[Related crates](#related-crates) below.

This is the inverse of that crate, and depends only on the same
[`er7`](https://crates.io/crates/er7) encoding layer it does — no HL7 v2.5
data-type dictionary is needed to reverse the conversion, because the
forward crate's key names always carry the field/component/subcomponent
*position* as the number after the key's last `.`, whether or not the name
in front of it is a recognized data type. See
[`spec/index.md`](spec/index.md) for exactly how that works and its
limits — it is the normative specification this crate implements.

A JSON fragment such as:

```json
{
  "PID.1": "1",
  "PID.3": { "CX.1": "241900" },
  "PID.5": { "XPN.1": { "FN.1": "TEST" }, "XPN.2": "FOUAZ" }
}
```

converts back to:

```
PID|1||241900||TEST^FOUAZ
```

## Usage

### Command line

The command is `hl7 convert json-to-er7`, from the
[`hl7-cli`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-cli) crate
(`cargo install hl7-cli`); this crate is a library and has no binary.

```sh
# From a file to stdout
hl7 convert json-to-er7 samples/orm_o01.json

# From stdin, to a file
cat samples/oru_r01.json | hl7 convert json-to-er7 -o out.hl7

# Choose the segment terminator
hl7 convert json-to-er7 --terminator crlf samples/orm_o01.json
```

Message-structure group keys (`"ORM_O01.PATIENT"`,
`"ORU_R01.ORDER_OBSERVATION"`, …) are flattened automatically, and a
repeating field/segment/group's JSON array un-arrays back into its
repetitions or repeated segments — grouped and `--flat`, single-occurrence
and repeated, all reconstruct the same message.

### Library

```rust
let json = r#"{
  "ORM_O01": {
    "MSH": { "MSH.1": "|", "MSH.2": "^~\\&", "MSH.9": {"MSG.1": "ORM", "MSG.2": "O01"} },
    "ORM_O01.PATIENT": {
      "PID": { "PID.5": { "XPN.1": {"FN.1": "TEST"}, "XPN.2": "FOUAZ" } }
    }
  }
}"#;
let er7 = hl7_2_from_json_into_er7::convert(json)?;
```

See also `convert_with_options` for the segment terminator
(`er7::RenderOptions`, re-exported as `hl7_2_from_json_into_er7::er7::RenderOptions`),
and `parse` when the caller wants the full `er7::Message` — to query or
edit it — rather than just its ER7 text:

```rust
use hl7_2_from_json_into_er7::parse;

let message = parse(json)?;
assert_eq!(message.query("PID-5.1")?.as_deref(), Some("TEST"));
```

`convert`, `convert_with_options` and `parse` return
`Result<_, hl7_2_from_json_into_er7::Hl7Error>`. They reject invalid JSON,
unusable message structure or delimiters, misplaced values and excessive
padding. See [the error table](spec/index.md#6-errors).

## What it does

- **A dependency-free JSON reader** (`src/json.rs`) accepts literal Unicode
  and escaped surrogate pairs. An unpaired surrogate reports a conversion
  error. Numeric values keep their exact spelling, and booleans convert
  to text even though the forward crate emits neither.
- **Position-based reconstruction, no data-type dictionary** (`src/reconstruct.rs`):
  every field, component, and subcomponent key's *position* comes from the
  number after its key's last `.`, so this crate reconstructs a message
  correctly whether the forward crate rendered typed keys (`"XPN.1"`) or
  fell back to generic ones (`"PID.5.1"`).
- **Group flattening and array un-nesting**: message-structure group keys
  are recognized by their dotted name and flattened back into a plain
  segment sequence, and a JSON array (repeating field, segment, or group)
  un-arrays back into repeated occurrences — no message-structure grammar
  is needed in this direction.
- **Delimiter recovery**: the header's `.1`/`.2` fields are reassembled into
  a synthetic header line and handed to `er7::Separators::from_header`,
  reusing `er7`'s own delimiter parsing.
- **Faithful re-escaping**: decoded leaf text is retokenized against `er7`'s
  own escape-sequence vocabulary, so delimiter characters are re-escaped
  while formatting sequences the forward crate never decoded (`\.br\`,
  `\H\`, …) are written back exactly as they were.
- **HL7 null**: JSON `null` reconstructs as the explicit null `""` at that
  position. If `"` is a delimiter, the output value is empty because
  ER7 cannot encode an explicit null with those delimiters.
- **Malformed nesting** causes an error before reconstruction can discard
  values: a list or object where one value belongs, or a segment or group that
  is not an object (`"PID": "SMITH"`). Text callers get a byte offset. Callers passing a parsed tree to
  `reconstruct::reconstruct` get `Hl7Error::MisplacedValue`.

### Upgrading from 0.9

Exhaustive matches on `Hl7Error` need a new arm for `Hl7Error::MisplacedValue`.
This also applies through `hl7::convert::json_to_er7` in `hl7` 0.11.
Report the input as invalid and skip writing the message. Use `parse` on
the original text when you need the byte offset.

## Limitations

See [`spec/index.md`](spec/index.md) §5 for the full list; the two worth
knowing up front:

- Blank repetitions omitted by the forward converter cannot be recovered.
  It retains them when the same field contains an explicit null.
  A lone nested null keeps its level through a trailing separator, as in
  `""^` for a null first component.
- One JSON document converts to one ER7 message; there is no batch-file
  convention on the JSON side to split.

## Documentation

- [`spec/index.md`](spec/index.md) — the normative specification (source of
  truth for behavior).
- `cargo doc --no-deps --open` — rustdoc for the library API.
- [`AGENTS.md`](AGENTS.md) — conventions and required checks for anyone
  (human or agent) changing this code; `CLAUDE.md` points here too.
- [`samples/`](samples/) — example JSON input files, including the exact
  documents the sibling crate's own golden tests produce.

## Development

```sh
cargo test                                # unit + integration tests, incl. round trips through real samples
cargo clippy --all-targets -- -D warnings # lint-clean
cargo fmt --check                         # formatting
cargo rustdoc --lib -- -W missing-docs    # every public item is documented
cargo run -p hl7-cli --bin hl7 -- convert json-to-er7 samples/orm_o01.json
```

## Related crates

Four small crates, all built on the same [`er7`](https://crates.io/crates/er7)
encoding layer, cover ER7's two directions against both target formats:

| Crate | Direction |
|---|---|
| [`hl7-2-from-er7-into-xml`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-xml) | ER7 → v2.xml XML |
| [`hl7-2-from-xml-into-er7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-xml-into-er7) | v2.xml XML → ER7 |
| [`hl7-2-from-er7-into-json`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-json) | ER7 → typed JSON |
| **`hl7-2-from-json-into-er7`** (this crate) | typed JSON → ER7 |

## References

- [`er7`](https://crates.io/crates/er7) — the ER7 encoding layer this crate
  writes onto
- [`hl7-2-from-er7-into-json`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-json)
  — the forward crate this one inverts
- [`hl7-2-from-er7-into-xml`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-xml)
  and [`hl7-2-from-xml-into-er7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-xml-into-er7)
  — the XML pair, doing the same job for v2.xml
- [RFC 8259 — The JavaScript Object Notation (JSON) Data Interchange Format](https://www.rfc-editor.org/rfc/rfc8259)
