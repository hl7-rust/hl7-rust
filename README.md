# hl7-2-redact

Deny-by-default redaction for HL7 v2 messages in ER7 (pipe-hat) encoding.

An HL7 v2 message is almost entirely patient detail. A process that logs one
— to find a failure, to trace a flow, to answer "what happened to the message
the ward is asking about?" — is putting clinical data into a store that is
queried far more widely, and retained far longer, than the message store it
came from. This crate is what goes between.

```rust
use hl7_2_redact::redact;

let message = "MSH|^~\\&|252|252|100|100|20260729095037|SEC|ADT^A28^ADT_A05|MSG1|P|2.5\r\
               PID|1||B0000010612^^^328^PI||SURNAME^FORENAME||20010909|M";

let redacted = redact(message);

// Routing metadata survives, so the message is still findable.
assert!(redacted.contains("|252|252|100|100|20260729095037|"));
assert!(redacted.contains("ADT^A28^ADT_A05"));
// The patient does not.
assert!(!redacted.contains("SURNAME"));
assert!(!redacted.contains("B0000010612"));
// MSH-8, the security field, is not on the allow-list.
assert!(!redacted.contains("SEC"));
```

## The rule is deny by default

Every field of every segment is masked unless a `Policy` names it. That is
the opposite of the usual shape, where a list of sensitive fields is redacted
and everything else passes — and the difference is what happens when a sender
adds a field. **Under an allow-list, an unforeseen field is masked. Under a
deny-list, it is published.**

`Policy::routing_metadata()` is the built-in answer: ten `MSH` fields — the
routing and metadata a support engineer needs to find one message among
millions — and nothing else, from any segment. `MSH-8`, the security field,
is deliberately not among them.

## Shape survives, content does not

Field *positions* are preserved: an empty field stays empty and a populated
one becomes the mask.

```rust
# use hl7_2_redact::redact;
// PID-2 is empty and PID-3 is not; both stay where they are.
assert_eq!(redact("MSH|^~\\&|A\rPID|1||X"), "MSH|^~\\&|A\rPID|***||***");
```

That keeps visible which segments arrived, how many fields each carried, and
where the gaps are — which is most of what a structural problem looks like,
without any of the content.

## Your own policy

```rust
use hl7_2_redact::Policy;

let policy = Policy::deny_all()
    .keep("MSH", [2, 9, 10])
    .keep("EVN", [1])
    .mask_with("[redacted]");
```

Field numbers are HL7's own, 1-based. The crate applies the `MSH`/`BHS`/`FHS`
offset for you — in `MSH|^~\&|…`, `MSH-1` *is* the separator, so splitting on
it shifts every field number by one. `keep("MSH", [9])` keeps the message
type, which is what `MSH-9` means to a person reading the standard. Getting
that wrong shifts an entire allow-list by one, which publishes the field next
to the one you meant to publish.

## What this is not

**Not a de-identification tool.** It is a positional editor. It cannot find
an identifier written into a free-text segment that a policy allows, and it
has no opinion about whether what survives is anonymous enough for a given
purpose — that is a judgement about a whole data set, made by a person.

**Not a parser.** It never rejects a message, never allocates proportional to
a declared length, and never panics on arbitrary bytes. Anything it cannot
recognise as ER7 is masked whole rather than inspected, because the content
of an unrecognised payload is by definition unknown. Those properties matter
because the caller is usually an ingress process logging whatever arrived on
a socket — including the five-byte frame with a multi-byte character where
the field separator should be, which is what a fuzzer finds in seconds.

## Hot paths

`Policy::redact_into` appends to a buffer you own, so a steady stream of
messages does not mean a steady stream of allocations.

## Dependencies

None, deliberately. This runs on a logging hot path in processes that handle
clinical data; every crate it pulled in would be a crate that has to be
audited for the same reason this one exists.

## License

MIT or Apache-2.0, at your option.
