# AGENTS.md

## Specification Driven Development

**The `spec/` directory is the source of truth.** 
- Before doing anything read all files inside the `spec/` directory using your file-reading tools.
- Treat all files inside `spec/` as strict requirements. Where any file disagrees with the spec, the spec wins: fix the file, or change the spec on purpose and bring the other files into line in the same commit. 
- Do not improvise structure, style, or citation practice.

## What this is

The `#[derive(FromElement)]` macro for the
[`hl7-core`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-core) crate,
which re-exports it behind its optional `derive` feature. Nobody depends
on this crate directly. Sibling of `hl7-2-derive`, adapted to `hl7-core`'s
element-and-attribute shape instead of `hl7-core`'s path strings.

It exists as a separate crate for the same reason `hl7-2-derive` does:
`hl7-core` advertises one small runtime dependency per half, and a proc-macro
crate cannot be conditionally compiled inside it. `syn` and `quote` are compiled
only for callers who ask for the macro. **Do not add dependencies here,
and do not move anything into `hl7-core` that would make its default build
pull them in.**

The behavior this macro generates against is specified in `hl7-core`'s
`spec/index.md` §8 (struct mode), together with `src/typed.rs`'s module
documentation there — the way `hl7-2-derive` generates against `hl7-core`'s
spec §6. There is no `spec/index.md` in this crate; those two are the
source of truth for what the attributes mean and how field types convert.

## Layout

```
src/lib.rs        The derive: attribute parsing (Mapping) and the one
                  code generator (from_element).
tests/main.rs   Tests, which compile real structs against the real
                  hl7-core crate — the only way to test a proc macro.
```

`hl7-core` is a dev-dependency by path, which makes this a dev-dependency
cycle (`hl7-core` depends on this crate for the `derive` feature). Cargo
allows that; don't try to "fix" it by vendoring types. Like
`hl7-2-derive`'s equivalent dev-dependency, this one needs no `features =
[...]` — `hl7-core`'s `FromElement`/`FromElementValue` traits are not gated
behind the `derive` feature, only the macro re-export is (see
`hl7-core/src/v3/mod.rs`).

## Working conventions

- **Rust edition 2024.** Dependencies: `proc-macro2`, `quote`, `syn` — and
  nothing else.
- Generated code names everything absolutely (`::hl7_core::v3::typed::FromElement`,
  `::core::default::Default`) so it compiles in a module that has imported
  none of it, or has shadowed the names.
- **Generated code returns `Result<Self, hl7_core::v3::Error>`.** An absent
  attribute or child reads as a default; a present but malformed value is
  `Error::InvalidValue` (the spec's RCA-IN-3 / RCA-IN-2 split). Never swallow
  that error in generated code.
- The generated code names `hl7-core` through the path `crate_path` returns —
  `::hl7_core::v3` by default, or whatever the struct's `#[element(crate = ...)]`
  says. Never hard-code `::hl7_core::v3` in a `quote!` again: a caller who renamed
  the dependency has no such path, and generated code is not something they
  can edit. The same rule holds in `hl7-2-derive`.
- A malformed attribute must produce a `syn::Error` pointing at the
  offending tokens, not a panic and not a confusing type error a hundred
  lines later. Test the message.
- Every public item needs a doc comment.
- Before finishing a change, run — in this crate and in `hl7-core`, from the
  workspace root, because the macro and the traits move together:
  ```sh
  cargo test -p hl7-3-derive -p hl7-core --all-features
  cargo clippy -p hl7-3-derive -p hl7-core --all-targets --all-features -- -D warnings
  cargo fmt --check
  ```

## Non-goals (don't "fix" these without discussion)

- **`#[derive(ToElement)]` / any write direction.** `hl7-core` has no
  XML-serialization capability yet; a write-direction macro would have
  nothing real to generate. Add it only after `hl7-core` itself can render
  XML back out.
- **`Vec<T>` field support** (a repeating child, the way `hl7-2-derive`
  supports `Vec<T>` for a repeating v2 field). `hl7-core`'s `FromElementValue`
  doesn't have the equivalent of `hl7-core`'s `Message::repetitions` to build
  it on yet — add both together, not this crate alone.
- Attributes that encode RIM vocabulary knowledge (`ActClass`, `ActMood`,
  and the rest). The macro maps a field to an attribute or child; what a
  code *means* is out of scope for `hl7-core` itself right now (see its
  `spec/index.md` §6), so it is doubly out of scope here.
- `serde` compatibility or reusing `#[serde(...)]` attributes. Serde for
  `hl7-core`'s own types is the separate opt-in `serde-hl7-v3` crate
  (`serde_hl7::v3` through the `serde-hl7` umbrella), hand-written
  against Serde's traits with no derive at all; it is not this macro's
  job and not a gap here.
- Deriving for enums or tuple structs: neither has a single element shape
  or the field names the mapping is built on.
- Runtime behavior of any kind. This crate emits code; it does not parse
  XML, and it must not gain a dependency on anything that does.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
