# Specification: `hl7-fake`, synthetic HL7® v2 messages

This is the single source of truth for what this crate makes. Every rule
here is exercised by a test (§6). `README.md` summarizes it.

## 0. Relationship to the rest of the family

`hl7-fake` is a library: it builds messages with `hl7-core`'s `Builder` and
returns them as `hl7_core::v2::Message`, so everything `hl7-core` does — paths,
validation, rendering — applies to them. It has no command line; `hl7
fake`, in `hl7-cli` (that crate's §3), is the one built on it. It adds
two dependencies of its own: `fake`, for names and addresses, and `rand`,
for the seeded generator. Neither reaches a crate that does not depend on
`hl7-fake`.

## 1. API (`src/lib.rs`)

- `Generator::new(seed, version)` — a generator for messages of release
  `version` (any `hl7_core::v2::Version`, 2.1 ... 2.9), seeded with a `u64`.
- `Generator::message(kind)` — the next message, of type `kind`. It
  returns `Result<Message, hl7_core::v2::Error>`: an error would be a defect in
  `hl7-core`'s bundled dictionaries, and is reported rather than a panic.
- `Generator::count()` — how many messages it has made, which is the number
  in the last control ID.
- `Generator::seed()` and `Generator::version()` — what it was made with,
  for reporting a failure so it can be repeated.
- `Generator::messages(kinds)` — an endless iterator of messages taking
  `kinds` in turn (the first is `kinds[0]`), drawing from the same sequence
  as calling `message` by hand; an empty `kinds` yields nothing.
- `Kind` — `AdtA01`, `AdtA04`, `AdtA08`, `OrmO01`, `OruR01`: the trigger
  events whose message structures `hl7-core` bundles (`hl7-core` §11). `Kind::ALL`
  lists them; `name()` and `Display` give `ADT^A01`; `FromStr` reads that,
  or `ADT_A01` for shells where `^` is special, in any case, and anything
  else is `UnknownKind`.

## 2. Deterministic

The same seed, release, and sequence of `message` calls give the same
messages from the same build. Nothing reads the clock, the environment, or
the operating system's random source: every value comes from one ChaCha8
generator seeded with the seed. ChaCha8 is named rather than `rand`'s
`StdRng` because its output for a seed is fixed, where `StdRng`'s algorithm
may change between `rand` releases. The promise is per build, not forever:
`fake`'s word lists can change between its releases, and the `Cargo.lock`
of whatever is built pins the one in use.

## 3. Never mistakable for production traffic

Every message has processing ID `T` (MSH-11), sending application
`HL7-FAKE` and facility `SYNTHETIC` (MSH-3, MSH-4), receiving
application `RECEIVER` and facility `SYNTHETIC` (MSH-5, MSH-6), and control
ID `SYN` followed by the message's 1-based number in its generator, eight
digits or more (`SYN00000001`, MSH-10). The number stops at `u64::MAX`.

## 4. Names and identifiers are made up

No value comes from a record. Names and addresses are drawn at random from
`fake`'s English word lists and combined independently, so any resemblance
to a real person is a coincidence of common words, never a copy. Medical
record numbers are random nine-digit numbers whose assigning authority is
`SYNTHETIC` (PID-3.4, identifier type `MR`), so they cannot collide with a
real facility's numbering. ZIP codes have five digits. Telephone numbers are in 555-0100 to 555-0199,
the North American range reserved for fiction. Birth dates fall between
1930 and 2020, and message and observation times in 2026. This is the
workspace rule that every sample is synthetic
([`spec/phi/index.md`](../../spec/phi/index.md), *This project's own data*)
applied to generated data.

## 5. Well formed

| kind | segments |
|---|---|
| `ADT^A01`, `ADT^A04`, `ADT^A08` | `MSH EVN PID PV1` |
| `ORM^O01` | `MSH PID PV1 ORC OBR` |
| `ORU^R01` | `MSH PID PV1 OBR OBX…` |

MSH-9 carries the code, trigger, and (from 2.3.1) structure ID that
`Builder::message_type` writes. An `ORM^O01` orders, and an `ORU^R01`
reports, a randomly chosen panel — lipid (LOINC 24331-1), basic metabolic
(51990-0), or complete blood count (58410-2) — with one numeric (`NM`)
`OBX` per analyte carrying its LOINC code, units, a typical adult reference
range, and an abnormal flag (`L`, `N`, or `H`) that agrees with the value.
Values are drawn from a range wider than the reference range, so some are
flagged. A result's observation time (OBR-7, OBX-14) is never later than
the message's time (MSH-7). The ranges make test data look realistic; they are not clinical
reference. Every message parses and validates with no `Severity::Error`
diagnostic under its release (`hl7-core` §8).

## 6. Traceability

| § | rule | test |
|---|---|---|
| 1 | kinds read with a caret or an underscore, in any case | `kinds_read_with_a_caret_or_an_underscore` |
| 1 | seed and release accessors; `messages` takes kinds in turn | `a_generator_reports_its_seed_and_release_and_iterates_kinds_in_turn` |
| 2 | the same seed gives the same messages; a different seed does not | `the_same_seed_gives_the_same_messages` |
| 3, 4 | test traffic, synthetic identifiers, fictional telephone numbers and dates | `messages_are_marked_as_test_traffic_and_made_up` |
| 4 | ZIP codes have five digits | `zip_codes_have_five_digits` |
| 5 | each kind's segments, structure, and observations | `each_kind_has_its_structure_and_segments`, `tests::decimals_read_tenths` |
| 3 | numbering stops at `u64::MAX` | `tests::numbering_stops_at_the_largest_number` |
| 5 | every kind validates under every release | `every_kind_validates_under_every_release` |
| 5 | each abnormal flag agrees with its value and reference range | `abnormal_flags_agree_with_the_value_and_reference_range` |
| 5 | results are not observed after the message is sent | `results_are_observed_no_later_than_they_are_sent` |

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
