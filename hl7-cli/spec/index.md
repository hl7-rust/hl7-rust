# Specification: the `hl7` command

This is the single source of truth for what the `hl7` command does. It is
the contract a script can rely on; `README.md` summarizes it. Every rule
here is exercised by a test in `tests/main.rs` (§6).

## 0. Relationship to the rest of the family

`hl7-cli` is the only crate in the workspace that ships a binary. The
libraries — `hl7-core`, `hl7-fake`, and the five conversion crates — have no
command line and no argument parser, so a program that depends on one of
them never compiles `clap`. This crate holds no HL7® knowledge of its own:
every subcommand parses its arguments, calls one library, and writes what
the library returns. Where a rule below is about *what* is produced (a tree,
a JSON key, a generated value), the library's own specification is
normative and this one only says how the command reaches it.

```
hl7-cli (the `hl7` binary, clap)
  |-- hl7 v2         -> hl7-core, and hl7-2-redact for --redact
  |-- hl7 fake   -> hl7-fake
  +-- hl7 convert    -> hl7-2-from-er7-into-json, hl7-2-from-er7-into-xml,
                        hl7-2-from-json-into-er7, hl7-2-from-xml-into-er7,
                        hl7-2-from-xsd-into-json-dictionary
```

The binary calls `hl7_cli::run()`, also available as `hl7::cli::run()` with
the umbrella's `cli` or `full` feature. The function reads the process's
arguments and uses the same files and standard streams as the command.
It returns `std::process::ExitCode` after dispatch. Help, version, and
usage errors exit the calling process through clap.

## 1. The command

```
cargo install hl7-cli

hl7 v2 [OPTIONS] [FILE]
hl7 fake [OPTIONS]
hl7 convert er7-to-json | er7-to-xml | json-to-er7 | xml-to-er7 | xsd-to-dictionary [OPTIONS] ...
```

Arguments are parsed by `clap`, with its default features off: no colour,
no terminal detection for its own messages, and no environment variable is read. `hl7` with no
subcommand prints its help and is a usage error. `-h, --help` and
`-V, --version` work at every level and print to standard output.

**Input and output.** Every subcommand that reads takes at most one input
operand, read as a file, or standard input when it is absent or `-`; a
second operand, `-` included, is a usage error, failing before any input is
read or output file is opened. `-o, --output FILE` writes to FILE instead of
standard output; `-` is standard output. Nothing else is read or written: no config file and no
history (see [`spec/phi/index.md`](../../spec/phi/index.md)).

**An existing output file is replaced whole or not at all.** FILE may be the
input. `hl7 v2` and `hl7 convert` write the result to a new file beside it,
`.hl7-<process id>.tmp`, and rename that over it. Only the owner can open the
new file until it has the same permissions as FILE. If anything fails, the new
file is removed and the old one is as it was. If the process is killed at that
moment, the new file can be left behind. A file left that way is not touched
and does not block a later write: the next name is tried,
`.hl7-<process id>-<number>.tmp`, up to 100 names. The folder
must allow new files. A read-only file is refused, a symbolic link still points
to its file, and anything that is not an ordinary file, such as `/dev/null`, is
written to directly. `hl7 fake`, which reads nothing, writes to FILE as it goes.

**ER7 on a terminal.** HL7 ends a segment with `\r`, which on a terminal
makes each segment overwrite the one before it. So when standard output is a
terminal and there is no `-o`, `hl7 v2 --er7`, `hl7 fake`, and the two
conversions to ER7 print each segment on its own line, whatever terminator
was asked for, and a blank line after each message or document. A file or a
pipe gets exactly what the rest of this document says.

**A message cannot control the terminal.** Control characters, other than a
tab, and the characters that reorder text (U+202A to U+202E, U+2066 to U+2069)
are shown escaped, such as `\u{1b}`, so that a value can neither send the
terminal a command nor appear as something else. The tree, `--check`, and
messages on standard error always do this, line breaks inside a value included,
so one value is one line. Everything else does it only on a terminal; a file or
a pipe gets the characters themselves. The marks U+200E and U+200F are not
escaped, because ordinary right-to-left text uses them.

A file name or another argument that a message on standard error quotes is
escaped the same way, line breaks included, so it cannot add a line of its
own. This covers usage errors too.

**Exit status.**

| status | when |
|---|---|
| 0 | success, including `--help` and `--version`; also `hl7` with no arguments, which prints what `--help` prints on standard output |
| 1 | reading, parsing, converting, editing, or writing fails, with a message on standard error prefixed `hl7: error:` |
| 2 | a usage error — an unknown subcommand or option, a missing or malformed option value, a second input — reported by `clap` on standard error with nothing on standard output; also `hl7 v2 --check` (without `--strict`) finding an error (§2) |

2 is `clap`'s own usage-error status, kept rather than remapped. When `--check` writes to standard output, diagnostics there distinguish
failed validation from a usage error. With `-o FILE`, diagnostics go to
FILE and both cases leave standard output empty. A usage error leaves
FILE untouched and prints the error on standard error.

## 2. `hl7 v2` (`src/v2.rs`)

Read, query, check, and modify HL7 v2 messages through `hl7-core` (its
specification is normative for the tree, paths, validation, and edits).
Input may hold one message, several, or a batch; each is handled
separately (`hl7-core` §9). A headerless fragment is an input error,
including after a batch trailer. The ER7 converters follow the same rule.
If `"` is a delimiter, `--null` fails without writing output (§1).

Output — the first one given wins, and the default is `--tree`; giving the
same option twice keeps its last value and its last place in that order:

| option | prints |
|---|---|
| `-t, --tree` | the message as an indented tree (`hl7-core` §4) |
| `-q, --query PATH` | every value at PATH, one per line |
| `-c, --check` | validation diagnostics (`hl7-core` §8), or `ok` |
| `-e, --er7` | the message back as ER7 |

Options: `-s, --set PATH=VALUE` and `-n, --null PATH` (both repeatable) edit
before printing, in the order given on the command line; `--set` without
`=` is a usage error. `-v, --hl7-version VER` forces a release (2.1 ...
2.9; anything else is a usage error); `-d, --dictionary FILE` reads through
a schema (`hl7-core` §5), and a dictionary that cannot be read or loaded is a
failure (1); `-f, --flat` suppresses grouping; `-p, --paths` shows each
node's path; `-S, --strict` fails on a validation error; `-R, --redact`
keeps message text out of whatever is printed. The tree and `--er7` show the
message as `hl7-2-redact`'s `routing_metadata` policy masks it: the sender,
receiver, date, type, processing ID, and version in `MSH` are kept, and every
other value is `***` (`XXX` when `*` is one of the message's delimiters).
`--query` prints a kept value as it is, `***` for each hidden one, and an empty
one as empty, so the number of lines is unchanged. A message whose header that
crate cannot read safely is an error, and none of it is printed. Masking is not
de-identification: a kept field shows whatever the sender put there, and the
shape of the message still shows. The masked message is for reading, not for
sending. `--check` prints
`Diagnostic::redacted()` lines (`hl7-core` §8.0), a `--strict` failure lists
its errors the same way, and any other parse error says only that parsing
failed (`message N: cannot parse (details withheld by --redact)`).
`--strict` validates the input and, when there are edits, re-parses and
validates the edited message under the same options (including any edited
`MSH-12` release or `--hl7-version` / `--dictionary` override) before
printing. After edits, non-strict `--check` also reads the edited ER7
under the same options. An unreadable or missing release fails parsing
(status 1). Validation errors in a readable message give status 2.

The batch segments `FHS`, `BHS`, `BTS`, and `FTS` belong to no message, so
`--er7` leaves them out. It then says so on standard error, with a line
prefixed `hl7: warning:`; the exit status does not change.

Successive trees are separated by a blank line; the value and ER7 outputs
are not, so they can be piped into another tool.

Exit status as §1: 1 for a parse error, including a `--strict` validation
failure, since strict mode turns a validation problem into a parse error;
2 when `--check` (without `--strict`) finds an error, not only warnings,
while still parsing and rendering successfully.

## 3. `hl7 fake` (`src/fake.rs`)

```
hl7 fake [--type TYPE]... [--count N] [--seed SEED] [-v VER] [-o FILE]
```

Writes synthetic test messages made by `hl7-fake`, whose specification
is normative for what is in them: fixed by the seed, marked as test
traffic (MSH-11 `T`), and with made-up names and identifiers.

- `--type TYPE` is `ADT^A01`, `ADT^A04`, `ADT^A08`, `ORM^O01`, or
  `ORU^R01`, also accepted with `_` for `^` and in any case. It may be
  repeated; successive messages take the given types in turn. The default
  is all five, in that order.
- `--count N` writes N messages, at least 1; the default is 1.
- `--seed SEED` is an unsigned 64-bit number. The same seed and the same
  other options give the same bytes from the same build. Without it, every run
  takes a new random seed and names it on standard error, before the first
  message: `hl7: seed N; add --seed N to repeat this run`. Standard output and
  FILE hold only messages, and with `--seed` nothing is written to standard
  error. A closed standard error does not stop the run.
- `-v, --hl7-version VER` writes messages for that release; the default
  is 2.5.

Output to a file or a pipe is what `hl7 v2 --er7` prints: each message's
ER7, `\r` between segments, followed by `\n`, so `hl7 fake --count 100 | hl7 v2 --check`
reads it straight back; on a terminal, see §1. Messages are written as they are made, so a large
count does not have to fit in memory.

## 4. `hl7 convert` (`src/convert.rs`)

Each conversion reads its input, calls its library, and writes the result.
The libraries' specifications are normative for the conversions themselves.

### 4.1 `hl7 convert er7-to-json`

`hl7-2-from-er7-into-json`. Input holds one or more ER7 messages, split
per that crate's §5; each converts independently, and a failure on any one
aborts the run (1, naming the message's 1-based position). Output documents
are joined with a single `\n`: in the pretty-printed default each document
already ends in a newline, so the join reads as a blank line; with
`--compact` it reads as one newline. Each is its own JSON document; the
output as a whole is not one JSON value when there is more than one message.

The batch segments `FHS`, `BHS`, `BTS`, and `FTS` belong to no message, so no
document holds them. When the input has any, both ER7 converters say so on
standard error after writing, with the warning of §2; the output and the exit
status do not change.

- `--flat` forces flat rendering for every message.
- `-d, --dictionary FILE` reads the file as UTF-8 and passes the text and path
  to `hl7_core::v2::Dictionary::from_json`. It applies to every message, including
  with `--require-order`. A read or dictionary error names the path and
  fails (1) before writing output.
- `--require-order` fails the run (1, naming the message) when a message's
  JSON cannot keep its segments in their original order (that crate's §3.1).
  Nothing is written for the failed message.
- `--compact` emits compact JSON instead of pretty-printed.

### 4.2 `hl7 convert er7-to-xml`

`hl7-2-from-er7-into-xml`. Input is split and converted as for §4.1, the
batch warning included, and the documents are joined with a blank line.

- `--flat` forces flat rendering for every message.
- `-d, --dictionary FILE` converts against that JSON dictionary instead of the
  bundled v2.5 tables (that crate's §4a); a read or load failure aborts the
  run (1).
- `--schema-shape` sets `Options::schema_shape`, so the dictionary also
  decides what the document contains (that crate's §4a).

### 4.3 `hl7 convert json-to-er7` and `hl7 convert xml-to-er7`

`hl7-2-from-json-into-er7` and `hl7-2-from-xml-into-er7`. Input holds one
converted-JSON or v2.xml document.

- `-t, --terminator <cr|lf|crlf>` chooses the segment terminator; `cr` (a
  bare carriage return) is the default and the only terminator HL7 permits
  on the wire. Any other value is a usage error.
- `--trailing-terminator` ends the last segment with a terminator too,
  which the default does not (`er7` spec §6.1).

### 4.4 `hl7 convert xsd-to-dictionary`

```
hl7 convert xsd-to-dictionary [OPTIONS] <DIRECTORY>
```

`hl7-2-from-xsd-into-json-dictionary`. The directory operand is required.
`--name`, `--version-id`, `--inherits`, `--alias CODE_TRIGGER=ID`
(repeatable; both sides non-empty, else a usage error) and `--structure ID`
(repeatable) set the corresponding `Options`. `--version-id` is spelled
that way because `-V, --version` is the program's own version. `--inherits`
takes a release `hl7-core` knows, such as `2.5`; any other value is a usage
error, since the dictionary written with it could not be loaded. Nothing is
written to the output file when conversion fails.

## 5. Limitations

- **One binary.** The six commands that used to ship with the libraries
  (`hl7-v2`, `hl7-2-from-er7-into-json`, and the rest) are subcommands of
  `hl7` now; there are no aliases under the old names.
- **Messages are read whole.** `hl7 v2` and `hl7 convert` read all their
  input before writing; only `hl7 fake` streams.

### 5.1 Migrating scripts

The six former binary names map to the subcommands in the README's
migration table. Install `hl7-cli` once and pass the subcommand before
the old arguments. Usage errors have status 2 (§1). The Bash build
example must fail if either generation or validation fails.

## 6. Traceability

| § | rule | test |
|---|---|---|
| 1 | `-o -` is standard output | `top_level::a_dash_is_standard_output` |
| 1 | an existing output file is replaced whole or not at all | `output::tests` (in `src/output.rs`), `v2::a_file_can_be_edited_in_place` |
| 1 | a failure is status 1 even when standard error is closed | `top_level::a_closed_standard_error_keeps_the_exit_status` |
| 1 | a terminal gets one segment per line; a file or pipe gets ER7 | `terminal::tests` (in `src/terminal.rs`), `top_level::a_real_terminal_gets_separate_lines` (Linux and macOS with `script`) |
| 1 | a file name or argument on standard error stays on its line | `top_level::a_file_name_cannot_add_a_line_to_standard_error` |
| 1 | the new file is private, and a leftover one does not block a write | `output::tests` (in `src/output.rs`) |
| 1 | a message cannot control the terminal | `terminal::tests` (in `src/terminal.rs`), `v2::a_message_cannot_control_the_terminal` |
| 1 | every command in `--help`, `EXAMPLES.md`, and `README.md` is accepted | `tests::every_documented_command_is_accepted` (in `src/lib.rs`) |
| 1 | subcommands, help, version, and usage errors at the top level | `top_level::the_command_lists_its_subcommands_and_needs_one` |
| 1, 2 | usage errors exit 2 with nothing on standard output; run-time failures exit 1 | `v2::the_cli_reports_bad_usage_without_a_stack_trace`, `v2::the_cli_rejects_missing_or_invalid_option_values`, `v2::the_cli_reports_an_unknown_option_and_hides_paths_unless_asked` |
| 1 | a second input is refused before anything is read or written | `v2::the_cli_rejects_a_second_input_when_one_is_stdin`, `xml_to_er7::a_second_input_is_an_error_even_when_it_is_a_dash` |
| 2 | tree, query, check, ER7, edits, batches, dictionaries | `v2::the_cli_prints_a_tree_by_default`, `v2::the_cli_queries_sets_and_checks`, `v2::the_cli_reads_a_batch_and_a_dictionary`, `v2::the_cli_renders_a_v26_acknowledgement`, `v2::the_cli_exercises_remaining_options_and_file_io`, `v2::the_cli_takes_a_file_name_without_a_separator` |
| 2 | failed validation writes diagnostics to the chosen file | `v2::the_cli_exercises_remaining_options_and_file_io` |
| 2 | check uses the edited release | `v2::check_uses_the_edited_release` |
| 2 | strict mode checks edits and header release changes | `v2::strict_mode_also_checks_what_the_edits_wrote`, `v2::strict_mode_revalidates_header_and_release_edits`, `v2::edits_are_only_validated_in_strict_mode` |
| 2 | `--er7` warns when it leaves out batch segments | `v2::er7_output_warns_when_batch_segments_are_left_out`, `v2::tests::retained_envelope_lines_do_not_trigger_a_warning` |
| 2 | `--redact` keeps message text out of check output and errors | `v2::redact_keeps_message_text_out_of_check_output_and_errors` |
| 2 | `--redact` masks the tree, `--query`, and `--er7`, or prints nothing | `v2::redact_masks_the_tree_queries_and_er7`, `v2::redact_refuses_what_it_cannot_mask` |
| 3 | the same seed gives the same output | `fake::the_cli_fakes_the_same_messages_for_the_same_seed` |
| 3 | without `--seed`, runs differ, and the seed each one names repeats it | `fake::a_run_without_a_seed_is_new_and_names_the_seed_that_repeats_it`, `fake::a_closed_standard_error_does_not_stop_a_run_without_a_seed` |
| 3 | without `--type`, every type is taken in turn | `fake::the_cli_fakes_every_type_in_turn_unless_told_which` |
| 3 | generated messages take the types in turn and read back | `fake::the_cli_fakes_test_messages_that_read_back` |
| 3 | fake's usage errors and output file | `fake::the_cli_fake_rejects_bad_usage_and_writes_files` |
| 3 | a failed write, inside the loop or at the final flush, exits 1 | `fake::the_cli_fake_reports_a_failed_write_while_generating_or_at_the_end` |
| 5.1 | Former command replacements and the Bash build example | `top_level::migration_table_commands_run`, `top_level::build_example_propagates_failures` |
| 4.1 | Default v2.5 dictionary and typed keys | `er7_to_json::default_dictionary_names_v25_components` |
| 4.1 | er7-to-json options, files, and errors | `er7_to_json::cli_contract_covers_success_and_argument_errors`, `er7_to_json::cli_reads_and_writes_named_files`, `er7_to_json::the_cli_takes_a_file_name_without_a_separator`, `er7_to_json::converts_against_a_supplied_dictionary_and_cli_flag` |
| 4.1 | `--require-order` fails only when order would be lost | `er7_to_json::require_order_fails_the_cli_only_when_order_would_be_lost`, `er7_to_json::grouped_adt_roles_across_a_visit_lose_order` |
| 4.1, 4.2 | batch segments left out of the documents are reported | `er7_to_json::batch_segments_that_are_left_out_are_reported`, `er7_to_xml::batch_segments_that_are_left_out_are_reported` |
| 4.2, 4.3 | XML round-trip limitations | `top_level::xml_round_trip_limitations` |
| 4.2 | er7-to-xml options, files, and errors | `er7_to_xml::cli_contract_covers_success_and_argument_errors`, `er7_to_xml::cli_uses_a_dictionary_and_output_file`, `er7_to_xml::the_cli_takes_a_file_name_without_a_separator` |
| 2, 4 | Malformed batch fragments and dictionary errors stop output | `top_level::invalid_input_does_not_replace_output` |
| 2, 4 | Quote delimiters preclude nulls | `top_level::quote_delimiters_keep_literal_data` |
| 4.1–4.3 | Nulls retain their level in both round trips | `top_level::nested_nulls_keep_their_level` |
| 4.3 | json-to-er7 and xml-to-er7 options, files, and errors | `json_to_er7::cli_contract_covers_success_and_argument_errors`, `json_to_er7::cli_reads_and_writes_named_files`, `json_to_er7::the_cli_takes_a_file_name_without_a_separator`, `xml_to_er7::cli_converts_the_same_sample_from_a_file_and_stdin`, `xml_to_er7::cli_options_output_and_usage_errors_are_covered` |
| 4.4 | `--inherits` names a known release | `xsd_to_dictionary::inherits_must_name_a_known_release` |
| 4.4 | xsd-to-dictionary options and errors | `xsd_to_dictionary::cli_contract_covers_conversion_and_argument_errors`, `xsd_to_dictionary::the_command_line_names_what_is_wrong_with_an_argument` |

---

HL7®, and FHIR® are the registered trademarks of Health Level Seven International and their use of these trademarks does not constitute an endorsement by HL7.
