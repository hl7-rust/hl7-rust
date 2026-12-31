# Specification: HL7® v2.xml → v2.5 ER7 conversion

This is the single source of truth for what this crate converts and how. It
describes observable behavior, not implementation details; where a rule is
implemented, the module is named so the two stay in sync. `README.md`
summarizes this document for newcomers — if the two disagree, this document
wins and the README should be corrected to match.

Status: describes the behavior of `hl7_2_from_xml_into_er7` as implemented. Every rule
below is exercised by a unit test (next to the code that implements it) or an
integration test (`tests/main.rs`). A change to this document that
isn't backed by a test, or a code change that isn't reflected here, is a bug.

## 1. Scope

Convert one HL7 v2.5 message, encoded in the official HL7 **v2.xml** XML
representation (namespace `urn:hl7-org:v2xml`), back to the traditional
pipe-delimited **ER7** ("Encoding Rule 7") syntax, as described in HL7's XML
encoding rules (see [References](#7-references)).

This crate is the inverse of the sibling
[`hl7-2-from-er7-into-xml`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-xml)
crate, and is intended primarily to read documents that one produced. It is
**not a validator**: it does not check cardinality, table values, or
data-type constraints, and it does not use or require an XSD.

### 1.1 No HL7 v2.5 dictionary — and why that's possible

Unlike its forward sibling, this crate carries no HL7 v2.5 data-type tables
at all. That sibling names every field element after either a known data
type (`<XPN.1>`) or, when the type is unknown, a bare position
(`<PID.5.1>`) — but in **both** cases, the number after the element name's
*last* `.` is always the 1-based position at that level: field number under
a segment, component number under a field repetition, subcomponent number
under a component (`hl7-2-from-er7-into-xml` spec §4.1–§4.2). Reading that
one number back out, at every level, is enough to rebuild the value tree
exactly — the data-type name that precedes it (`XPN`, `CX`, or nothing at
all) is decoration this crate never has to interpret. See §3.

## 2. XML parsing (`hl7-2-xml-lite-helper`)

Since 0.5.0 this crate does not read XML itself: the [`hl7-2-xml-lite-helper`]
crate does, re-exported here as [`crate::xml`], and its own `spec/index.md`
is normative for what it reads. Until 0.5.0 this crate carried its own
minimal, hand-written XML reader (`src/xml.rs`); the helper reads the same
subset a v2.xml document uses:

[`hl7-2-xml-lite-helper`]: https://crates.io/crates/hl7-2-xml-lite-helper

- One root element, arbitrarily nested child elements, and character data.
- The five predefined entities (`&amp; &lt; &gt; &quot; &apos;`) and numeric
  character references (`&#NN;`, `&#xHH;`); anything else that looks like an
  entity but isn't recognized is kept literally.
- Attributes are recognized and skipped — this crate has no use for `xmlns`
  or any other attribute.
- A `<?xml ... ?>` declaration, comments (`<!-- ... -->`), and a `DOCTYPE`
  are skipped wherever they appear before the root element; comments and
  `CDATA` sections are also accepted inside element content.
- **Mixed content is not supported**, because the source format never
  produces it: an element is read as a container (its child elements are
  kept, and white space between them — pretty-printing — is discarded)
  whenever it has at least one child element, and as a leaf (its text is
  kept) otherwise. Text beside child elements is an error (§5). An element
  with neither text nor children is a leaf with no text — see §4.4.

Parsing produces a tree of [`xml::Element`] (helper spec §3.1): each element
carries a name plus either `children` or a (possibly empty) `text: String`,
mirroring the element the forward crate renders to.

Anything that isn't well-formed XML by the helper's rules — an unclosed
element, a mismatched close tag, a malformed attribute — is
`Hl7Error::Xml`, the only category of failure this crate reports that isn't
about what the XML means as HL7.

It is shared rather than owned because three crates in this family needed
the same XML subset and each had written it; `hl7-2-xml-lite-helper` has
no dependencies of its own, so the audit surface is unchanged from before
it existed.

### 2.1 Namespace prefixes

Every element name this crate reads is the element's **local** name: the
part after the first `:`, or the whole name when there is no `:` (helper
spec §3.2). The v2.xml namespace `urn:hl7-org:v2xml` may be bound to a
prefix rather than made the default, so the same message may arrive as
`<MSH><MSH.1>|</MSH.1></MSH>` from one serializer and
`<ns0:MSH><ns0:MSH.1>|</ns0:MSH.1></ns0:MSH>` from another. Which prefix a
serializer chose — `ns0`, `hl7`, `v2`, none — carries no information about
the message, so it is stripped before anything else looks at a name, at
every level:

- the segment/group test in §3.1,
- the `MSH`/`FHS`/`BHS` header test and the synthetic header line in §3.2,
- the trailing position number in §3.3,
- the segment ID written into the reconstructed `er7::Segment`, which is
  therefore always the bare `MSH`, `PID`, `ZDS`, … as ER7 requires.

Prefixes are stripped, not resolved: `xmlns` declarations are not
interpreted, so a document is read the same way whether or not it declares
the v2.xml namespace at all, and a document that used the same local names
under a *different* namespace would be read as v2.xml. That is the same
trade the helper makes (helper spec §3.2), and v2.xml documents do not mix
namespaces.

## 3. Reconstructing the value tree (`src/reconstruct.rs`)

### 3.1 Flattening groups back to a segment sequence

The forward crate nests segments into message-structure group elements for
the few structures it has a grammar for, e.g. `<ORM_O01.PATIENT>` or
`<ORU_R01.ORDER_OBSERVATION>` (`hl7-2-from-er7-into-xml` spec §3). This
crate does not know any message-structure grammar, and does not need one:
every group element is named `{message-structure}.{group}`, so a child
element is a segment when its local name (§2.1) contains no `.`, and a
group — to be recursed into, not kept — when it does. Real segment IDs never contain a
`.`, and every group name does, regardless of how deeply it is nested (the
`{message-structure}` prefix in a group's name is always the top-level one,
never accumulated per nesting level).

Flattening walks the whole tree this way and collects the segment elements
in document order. The result is exactly what the forward crate's own
`--flat` option would have produced, and a flat segment sequence is all ER7
needs — so this crate reconstructs the same message whether its input was
flat or grouped.

### 3.2 Recovering the delimiters

The first flattened segment must be `MSH`, `FHS`, or `BHS` — the same
requirement `er7::parse` places on ER7 text. Its `.1` and `.2` child
elements hold the field separator and encoding characters exactly as the
forward crate wrote them (see §4.1 below); this crate reassembles them into
a synthetic header line (e.g. `MSH|^~\&|`) and hands it to
[`er7::Separators::from_header`], reusing that crate's own delimiter
parsing rather than duplicating it.

Before assembling that line, the converter requires exactly one Unicode
scalar value in the field separator. The encoding text must be free of the
field separator, carriage returns, and line feeds. Otherwise conversion
returns `BadMshHeader`, since rendering those characters literally would
change the header's field or segment boundaries.

### 3.3 Fields, repetitions, components, subcomponents

Within a segment element, each child's local name (§2.1) is `{segment}.n`;
`n` is the field number. Multiple children sharing the same `n` — sibling elements in
document order — are that field's repetitions, in that order. A field
number the segment element never mentions is absent (`Field::default()`),
not empty, matching how the forward crate omits an empty field entirely
rather than rendering an element for it.

The same rule applies one level down for components (children of one field
repetition, keyed by the number after their name's last `.`) and one level
further for subcomponents (children of one component). A **component**
number never repeats within one repetition — HL7 doesn't have repeating
components — so a duplicate is not a list: only its first occurrence is
read, and a later one that holds text is an error (§5). The same holds for
a subcomponent number within one component.

At any of these levels, one element decides its own shape:

| Element has…              | Becomes                                          |
|----------------------------|---------------------------------------------------|
| child elements              | a container: recurse one level down                |
| text, no children           | a leaf holding that text (§3.4)                    |
| neither text nor children   | *empty* at that position — not the null (§4.4)     |

A gap between mentioned positions (e.g. components 1 and 3 present, 2 not)
is filled with an empty placeholder at that position — `Component::default()`
or `Subcomponent::default()` — which is exactly what the forward crate
itself omits when a value is blank rather than null.

If the sole child at position one is an explicit null, append one empty
sibling. A lone null component thus renders as `""^` and a lone null
subcomponent as `""&`, using the declared separators. This keeps the parent
non-null. Each added slot counts against the padding limit (§5). A null
directly on a field repetition stays `""`.

### 3.3a The explicit null is text, an empty element is not

The [XML Encoding Rules][xml-encoding-rules] give the two opposite
meanings: "the occurrence of an empty element is treated as not existing to
keep backward compatibility with ER7", while the two double quote marks
`""` say the sender "ascertained that a data field has been deleted" and
the receiver should clear it. So:

- `<HD.2/>` and `<HD.2></HD.2>` reconstruct as an **empty** value — a
  position that exists and carries nothing.
- `<HD.2>""</HD.2>` reconstructs as the **explicit null** `""`, which is
  simply its text kept unchanged by §3.4 (`""` holds no delimiter and no
  escape character, so there is nothing to re-escape).

Before this rule, an empty element became the explicit null. That is the encoding
a schema-shaped document (`hl7-2-from-er7-into-xml` spec §4a rule 3) uses
to pad every declared-but-absent field and component, so a padded document
— the shape real senders validate against an XSD — read back as a message
whose absent fields had all become deletion instructions. The forward crate
was changed in the same commit to write the null as its literal text, so
the pair still round-trips both cases exactly.

[xml-encoding-rules]: https://www.hl7.eu/refactored/encoding02xml.html

### 3.4 Re-escaping leaf text

Both reverse converters use the same escape pairing and rendering rules
in `src/escape.rs`. Each format decides how to recognize literal quotation
marks and whether a decoded hex escape must stay encoded. Each packaged
crate includes the shared source and its tests.

The forward crate's leaf text is not fully decoded: `er7`'s `unescape`
resolves only the five delimiter escape sequences (`\F\ \S\ \T\ \R\ \E\`)
and well-formed `\Xdd..\` hex data, and leaves every other escape sequence —
formatting commands (`\.br\`), highlighting (`\H\` / `\N\`), locally defined
sequences (`\Zdd..\`), character-set switches — exactly as written (`er7`
spec §5.2). So the text this crate reads back is a mix of literal delimiter
characters and untouched escape sequences, and turning it back into raw ER7
means telling those apart rather than escaping every character blindly.

An escape character in the text is therefore either a character of the value or
one end of a sequence. Between two of them, the text can be:

- a **standard** sequence, one HL7 v2.5 chapter 2 §2.7 describes: `\H\`, `\N\`,
  a formatting command (`br`, `ce`, `fi`, `in`, `nf`, `sk`, `sp`, `ti`, with an
  optional number), `\Cxxyy\`, `\Mxxyy\`, `\Mxxyyzz\`, and `\Zdd..\` in hex pairs;
- a **loose** one, which has the first letter of a kind above but another body,
  such as `\Zlocal\`, or an `\X..\` that does not decode;
- an **unknown** one, such as `\Q\`; or
- **no sequence**, when the forward crate could not have left it as written:
  a delimiter escape, an `\Xdd..\` that decodes (except as below), or anything holding a
  delimiter (its first character included) or a line break.

Two hex escapes come from the forward crate itself (its spec §4.4) and are
kept: `\X2222\` as the whole text, and hex for characters XML cannot carry,
which counts as standard.

Of all the ways to pair the escape characters up, this crate takes the one with
the most standard sequences, then the most of the other two kinds, then the one
that pairs from the left. Standard and loose sequences are copied. Every other
escape character is data and becomes `\E\`, both ends of an unknown sequence
included. So a stray escape character, or a word that only looks like a
sequence, cannot break a standard one beside it: `5\10\.br\next` becomes
`5\E\10\.br\next`, and `5\Cells\.br\next` becomes `5\E\Cells\.br\next`.

Everything between is data, re-escaped for the delimiters and control
characters it contains (`er7::escape::escape`).

Decoding the result always gives the text back, apart from those two hex escapes, which decode to
their characters. What the text cannot say is
whether a sequence in it was data: `\E\H\E\` and `\H\` reach this crate as the
same characters, as do `\E\X01\E\` and `\X01\`, and are read as the sequence. The forward crate's output
does not distinguish them.

Where a quotation mark is any delimiter, including escape or truncation,
ER7 has no explicit null. The text `""` is then data and is escaped.

## 4. Segment- and field-level special cases

### 4.1 The header's delimiter fields

A header segment's field 1 (the field separator) and field 2 (the encoding
characters) are stored literally in `er7`'s value tree, never escaped —
they *are* the delimiters, not data encoded with them (`er7` spec §3.4).
The generic field-building rule in §3.3 cannot know that on its own, so
after building a header segment's fields generically, this crate overwrites
positions 1 and 2 with the segment's `.1`/`.2` text taken verbatim (decoded
from XML entities, but not escape-decoded or re-escaped).

This applies to **every** header segment (`MSH`, `FHS`, and `BHS`), not only
the first. `er7` reads the whole message under the opening header's
delimiters, so a later header must declare the same field separator, and its
field 2 must hold no field separator or line break; otherwise the conversion
fails with `BadMshHeader`. Its field 2 may name other encoding characters:
it is kept as text. A later header with no fields at all stays that way.

Since field 2 is taken verbatim, one thing does not come back: a character XML
cannot carry, in a later header's field 2, arrives as the hex escape the
forward crate wrote for it (its spec §4.4) and stays that escape.

### 4.2 Unrecognized segments and fields

Because reconstruction is purely positional (§1.1), a segment this crate
has never heard of — a Z-segment, or any segment the forward crate had no
data-type table for — reconstructs exactly like any other: its field
elements are still named `{segment}.n`, just with generic component/
subcomponent names below them (`{segment}.n.m`, `{segment}.n.m.k`) rather
than a data-type name, and the same last-`.`-is-the-position rule reads
them identically either way.

## 5. Fallback behavior and limitations

Fidelity degrades gracefully rather than failing, matching the forward
crate's own philosophy:

- **No dictionary, so no validation** of segment shape, data types,
  cardinality, or table values.
- **A segment named like a group cannot be told from one.** A segment
  element whose name contains a `.` is read as a group and flattened, so a
  segment the sender called `Z.1` contributes nothing when it is empty, and
  is an error when its fields hold text, which then stands where segments
  belong. Nothing in the document distinguishes the two cases, and this crate has no
  message-structure grammar to consult (§3.1). The sibling forward crate
  never produces such a name — it strips `.` from segment IDs for exactly
  this reason — so this can only arise from another producer's output.
- **An element with no parseable trailing index** (should not arise from
  the forward crate's own output) is assigned the position right after the
  highest index already seen at that level. For example, after `<PID.3>`
  and then `<PID.2>`, an unnumbered element becomes field 4.
- **A position above 10,000** is treated the same way, for the same
  reason and one more: reconstruction is dense, so position `n` costs `n`
  slots at that level, and a name is only text. `<PID.100000000>` — a
  hundred bytes of input — would otherwise ask for a hundred million
  fields, and a larger number for more memory than the machine has. Real
  segments run to tens of fields, so the cap is far above anything HL7
  defines and far below anything that hurts.
- **The gaps in one message may cost at most 1,000,000 empty slots.** Past
  that, conversion fails with `BadMshHeader`. Slots with a value do not count,
  so a message is never refused for its length alone.
- **Text that would be dropped is an error.** `parse` and `convert` return an
  `Xml` error, with the byte offset of the element's start tag, for:
  - text beside child elements, at any level;
  - a segment or group element that holds only text, such as
    `<PID>text</PID>`;
  - text below the subcomponent level;
  - text in a second element for one component or subcomponent number
    (§3.3);
  - a second value, or child elements with text, for a header's `.1` or `.2`
    (§4.1).

  Text of white space alone does not count, and neither do empty elements,
  such as the padding below a subcomponent in a schema-shaped document
  (`hl7-2-from-er7-into-xml` spec §4a). The error never quotes the text.
  Some schemas nest a further data type below a subcomponent; ER7 has no
  level for it, so a value there is refused too.
  `reconstruct::reconstruct`, which is given an element tree, does not check:
  it discards such text, and reads a subcomponent with children as empty.
- **Omitted repetitions cannot be recovered.** The forward crate normally
  drops blank repetitions, so `A~~B` returns as `A~B`. When the field
  contains an explicit null at any level, the forward crate retains its
  blank repetitions, so `~""` remains two repetitions.
- **Element text of exactly two double quote marks is the explicit null.**
  ER7 can say "two quotation marks" as data (`\X2222\`), and the forward
  crate writes such data in that spelling, which is kept. XML from another
  producer that means literal quotes by bare `""` is read as the null.
- **One document per conversion.** Unlike ER7, which has an established
  batch-file convention, v2.xml as this crate reads it holds exactly one
  message per document; converting several means calling [`convert`]
  (or [`parse`]) once per document. Anything but white space, comments, and
  processing instructions after the root element, including a second
  document, is an `Xml` error: nothing is converted.
- **An `<escape>` element is an error.** Some producers write a formatting
  sequence as an element inside a value: `line 1<escape V=".br"/>line 2`. The
  XML reader does not keep where a child stands in the text around it, so the
  value cannot be rebuilt. `parse` and `convert` return an `Xml` error with the
  tag's byte offset. If the scanner cannot locate the tag, it reports
  the end of the input and conversion still fails. `reconstruct::reconstruct`,
  which is given an element tree, does not check. Callers must exclude
  `<escape>` elements before passing a tree or risk losing field text.
- **Two inputs do not round-trip.** A segment ID that is not a letter followed
  by ASCII letters and digits may be renamed on the way out, and so come back
  under another name, or not at all. Nor is it compared when a value would
  reach the XML as text that reads as a hex escape (forward spec §6). A later header
  that declares other delimiters than the message opened with may be refused
  here. The round-trip fuzz target converts both, and does not compare them.

## 6. Errors

| `Hl7Error` variant | When |
|---------------------|------|
| `Xml(xml::Error)`    | the input is not well-formed XML by `hl7-2-xml-lite-helper`'s rules, it holds an `<escape>` element, or it holds text that would be dropped (§5) |
| `Empty`              | the document has no segment elements at all |
| `MissingMsh`         | the first segment element is not `MSH`, `FHS`, or `BHS` |
| `BadMshHeader(detail)` | the opening header's `.1`/`.2` fields don't declare a usable delimiter set, a later header's do not fit it (§4.1), a segment name is empty or holds a delimiter, or the gaps in the message pass the padding limit (§5) |

Nothing else fails: an unrecognized segment, an unparseable position, or a
structure the forward crate never actually produces all reconstruct into
*something* rather than being rejected (§5), so long as no text is lost.

## 7. References

- [`er7`](https://crates.io/crates/er7) — the ER7 encoding layer this crate
  writes onto; its `spec/index.md` is normative for delimiters, the value
  tree, escape sequences, and rendering.
- [`hl7-2-from-er7-into-xml`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-xml)
  — the forward crate this one inverts; its `spec/index.md` is normative for
  exactly how v2.xml elements are named and shaped.
- [`hl7-2-from-er7-into-json`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-er7-into-json)
  and [`hl7-2-from-json-into-er7`](https://github.com/hl7-rust/hl7-rust/tree/main/hl7-2-from-json-into-er7)
  — the JSON pair, applying the same positional-reconstruction idea (§1.1)
  to the typed JSON mapping instead of v2.xml.
- [HL7 v2.xml encoding](https://www.hl7.eu/refactored/encoding02xml.html)
- [XML schemas for HL7 v2.5 and earlier (Australian Digital Health Agency)](https://implementer.digitalhealth.gov.au/standards/v2-xml-xml-schemas-for-hl7-version-2-5-and-earlier)

## 8. Command line

This crate has no binary and no argument parser. The command line that
used to ship here as `hl7-2-from-xml-into-er7` is `hl7 convert xml-to-er7`, in the `hl7-cli`
crate, and its contract — options, input and output, exit status — is
[`hl7-cli/spec/index.md`](../../hl7-cli/spec/index.md) §4.3.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
