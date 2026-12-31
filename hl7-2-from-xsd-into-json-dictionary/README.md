# hl7-2-from-xsd-into-json-dictionary

[![crates.io](https://img.shields.io/crates/v/hl7-2-from-xsd-into-json-dictionary.svg)](https://crates.io/crates/hl7-2-from-xsd-into-json-dictionary)
[![docs.rs](https://img.shields.io/docsrs/hl7-2-from-xsd-into-json-dictionary)](https://docs.rs/hl7-2-from-xsd-into-json-dictionary)
[![CI](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml)
[![license](https://img.shields.io/crates/l/hl7-2-from-xsd-into-json-dictionary.svg)](https://github.com/hl7-rust/hl7-rust/blob/main/LICENSE.md)

> HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
>
> This project uses the HL7® name in its package names, its organization
> name, and its domain, which is beyond fair use; we are requesting
> permission from HL7® for that.

Read a directory of HL7 version 2 XML Schema Definition (XSD) files — the
v2.xml encoding, as HL7 published it or as a vendor customised it — and write
the JSON dictionary the
[`hl7-core`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-core)
crates read.

HL7 publishes v2.xml as schemas. `hl7-core` reads a dictionary, because one
dictionary format can serve every release and every local dialect from a
single build. This crate is the bridge: it turns the schemas a site already
has into the dictionary the crates already read.

## Why you would want one

The dictionary it writes carries **cardinality** as well as data types —
each field's `minOccurs` and `maxOccurs` become `required` and `repeats`.
That is what lets `hl7-2-from-er7-into-xml` run in schema mode and emit a
document that validates against the very schemas the dictionary was built
from: required fields present even when empty, every declared component
written, and no field split into more elements than the schema allows.

## Install

```sh
cargo install hl7-cli
```

## Use

A schema directory holds three base files that every message shares, plus one
file per message structure:

```text
schemas/paris/
  2_5_1_types.xsd      composite data types and their components
  2_5_1_fields.xsd     every SEG.n element and the data type it carries
  2_5_1_segments.xsd   each segment's field list, with cardinality
  ADT_A05.xsd          one abstract message structure each
  ADT_A39.xsd
```

The `2_5_1` prefix is discovered from a structure file's `<xsd:include>`, so
the directory can be named for the sending system rather than for the HL7
release.

The published layout, with `datatypes.xsd`, `fields.xsd`, `segments.xsd`,
`messages.xsd`, and `batch.xsd`, is read too: the types file is the one the
fields schema includes, and the last two are not message structures.

If an extension chain loops or ends at an unresolved dotted name, the
dictionary leaves that type blank. Field positions and cardinality stay
intact. The workspace's `compare_fields --pilot` example reports those
fields as missing. The comparison requires one consistent v2.5 prefix
across the base files and includes. With a mixed directory it exits 2
before printing any results.

The converter checks both parts of a numbered reference. For example,
`hl7:MRG.6` identifies MRG-6. A reference to `ZED.6` inside the MRG
sequence is skipped. The same rule applies to composite components.

```sh
hl7 convert xsd-to-dictionary schemas/paris -o paris.json
```

Two things the schemas cannot tell you, so you pass them in:

```sh
hl7 convert xsd-to-dictionary schemas/paris \
    --name paris \
    --alias ADT_A28=ADT_A05 \
    --alias ADT_A31=ADT_A05 \
    -o paris.json
```

`--alias` says which trigger events arrive carried by another message's
structure. A directory holds `ADT_A05.xsd` but never says that an `ADT^A28`
is one, so that mapping has to come from you. `--inherits 2.5` layers the
document over a bundled release instead of standing alone.

Then read it:

```rust
let text = std::fs::read_to_string("paris.json")?;
let dictionary = hl7_core::v2::Dictionary::from_json(&text, "paris")?;
assert_eq!(dictionary.field_type("PID", 3), Some("CX"));
assert!(dictionary.field_cardinality("PID", 3).repeats);
# Ok::<(), Box<dyn std::error::Error>>(())
```

Or hand it straight to a converter:

```sh
hl7 convert er7-to-xml --dictionary paris.json --schema-shape message.hl7
```

## As a library

```rust
use hl7_2_from_xsd_into_json_dictionary::{Options, convert_directory};

let document = convert_directory("schemas/paris".as_ref(), &Options::default())?;
std::fs::write("paris.json", document.to_json())?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Dependencies

One:
[`hl7-2-xml-lite-helper`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-xml-lite-helper),
the small, dependency-free XML reader shared with `hl7-2-soap`,
`hl7-2-from-xml-into-er7`, `hl7-core`, and `hl7-3-soap`, re-exported here as
`xml` so a caller can name
`xml::Element` without adding its own dependency on it. Reading XSD needs
an XML reader; writing a dictionary needs a JSON writer, which is small and
specific enough to the one shape involved to live here rather than pull in
a general-purpose one. `hl7-core` itself is a dev-dependency only, used to
check that a generated dictionary loads (see `spec/index.md` §7) — it is
not needed to build this crate.

## Specification

`spec/index.md` is the source of truth for what this crate does. If it and
the README disagree, the spec wins.

## License

Licensed under any of MIT, Apache-2.0, BSD-3-Clause, GPL-2.0-only, GPL-3.0-only, OGL-UK-3.0, or
CC-BY-SA-4.0, at your option.
