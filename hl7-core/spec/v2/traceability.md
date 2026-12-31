[`hl7-core` specification](index.md) → §13 Traceability

## 13. Traceability

This table names the tests that exercise each section. §12, the command
line, is `hl7-cli`'s, and so are its tests (`hl7-cli/spec/index.md` §6).

Unit tests live in their module's `#[cfg(test)] mod tests`; integration
tests in `tests/main.rs`, property tests (proptest, generated inputs that
shrink to a minimal failing case) in `tests/main/properties.rs`; derive tests in
`../hl7-2-derive/tests/main.rs`.

| § | rule | test |
|---|---|---|
| 2.1 | input normalization | `tests::normalizes_before_parsing` |
| 2.2 | only a bad header fails | `tests::maps_er7_errors_onto_this_crates_type` |
| 3.1 | dictionary format, structure shorthand | `dictionary::tests::reads_structures_including_the_string_shorthand` |
| 3.1–3.2 | dictionary member names and duplicate positions | `integration::dictionary_errors_identify_the_unexpected_member`, `dictionary::tests::a_name_stated_twice_is_an_error_naming_it` |
| 3.2 | list replaces, object overrides positions | `dictionary::tests::a_sparse_delta_restates_one_position_and_keeps_the_rest` |
| 3.3 | `inherits`: replace, remove, inherit | `dictionary::tests::a_delta_adds_removes_and_inherits`, `dictionary::tests::layering_over_an_explicit_base_ignores_inherits` |
| 3.4 | every bundled release loads and reads | `version::tests::bundled_dictionaries_all_load`, `integration::every_bundled_release_reads_a_message_that_declares_it`, `integration::a_release_difference_changes_how_a_field_reads` |
| 3.4 | the added v2.5 segments are typed and follow the release | `integration::the_segments_added_to_v2_5_are_typed_and_follow_the_release` |
| 3.4, 8 | MSH-7 changes from TS to DTM | `integration::message_timestamp_follows_the_declared_release` |
| 3.4 | MRG-6 uses CX and MRG-7 uses XPN | `integration::mrg_6_and_mrg_7_use_their_v25_types` |
| 3.5 | release choice and nearest-older fallback | `version::tests::falls_back_to_the_nearest_older_release`, `message::tests::reads_the_version_from_msh_12`, `message::tests::rejects_an_absent_empty_or_unreadable_msh_12`, `tests::forcing_a_version_overrides_the_header`, `integration::rejects_malformed_release_numbers_before_selecting_a_dictionary` |
| 4.1 | structure ID, aliases, MSH-9.3 | `message::tests::reads_version_and_structure_off_the_header` |
| 4.2 | node names, typed and positional | `generic::tests::names_known_types_after_the_type_and_the_rest_positionally` |
| 4.2 | every node carries its path | `generic::tests::every_node_carries_the_path_that_reads_it_back` |
| 4.3 | repetitions are siblings; `repetitions` vs `get_all` | `generic::tests::repetitions_are_separate_siblings`, and the doc test on `Message::repetitions` |
| 4.3 | the explicit null survives | `generic::tests::the_explicit_null_survives` |
| 4.4 | OBX-5 typed by OBX-2 | `generic::tests::obx_5_takes_its_type_from_obx_2`, `dictionary::tests::resolves_obx_5_through_obx_2`, `validate::tests::checks_obx_5_against_a_primitive_named_by_obx_2` |
| 4.5 | grouping, and its all-or-nothing fallback | `structure::tests::*`, `generic::tests::groups_nest_under_the_structure_id`, `message::tests::falls_back_to_a_flat_tree_when_the_structure_does_not_fit` |
| 4.6 | detached node construction preserves every public part | `generic::tests::constructs_a_detached_node_from_public_parts` |
| 5 | schema mode end to end | `integration::schema_mode_teaches_the_parser_one_vendors_dialect` |
| 3.2.2 | unverified types: format, inheritance, warnings | `dictionary::tests::unverified_positions_are_named_as_segment_and_field`, `validate::tests::a_disputed_field_type_is_a_warning_not_a_rejection`, `validate::tests::a_dialect_that_restates_a_disputed_field_is_taken_at_its_word` |
| 3.2 | loading time stays proportional to the document | `dictionary::tests::a_long_name_does_not_make_loading_quadratic` |
| 3.4 | bundled types change only on purpose (a change detector, not verification) | `field_types::bundled_field_types_change_only_on_purpose` |
| 6.1 | a scalar reads only the position it writes | `typed::tests::a_scalar_reads_only_the_position_it_writes_to`, `derive::a_struct_never_takes_a_value_from_a_later_segment` |
| 6.1 | writing back what was read keeps the message | `typed::tests::writing_back_what_was_read_keeps_how_it_was_written`, `typed::tests::an_edited_value_is_still_written`, `typed::tests::a_shortened_list_of_numbers_keeps_each_value_with_its_own_data` |
| 6 | the four attributes | `derive::reads_each_annotated_field_from_its_path`, `derive::nests_structs_and_keeps_the_raw_message` |
| 6.1 | required, optional, repeating, bad values | `typed::tests::reads_scalars_repetitions_and_absences`, `typed::tests::a_required_field_that_is_absent_is_an_error`, `typed::tests::a_value_of_the_wrong_shape_names_the_path`, `typed::tests::booleans_read_the_spellings_senders_use` |
| 6.1 | a write never turns parts into one escaped value | `typed::tests::an_unedited_value_with_parts_is_written_back_as_it_was`, `typed::tests::an_edit_cannot_turn_parts_into_one_escaped_value`, `typed::tests::a_list_of_literal_delimiters_round_trips` |
| 6.1 | custom scalar conversion on derived fields | `integration::derived_fields_use_custom_scalar_conversions` |
| 6.1 | vector writes preflight positions and replace existing values at the selected path | `integration::writing_a_shorter_vector_replaces_existing_repetitions`, `integration::writing_a_component_vector_preserves_sibling_values`, `integration::a_rejected_vector_write_leaves_every_byte_alone`, `typed::tests::vector_writes_require_a_field_with_an_open_repetition` |
| 6.1 | vector writes never move a value to another repetition or segment | `integration::a_component_vector_never_moves_a_value_to_another_repetition`, `integration::a_vector_gathered_from_several_segments_is_not_written_into_the_first` |
| 6.2 | the raw escape hatch | `integration::struct_mode_keeps_the_generic_escape_hatch_on_the_same_object` |
| 7.1 | set escapes, `set_er7` does not; creation | `message::tests::set_escapes_and_set_er7_does_not`, `message::tests::writes_values_creating_what_is_missing`, `integration::escaped_text_survives_the_whole_trip` |
| 7.1 | refused writes change nothing | `integration::encoded_writes_cannot_create_a_sibling_on_reparse`, `integration::a_refused_write_leaves_every_byte_alone`, `integration::a_vector_cannot_rewrite_the_header_delimiters` |
| 6 | non-finite writes refused | `integration::a_non_finite_number_is_refused_before_anything_is_written` |
| 4.5 | required groups are filled | `integration::a_required_group_cannot_be_left_empty_by_backtracking` |
| 4.3, 7.2, 8 | quotation mark as a delimiter | `integration::a_quote_delimiter_leaves_no_null_marker`, `validate::tests::an_explicit_null_is_not_checked_as_a_value_at_any_level` |
| 7.2 | empty, null, and literal quotes | `message::tests::distinguishes_clearing_from_nulling`, `integration::two_quotation_marks_round_trip_as_text` |
| 7.1, 7.2 | replacing, nulling, and clearing repeating fields | `integration::whole_field_edits_replace_all_repetitions`, `integration::encoded_field_edits_use_the_declared_separators` |
| 7.3 | segment edits and header delimiters | `message::tests::adds_and_removes_segments`, `integration::new_headers_declare_the_active_delimiters` |
| 7.4 | validate the edited release and respect overrides | `builder::tests::build_valid_resolves_the_final_release` |
| 7.4 | building, and `acknowledge` | `builder::tests::*`, `integration::building_a_reply_to_a_message`, `integration::a_builder_makes_a_message_from_nothing_that_parses_back` |
| 7.4 | builder write selection | `integration::builder_setters_fill_the_appended_segment`, `integration::whole_message_encoding_ends_the_builders_segment_selection` |
| 7.4 | reply routing, processing ID, and dictionary | `builder::tests::swaps_complete_routing_fields`, `integration::acknowledgements_copy_the_complete_processing_id`, `integration::acknowledgements_use_the_received_messages_dictionary` |
| 7.4 | no reply without MSH-10; MSA-2 as received | `builder::tests::a_message_without_a_control_id_is_not_acknowledged`, `builder::tests::msa_2_echoes_the_control_id_as_received`, `builder::tests::msa_2_never_carries_a_framing_byte` |
| 8.1 | a missing segment inside a group | `validate::tests::a_missing_segment_inside_a_group_is_reported_as_missing`, `validate::tests::a_segment_the_grammar_has_no_place_for_is_still_a_mismatch` |
| 8 | every diagnostic kind | `validate::tests::*` |
| 8 | skip empty repetitions and null components | `validate::tests::empty_and_null_values_skip_format_and_component_checks` |
| 8.1 | a segment the dictionary lacks is a warning | `validate::tests::a_segment_the_dictionary_lacks_is_not_the_senders_error` |
| 8.1 | malformed IDs with and without a grammar | `validate::tests::segment_id_syntax_is_independent_of_the_grammar` |
| 8.1 | Z-segment leniency | `validate::tests::unknown_segments_and_fields_are_warnings_not_errors`, `integration::the_samples_parse_and_report_what_they_should`, `integration::strict_mode_checks_z_segments_named_in_the_structure` |
| 8.2 | strict mode | `tests::strict_mode_turns_diagnostics_into_a_failure`, `integration::strict_mode_is_the_difference_between_reporting_and_refusing` |
| 9 | batch splitting | `tests::splits_batches_into_messages`, `integration::a_batch_file_becomes_one_message_each`, `integration::batch_splitting_keeps_headerless_fragments_for_diagnosis` |
| 10 | error variants | `message::tests::reads_values_by_path`, `message::tests::writes_values_creating_what_is_missing`, `dictionary::tests::reports_where_a_malformed_dictionary_is_wrong` |
| 2, 7 | round trip after parse and after edit | `message::tests::round_trips_an_unmodified_message`, `integration::reading_modifying_and_writing_round_trips`, `properties::rendered_er7_is_a_fixed_point` |
| 2.1 | leading and trailing Unicode whitespace is trimmed from each line | `tests::normalizes_before_parsing`, `properties::line_trimming_drops_unicode_whitespace_at_a_segment_end` |
| 2.2, 8 | reading arbitrary text never panics | `properties::reading_arbitrary_text_never_panics` |
| 7.1 | `set` then `get` returns the text written, for generated text | `properties::set_then_get_returns_the_text_written` |
| 8.0 | redacted diagnostics carry no message text, for generated messages | `properties::redacted_diagnostics_never_contain_message_text` |
