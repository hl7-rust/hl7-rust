# hl7 examples

> HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.

A cookbook for the `hl7` command. The files named here are the samples in
this workspace (`hl7-core/samples/` and the converters' `samples/`), or ones
`hl7 fake` makes; none holds patient data. Every option is in
`hl7 <subcommand> --help`; the contract is [`spec/index.md`](spec/index.md).

## Start with test data

```sh
# 1000 messages, every type in turn, new ones each run.
hl7 fake --count 1000 > feed.hl7

# The same 1000 every time.
hl7 fake --count 1000 --seed 42 > feed.hl7

# Choose the types: admissions only, or orders and results in turn.
hl7 fake --type ADT^A01 --count 1000 > adt.hl7
hl7 fake --type ORM^O01 --type ORU^R01 --count 300 -o lab.hl7

# For an older interface: messages for release 2.3. Use _ for ^ if your
# shell treats ^ specially.
hl7 fake --type oru_r01 -v 2.3 --count 50 > results-23.hl7
```

Without `--seed`, the seed is printed on standard error, so any run can be
repeated by adding it: `hl7: seed 7; add --seed 7 to repeat this run`.

On a terminal, each segment is on its own line; a file or a pipe gets ER7.
Every generated message has MSH-11 `T` (test traffic), facilities called
`SYNTHETIC`, control IDs `SYN00000001` and on, and made-up names and
numbers — see [`hl7-fake`](../hl7-fake/README.md).

## Look at a message

```sh
hl7 v2 message.hl7                 # the tree, grouped by message structure
hl7 v2 --paths message.hl7         # ... with the path that reads each value
hl7 v2 --flat message.hl7          # segments in file order, no groups
hl7 fake | hl7 v2              # standard input works everywhere
```

Show a message to someone without showing the patient. The sender, receiver,
date, type, and version stay; every other value is `***`, in the tree, `-q`,
and `-e`. This masks by position, and is not de-identification.

```sh
hl7 v2 --redact message.hl7
hl7 v2 --redact -e feed.hl7 > shape.txt
```

## Pull values out

```sh
hl7 v2 -q PID-5.1 message.hl7      # family name
hl7 v2 -q PID-3.1 batch.hl7        # one line per message in a batch
hl7 v2 -q OBX-5 results.hl7        # every observation value, one per line
hl7 v2 -q 'OBX[2]-5' results.hl7   # the second OBX's value

# Count messages by type in a feed.
hl7 v2 -q MSH-9.1 feed.hl7 | sort | uniq -c
```

## Check messages

```sh
hl7 v2 --check message.hl7         # diagnostics, or "ok"; exit status 2 on an error
hl7 v2 --check --redact feed.hl7   # the same, with no message text in the output
```

In a Bash build script, fail if generation or validation fails. The seed
on standard error lets you reproduce the feed.

```bash
set -o pipefail
hl7 fake --count 1000 | hl7 v2 --check --redact > /dev/null || {
  echo "message generation or validation failed" >&2
  exit 1
}
```

## Modify a message

```sh
# Set, null, and write the result back as ER7. Edits apply in the order given.
hl7 v2 -s PID-8=F -s PV1-2=O -n PID-13 -e message.hl7 > edited.hl7

# Refuse to write anything that would not validate.
hl7 v2 --strict -s MSH-12=2.5 -e message.hl7
```

## Vendor dialects

```sh
# Build a dictionary from a site's v2.xml schemas, as a delta over 2.5.
hl7 convert xsd-to-dictionary --inherits 2.5 --name "Site ADT" schemas/ -o site.json

# Then read, check, and convert through it.
hl7 v2 -d site.json --check message.hl7
hl7 convert er7-to-json -d site.json message.hl7
```

## Convert

```sh
hl7 convert er7-to-json message.hl7 > message.json
hl7 convert er7-to-json --compact feed.hl7          # one JSON document per line
hl7 convert er7-to-xml message.hl7 > message.xml
hl7 convert json-to-er7 message.json
hl7 convert xml-to-er7 -t lf message.xml            # newline-terminated segments, for reading

# A round trip, to check a converter against your messages: one message a file.
# Both sides get one segment a line, so line endings are not differences.
tr '\r' '\n' < message.hl7 | grep . > before.txt
hl7 convert er7-to-json message.hl7 | hl7 convert json-to-er7 -t lf --trailing-terminator | diff before.txt -
```

A difference that remains can be one the conversion documents: it drops blank
repetitions and trailing empty fields and components.

## Exit status

| status | meaning |
|---|---|
| 0 | success |
| 1 | reading, parsing, converting, or writing failed; the reason is on standard error as `hl7: error: …` |
| 2 | a usage error (clap's message on standard error), or `hl7 v2 --check` found an error |
