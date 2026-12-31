# Specification: hl7-2-redact

This is the single source of truth for what this crate does and how. It
describes observable behavior, not implementation details. `README.md`
summarizes this document — if the two disagree, this document wins.

Every rule below is exercised by a test in `tests/main.rs`, unless it says
otherwise. A change to this document that isn't backed by a test, or a code
change that isn't reflected here, is a bug.

## 1. Scope

**In scope:** a copy of an HL7® v2 message in which a policy's fields are kept
and every other value is replaced by a mask, for a log.

**Out of scope, deliberately:**

- **De-identification.** The crate edits by position. A field a policy keeps
  is kept whatever the sender put in it. Whether the result is anonymous is a
  person's judgement.
- **Masking part of a field.** A field is kept whole or masked whole.
- **Keeping a usable message.** The result keeps the shape for a reader; it is
  not a message to send on.
- **Transport framing.** MLLP block characters or a byte-order mark before the
  header make a message unreadable (§3), so it is masked whole. Remove them
  first.

## 2. Reading lines

`\r` and `\n` both end a line, and empty lines are dropped. The result joins
lines with `\r`, with none at the end.

Text that is empty or only white space is returned unchanged.

## 3. The header

The first line decides whether the text can be read. It must:

1. start with `MSH`, `BHS` or `FHS`, or the refusal is `NotAMessageHeader`;
2. go on after that name, or it is `HeaderTooShort`;
3. declare usable delimiters, or it is `UnusableDelimiters`. The fourth
   character is the field separator. The text from there to the next separator
   is the encoding characters, and there must be one to five of them. None of
   these may be a letter, a digit, white space or a control character. Also:
   - the field separator is not `^`, `~`, `\` or `&`, which HL7 uses as
     encoding characters;
   - a separator other than `|` is usable only if the first line holds no
     `|`;
   - no encoding character is declared twice;
   - the field after the encoding characters (`MSH-3`) is not made only of
     punctuation and symbols.
4. hold no control character, line separator (U+2028) or paragraph separator
   (U+2029), or it is `ControlCharacterInHeader`.

In the last two points of rule 3, a field that is the default mask, `***`, is
allowed, so that a result can be read again. So is an `MSH-3` of `""`, HL7's
explicit null.

Rule 3 matters because a wrong separator splits a message in the wrong places.
In `MSH |^~\&|…`, with a stray space, the separator would be the space, whole
segments would become one field, and a segment name could carry a patient's
details with it. A separator too many before `MSH-3` moves every later field,
so that a position a policy keeps holds its neighbor's value. Rule 4 matters
because such a character can be a segment break that this crate does not split
on (§5.2), and can change what a log viewer shows.

Characters outside ASCII, such as `§`, may be delimiters.

`separator_of` returns the field separator, or `None` for text that cannot be
read.

### 3.1 Text that cannot be read

`Policy::on_unrecognised` chooses:

| Choice | Result |
|---|---|
| `Reject` | the mask, once |
| `Accept` | the text, unchanged |
| `Refuse` | `try_redact` and `try_redact_into` return `Refused`; `redact` and `redact_into` write the mask |

With no choice made, it is `Reject`, except that a policy which accepts
everything and rejects nothing uses `Accept`, because it changes nothing.

`Refused` holds the reason and the length in bytes, and nothing from the text.
A refusal adds nothing to the caller's buffer.

## 4. Segment names

The text before a line's first separator is its name. It is written out if any
of these is true, and otherwise the mask is written in its place:

1. HL7 defines it (§4.1);
2. the policy names it, in `accept`, `accept_segment`, `reject`,
   `reject_segment` or `keep_segment_name`;
3. the policy accepts by default and rejects nothing;
4. the policy accepts by default and the name is `Z` and two more ASCII
   capitals or digits.

When a name is masked, so is every field on its line, whatever the policy says:
the line is not a segment.

A line break inside a free-text field is why. It leaves the rest of the note at
the start of a line, where a name should be, and being three letters long does
not make `LEE` a segment.

### 4.1 The standard names

`is_standard_segment_name` knows the 197 names in HL7's own index of segments
for the releases from 2.1 to 2.9
([`spec/schema-data-provenance`](https://github.com/hl7-rust/hl7-rust/blob/main/spec/schema-data-provenance/index.md)
says how the list was made). Case matters. Z-segments are not in it.

## 5. Fields

A line's fields are numbered as HL7 numbers them: from 1, or from 2 in `MSH`,
`BHS` and `FHS`, where field 1 is the separator itself.

For each field, the first of these that applies decides:

1. an empty field stays empty;
2. on a line whose name was masked, it is masked;
3. at or after a field that runs into another line (§5.2), it is masked;
4. `reject` or `reject_segment` names it: masked;
5. `accept` or `accept_segment` names it: kept, subject to §5.1;
6. the policy's default.

Rejecting wins over accepting, so a field in both lists is masked.
`disposition_of` and `accepts` report rules 4 to 6 alone.

An empty field shows that the sender sent nothing, which is part of the shape.
A field holding `""`, HL7's explicit null, is not empty.

### 5.1 Header lines after the first

A note can contain a line that looks like a header. So under a policy that
rejects by default, rule 4 keeps nothing on a `MSH`, `BHS` or `FHS` line after
the first, unless both of these are true:

- the first line is `BHS` or `FHS`, so this is a batch, which has headers;
- the line declares the same encoding characters as the first.

Several messages in one text without a batch header are therefore masked after
the first one's header. Redact them one at a time.

### 5.2 A line that runs into the next

A sender can end a segment in a way that §2 does not split on. The next
segment's fields are then read as more fields of this line, at positions a
policy may keep. So a field **runs into another line** if either:

- it holds a control character, U+2028 or U+2029; or
- it ends in a segment name that comes straight after white space, after `\`,
  or after the two characters `\r` or `\n` written as text. The segment name
  is one HL7 defines (§4.1), one the policy names, or `Z` and two more ASCII
  capitals or digits.

That field, and every later field on the same line that is not empty, is
masked. This holds for every line and whatever the policy says, except for a
policy that accepts everything and rejects nothing, which changes nothing.

A name joined to other text is not enough: `LONDON` ends in `DON`, and is
kept.

### 5.3 Header fields with a fixed form

A separator too many or too few moves every later field by one, so a position
that a policy keeps can hold its neighbor's value. Four `MSH` fields have a
form that gives this away, and on a `MSH` line each is kept only if it has it:

| Field | Form |
|---|---|
| `MSH-7` | four to fourteen digits, an optional fraction of one to four, and an optional zone such as `+0100`; then, optionally, a degree of precision (`Y`, `L`, `D`, `H`, `M` or `S`) |
| `MSH-9` | a three-character message code, then optionally a three-character event and a structure such as `ADT_A01`, all capitals, digits and `_` |
| `MSH-11` | `P`, `D` or `T`, then optionally a mode `A`, `R`, `I` or `T` |
| `MSH-12` | a version such as `2.5` or `2.5.1`, then optionally codes with no lower case and no spaces |

A field holding `""` passes. Anything else is masked, whatever the policy says,
except for a policy that accepts everything and rejects nothing.

## 6. Policies

| Policy | Default | Exceptions |
|---|---|---|
| `reject_all` | reject | none |
| `accept_all` | accept | none |
| `routing_metadata` | reject | accepts `MSH` 2, 3, 4, 5, 6, 7, 9, 11 and 12 |

`routing_metadata` is `Policy::default()`, and what the function `redact`
uses. It leaves out:

- **`MSH-8`** (security), which can hold a credential.
- **`MSH-10`** (control ID). Some senders build it from a patient's number. A
  caller whose senders do not can add it with `.accept("MSH", [10])`.

The mask is `***` unless `mask_with` changes it.

With the default mask, and a separator other than `*`, redacting the result of
`routing_metadata` again changes nothing when the message starts with `MSH`.

A result in which `MSH-2` is masked can be read again only with the default
mask (§3).

## 7. Guarantees

- **No panic**, for any text and any policy. The fuzz target checks this.
- **One line for each segment.** When a message is read, and the policy
  changes something, no field in the result holds a control character, U+2028
  or U+2029. The mask and any segment names are the caller's to choose.
- **No dependencies.** This runs wherever a message is logged, so a reviewer
  has to be able to read all of it. `criterion`, `proptest` and
  `libfuzzer-sys` are for development only.
- **Nothing is written, sent or remembered.**

## 8. Known limits

- Some standard names are also people's names, such as `DON` and `LAN`. If a
  note has one alone at the start of a line, it is kept.
- If a line of a note is written exactly like a segment the policy accepts, its
  accepted fields are kept. `routing_metadata` accepts only `MSH` fields, so
  under it this can happen only in a batch (§5.1).
- The kept `MSH` fields are the sender's own text. If a sender puts a
  patient's details there, they are kept.
- A field separator too many or too few moves every later field by one. §3 and
  §5.3 catch `MSH-8` arriving in `MSH-7`, `MSH-9`, `MSH-11` or `MSH-12`, unless
  it has that field's form, such as a credential that is all digits landing in
  `MSH-7`. Two or more separators too few can move it into `MSH-3` to `MSH-6`,
  which have no form, and nothing catches that.
- A segment break written in a way that §5.2 does not name, or left out, is not
  seen. The next segment's fields are then kept where their positions are
  accepted.
- The checks in §3, §5.2 and §5.3 can mask more than needed: a header with a
  tab, an `MSH-3` of `-`, a date written `2026-08-14` in `MSH-7`, or a facility whose name ends in a separate word such as
  `DON`.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
