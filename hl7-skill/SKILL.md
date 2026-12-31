---
name: hl7-skill
description: Explain Health Level Seven (HL7®) concepts, terminology, and ideas — what a segment, field, component, and repetition are; what MSH-9, ER7, the HL7 null, v2.xml, and Z-segments mean; how HL7 v2 differs from v3 and FHIR® — with worked examples from the hl7-rust workspace. Use whenever the task is understanding an HL7 message or vocabulary, not only when this repo's code is involved — for example "what does MSH mean", "explain HL7 segments/fields", "what is ER7", "what's the difference between HL7 v2 and v3", "what is the HL7 null", an unfamiliar pipe-delimited (`MSH|^~\&|...`) message, or an HL7 v2/v3 term used without explanation.
---

# HL7 concepts, terminology, and ideas

A general-purpose explainer for Health Level Seven (HL7®) itself — the
vocabulary, the encoding, and the ideas — not a how-to for any one tool.
Every example below is real output from the `hl7-rust` workspace, so it
doubles as a tour of that project, but the concepts apply to any HL7 v2
system. This skill is for people *using* HL7 or this workspace, not for
changing the workspace's own code — for that, see the sibling
[`hl7-rust-maintainer-skill`](../hl7-rust-maintainer-skill/SKILL.md).

## Install and quick start

Nineteen crates; one binary, `hl7` (from `hl7-cli`), with `hl7 v2`,
`hl7 fake`, and `hl7 convert` subcommands. Full install notes: [`INSTALL.md`](../INSTALL.md).

```sh
brew install hl7-rust/tap/hl7            # macOS and Linux
sudo apt install hl7                     # Debian and Ubuntu (APT source in INSTALL.md)
winget install hl7                       # Windows, once Microsoft accepts it
cargo install hl7-cli                    # anywhere, with Rust
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/hl7-rust/hl7-rust/releases/latest/download/hl7-cli-installer.sh | sh   # macOS and Linux (cargo-dist)
powershell -ExecutionPolicy ByPass -c "irm https://github.com/hl7-rust/hl7-rust/releases/latest/download/hl7-cli-installer.ps1 | iex"   # Windows (cargo-dist)
hl7 fake --count 10 --seed 1         # synthetic test messages, to practice on
```

```toml
[dependencies]
hl7 = "0.12"          # umbrella: hl7::v2 + hl7::v3 (both live in hl7-core 0.3.x)
# hl7-2-mllp, hl7-2-soap, hl7-2-redact, serde-hl7 are separate opt-in crates
```

Trouble? An unparseable message usually has no valid `MSH`; unknown segments
and Z-segments are kept, not rejected. Run `hl7 v2 --check FILE` first, and
never paste real patient data into issues (see `PHI.md`). To log a message, mask
it first with `hl7-2-redact`.

## HL7 is a family, not one standard

"HL7" names an organization and several unrelated standards it publishes.
They share little beyond the name and the problem — moving clinical data
between systems:

- **HL7 v2** — delimited text, releases 2.1 through 2.9, first published
  in the late 1980s and still the format most healthcare data actually
  moves in. Flexible to the point of being negotiable: two "v2" senders
  routinely disagree on details, which is why version- and dialect-aware
  tooling matters.
- **HL7 v3** — XML generated from one strict object model, the Reference
  Information Model (RIM). Traded v2's flexibility for rigor. V3
  *messaging* saw limited adoption; what did succeed, and still runs, is
  the Clinical Document Architecture (CDA®) and national registries built
  on the same model.
- **The HL7® FHIR® standard** — resources over HTTP, the current
  direction of travel, and a clean break from both v2 and v3's message
  shapes.

A "message", a "segment", and a "code" mean different things in each of
these — treat them as related but distinct vocabularies, not dialects of
one thing.

## ER7: the pipes and carets

ER7 (Encoding Rules version 7) is v2's traditional wire encoding — the
pipe-delimited text everyone pictures when they hear "HL7". Its delimiters
are not fixed by the standard; each message declares its own, in its first
line:

```
MSH|^~\&|LAB|ACME|EHR|CLINIC|20260814080000||ORU^R01|MSG00042|P|2.5
```

`MSH-1` is the character immediately after `MSH` — here `|`, the field
separator. `MSH-2` is the next four characters, `^~\&`, which are the
component, repetition, escape, and subcomponent separators, in that
order. Code that hardcodes those five characters will misread any sender
that chose differently — and senders do.

## The anatomy of a message

A message is a sequence of segments, one per line, each named by three
characters. A segment is a sequence of fields. A field may repeat, may
split into components, and a component may split into subcomponents —
four levels, four separators:

```
PID|1||444333222^^^ACME&1.2.3.4&ISO^MR||EVERYWOMAN^EVE^E
 ^  ^  ^                                       ^
 |  |  |                                       PID-5, an XPN (person name)
 |  |  PID-3, a CX (identifier), whose 4th component
 |  |  is itself an HD with subcomponents split by &
 |  PID-2, not sent
 PID-1, the set ID

Field        PID-3          separated by |
Repetition   PID-3[2]       separated by ~
Component    PID-3.4        separated by ^
Subcomponent PID-3.4.2      separated by &
```

## Names describe, paths address

Two vocabularies show up in every HL7 tool's output, and they are not
interchangeable:

- A **path** is an address: `PID-5.1` means segment `PID`, field 5,
  component 1. Query languages and edit operations take paths.
- A **name** is a description: `XPN.1` means the family-name component of
  an Extended Person Name. Trees, XML elements, and JSON keys use names,
  and a *dictionary* (below) is what supplies them.

## The dictionary

The dictionary is the per-release knowledge that turns positions into
meaning: which data type each field of each segment carries, which
components each composite type has, and what the message structures look
like. v2.5 is typically the most complete base; other releases are deltas
of it.

A dictionary doubles as a way to describe a vendor's own dialect —
state it as data (a JSON file, in `hl7-rust`'s case) rather than code, and
adding a local field becomes a configuration change:

```json
{
  "inherits": "2.5",
  "segments": { "ZAC": ["SI", "XPN", "DT"] }
}
```

## Message structures, and MSH-9

`MSH-9` says what a message is: a message code (`ORU`), a trigger event
(`R01`), and, from v2.3.1 on, a message-structure id (`ORU_R01`). The
structure is a grammar over segments that says which ones group together
— an `ORU_R01` is a patient result containing an order observation
containing observations.

## The HL7 null is not an empty field

HL7 v2 distinguishes "I am not telling you anything about this field"
from "delete the value you currently hold." The second is the *explicit
null*, written as two double quotes:

```
PID|1||""||SMITH
      ^  ^
      |  the explicit HL7 null: "delete the value you have"
      not sent: "I am not telling you anything about this field"
```

In an update message that is the difference between leaving a patient's
address alone and erasing it — worth checking for explicitly in any code
that reads a field and finds it empty.

## Escape sequences

A value that needs to contain a delimiter escapes it, using whichever
character `MSH-2` declared as the escape character (conventionally `\`):

```
\F\   |     the field separator, as a value
\S\   ^     component separator
\T\   &     subcomponent separator
\R\   ~     repetition separator
\E\   \     the escape character itself
\X0A\ hex   an arbitrary byte
\.br\       a formatting command — often kept literally, not decoded
```

## v2.xml, and JSON mappings

HL7 also publishes an official XML encoding of v2, namespace
`urn:hl7-org:v2xml`. Every field, component, and subcomponent becomes an
element whose name carries its *position* as the number after the last
dot — `<PID.5>`, and inside it `<XPN.1>` when the dictionary knows the
type, or `<PID.5.1>` when it does not. That naming rule is why converting
XML *back* to ER7 needs no dictionary at all — the position is in the
name.

There is no official "v2.json". A JSON mapping such as the one
`hl7-rust`'s `hl7-2-from-er7-into-json` defines is one project's choice,
typically built to preserve everything v2.xml preserves while using
idiomatic JSON: real arrays for repetition, real `null` for the HL7 null,
and every scalar as a *string* — HL7 numeric text carries leading zeros,
explicit signs, and trailing precision that a JSON number would silently
destroy.

## HL7 v3: the RIM and the envelope

Where v2 is a set of message layouts, v3 is one object model — the
Reference Information Model — with six backbone classes (`Act`,
`Entity`, `Role`, `ActRelationship`, `Participation`, `RoleLink`) that
every domain payload is assembled from. Every v3 interaction shares a
three-level envelope:

```
Message                       level 1 — transport: sender, receiver, id
└── ControlAct                 level 2 — the real-world trigger event
    └── domain payload          level 3 — the interaction's own content
```

## Getting values in and out of JSON and YAML

Two different questions hide behind "give me this message as JSON", and
`hl7-rust` answers them with different tools:

- **"Write it down in a shape a human or another program reads."** That is
  a *conversion* — `hl7-2-from-er7-into-json` (the section above), a fixed
  document shape the crate's spec defines — one top-level key for the
  message structure, then segment and field names
  (`"PID": {"PID.5": {"XPN.1": "EVERYWOMAN"}}`), repeats as arrays — with
  its own reverse crate to get back to ER7. Not Serde; nothing to implement.
- **"Carry a parsed value through Serde"** — into `serde_json`,
  `serde_yaml`, `bincode`, or any other Serde format your program already
  uses, and get the same value back. That is what the `serde-hl7` crates
  do (`serde_hl7::v2` and `serde_hl7::v3`, or `serde-hl7-v2` and
  `serde-hl7-v3` directly). Each wraps a parsed type in a same-named
  newtype; JSON below is just the easiest format to show on a page.

For **v2**, the round-tripping type is `Message`, and what it writes is
the ER7 text itself plus the release it was read as — the one form every
v2 system already agrees on, and one that deserializes by parsing again
with the version pinned:

```rust
use serde_hl7_v2::Message;

let message = Message::parse(text)?;          // text: an ER7 message
let json = serde_json::to_string_pretty(&message)?;
// {"version": "2.5", "er7": "MSH|^~\\&|LAB|ACME|…"}
let back: Message = serde_json::from_str(&json)?;
assert_eq!(back.to_er7(), text);
assert_eq!(back.version(), message.version());
```

The dictionary-named tree from earlier — `PID.5`, `XPN.1`, every node an
object with `name`, `path`, `kind`, `text`, `null`, `children` — is
`Node`. It round-trips recursively as a detached snapshot: the six fields
come back exactly, but the restored tree is not attached to a `Message`.
Validation findings ride along as `Diagnostic`, which also round-trips:

```rust
use serde_hl7_v2::{Diagnostic, Node};

let message = hl7_core::v2::parse(text)?;
let tree = Node(message.tree());
let json = serde_json::to_value(&tree)?;
let back: Node = serde_json::from_value(json)?;
assert_eq!(back, tree);
let findings: Vec<Diagnostic> = message.validate().into_iter().map(Diagnostic).collect();
```

For **v3**, every wrapped value — the `Message` envelope, `ControlAct`,
the six RIM classes, the data types, the XML element tree beneath them —
is an object whose keys are the HL7 v3 XML names in lowerCamelCase
(`classCode`, `codeSystem`, `interactionId`, `controlAct`); the value
round-trips, though the XML does not, since `hl7-core` reads XML without
writing it:

```rust
use serde_hl7_v3::{Message, Role};

let message = Message::parse(xml)?;           // xml: a v3 interaction
let json = serde_json::to_string_pretty(&message)?;
let back: Message = serde_json::from_str(&json)?;
assert_eq!(back, message);

// The domain payload is an element tree until you say what it is:
let domain = message.control_act.as_ref().and_then(|act| act.domain.as_ref()).unwrap();
let patient = Role(hl7_core::v3::rim::Role::from_element(domain));
```

Both crates ignore unknown keys by default, so a hand-written fixture
with `"verison"` for `"version"` reads without a word; wrap the type as
`Strict<Message>` to have the typo reported by name instead. The runnable
versions of these three snippets are `serde-hl7-v2/examples/` and
`serde-hl7-v3/examples/` (`cargo run -p serde-hl7-v2 --example
v2_round_trip_via_json`).

## Transports: MLLP and SOAP

A v2 message carries no length prefix and no self-delimiting syntax, so a
receiver reading a raw TCP socket cannot tell where one message stops and
the next begins. MLLP (the Minimal Lower Layer Protocol) is the answer,
and the entire protocol is three bytes:

```
<VT> message <FS><CR>
0x0B          0x1C 0x0D
```

No length, no checksum, no session, no negotiation, no encryption. MLLP
has no acknowledgement mechanism of its own either — the reply HL7 expects
is another HL7 message, an `ACK` whose `MSA-2` echoes the control ID of
the message being answered. A message with no control ID cannot be matched
to a reply, so `hl7-rust` refuses to build one for it.

SOAP is the other transport: the same job over HTTP, with an envelope and
usually a WSDL — v2's exception and v3's historical norm.

## Z-segments, and degrading rather than rejecting

Any segment whose name begins with `Z` is local by definition — the
standard reserves the letter and says nothing about what's inside.
Nearly every real interface carries at least one, alongside fields past
the end of a published segment and data types no dictionary has ever
seen. A common, useful design choice (the one `hl7-rust` makes
throughout) is to *degrade rather than reject*: an unknown segment keeps
its positional values under a generic name, an unrecognized structure
renders flat instead of failing, and none of that trips strict
validation on its own. The cost is a lost typed *name*, never a lost
*value*. A data type that a dictionary states *wrongly* is different:
strict mode can reject a message for it.

## Trying these ideas against a real message

`hl7-rust` ships a CLI for exactly this kind of exploration — pointing it
at an unfamiliar message and reading back paths, names, and structure:

```sh
hl7 v2 --paths samples/vendor.hl7      # every value, with its address
hl7 v2 --query PID-3 samples/vendor.hl7 # one field, by path
hl7 v2 --check samples/vendor.hl7       # does it parse and hold together?

hl7 convert er7-to-json samples/orm_o01.hl7   # ER7 -> the ideas above, as JSON
hl7 convert er7-to-xml  samples/orm_o01.hl7   # ER7 -> the official v2.xml
```

For the technical detail behind each command — every crate, every flag,
every conversion rule — see [`README.md`](../README.md) and each crate's
own `README.md` and `spec/index.md`, or the narrative version at
[hl7-rust.github.io](https://hl7-rust.github.io) (start with
[Concepts](https://hl7-rust.github.io/docs/concepts/), which this file
summarizes).

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
