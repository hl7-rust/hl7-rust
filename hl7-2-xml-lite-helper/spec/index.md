# Specification: hl7-2-xml-lite-helper

This is the single source of truth for what this crate does and how. It
describes observable behavior, not implementation details. `README.md`
summarizes this document — if the two disagree, this document wins.

Every rule below is exercised by a test in `tests/main.rs`. A change
to this document that isn't backed by a test, or a code change that isn't
reflected here, is a bug.

## 1. Scope

**In scope:** reading a well-formed XML document into a tree of elements,
each with a name, attributes, text, and children; and escaping text for
writing one.

**Out of scope, deliberately:** validation, schemas, DTDs, entity
declarations, namespace resolution, streaming, XPath, mutation, and
serialization of a tree. Anything that needs those needs a different crate,
and saying so here is cheaper than half-implementing them.

## 2. Why it exists, and why the name

Three crates in this family each carried their own reader for this same
subset, differing only in which half they discarded:
`hl7-2-from-xml-into-er7` kept text and dropped attributes,
`hl7-2-from-xsd-into-json-dictionary` kept attributes and dropped text, and
`hl7-2-soap` kept text and dropped attributes again. Keeping all four
things satisfies all three, and healthcare integration code that gets
audited is better with one parser to read than three.

The name places it in the family rather than claiming a general one. The
code is not HL7®-specific and could serve anything, but it is maintained for
its callers in this family — those three, joined since by `hl7-core` and
`hl7-3-soap` — its trade-offs (§3.2, §6) are chosen for their documents,
and a neutral name would invite users it is not meant for.

## 3. Reading (`parse`)

### 3.1 Structure

`parse` returns the root element. Anything before it — the XML declaration,
comments, a `DOCTYPE`, in any order and repetition — is skipped, and
anything after its closing tag is ignored, which is how every reader treats
a trailing newline. A document with no root element is `NoRootElement`.

`parse_single` reads the same way and then requires that only white space,
comments, and processing instructions follow the root element. Anything
else, including a second XML declaration, is `Malformed`. It is for callers
to whom ignoring the rest would mean losing data.

Within an element: comments, processing instructions and a `DOCTYPE` are
skipped; CDATA delimiters are skipped and their content kept as text;
child elements are collected in document order.

### 3.2 Names and prefixes

Prefixes are **not resolved**. `local_name` is the part after the first
colon, and `local_name`, `attribute`, `child`, `children_named`, `find` and
`text_at` all match on it. `xmlns` declarations are ordinary attributes and
are not interpreted.

The consequence, stated plainly: two elements from different namespaces with
the same local name are indistinguishable. This crate is for documents where
that cannot happen or does not matter.

### 3.3 Text

Text is entity-decoded and accumulated across the element's content.
**Whitespace-only text is dropped when the element has children**, because
it is indentation. Text in a leaf is kept byte for byte, including leading
and trailing spaces, because a value may depend on them.

Mixed content — text *and* children — keeps both. This crate does not decide
what that means; a caller that never expects mixed content should say so
itself rather than rely on the reader to discard it.

`text_opt` reports empty text as `None`. `<a/>` and `<a></a>` are the same
element: nothing in the documents this crate is for depends on the
difference.

### 3.4 Attributes

Read from either quote style, entity-decoded, and stored by name as written
in a `BTreeMap`, so iteration is in name order and repeated names collapse
to the last (a repeated attribute is not well-formed XML). `attribute`
matches by local name.

### 3.5 Entities

The five predefined entities and numeric character references (`&#65;`,
`&#x41;`) decode. Anything else that looks like an entity is **kept
literally** rather than rejected — leniency chosen because the alternative
is refusing a document over a fragment nobody was going to read.

### 3.6 Errors

| Error | Means |
|---|---|
| `NoRootElement` | nothing but prolog and whitespace |
| `Malformed(reason, offset)` | anything else, such as an element never closed or closed by another name, with a byte offset |

**No error quotes the document**, in `Display` or in `Debug`. A sender
chooses the element names, so `<SMITH^JOHN>` can put a patient's name in one,
and errors are what callers log. `Unclosed` and `Mismatched` carried names;
they are deprecated and no longer returned.

There is no recovery: a document that is not well-formed is an error, not a
best guess.

### 3.7 Nesting limit

Elements may nest at most **256** deep; past that, reading stops with
`Malformed`.

Reading keeps the open elements on the heap, so a document at the limit reads
on a small thread. The tree it returns is still walked by recursion when it is
dropped, cloned, or compared, and by most callers, so nesting depth is stack
depth. Without a limit, a few kilobytes of nothing but open tags overflow the
stack and abort the process — a crash the caller cannot catch, from input the
caller did not write, which is the one failure mode a reader must not have. An
error is recoverable; an abort is not.

The limit is not a judgement about documents. A v2.xml message reaches its
subcomponents in six levels and a SOAP envelope in about the same, so 256
is far above anything this crate is for and far below anything that
threatens the stack.

## 4. Writing (`escape`)

`escape` replaces all five of `& < > " '`. All five, not the three that
element content strictly needs, because a value may be quoted into an
attribute instead and this crate does not get to choose. A character XML 1.0
cannot carry in any form (most control characters, U+FFFE, and U+FFFF) becomes
U+FFFD, so the result is always well-formed content.

## 5. Dependencies

None, and it stays that way. A crate whose argument is that it is small
enough to audit cannot have dependencies that also need auditing.

Development dependencies are a separate question and are not covered by
the rule above: `criterion` is compiled only for `cargo bench`, and
`libfuzzer-sys` only for `cargo +nightly fuzz` in the separate `fuzz/`
workspace. Neither is linked into the library or the binary, and neither
reaches anyone who depends on this crate, so neither adds to the audit
surface the rule is protecting.

## 6. What this is not

It is not fast. It allocates a `String` for every name, value and text node,
and it copies text it could borrow. That is the correct trade for documents
of the size this reads — an envelope, a schema, a message — and the wrong
one for a gigabyte of XML, which is a reason to use a different crate rather
than to complicate this one.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
