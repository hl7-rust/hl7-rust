# hl7-2-redact

[![crates.io](https://img.shields.io/crates/v/hl7-2-redact.svg)](https://crates.io/crates/hl7-2-redact)
[![docs.rs](https://img.shields.io/docsrs/hl7-2-redact)](https://docs.rs/hl7-2-redact)
[![CI](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/hl7-rust/hl7-rust/actions/workflows/ci.yml)
[![license](https://img.shields.io/crates/l/hl7-2-redact.svg)](https://github.com/hl7-rust/hl7-rust/blob/main/LICENSE.md)

> HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
>
> This project uses the HL7® name in its package names, its organization
> name, and its domain, which is beyond fair use; we are requesting
> permission from HL7® for that.

Mask an HL7® v2 message before you log it. The shape and the routing fields
stay; everything else becomes `***`.

```sh
cargo add hl7-2-redact
```

```rust
use hl7_2_redact::redact;

let message = "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000||ORU^R01|MSG42|P|2.5\r\
               PID|1||241900^^^ACME||SMITH^JOHN||19700101|M";

assert_eq!(
    redact(message),
    "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000||ORU^R01|***|P|2.5\r\
     PID|***||***||***||***|***"
);
```

It has no dependencies, no input makes it panic, and the whole crate is short
enough to review.

**It does not de-identify.** It edits by position, and keeps an accepted field
whatever is in it. The exception is `MSH-7`, `MSH-9`, `MSH-11`, and `MSH-12`,
which have a fixed form and are masked when they do not have it. To replace patient identifiers and still have a usable
message, see [`er7-redact`](https://crates.io/crates/er7-redact).

## Choose what is kept

```rust
use hl7_2_redact::Policy;

// Start from the default, and keep the event type and the control ID too.
let policy = Policy::routing_metadata()
    .accept("EVN", [1])
    .accept("MSH", [10]);

// Start from nothing.
let strict = Policy::reject_all().accept("MSH", [9]);

// Keep everything except what you name. Only for messages known to be safe.
let open = Policy::accept_all().reject("PID", [3, 5, 7, 11]);
```

Prefer the first two. When a sender adds a field nobody expected, they mask it,
and the third publishes it.

The control ID, `MSH-10`, is masked by default because some senders build it
from a patient's number.

## Free text with line breaks

A line break inside a note leaves its next words where a segment's name should
be. So a name is kept only if HL7 defines it, or the policy names it:

```rust
use hl7_2_redact::{Policy, redact};

let message = "MSH|^~\\&|LAB\rNTE|1||Seen today\nSMITH, John\rZPD|local";
assert_eq!(redact(message), "MSH|^~\\&|LAB\rNTE|***||***\r***\r***|***");

let policy = Policy::routing_metadata().keep_segment_name("ZPD");
assert_eq!(policy.redact(message), "MSH|^~\\&|LAB\rNTE|***||***\r***\rZPD|***");
```

## Messages that cannot be read

Text that is not HL7 v2, or whose header is damaged, is masked whole. To find
out about it instead:

```rust
use hl7_2_redact::{Policy, Refusal, Unrecognised};

let policy = Policy::routing_metadata().on_unrecognised(Unrecognised::Refuse);
let refused = policy.try_redact("MSH |^~\\&|LAB").unwrap_err();
assert_eq!(refused.reason(), Refusal::UnusableDelimiters);
```

The error holds a reason and a length, and none of the text.

A header is damaged if its delimiters cannot be trusted: for example, a stray
character after `MSH`, a separator too many before `MSH-3`, or a control
character anywhere in the line. Spec §3 has the rules.

Remove MLLP framing before redacting, and redact messages one at a time.

## Lines that run together

Only `\r` and `\n` end a line. If a field holds a control character or a line
separator, or ends in a segment name after a space or a `\r` written as text,
it is masked, and so is the rest of its line. Other ways of running segments
together are not seen (spec §5.2 and §8).

## Moving from 0.1

Version 0.1 could let patient details through. Please upgrade.

- A line's first item was kept whatever it was. Now it has to be a segment name
  that HL7 defines or the policy names. Name your Z-segments with
  `keep_segment_name`.
- A header with a wrong separator was accepted. Now the message is masked whole.
- A later line starting `MSH` kept its routing fields. Now it does so only in a
  batch.
- `MSH-10` was kept by default. Add it back with `.accept("MSH", [10])`.
- `Policy::accept_all()` with something rejected returned unreadable text
  unchanged. Now it masks it.
- `Refusal` has a new reason and is `#[non_exhaustive]`.

## Specification

`spec/index.md` is the source of truth, and lists the known limits. If it and
the README disagree, the spec wins.

## License

Licensed under any of MIT, Apache-2.0, BSD-3-Clause, GPL-2.0-only, GPL-3.0-only, OGL-UK-3.0, or
CC-BY-SA-4.0, at your option.
