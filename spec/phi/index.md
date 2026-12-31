[hl7-rust](../../README.md) → spec → PHI

# Protected health information

Every message these crates touch is a clinical record. This document states
what the crates do with it, what they do not do with it, and where a value
can escape into somewhere you did not intend — so that a reviewer can check
the claims rather than take them on trust.

None of this is legal advice, and none of it is a compliance certification.
It is a description of observable behavior, and like every other document
under `spec/`, a change to the code that contradicts it is a bug.

## Contents

- [The short version](#the-short-version)
- [What the libraries do](#what-the-libraries-do)
- [What the libraries never do](#what-the-libraries-never-do)
- [Where a value can escape](#where-a-value-can-escape)
- [What is not defended against](#what-is-not-defended-against)
- [The command-line tools](#the-command-line-tools)
- [The transports](#the-transports)
- [This project's own data](#this-projects-own-data)
- [If you are reviewing this for a deployment](#if-you-are-reviewing-this-for-a-deployment)

## The short version

The message parsers and converters work in memory. They do not store
messages, log them, or open sockets. The XSD dictionary builder reads
schema files. The [command-line tools](#the-command-line-tools) can read
and write messages on disk. This includes calling `hl7_cli::run()` or
`hl7::cli::run()` from Rust. Throughout this document the CLI includes
both entry points.

The one thing to know before you log an error: **error and diagnostic
messages can quote a value from the message.** See
[Where a value can escape](#where-a-value-can-escape).

## What the libraries do

- Hold the message text you passed in, and the parsed structure over it.
  `er7` stores text as sent and decodes on demand, which is what makes a
  byte-for-byte round trip possible — and it also means the original bytes
  stay in memory for the lifetime of the `Message`.
- Read the bundled release dictionaries, which are compiled into the binary
  with `include_str!` from `hl7-core/schemas/` and parsed on first use. No file
  is opened for them at run time.
- Read a dictionary you supply, from a string or from bytes you read
  yourself. The crate does not fetch it. Errors for unknown settings
  include the dictionary key path. Keep patient data out of these keys.
- Return values, trees, diagnostics, and rendered text to the caller.

## What the libraries never do

Verifiable by reading the manifests and grepping the sources:

| Not done | How to check |
|---|---|
| No logging or tracing | No `log`, `tracing`, or any logging facade in any `Cargo.toml` in the workspace |
| No telemetry, analytics, or phone-home | No HTTP client anywhere; no network dependency of any kind |
| No filesystem access from message parsers or converters | `std::fs` and `File::open` appear in the `hl7-cli` command implementation (`src/v2.rs`, `src/convert.rs`, `src/fake.rs`, `src/output.rs`) — and in one deliberate exception that touches no messages: `hl7-2-from-xsd-into-json-dictionary`'s library reads the XSD schema files you name (`src/lib.rs`, `structure_files` and `read_xml`), because reading them is that crate's entire purpose |
| No environment variables | The CLI uses clap with its `env` feature disabled |
| No sockets opened | No library source opens a socket; the MLLP crate is generic over a byte stream you supply. `std::net` does appear once, in `hl7-2-mllp/src/lib.rs`, but only inside a rustdoc usage example (`//! use std::net::TcpListener;`) — not runtime library code, and worth knowing about before you go looking, since it is the one `std::net` hit a source grep turns up |
| No subprocesses | The CLI uses `std::process` for exit status and process ID. It launches no child process |
| No global or ambient state | Nothing is cached across calls except the lazily parsed bundled dictionaries, which contain no message data |
| No serialization framework | The message parsers and converters use hand-written JSON readers for dictionaries and typed messages. The three `serde-hl7` bridge crates (`serde-hl7`, `serde-hl7-v2`, `serde-hl7-v3`) provide opt-in Serde support |

Runtime dependencies include `er7-core`,
the workspace's own XML reader `hl7-2-xml-lite-helper`, and
`jiff` in `hl7-2-mllp` — optional, off by default, and used only to stamp
a generated acknowledgement with the wall clock — and `serde` in the three
`serde-hl7` bridge crates, enabled through the umbrella's `serde` feature. `hl7-2-redact`
depends on nothing. `hl7-fake` adds `fake` (word lists for made-up names and
addresses) and `rand` (the seeded ChaCha8 generator), which also links
`getrandom`, although a seeded generator never calls it. `hl7-cli` adds `clap` for argument parsing.
The umbrella's `cli` and `full` features include both crates. The `syn`,
`quote`, and `proc-macro2` crates appear in the two `*-derive` crates and
run at compile time only (and, through `clap_derive`, while compiling
`hl7-cli`). `criterion` and `libfuzzer-sys` are development dependencies and
are never linked into a library or a binary you ship.

## Where a value can escape

This is the part that matters in practice, because the usual way PHI leaves
a well-behaved system is a log line.

**Errors that carry message content:**

| Variant | Carries |
|---|---|
| `Error::BadValue { path, expected, found }` | `found` is the offending text from the message, verbatim |
| `Error::BadMshHeader(String)` | The detail can quote part of the malformed header |
| `Error::BadVersion(String)` | The rejected MSH-12.1 value, including any nonnumeric text, also when `build_valid` or `hl7 v2 --check` reads an edited header |
| `Error::Path(String)`, `Error::UnwritablePath(String)` | The path, which names a location rather than a value |
| `Error::Invalid(Vec<Diagnostic>)` | Every `Severity::Error` diagnostic, with the caveat below |
| `hl7_core::v3::Error::InvalidValue { name, value, expected }` | `value` is the offending attribute or child text from the HL7® v3 element, verbatim |

**SOAP faults that carry message content.** `message::check` in `hl7-2-soap`
and `hl7-3-soap` returns a `Fault` whose `reason` can quote the payload:

| Refusal | `reason` quotes |
|---|---|
| Unaccepted structure (v2) or interaction (v3) | The payload's element name, which the sender chooses |
| Unaccepted assigning authority (403) | The authority the payload claims |

The reason is also in the fault's `Display` and `Debug` forms, and in the
envelope that `to_envelope` writes back to the sender. Log its `code` and
`status`.

**Diagnostics that carry message content.** Three kinds interpolate text
taken from the message:

| Kind | Where the text appears |
|---|---|
| `Kind::ValueFormat` | `detail` is `"{value:?} is not a valid {data_type} value"` — the value itself |
| `Kind::StructureUnknown` | `detail` names the message structure ID derived from MSH-9 (`{id}`) |
| `Kind::SegmentUnknown` | `path` is built from the input segment name (`{name}[{n}]`), even for malformed IDs in strict errors. Only the warning for an unknown well-formed ID repeats the name in `detail` |

`Diagnostic::redacted()` (`hl7-core` spec §8.0) is the form that is safe to
log. The MSH-12 `Header` warning for an unmodelled release also quotes the
declared version in `detail` (a caller can edit MSH-12 after parsing), so
the safe set is "kind, severity, position", not "every kind except these
three".

Three crates write their errors without message text. A `serde-hl7-v2` or
`serde-hl7-v3` error is a Serde string that a caller could not redact, so no
type in either crate quotes the value or the key it refused (§5.1 of each
spec). A duplicate name in a v3 Serde attribute map yields the fixed text
`duplicate attribute (name withheld)`. A container or format the caller
chose may still add its own words. An
`hl7-2-xml-lite-helper` error gives a reason and a byte offset, never an
element name, because a sender chooses those (its spec §3.6).

A sender controls all three strings, so a malformed or hostile message can
place arbitrary text in them. Every other diagnostic kind reports a location
and a description of the problem, not the content at that location. The
`serde-hl7-v2` diagnostic wrapper serializes both `path` and `detail`, so
the same three kinds reach any serialized output. Its `RedactedDiagnostic`
is the log-safe counterpart: its `Serialize`, `Debug`, and `Display` all
write only severity, kind, and the redacted path. Logging every warning, or
stripping only the value from `ValueFormat`, therefore still leaves a route
for message text into a log collector.

`Display` for both types reproduces those strings, so
`format!("{error}")`, `error.to_string()`, `{:?}`, `println!`, `panic!`,
`.unwrap()`, `.expect()`, and any logging call you make yourself will
carry a value if the error is one of the kinds above.

**A path is not a value, but it is not nothing.** `OBX[200]-5` says nothing
about a patient. `Diagnostic::path` and the path in an error are safe to log
in a way the detail is not, with one exception: a `SegmentUnknown` path
contains the input segment name.

**What to do about it.** If your logs are less trusted than your message
store — which is usual, because logs are shipped, aggregated, and retained
differently — match on the error and log the parts you want rather than
formatting the whole thing:

```rust
use hl7_core::v2::{Error, FromHl7Text};

match u32::from_hl7_text(&text, "PID-1") {
    Err(Error::BadValue { path, expected, .. }) => {
        // Deliberately drops `found`.
        eprintln!("{path}: expected {expected}");
    }
    Err(error) => eprintln!("{error}"),
    Ok(value) => { /* ... */ }
}
```

**To log a message itself**, mask it first with
[`hl7-2-redact`](../../hl7-2-redact/spec/index.md). By default it keeps the
segment names HL7® defines, which fields were filled in, and the routing fields
of `MSH`. It replaces everything else, and masks the whole message if its header
is damaged. Its §8 lists what can still get through. `hl7 v2 --redact` prints a
message this way in the tree, `--query`, and `--er7`, and prints nothing if the
header is damaged (`hl7-cli/spec/index.md` §2).

The same applies to `Message::validate`: filter on `severity` and `kind`,
log `path`, and treat `detail` as message content.

## What is not defended against

Stated plainly, because a security review will ask and a vague answer is
worse than a limitation:

- **Memory is not zeroed.** `String` and `Vec<u8>` holding message text are
  freed normally when a `Message` drops; the bytes are not overwritten
  first. A core dump, a swap file, or a heap inspection can contain message
  content. No crate here uses `zeroize` or a locked allocator, and adding
  one would not be meaningful while the caller also holds the original
  `&str`.
- **No constant-time anything.** Nothing here is a cryptographic operation,
  and no comparison is timing-hardened.
- **No access control.** These are parsing libraries. Who may read which
  message is entirely the caller's question.
- **No encryption, at rest or in transit.** MLLP is plaintext framing on
  whatever stream you give it; if that stream should be TLS, you supply the
  TLS stream.
- **No de-identification.** Nothing here makes a data set anonymous, and
  nothing is planned that would claim to. `hl7-2-redact` masks a message for a
  log by position. It keeps the fields its policy accepts, whatever is in them,
  so its result can still hold something about a patient. Whether data is
  anonymous is a judgement about that data, for a person to make.
- **No audit trail.** Nothing records that a message was read. If your
  environment requires an access log, that is above this layer.

## The command-line tools

The `hl7` binary, from `hl7-cli` — `hl7 v2`, `hl7 fake`, and the
`hl7 convert` subcommands — does what you point it at and nothing else:
read a named file or standard input, write a named file or standard
output, exit. No config file is searched
for, no environment variable is consulted, and no history is kept. The one
temporary file is the new version of an output file that already exists: it
sits beside that file, with the same permissions, for as long as the write
takes, so that a failed write cannot destroy the only copy of a message. If the
process is killed at that moment, a `.hl7-<process id>.tmp` file can be left
behind, and it holds message text. `hl7 fake` reads nothing at all: its messages come
from a seed, yours or a random one it prints on standard error, are marked as test traffic (MSH-11 `T`), and carry only
made-up names and identifiers (`hl7-fake/spec/index.md` §3–§4).

Two ordinary shell hazards are worth naming anyway, because they are how
PHI most often leaks from a command line and neither is something a program
can prevent:

- **Shell history.** A message passed as a command-line argument lands in
  `~/.zsh_history`. Pipe it or redirect from a file instead.
- **Terminal scrollback and screen sharing.** Output printed to a terminal
  persists in the scrollback buffer, and in whatever recording of the
  session exists.

## The transports

Both transport crates are deliberately narrower than they sound.

`hl7-2-mllp` implements MLLP framing over a `Transport` — a trait for any
byte stream. It does not open, bind, connect, or configure anything. The
caller passes a `TcpStream`, a TLS stream, a Unix socket, or a test buffer.
So the security properties of the connection are the caller's, and MLLP by
itself provides no confidentiality, integrity, or authentication. That is a
property of MLLP as specified, not a shortcut taken here.

A `Framer` and an `IoTransport` hold message bytes, and their `Debug` forms
write none of them. An `IoTransport` does write its stream in whatever form the
stream's own `Debug` gives, so a stream that holds bytes, such as a
`Cursor`, shows them. The listener example logs a segment count and fixed
error text, never a value from a message.

`hl7-2-soap` builds and parses SOAP envelopes. It contains no HTTP client
and no HTTP server; its only dependency is the shared XML reader. You do
the HTTP with whatever your organization has approved.

A receiver's SOAP fault and status text are the peer's words, and a fault
string often echoes the content it refused. `response::evaluate` in
`hl7-2-soap` and `hl7-3-soap` returns that text in `Outcome::Rejected`;
`response::evaluate_correlated` (and `hl7_3_soap`'s
`response::evaluate_correlated_with_root`) returns fixed reasons only, so its outcome
is the one to log.

The practical consequence for a deployment review: the network posture of a
system built on these crates is decided entirely by the code around them,
which is where a reviewer should look.

## This project's own data

- **Every sample, test fixture, and benchmark input in this repository is
  synthetic.** There is no real patient data anywhere in the history, and
  none may be added — including in an issue, a pull request, a test that
  reproduces a bug, or a benchmark corpus.
- **Benchmark inputs are either generated in code** (`hl7-core/benches/parse.rs`,
  and most of the conversion crates' `benches/convert.rs`) **or are this
  repository's own synthetic sample files**, compiled in with `include_str!`
  — `hl7-2-from-xml-into-er7` and `hl7-2-from-json-into-er7` read
  `samples/orm_o01.*` that way. Either way the input is in the repository
  and reviewable. There is no external corpus, no downloaded fixture, and
  no benchmark that reads whatever happens to be on the machine.
- **Generated test messages are synthetic by construction.** `hl7-fake`
  (and `hl7 fake`, built on it) makes messages from a seed alone:
  MSH-11 is `T`, the processing ID for test traffic; facilities and the
  record-number assigning authority are `SYNTHETIC`; names and addresses
  are word-list combinations; telephone numbers are in the 555-01xx range
  reserved for fiction. No value is read from a record
  ([`hl7-fake/spec/index.md`](../../hl7-fake/spec/index.md) §3–§4).
- **Reports must be redacted.** [`CONTRIBUTING.md`](../../CONTRIBUTING.md)
  says how: keep the structure, replace the values. Structure is what
  reproduces a parsing bug; names and identifiers are not.
- **The website sets no cookies, runs no analytics, and loads no
  third-party script.** It is a static site on GitHub Pages; its stylesheets
  and fonts are served from the same origin. The two `localStorage` keys
  remember the theme (`hl7-rust-theme`) and text size (`hl7-rust-text-size`).
- **The browser inspector is for synthetic input only.** Load the static
  WebAssembly module from this site. No message or result goes into a
  request, URL, log, storage API or share action. Disable spell checking
  and form autocomplete. Bind values as text and report parse failures
  without echoing input. Editing discards the previous result and clearing
  removes the input as well. These controls do not protect against browser
  extensions, screenshots or someone looking at the screen.

If real patient data does reach an issue, a pull request, or a commit, say
so at <joel@joelparkerhenderson.com> and it will be handled as an incident:
removed, and the history rewritten if it landed in one.

## If you are reviewing this for a deployment

The five things a review usually wants, with where to check each:

1. **Dependency surface.** `cargo tree -p hl7-core` — two crates, `er7-core` and
   `hl7-2-xml-lite-helper`, both dependency-free. Add `--all-features` to see what `derive` pulls in at
   compile time. `cargo tree -p serde-hl7` shows the one crate the opt-in
   Serde bridges add, `serde`.
2. **No network or filesystem access from message parsers or converters.**
   Grep the sources for `std::net`, `std::fs`, and `std::env`; they appear
   only in the CLI (`hl7-cli`), with two exceptions that touch no messages: a
   `std::net::TcpListener` inside a rustdoc usage example in
   `hl7-2-mllp/src/lib.rs`, not runtime code; and
   `hl7-2-from-xsd-into-json-dictionary`'s library, which reads the XSD
   schema files you name because reading them is that crate's entire
   purpose (see [What the libraries never do](#what-the-libraries-never-do)
   above).
3. **No logging.** Grep the manifests for `log` and `tracing`.
4. **What can appear in an error.**
   [Where a value can escape](#where-a-value-can-escape) above, then
   `hl7-core`'s `src/lib.rs` `Error` enum and `src/validate.rs` `Diagnostic`.
5. **Licensing.** MIT, Apache-2.0, BSD-3-Clause, GPL-2.0-only, GPL-3.0-only, OGL-UK-3.0, or
   CC-BY-SA-4.0, at your option — the same seven in every crate, byte for
   byte.

What this project cannot give you is a HIPAA, GDPR, or MDR attestation. A
library is not a covered entity and does not have a compliance posture; the
system you build around it does. What is offered instead is that every
claim on this page is a property of the code that you can verify yourself
in an afternoon.

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
