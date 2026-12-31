# Specification: HL7® v2 from XSD into JSON dictionary

This is the single source of truth for what this crate does and how. It
describes observable behavior, not implementation details; where a rule is
implemented, the module is named so the two stay in sync. `README.md`
summarizes this document for newcomers — if the two disagree, this document
wins and the README should be corrected to match.

Every rule below is exercised by a unit test (next to the code that
implements it, in that module's `#[cfg(test)]` block) or an integration test
(`tests/main.rs`, against `samples/example/`). A change to this
document that isn't backed by a test, or a code change that isn't reflected
here, is a bug.

## 0. Relationship to the rest of the family

```
hl7-2-from-xsd-into-json-dictionary     schemas -> dictionary (this crate)
              |
              v
hl7-core       reads the dictionary (its spec/index.md §3)
              |
              +-- hl7-2-from-er7-into-xml     converts against it
              +-- ...
```

This crate runs at authoring time and writes a file. Nothing reads its
output at runtime except through `hl7_core::v2::Dictionary::from_json`, so the
contract between the two is that format and nothing more: this crate does
not depend on `hl7-core` to build, and depends on it only to test that what
it writes loads (§7).

## 1. Scope

**In scope:** the HL7 v2.xml schema set — composite data types, segment
field lists with cardinality, and abstract message structures with their
segment groups.

**Out of scope:** validating a document against a schema, general XML Schema
(`xsd:restriction` facets, `xsd:any`, imports, redefines),
resolving `<xsd:include>` beyond what §2 reads out of it, and
anything about ER7. A construct not listed in §3 is skipped, never an error:
a schema that carries more than this crate models still converts, and what
it models is simply less.

## 2. Input

A **schema directory** holds:

| file | contributes |
|---|---|
| `<prefix>_types.xsd` | composite data types and their components |
| `<prefix>_fields.xsd` | every `SEG.n` element and the data type it carries |
| `<prefix>_segments.xsd` | each segment's field list, with cardinality |
| one file per structure | one abstract message structure each |

A file is a **structure schema** when its name ends in `.xsd` and it is none
of these:

- a base file, named `types.xsd`, `fields.xsd`, or `segments.xsd`, or ending
  in `_types.xsd`, `_fields.xsd`, or `_segments.xsd`;
- a types file found through the fields schema (below);
- without a `<ID>.CONTENT` complexType of its own, either the batch envelope,
  which declares `BATCH.CONTENT` (`batch.xsd`), or a file that only gathers
  structures: it declares no complexType and includes at least one other
  structure schema of the directory (`messages.xsd`).

Its structure ID is its filename without the extension (`ADT_A05.xsd` ->
`ADT_A05`), and it must declare a `<ID>.CONTENT` complexType or conversion
fails.

The published v2.xml schema sets keep their data types in `datatypes.xsd`.
So when the directory has no `<prefix>_types.xsd` (or `types.xsd`), the files
that the fields schema includes are read as the types files. Each is looked
for by file name in the schema directory; a path in `schemaLocation` is not
followed. When the fields schema includes nothing, the missing conventional
types file is the error.

`<prefix>` is read from the first structure schema that includes a
`<prefix>_segments.xsd` (`schema::included_prefix`), so the directory name
carries no meaning. A directory where no structure schema includes one is an
error: the base files cannot be found.

### 2.1 The XML this crate reads (`hl7-2-xml-lite-helper`, re-exported as `xml`)

Elements, attributes, and nesting are retained; character data, comments,
processing instructions, CDATA, and a `DOCTYPE` are skipped, because no
construct in §3 carries text. Attribute values decode the five predefined
entities and numeric character references.

Namespace prefixes are **not** resolved: `xsd:complexType`,
`xs:complexType`, and `complexType` are the same element. The names this
crate looks for exist only in XML Schema, so the local name is unambiguous
in any real schema.

## 3. What is read, and what it becomes

### 3.1 Cardinality

Two booleans, from every `<xsd:element>` in a sequence or choice:

- `required` is `minOccurs >= 1`. **An absent `minOccurs` is 1**, per XML
  Schema, which is what makes `<xsd:element ref="MSH"/>` required.
- `repeats` is `maxOccurs` being `unbounded` or greater than 1. An absent
  `maxOccurs` is 1.

An unparseable `minOccurs` reads as required and an unparseable `maxOccurs`
as non-repeating — the stricter reading in both cases.

An `<xsd:choice>` becomes its alternatives in document order, each optional,
because the dictionary format cannot say "one of these". A sequence or choice
nested in another is read in place: what it holds is required only if it is,
and repeats if it does. So a dictionary accepts every message with one
alternative, and also accepts one with none or several; alternatives of a
repeating choice that arrive mixed (`OBR`, `RXO`, `OBR`) are reported as out
of order.

The exact upper bound is dropped: nothing downstream distinguishes "at most
10" from "unbounded", so both are `repeats: true`.

### 3.2 Data types (`types` — `schema::Types`)

A composite is an `<xsd:complexType name="XPN">` whose sequence refs
`XPN.1`...`XPN.n`. Each ref resolves to a data type by following its
declared type through `.CONTENT` wrappers:

```
XPN.1  -> type="XPN.1.CONTENT" -> complexContent extension base="FN" -> FN
HD.1   -> type="HD.1.CONTENT"  -> simpleContent  extension base="IS" -> IS
MSH.3  -> type="HD"                                                  -> HD
```

The walk stops at a type that has children of its own — a composite — and
guards against extensions that cycle. Both `complexContent` and
`simpleContent` extensions are followed: the first is how a component names
its own composite, the second is how a leaf names its primitive.

Only names without a dot are emitted as data types. An HL7 data type is a
short alphanumeric name (`XPN`, `CX`), never a dotted one, so the
`PID.CONTENT` and `XPN.1.CONTENT` entries that share the table are filtered
out. An element whose type cannot be resolved contributes the empty string,
which the dictionary format reads as unstated.

An extension chain that revisits any type has no resolved type, even if
the repeated name looks like a primitive. A chain ending at a dotted helper
name is also unresolved, including a missing `.CONTENT` declaration. Keep
that field or component in its numbered position. For fields, retain the
declared cardinality. An undotted terminal name can still designate a
primitive without a separate declaration. Terminal `varies` and `anyType`
map to `VAR`.

The numeric suffix of each component ref determines its position, under
the same 1–10,000 bound as segment fields (§3.3). For example, a sequence
declaring only `CX.1` and `CX.4` leaves two empty strings between their
types. Declaration order does not shift components. Refs without a usable
position are skipped. A type with no numbered components is omitted from
the composite table.

For both components and segment fields, strip the XML namespace prefix
from the ref, then require the exact enclosing type or segment name, a
single dot, and a position written in ASCII decimal digits. For example,
`hl7:CX.4` can fill component 4 of `CX`. Skip `HD.4`, `CX.1.4`, and
`CX.+4` there. Skipped refs neither extend a list nor replace an entry.

### 3.3 Segments (`segments` — `schema::segments`)

Every `<SEG>.CONTENT` complexType in the segments schema becomes one entry.
A field's position is **its field number**, taken from the ref's numeric
suffix, not its position in the sequence — so a schema that declares `PID.1`,
`PID.3` and `PID.5` produces a five-entry list whose second and fourth
entries are unstated. A field number outside 1–10,000
is skipped like a ref with no numeric suffix: the list is sized by the field
number, so a malformed ref must not decide how much is allocated, and no
HL7 segment comes near the bound.

The name check in §3.2 uses the segment name without `.CONTENT`.
A ref to `ZED.6` in `MRG.CONTENT` contributes neither a type nor
cardinality to MRG-6, even when `ZED.6` is declared in the fields schema.

A `.CONTENT` name that still contains a dot is not a segment and is skipped.
A segment whose sequence is empty is left out entirely: `Hxx.CONTENT` is
HL7's placeholder for an arbitrary Z-segment, and a dictionary that does not
mention a segment already means "unknown", which is what a wildcard is.

### 3.4 Structures (`structures` — `schema::structure`)

The root complexType is `<ID>.CONTENT`. Each ref in its sequence is a
**group** when the same file declares a `.CONTENT` complexType of that name,
and a **segment** otherwise; groups recurse, and a ref that would reopen a
group already being read is treated as a segment so a self-referential
schema cannot loop.

A structure may open at most 64 levels of groups, the structure itself
counted, and hold at most 50,000 items. Past either limit conversion fails
with `Error::Io` of kind `InvalidData`, naming the file and the limits. That
is not `Error::NoStructure`, which means the `<ID>.CONTENT` complexType is
absent.

A group is named without its structure prefix — `ADT_A05.PROCEDURE` becomes
`PROCEDURE` — matching how the reading crates name group nodes: the
structure ID, a dot, then the group name.

## 4. What the schemas cannot say (`Options`)

Two things are not derivable from a schema directory and are supplied by the
caller:

- **`aliases`** — which trigger events arrive carried by another message's
  structure (`ADT_A28` -> `ADT_A05`). A directory holds `ADT_A05.xsd` but
  never says that an `ADT^A28` is one.
- **`inherits`** — a bundled release to layer the document over. Without it
  the document stands alone, which a full set of schemas justifies.

`name` is recorded in the description only; the reading crate takes a
dictionary's name as an argument. `version` defaults to the base-file prefix
with underscores as dots (`2_5_1` -> `2.5.1`) and can be overridden.
`structures` restricts conversion to named structures, and naming one the
directory has no schema for is an error rather than a silent omission.

## 5. Output (`src/dictionary.rs`)

`hl7-core`'s dictionary format, indented two spaces, with a trailing
newline, so a generated file and a hand-written one diff against each other.
Members are written in the order `version`, `description`, `inherits`,
`types`, `segments`, `aliases`, `structures`, and every map is in sorted key
order, so the output is deterministic: the same schemas always produce the
same bytes.

A field is written as a bare data type name when the schema said nothing
beyond the type, and as an object when it did — `{"type": "XTN", "repeats":
true}`. Absent flags are omitted rather than written false.

The `description` records the tool, the source directory, and the base
prefix, and says not to hand-edit. A generated dictionary is a build
artifact; the schemas are the source.

## 6. Dependencies

One: `hl7-2-xml-lite-helper`, the small, dependency-free XML reader shared
across five crates — this one, `hl7-2-soap`, `hl7-2-from-xml-into-er7`,
`hl7-core`, and `hl7-3-soap` (§2.1) — re-exported as `xml`. Writing a
dictionary needs a JSON writer (§5), which is small and
specific enough to the one shape involved to live here rather than pull in
a general-purpose one. `hl7-core` is a dev-dependency only, for §7 — it is
not needed to build this crate.

## 7. Testing

Beyond the per-module unit tests, `tests/main.rs` converts
`samples/example/` — a small schema set shaped like a real one, exercising
primitive components, a nested composite, a skipped field number, an empty
placeholder segment, and a group — and then **loads the result with
`hl7_core::v2::Dictionary::from_json`**, checking that the data types,
cardinality, and structure all survive. That test is the contract in §0: the
only thing that makes this crate's output correct is that the crate meant to
read it can.

### 7.1 Comparing field types

The workspace example `compare_fields` checks a schema directory against
the bundled v2.5 dictionary. It uses default generator options, so the
generated document stands alone and its release comes from the base
prefix. Both dictionaries must declare 2.5. The example reads the generated
JSON in memory through `hl7_core::v2::Dictionary::from_json`.

For comparison, require a single set of base files. Check every top-level
XSD filename and each direct `include`'s `schemaLocation` basename for
`types.xsd`, `fields.xsd`, and `segments.xsd`, with or without a prefix.
All such names must use the same prefix, either `2_5` or `2.5`. A bare
name, a second prefix, or another release is an input error before any
rows are printed. Ignore unrelated includes and never follow them. This
check applies to both comparison modes. Ordinary conversion still takes
the first prefix (§2).

Compare the union of stated field types by segment and 1-based numeric
position, in that order. Empty type strings and gaps are unstated.
Ignore cardinality, key order, descriptions, structures, and composites.
Report each difference once with both types, marking the missing side.
`--pilot` restricts the report to MRG-6, MRG-7, SPM-22, and SPM-25,
including matches. An unstated pilot field on either side needs review,
even when both are missing. Report unresolved types (§3.2) as missing.
Exit 0 for agreement, 1 for differences, and
2 for usage, input, or release errors. A match only compares declarations.
See the [provenance policy](../../spec/schema-data-provenance/index.md).

## 8. Command line

This crate has no binary and no argument parser. The command line that
used to ship here as `hl7-2-from-xsd-into-json-dictionary` is `hl7 convert xsd-to-dictionary`, in the `hl7-cli`
crate, and its contract — options, input and output, exit status — is
[`hl7-cli/spec/index.md`](../../hl7-cli/spec/index.md) §4.4.

## 9. References

- HL7 v2.xml encoding syntax, and the published schema sets
- `hl7-core`, `spec/index.md` §3 — the dictionary format
- `hl7-2-from-er7-into-xml`, `spec/index.md` §4a — schema mode, which is
  what the cardinality in §3.1 is for
- W3C XML Schema Part 1, §3.9 (`minOccurs`/`maxOccurs` defaults)

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
