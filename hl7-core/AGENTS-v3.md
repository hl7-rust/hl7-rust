# AGENTS.md

## Specification Driven Development

**The `spec/` directory is the source of truth.** 
- Before doing anything read all files inside the `spec/` directory using your file-reading tools.
- Treat all files inside `spec/` as strict requirements. Where any file disagrees with the spec, the spec wins: fix the file, or change the spec on purpose and bring the other files into line in the same commit. 
- Do not improvise structure, style, or citation practice.

## What this is

The Reference Information Model (RIM) backbone classes, the six data
types RIM attributes are built from (`II`, `CD`, `IVL`, `PQ`, `ED`,
`NullFlavor`), and the three-level message envelope for HL7® v3 — **a
foundation, not a complete implementation**. Read `spec/v3/index.md` §1
before assuming anything is missing is a bug; it almost certainly is
documented scope.

Its siblings are fewer than `hl7-core`'s: `hl7-3-soap` (transport — HL7 v3
over SOAP/HTTP, reading through the same XML layer without depending on
this crate) and `serde-hl7-v3` (Serde for this crate's own types, reached
as `serde_hl7::v3` through the `serde-hl7` umbrella). There is no
`hl7-3-mllp`, nothing like `hl7-2-from-er7-into-json`, and no
encoding-layer crate underneath — HL7 v3 is XML natively, so
`hl7-2-xml-lite-helper` (a sibling crate, not something this one wraps in
its own module) fills the role `er7` plays for `hl7-core`. See
`spec/v3/index.md` §0.

It also has a struct mode: `src/v3/typed.rs`'s `FromElement`/`FromElementValue`
traits, and the `#[derive(FromElement)]` macro in the sibling crate
`hl7-3-derive`, behind this crate's optional `derive` feature — mirroring
`hl7-core`'s own struct mode and `hl7-2-derive`. See spec/v3/index.md §8.

See `README-v3.md` for the user-facing pitch and `spec/v3/index.md` for the
exact, normative rules — **`spec/v3/index.md` is the single source of truth
for behavior.**

## Layout

```
src/v3/mod.rs           Crate docs, the Error type, the xml re-export.
src/v3/vocabulary.rs     II, CD, IVL, PQ, ED, NullFlavor: the data types RIM
                     attributes are built from — spec/v3/index.md §3.
src/v3/rim.rs            The six backbone classes and their from_element
                     readers — spec/v3/index.md §4.
src/v3/message.rs        Message, ControlAct, and parse() — the three-level
                     envelope — spec/v3/index.md §5.
src/v3/typed.rs           Struct mode: FromElement/FromElementValue, behind
                     the optional derive feature — spec/v3/index.md §8.
spec/v3/index.md          Normative specification (source of truth).
```

Each module has unit tests in a trailing `#[cfg(test)] mod tests` block —
this crate has no `tests/main.rs` yet; add one if a test needs more
than one module's types together (nothing has, so far).

## Working conventions

- **Rust edition 2024.** One runtime dependency by default:
  `hl7-2-xml-lite-helper`. Don't add another without discussion — the
  whole reason this crate reads through the shared helper instead of
  writing its own XML parser is to keep this crate's audit surface as
  small as `hl7-2-soap`'s or `hl7-2-from-xml-into-er7`'s. The derive macro
  lives in the sibling crate `hl7-3-derive`, behind this crate's optional
  `derive` feature, so the default build is unaffected.
- **Every `rim`/`vocabulary` `from_element` reader is infallible and total.
  (The struct-mode `FromElement`/`FromElementValue` traits are the exception:
  they return `Result`, because a present but malformed number or boolean is
  `Error::InvalidValue`, never a default.)** A missing
  optional attribute or child reads as `None` or an empty `Vec`, never a
  panic and never an error — matching `hl7-core` generic mode's "degrade,
  don't reject" philosophy. Only [`message::parse`] returns a `Result`,
  and its only error is malformed XML (`Error::Xml`); see spec/v3/index.md §5.2.
- **A required RIM attribute** (`classCode`, `moodCode`, `typeCode`)
  **absent from an element reads as an empty string**, not an error or a
  panic — this crate reads what a message says, including a nonconforming
  one, rather than refusing it. Don't change this to a `Result` without
  discussion; it changes every reader's signature.
- **No vocabulary domain validation, on purpose.** A `CD.code` is read
  verbatim; this crate does not bundle or check against `ActClass`,
  `ActMood`, or any other domain's allowed values. See spec/v3/index.md §6
  for why, and don't add partial validation for one domain without a plan
  for the rest — a coded field that's checked sometimes and not others is
  worse than one that's never checked.
- Every public item needs a doc comment; `src/v3/mod.rs` carries
  `#![warn(missing_docs, clippy::pedantic)]` to enforce it.
- Before finishing a change, run:
  ```sh
  cargo test -p hl7-core
  cargo clippy -p hl7-core --all-targets -- -D warnings
  cargo fmt --check -p hl7-core
  ```

## Making a spec-affecting change

1. **Update `spec/v3/index.md` first** so it states the new behavior
   precisely, including the §7 traceability table entry.
2. Implement it, matching the module boundaries above.
3. Add or update the tests that pin it.
4. Update `README-v3.md` only if the user-facing summary or examples change.
5. Run the checks above.

## Non-goals (don't "fix" these without discussion)

- **Modeling HL7 v3's full data type hierarchy** (generic `IVL<T>`, `RTO`,
  `BL`/`BN`, `SC`, and the rest). `IVL`/`PQ`/`ED`/`NullFlavor` (§3) cover
  what shows up often enough in real messages to be worth a type; adding
  another means a real caller needs it, not that the table looks
  incomplete.
- **Parsing `IVL`/`PQ` values, units, or bounds** (`effective_time` and
  friends) into a structured time, interval arithmetic, or a checked
  numeric type. Read as written until a caller's need shapes what "parsed"
  should mean here.
- **Vocabulary domain validation** — see spec/v3/index.md §6.
- **A Clinical Document Architecture document model.** The document
  architecture reuses the RIM but has its own section/entry/narrative
  structure; that's a different crate's job if it happens.
- **A CLI**, unlike `hl7-core`. Nothing about this crate's current scope
  needs one.
- **A `serde` feature or dependency.** Serde for `Message`, `ControlAct`,
  the RIM classes, and the data types already exists in the opt-in sibling
  crate `serde-hl7-v3`, which depends on this one; the absence here is
  deliberate, not a gap.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
