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

/// The messages among `cases` that are not masked whole, or are not reported
/// as unreadable.
fn readable(cases: &[String]) -> Vec<String> {
    let refuse = Policy::default().on_unrecognised(Unrecognised::Refuse);
    cases
        .iter()
        .filter(|case| {
            redact(case) != "***"
                || separator_of(case).is_some()
                || refuse.try_redact(case).map_err(|refused| refused.reason())
                    != Err(Refusal::UnusableDelimiters)
        })
        .cloned()
        .collect()
}

/// A full message under `name`, with `declared` where the delimiters belong.
fn declaring(name: &str, declared: &str) -> String {
    format!(
        "{name}{declared}|LAB|ACME|EHR|CLINIC|20260814080000|KEY|ORU^R01|MSG42|P|2.5\r\
         PID|1||241900"
    )
}

#[test]
fn a_stray_delimiter_after_the_header_name_masks_the_whole_message() {
    let mut cases = Vec::new();
    for name in ["MSH", "BHS", "FHS"] {
        for stray in ['\\', '~', '^', '&'] {
            cases.push(declaring(name, &format!("{stray}|^~\\&")));
            // With a separator of the sender's own choosing.
            cases.push(declaring(name, &format!("{stray}|^~\\&")).replace('|', "$"));
        }
    }
    // Another separator is declared, and the line still holds the usual one.
    cases.push("MSH#|^~\\&#KEY".to_owned());
    cases.push("MSH$%~\\&$LAB|KEY".to_owned());
    assert_eq!(readable(&cases), Vec::<String>::new());
}

#[test]
fn a_field_separator_too_many_before_msh_3_masks_the_whole_message() {
    let cases: Vec<String> = ["MSH", "BHS", "FHS"]
        .into_iter()
        .flat_map(|name| {
            ["|^|~\\&", "|^~|\\&", "|^~\\|&"].map(|declared| declaring(name, declared))
        })
        .collect();
    assert_eq!(readable(&cases), Vec::<String>::new());
}

/// The fields of a full header from `MSH-3` on, with a credential in `MSH-8`.
const FULL: [&str; 10] = [
    "LAB",
    "ACME",
    "EHR",
    "CLINIC",
    "20260814080000",
    "PLANTEDKEY",
    "ORU^R01",
    "MSG42",
    "P",
    "2.5",
];

fn header_of(fields: &[&str]) -> String {
    format!("MSH|^~\\&|{}", fields.join("|"))
}

#[test]
fn a_separator_too_many_after_msh_3_does_not_publish_msh_8() {
    // Up to four stray separators, at any one place before MSH-8.
    for extra in 1..=4 {
        for at in 1..=5 {
            let mut fields = FULL.to_vec();
            for _ in 0..extra {
                fields.insert(at, "");
            }
            let output = redact(&header_of(&fields));
            assert!(!output.contains("PLANTED"), "{extra} at {at}: {output}");
        }
    }
}

#[test]
fn a_separator_too_few_after_msh_3_does_not_publish_msh_8() {
    for at in 0..5 {
        let mut fields: Vec<String> = FULL.iter().map(|&field| field.to_string()).collect();
        let next = fields.remove(at + 1);
        fields[at].push_str(&next);
        let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
        let output = redact(&header_of(&fields));
        assert!(
            !output.contains("PLANTED"),
            "after MSH-{}: {output}",
            at + 3
        );
    }
}

#[test]
fn header_fields_with_a_fixed_form_are_kept_only_in_that_form() {
    let header = |time: &str, kind: &str, processing: &str, version: &str| {
        format!("MSH|^~\\&|A|B|C|D|{time}||{kind}|1|{processing}|{version}")
    };
    for (time, kind, processing, version) in [
        ("2026", "ACK", "P", "2.1"),
        (
            "20260814080000.1234+0100",
            "ADT^A01^ADT_A01",
            "T^A",
            "2.3.1",
        ),
        (
            "202608140800-0500^S",
            "ZAB^Z01",
            "D",
            "2.5^USA&&ISO3166_1^2.1",
        ),
        ("\"\"", "ORU^R01^ORU_R01", "P^", "2.9"),
    ] {
        let output = redact(&header(time, kind, processing, version));
        let expected = header(time, kind, processing, version).replace("|1|", "|***|");
        assert_eq!(output, expected);
    }
    for (time, kind, processing, version) in [
        ("SMITH", "SMITH^JOHN", "SMITH", "SMITH"),
        ("19700101 SMITH", "ADT^SMITH", "P^SMITH", "2.5^Smith"),
        ("202", "A01^ADT^SMITH_JOHN", "X", "25"),
        ("2026-08-14", "adt", "p", "2"),
    ] {
        assert_eq!(
            redact(&header(time, kind, processing, version)),
            "MSH|^~\\&|A|B|C|D|***||***|***|***|***",
            "{time} {kind} {processing} {version}"
        );
    }
}

#[test]
fn each_encoding_character_is_declared_once() {
    let cases = ["|^^\\&", "|^~\\\\", "|^~\\&&"].map(|declared| declaring("MSH", declared));
    assert_eq!(readable(&cases), Vec::<String>::new());
}

#[test]
fn a_third_field_that_is_an_explicit_null_or_a_mask_can_be_read() {
    for header in [
        "MSH|^~\\&|\"\"|ACME",
        "MSH|^~\\&|***|ACME",
        "MSH|***|***|ACME",
    ] {
        assert_eq!(separator_of(header), Some('|'), "{header:?}");
    }
    assert_eq!(
        redact("MSH|^~\\&|\"\"|ACME"),
        "MSH|^~\\&|\"\"|ACME",
        "an explicit null is not punctuation left over from MSH-2"
    );
}

// --------------------------------------------------------------------
// §3 and §5.2 A header that runs into the next segment
// --------------------------------------------------------------------

/// Ways a segment can end that this crate does not split on.
const OTHER_BREAKS: [&str; 12] = [
    "\\r",
    "\\n",
    "\\r\\n",
    "\\X0D\\",
    "\\.br\\",
    " ",
    "\u{b}",
    "\u{c}",
    "\u{85}",
    "\u{2028}",
    "\u{2029}",
    "\u{1c}\u{1d}",
];

#[test]
fn a_short_header_that_runs_into_a_segment_publishes_none_of_it() {
    let fields: Vec<&str> = HEADER.split('|').collect();
    let patient = "PID|1||PLANTED1^^^ACME|PLANTED2|PLANTED3^JOHN|PLANTED4|PLANTED5|M|PLANTED6\
                   |PLANTED7|PLANTED8|PLANTED9|PLANTED10";
    let mut leaked = Vec::new();
    // Up to MSH-3, MSH-4, and so on to MSH-12.
    for last in 3..=12 {
        let header = fields[..last].join("|");
        for ending in OTHER_BREAKS {
            // The last header field is filled in, or left empty.
            for header in [header.clone(), format!("{header}|")] {
                let message = format!("{header}{ending}{patient}");
                for message in [message.clone(), format!("BHS|^~\\&|LAB\r{message}")] {
                    if redact(&message).contains("PLANTED") {
                        leaked.push(message);
                    }
                }
            }
        }
    }
    assert!(
        leaked.is_empty(),
        "{} leak, first {:?}",
        leaked.len(),
        leaked[0]
    );
}

#[test]
fn a_field_that_ends_in_a_segment_name_masks_the_rest_of_its_line() {
    assert_eq!(
        redact("MSH|^~\\&|LAB|ACME PID|EHR||20260814080000"),
        "MSH|^~\\&|LAB|***|***||***"
    );
    // A Z-segment, and a name the policy gave.
    assert_eq!(redact("MSH|^~\\&|LAB ZPD|SMITH"), "MSH|^~\\&|***|***");
    let policy = Policy::routing_metadata().keep_segment_name("QQQ");
    assert_eq!(
        policy.redact("MSH|^~\\&|LAB QQQ|SMITH"),
        "MSH|^~\\&|***|***"
    );
    // The same on any segment, and whether or not the policy keeps the field.
    let policy = Policy::reject_all().accept("PID", [3, 8]);
    assert_eq!(
        policy.redact("MSH|^~\\&|LAB\rPID|1||9|a\\rNK1||||M"),
        "MSH|***|***\rPID|***||9|***||||***"
    );
    // Accepting by default does not undo it, unless nothing is rejected.
    let message = "MSH|^~\\&|LAB PID|SMITH";
    assert_eq!(
        Policy::accept_all().reject("PID", [5]).redact(message),
        "MSH|^~\\&|***|***"
    );
    assert_eq!(Policy::accept_all().redact(message), message);
    // The result can be read again.
    let once = redact(message);
    assert_eq!(redact(&once), once);
}

#[test]
fn words_that_only_look_like_they_end_in_a_segment_name_are_kept() {
    let message = "MSH|^~\\&|LONDON|APP_DEV|PID|ST. MARY'S|20260814080000||ADT^A01^ADT_A01|1|P|2.5";
    assert_eq!(redact(message), message.replace("|1|P|", "|***|P|"));
}

// --------------------------------------------------------------------
// §5.2 Control characters and line separators
// --------------------------------------------------------------------

#[test]
fn no_control_character_or_line_separator_is_kept() {
    let policy = Policy::reject_all()
        .accept("PID", [1, 2])
        .accept("MSH", [3]);
    for character in [
        '\u{0}', '\u{1b}', '\u{7f}', '\u{85}', '\u{9b}', '\u{2028}', '\u{2029}',
    ] {
        // In the first line, the message cannot be read.
        let first = format!("{HEADER}{character}[2J");
        assert_eq!(redact(&first), "***", "{character:?}");

        // In a later header line of a batch, and in any field a policy keeps.
        let later = format!("BHS|^~\\&|LAB\rMSH|^~\\&|LAB{character}x|y");
        assert_eq!(
            redact(&later),
            "BHS|***|***\rMSH|^~\\&|***|***",
            "{character:?}"
        );
        let field = format!("MSH|^~\\&|LAB\rPID|a{character}b|c");
        assert_eq!(
            policy.redact(&field),
            "MSH|***|LAB\rPID|***|***",
            "{character:?}"
        );
    }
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
    for text in ["MSH|^~\\&|LAB\u{b}PID|1", "MSH|^~\\&|LAB\u{2028}"] {
        assert_eq!(refusal(text), Refusal::ControlCharacterInHeader, "{text:?}");
    }
    assert_eq!(
        Refusal::ControlCharacterInHeader.to_string(),
        "the header line holds a control character or line separator"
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

/// §4.1's names, written out a second time, so that a change to the crate's
/// list is noticed.
const SEGMENT_NAMES: &str = "
    ABS ACC ADD ADJ AFF AIG AIL AIP AIS AL1 APR ARQ ARV AUT BHS BLC BLG BPO BPX
    BTS BTX BUI CDM CDO CER CM0 CM1 CM2 CNS CON CSP CSR CSS CTD CTI CTR DB1 DEV
    DG1 DMI DON DPS DRG DSC DSP DST ECD ECR EDU EQL EQP EQU ERQ ERR EVN FAC FHS
    FT1 FTS GOL GP1 GP2 GT1 IAM IAR IIM ILT IN1 IN2 IN3 INV IPC IPR ISD ITM IVC
    IVT LAN LCC LCH LDP LOC LRL MCP MFA MFE MFI MRG MSA MSH NCK NDS NK1 NPU NSC
    NST NTE OBR OBX ODS ODT OH1 OH2 OH3 OH4 OM1 OM2 OM3 OM4 OM5 OM6 OM7 OMC ORC
    ORG ORO OVR PAC PCE PCR PD1 PDA PDC PEO PES PID PKG PM1 PMT PR1 PRA PRB PRC
    PRD PRT PSG PSH PSL PSS PTH PV1 PV2 PYE QAK QID QPD QRD QRF QRI RCP RDF RDT
    REL RF1 RFI RGS RMI ROL RQ1 RQD RX1 RXA RXC RXD RXE RXG RXO RXR RXV SAC SCD
    SCH SCP SDD SFT SGH SGT SHP SID SLT SPM SPR STF STZ TCC TCD TQ1 TQ2 TXA UAC
    UB1 UB2 URD URS VAR VND VTQ
";

#[test]
fn the_standard_names_are_exactly_these() {
    let expected: Vec<&str> = SEGMENT_NAMES.split_whitespace().collect();
    assert_eq!(expected.len(), 197);

    // Every name of three capitals or digits.
    let characters = || ('A'..='Z').chain('0'..='9');
    let mut found = Vec::new();
    for first in characters() {
        for second in characters() {
            for third in characters() {
                let name = String::from_iter([first, second, third]);
                if is_standard_segment_name(&name) {
                    found.push(name);
                }
            }
        }
    }
    found.sort();
    assert_eq!(found, expected);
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
        "\u{2028}",
        "\u{1b}",
        " PID",
        "\\rPID",
        "~",
        "\\",
        "&",
        "^",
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
