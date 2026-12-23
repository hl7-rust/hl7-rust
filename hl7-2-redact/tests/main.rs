//! Every rule in `spec/index.md`, from outside the crate. All patients are made
//! up.

// RCA-EXC-5: test code may use plain operators, `unwrap` and `expect`.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::string_slice,
    clippy::arithmetic_side_effects,
    clippy::integer_division,
    clippy::default_numeric_fallback,
    reason = "RCA-EXC-5: test code may use plain operators, unwrap and expect"
)]

mod oracle;

use hl7_2_redact::{
    DEFAULT_MASK, Disposition, Policy, ROUTING_METADATA_MSH_FIELDS, Refusal, Unrecognised,
    is_standard_segment_name, redact, separator_of,
};
use proptest::prelude::*;

const HEADER: &str = "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000|KEY|ORU^R01|MSG42|P|2.5";
const REDACTED_HEADER: &str = "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000|***|ORU^R01|***|P|2.5";

/// The default policy's result for `HEADER` and then `rest`, without the header.
fn after_header(rest: &str) -> String {
    let output = redact(&format!("{HEADER}\r{rest}"));
    output
        .strip_prefix(&format!("{REDACTED_HEADER}\r"))
        .expect("the header comes first")
        .to_owned()
}

// --------------------------------------------------------------------
// §2 Reading lines
// --------------------------------------------------------------------

#[test]
fn any_line_ending_separates_segments_and_blank_lines_are_dropped() {
    for ending in ["\r", "\n", "\r\n", "\r\r", "\n\n"] {
        let message = format!("{ending}{HEADER}{ending}PID|1||241900{ending}");
        assert_eq!(redact(&message), format!("{REDACTED_HEADER}\rPID|***||***"));
    }
}

#[test]
fn blank_text_is_returned_unchanged() {
    for text in ["", " ", "\r\n", "\t \r"] {
        assert_eq!(redact(text), text);
        assert_eq!(Policy::reject_all().redact(text), text);
    }
}

// --------------------------------------------------------------------
// §3 The header
// --------------------------------------------------------------------

#[test]
fn a_stray_space_after_msh_masks_the_whole_message() {
    let message = "MSH |^~\\&|LAB|ACME|EHR|CLINIC|20260814080000||ORU^R01|1|P|2.5\r\
                   PID|1||241900^^^ACME||SMITH^JOHN||19700101|M|||1 HIGH STREET";
    assert_eq!(redact(message), "***");
}

#[test]
fn a_header_with_unusable_delimiters_cannot_be_read() {
    let headers = [
        "MSH |^~\\&|LAB",
        "MSH\t|^~\\&|LAB",
        "MSH\u{0}|^~\\&|LAB",
        "MSHA^~\\&ALAB",
        "MSH1^~\\&1LAB",
        "MSHé^~\\&éLAB",
        "MSH|",
        "MSH||LAB",
        "MSH|LAB|ACME",
        "MSH|^~\\&#!|LAB",
        "MSH|^ \\&|LAB",
        "MSH|^~\\\u{1}|LAB",
    ];
    for header in headers {
        assert_eq!(redact(header), "***", "{header:?}");
        assert_eq!(separator_of(header), None, "{header:?}");
        assert_eq!(refusal(header), Refusal::UnusableDelimiters, "{header:?}");
    }
}

#[test]
fn unusual_but_usable_delimiters_are_read() {
    for (header, separator) in [
        ("MSH|^~\\&|LAB", '|'),
        ("MSH|^~\\&#|LAB", '|'),
        ("MSH|^|LAB", '|'),
        ("MSH$%~\\&$LAB", '$'),
        ("MSH§^~\\&§LAB", '§'),
        ("MSH|^~\\&", '|'),
        ("BHS|^~\\&|LAB", '|'),
        ("FHS|^~\\&|LAB", '|'),
    ] {
        assert_eq!(separator_of(header), Some(separator), "{header:?}");
        assert!(redact(header).starts_with(&header[..3]), "{header:?}");
    }
    assert_eq!(
        redact("MSH§^~\\&§LAB\rPID§1§§241900"),
        "MSH§^~\\&§LAB\rPID§***§§***"
    );
}

/// Why `text` could not be read.
fn refusal(text: &str) -> Refusal {
    Policy::default()
        .on_unrecognised(Unrecognised::Refuse)
        .try_redact(text)
        .expect_err("cannot be read")
        .reason()
}

#[test]
fn a_refusal_says_why() {
    for text in [
        "PID|1",
        "MS",
        "msh|^~\\&|",
        " MSH|^~\\&|",
        "{}",
        "é",
        "\u{b}MSH|^~\\&|",
    ] {
        assert_eq!(refusal(text), Refusal::NotAMessageHeader, "{text:?}");
    }
    for text in ["MSH", "BHS", "FHS", "MSH\rPID|1"] {
        assert_eq!(refusal(text), Refusal::HeaderTooShort, "{text:?}");
    }
    assert_eq!(
        Refusal::NotAMessageHeader.to_string(),
        "it does not start with MSH, BHS or FHS"
    );
    assert_eq!(
        Refusal::HeaderTooShort.to_string(),
        "the header declares no field separator"
    );
    assert_eq!(
        Refusal::UnusableDelimiters.to_string(),
        "the header's delimiters are unusable"
    );
}

#[test]
fn a_refusal_holds_the_length_and_none_of_the_text() {
    let policy = Policy::default().on_unrecognised(Unrecognised::Refuse);
    let mut buffer = String::from("before ");
    let refused = policy
        .try_redact_into("SMITH, John", &mut buffer)
        .unwrap_err();
    assert_eq!(buffer, "before ");
    assert_eq!(refused.payload_length(), 11);
    assert_eq!(
        refused.to_string(),
        "not a readable HL7 v2 message (11 bytes): it does not start with MSH, BHS or FHS"
    );
    assert!(!format!("{refused:?}").contains("SMITH"));
    let error: Box<dyn std::error::Error> = Box::new(refused);
    assert!(error.source().is_none());

    // The forms that cannot report it mask it.
    assert_eq!(policy.redact("SMITH, John"), "***");
    policy.redact_into("SMITH, John", &mut buffer);
    assert_eq!(buffer, "before ***");
}

#[test]
fn unreadable_text_is_masked_unless_the_policy_changes_nothing() {
    let text = "SMITH, John";
    let cases = [
        (Policy::default(), Unrecognised::Reject),
        (Policy::reject_all(), Unrecognised::Reject),
        (Policy::accept_all(), Unrecognised::Accept),
        (
            Policy::accept_all().accept("PID", [5]),
            Unrecognised::Accept,
        ),
        (
            Policy::accept_all().reject("PID", [5]),
            Unrecognised::Reject,
        ),
        (
            Policy::accept_all().reject_segment("PID"),
            Unrecognised::Reject,
        ),
        (
            Policy::accept_all().on_unrecognised(Unrecognised::Reject),
            Unrecognised::Reject,
        ),
        (
            Policy::reject_all().on_unrecognised(Unrecognised::Accept),
            Unrecognised::Accept,
        ),
    ];
    for (policy, expected) in cases {
        assert_eq!(policy.unrecognised(), expected, "{policy:?}");
        let kept = expected == Unrecognised::Accept;
        assert_eq!(policy.redact(text), if kept { text } else { "***" });
        assert_eq!(
            policy.try_redact(text).as_deref(),
            Ok(if kept { text } else { "***" })
        );
    }
}

// --------------------------------------------------------------------
// §4 Segment names
// --------------------------------------------------------------------

#[test]
fn a_line_break_in_a_note_does_not_leak_the_next_line() {
    assert_eq!(
        after_header("NTE|1||Seen in clinic\nSMITH, John DOB 01/01/1970\nLEE\nLee|x\r\nOBX|1"),
        "NTE|***||***\r***\r***\r***|***\rOBX|***"
    );
}

#[test]
fn a_z_segment_is_masked_until_the_policy_names_it() {
    assert_eq!(after_header("ZPD|1|SMITH"), "***|***|***");
    let message = format!("{HEADER}\rZPD|1|SMITH");
    let named = [
        (Policy::default().keep_segment_name("ZPD"), "ZPD|***|***"),
        (Policy::default().reject("ZPD", [1]), "ZPD|***|***"),
        (Policy::default().accept("ZPD", [1]), "ZPD|1|***"),
        (Policy::default().accept_segment("ZPD"), "ZPD|1|SMITH"),
    ];
    for (policy, expected) in named {
        assert_eq!(
            policy.redact(&message),
            format!("{REDACTED_HEADER}\r{expected}")
        );
    }
}

#[test]
fn accepting_by_default_still_masks_a_line_that_is_not_a_segment() {
    let message = "MSH|^~\\&|LAB\rNTE|1||note\nSMITH, John|x\rZPD|a\rZoe|b\rPID|1||9";
    let policy = Policy::accept_all().reject("PID", [3]);
    assert_eq!(
        policy.redact(message),
        "MSH|^~\\&|LAB\rNTE|1||note\r***|***\rZPD|a\r***|***\rPID|1||***"
    );
}

#[test]
fn accepting_everything_changes_only_line_endings() {
    let message = "MSH|^~\\&|LAB\r\nNTE|1||note\nSMITH, John|x\rZoe|b";
    assert_eq!(
        Policy::accept_all().redact(message),
        "MSH|^~\\&|LAB\rNTE|1||note\rSMITH, John|x\rZoe|b"
    );
}

#[test]
fn standard_names_are_hl7s_own_and_case_matters() {
    for name in ["MSH", "PID", "OBX", "NTE", "FT1", "ABS", "VTQ", "BHS"] {
        assert!(is_standard_segment_name(name), "{name}");
    }
    for name in ["", "PI", "PIDX", "pid", "PID ", "LEE", "ZPD", "ZL7", "***"] {
        assert!(!is_standard_segment_name(name), "{name}");
    }
}

// --------------------------------------------------------------------
// §5 Fields
// --------------------------------------------------------------------

#[test]
fn fields_are_masked_whole_and_empty_ones_stay_empty() {
    assert_eq!(
        after_header(r#"PID|1||241900^^^ACME~77||SMITH^JOHN||""|"#),
        "PID|***||***||***||***|"
    );
    assert_eq!(after_header("PID"), "PID");
    assert_eq!(after_header("PID|"), "PID|");
}

#[test]
fn header_fields_are_numbered_from_two_and_others_from_one() {
    let message = "MSH|^~\\&|THREE|FOUR\rPID|ONE|TWO|THREE";
    let policy = Policy::reject_all()
        .accept("MSH", [3])
        .accept("PID", [1, 3]);
    assert_eq!(
        policy.redact(message),
        "MSH|***|THREE|***\rPID|ONE|***|THREE"
    );

    for name in ["BHS", "FHS"] {
        let policy = Policy::reject_all().accept(name, [2, 4]);
        assert_eq!(
            policy.redact(&format!("{name}|^~\\&|THREE|FOUR")),
            format!("{name}|^~\\&|***|FOUR")
        );
    }
}

#[test]
fn rejecting_wins_over_accepting() {
    let message = "MSH|^~\\&|LAB\rPID|1|2|3";
    for policy in [
        Policy::accept_all().accept("PID", [2]).reject("PID", [2]),
        Policy::reject_all()
            .reject("PID", [2])
            .accept_segment("PID")
            .accept_segment("MSH"),
    ] {
        assert_eq!(policy.redact(message), "MSH|^~\\&|LAB\rPID|1|***|3");
    }
    let policy = Policy::accept_all()
        .accept("PID", [2])
        .reject_segment("PID");
    assert_eq!(policy.redact(message), "MSH|^~\\&|LAB\rPID|***|***|***");
}

#[test]
fn rejecting_a_segment_leaves_the_others_alone() {
    let policy = Policy::accept_all().reject_segment("PID");
    assert_eq!(
        policy.redact("MSH|^~\\&|LAB\rPID|1|2\rEVN|A01"),
        "MSH|^~\\&|LAB\rPID|***|***\rEVN|A01"
    );
}

#[test]
fn exceptions_add_up_and_never_narrow() {
    let policy = Policy::reject_all().accept("PID", [1]).accept("PID", [3]);
    assert!(policy.accepts("PID", 1) && policy.accepts("PID", 3));
    assert!(!policy.accepts("PID", 2));

    let policy = Policy::reject_all()
        .accept_segment("PID")
        .accept("PID", [1]);
    assert!(policy.accepts("PID", 2));
}

#[test]
fn a_policy_reports_what_it_does() {
    let policy = Policy::routing_metadata();
    assert_eq!(policy.disposition(), Disposition::Reject);
    assert_eq!(Policy::accept_all().disposition(), Disposition::Accept);
    assert_eq!(policy.disposition_of("MSH", 9), Disposition::Accept);
    assert_eq!(policy.disposition_of("PID", 9), Disposition::Reject);
    assert!(Disposition::Accept.is_accept());
    assert!(!Disposition::Reject.is_accept());
    assert_eq!(Disposition::default(), Disposition::Reject);
}

// --------------------------------------------------------------------
// §5.1 Header lines after the first
// --------------------------------------------------------------------

#[test]
fn a_note_that_looks_like_a_header_is_masked() {
    assert_eq!(
        after_header("NTE|1||note\nMSH|SMITH|John\nMSH|^~\\&|SMITH|John"),
        "NTE|***||***\rMSH|***|***\rMSH|***|***|***"
    );
}

#[test]
fn a_batch_keeps_the_routing_fields_of_each_message() {
    let output = redact(&format!(
        "FHS|^~\\&|LAB\rBHS|^~\\&|LAB\r{HEADER}\rPID|1\r{HEADER}\rMSH|SMITH|John\rMSH"
    ));
    assert_eq!(
        output,
        format!(
            "FHS|***|***\rBHS|***|***\r{REDACTED_HEADER}\rPID|***\r{REDACTED_HEADER}\r\
             MSH|***|***\rMSH"
        )
    );
}

#[test]
fn accepting_by_default_keeps_later_headers_but_still_obeys_reject() {
    let message = "MSH|^~\\&|LAB\rMSH|SMITH|John|x";
    let policy = Policy::accept_all().reject("MSH", [3]);
    assert_eq!(policy.redact(message), "MSH|^~\\&|***\rMSH|SMITH|***|x");
}

// --------------------------------------------------------------------
// §6 Policies
// --------------------------------------------------------------------

#[test]
fn the_default_policy_keeps_the_routing_fields() {
    assert_eq!(redact(HEADER), REDACTED_HEADER);
    assert_eq!(ROUTING_METADATA_MSH_FIELDS, [2, 3, 4, 5, 6, 7, 9, 11, 12]);
    assert_eq!(Policy::default(), Policy::routing_metadata());
    assert_eq!(Policy::default().redact(HEADER), REDACTED_HEADER);
}

#[test]
fn the_control_id_is_masked_until_the_policy_accepts_it() {
    assert!(!redact(HEADER).contains("MSG42"));
    let policy = Policy::default().accept("MSH", [10]);
    assert!(policy.redact(HEADER).contains("|MSG42|"));
}

#[test]
fn the_mask_can_be_changed() {
    assert_eq!(DEFAULT_MASK, "***");
    let policy = Policy::default().mask_with("[removed]");
    assert_eq!(
        policy.redact("MSH|^~\\&|LAB\rPID|1\nSMITH"),
        "MSH|^~\\&|LAB\rPID|[removed]\r[removed]"
    );
    assert_eq!(policy.redact("SMITH"), "[removed]");
}

#[test]
fn a_buffer_is_added_to() {
    let mut buffer = String::from("log: ");
    Policy::default().redact_into("MSH|^~\\&|LAB\rPID|1", &mut buffer);
    assert_eq!(buffer, "log: MSH|^~\\&|LAB\rPID|***");
}

// --------------------------------------------------------------------
// §7 Guarantees, against tests/oracle
// --------------------------------------------------------------------

/// A message-like text: real delimiters and names, and patients' words wherever
/// they might turn up.
fn message_like() -> impl Strategy<Value = String> {
    let piece = prop::sample::select(vec![
        "MSH",
        "BHS",
        "FHS",
        "PID",
        "NTE",
        "ZPD",
        "LEE",
        "SMITH",
        "Zoe",
        "|",
        "|",
        "|",
        "^~\\&",
        "|^~\\&|",
        "MSH|^~\\&|",
        "\r",
        "\n",
        " ",
        "*",
        "***",
        "§",
        "é",
        "\"\"",
        "\u{b}",
    ]);
    let start = prop::sample::select(vec![
        "",
        "MSH",
        "MSH|^~\\&|",
        "BHS|^~\\&|",
        "MSH§^§",
        "MSH ",
    ]);
    (start, prop::collection::vec(piece, 0..40))
        .prop_map(|(start, pieces)| format!("{start}{}", pieces.concat()))
}

proptest! {
    #[test]
    fn only_what_the_spec_allows_is_kept(input in message_like()) {
        oracle::check(&input, &redact(&input));
    }

    #[test]
    fn any_text_at_all_is_safe(input in any::<String>()) {
        oracle::check(&input, &redact(&input));
        oracle::check(&format!("MSH|^~\\&|{input}"), &redact(&format!("MSH|^~\\&|{input}")));
    }

    /// A patient's name, in any field or loose in a note, never comes out.
    #[test]
    fn a_planted_name_never_comes_out(
        segment in prop::sample::select(vec!["PID", "NTE", "OBX", "ZPD", "PLANTED", "MSH", "BHS"]),
        before in 0_usize..12,
        ending in prop::sample::select(vec!["\r", "\n", "\r\n"]),
        glue in prop::sample::select(vec!["", " ", "^", "~", "\r", "\n", "\r\n", "\nMSH|", "\nMSH|^~\\&|"]),
    ) {
        let fields = "|x".repeat(before);
        let input = format!("{HEADER}{ending}{segment}{fields}|note{glue}PLANTED{glue}more|PLANTED");
        let output = redact(&input);
        prop_assert!(!output.contains("PLANTED"), "{output}");
        prop_assert!(output.starts_with(REDACTED_HEADER));
    }
}
