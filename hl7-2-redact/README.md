# hl7-2-redact

Redaction for HL7 v2 messages in ER7 (pipe-hat) encoding, in either
direction: **reject by default** and name what survives, or **accept by
default** and name what does not.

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

// Routing metadata is accepted, so the message is still findable.
assert!(redacted.contains("|252|252|100|100|20260729095037|"));
assert!(redacted.contains("ADT^A28^ADT_A05"));
// The patient is not.
assert!(!redacted.contains("SURNAME"));
assert!(!redacted.contains("B0000010612"));
// MSH-8, the security field, is not accepted.
assert!(!redacted.contains("SEC"));
```

## Two dispositions

Every field is either **accepted** — it survives into the output — or
**rejected** — it is replaced by a mask. A `Policy` decides which, starting
from a default disposition and applying whatever exceptions you name.

| | Starts from | You name | Use when |
| --- | --- | --- | --- |
| `Policy::reject_all()` | reject everything | what to **accept** | the payload is clinical and you are publishing a little of it |
| `Policy::accept_all()` | accept everything | what to **reject** | the payload is already known-safe and you are removing a few known fields |

**Reject by default is the safer of the two, and it is the default.** The
difference is what happens when a sender adds a field nobody anticipated:
rejecting by default masks it, accepting by default publishes it. Reach for
`accept_all()` when you genuinely know the whole shape of what you are
handling — a synthetic corpus, a message that has already been through a
redactor, a feed with no patient content — and not merely because it is fewer
lines to write.

`Policy::routing_metadata()` is the built-in reject-by-default answer: ten
`MSH` fields — the routing and metadata a support engineer needs to find one
message among millions — and nothing else, from any segment. `MSH-8`, the
security field, is deliberately not among them.

```rust
use hl7_2_redact::Policy;

// Reject by default, naming what survives.
let strict = Policy::reject_all()
    .accept("MSH", [2, 9, 10])
    .accept("EVN", [1]);

// Accept by default, naming what does not.
let loose = Policy::accept_all()
    .reject_segment("PID")
    .reject_segment("NK1")
    .reject("PV1", [7]);
```

### Order of decision

For each field, in this order:

1. a **reject** exception naming it wins,
2. otherwise an **accept** exception naming it wins,
3. otherwise the policy's disposition applies.

Reject beating accept is deliberate. A field named in both lists is a policy
somebody got wrong, and masking it is the direction that fails safely.

## Shape survives, content does not

Field *positions* are preserved: an empty field stays empty and a populated
one becomes the mask. Segment identifiers are structural and are always
emitted.

```rust
# use hl7_2_redact::redact;
// PID-2 is empty and PID-3 is not; both stay where they are.
assert_eq!(redact("MSH|^~\\&|A\rPID|1||X"), "MSH|^~\\&|A\rPID|***||***");
```

That keeps visible which segments arrived, how many fields each carried, and
where the gaps are — which is most of what a structural problem looks like,
without any of the content.

## Field numbering

Field numbers are HL7's own, 1-based. The crate applies the `MSH`/`BHS`/`FHS`
offset for you — in `MSH|^~\&|…`, `MSH-1` *is* the separator, so splitting on
it shifts every field number by one. `accept("MSH", [9])` accepts the message
type, which is what `MSH-9` means to a person reading the standard. Getting
that wrong shifts an entire policy by one, which publishes the field next to
the one you meant to publish — so it applies to `reject` exceptions equally.

## What this is not

**Not a de-identification tool.** It is a positional editor. It cannot find
an identifier written into a free-text segment that a policy accepts, and it
has no opinion about whether what survives is anonymous enough for a given
purpose — that is a judgement about a whole data set, made by a person.

**Not a parser.** It never allocates proportional to a declared length, and
never panics on arbitrary bytes. Anything it cannot recognise as ER7 is
handled whole rather than inspected, because the content of an unrecognised
payload is by definition unknown. Those properties matter because the caller
is usually an ingress process logging whatever arrived on a socket —
including the five-byte frame with a multi-byte character where the field
separator should be, which is what a fuzzer finds in seconds.

## An invalid payload: mask it, pass it, or refuse it

`Unrecognised` decides what happens to a payload that is not readable as ER7
at all:

| | What comes out | Use when |
| --- | --- | --- |
| `Unrecognised::Reject` | the mask, in place of the whole payload | the default: safe, and always produces a log line |
| `Unrecognised::Accept` | the payload, unchanged | you already know it is not clinical |
| `Unrecognised::Refuse` | nothing — `try_redact` returns `Refused` | a placeholder is not good enough and the caller must decide |

Refusal is the one that needs the fallible API. `***` in a log line cannot
distinguish "this was masked" from "this could not be read", and for a caller
that must fail the operation, raise an alert, or route the payload somewhere
it can be inspected safely, that distinction is the whole point.

```rust
use hl7_2_redact::{Policy, Refusal, Unrecognised};

let policy = Policy::routing_metadata().on_unrecognised(Unrecognised::Refuse);

// A real message is redacted as usual.
let redacted = policy.try_redact("MSH|^~\&|APID|1||SECRET")?;
assert_eq!(redacted, "MSH|^~\&|APID|***||***");

// A payload that is invalid is refused.
let error = policy.try_redact(r#"{"nhsNumber": "4444444444"}"#).unwrap_err();
assert_eq!(error.reason(), Refusal::NotAMessageHeader);
# Ok::<(), hl7_2_redact::Refused>(())
```

`Refusal` separates `NotAMessageHeader` from `HeaderTooShort`, because a
wrong format and a truncated frame usually have different causes — the
difference between suspecting a sender and suspecting a socket.

**The error carries no payload content, deliberately.** An error type that
quoted the offending input would defeat the crate: the refusal exists
precisely because the content is unknown, and the error is the thing most
likely to be logged. What it carries instead is the reason and the payload's
length in bytes — enough to tell a five-byte truncation from a five-megabyte
wrong format, and nothing that could be a patient.

Two smaller guarantees: an empty payload is returned unchanged under every
setting, refusal included; and on refusal `try_redact_into` leaves your buffer
exactly as it found it, so a caller reusing one buffer cannot end up logging a
half-written message.

## Hot paths

`Policy::redact_into` appends to a buffer you own, so a steady stream of
messages does not mean a steady stream of allocations.

## Dependencies

None, deliberately. This runs on a logging hot path in processes that handle
clinical data; every crate it pulled in would be a crate that has to be
audited for the same reason this one exists.

## License

MIT or Apache-2.0, at your option.
