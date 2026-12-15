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
use hl7_2_from_er7_into_json::{
    Options, convert, convert_with_options, preserves_segment_order, split_messages,
};
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run_cli(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_hl7-2-from-er7-into-json"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn cli_contract_covers_success_and_argument_errors() {
    let message = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rPID|1";

    let output = run_cli(&["--compact", "--flat", "-"], message);
    assert!(output.status.success());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("\"PID.1\":\"1\"")
    );

    for flag in ["--help", "--version"] {
        assert!(run_cli(&[flag], "").status.success());
    }
    let help = String::from_utf8(run_cli(&["--help"], "").stdout).unwrap();
    assert!(help.contains("HL7®"), "{help}");
    assert!(
        help.contains("are the registered trademarks of Health Level Seven"),
        "{help}"
    );
    let unknown = run_cli(&["--unknown"], "");
    assert!(
        String::from_utf8(unknown.stderr)
            .unwrap()
            .contains("unknown option")
    );
    for args in [
        &["--unknown"][..],
        &["--output"][..],
        &["first", "second"][..],
        &["first", "-"][..],
    ] {
        let output = run_cli(args, "");
        assert!(!output.status.success());
        assert!(String::from_utf8(output.stderr).unwrap().contains("error:"));
    }
    assert!(!run_cli(&[], "not a message").status.success());
    assert!(!run_cli(&[], "").status.success());

    let directory =
        std::env::temp_dir().join(format!("hl7-er7-json-cli-errors-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    assert!(
        !run_cli(&["--output", directory.to_str().unwrap()], message)
            .status
            .success()
    );
    let output = Command::new(env!("CARGO_BIN_EXE_hl7-2-from-er7-into-json"))
        .stdin(Stdio::from(std::fs::File::open(&directory).unwrap()))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        !Command::new(env!("CARGO_BIN_EXE_hl7-2-from-er7-into-json"))
            .arg(directory.join("missing.hl7"))
            .output()
            .unwrap()
            .status
            .success()
    );

    let mut child = Command::new(env!("CARGO_BIN_EXE_hl7-2-from-er7-into-json"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    child
        .stdin
        .take()
        .unwrap()
        .write_all(message.as_bytes())
        .unwrap();
    assert!(!child.wait().unwrap().success());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn cli_reads_and_writes_named_files() {
    let directory = std::env::temp_dir().join(format!("hl7-er7-json-cli-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let input = directory.join("input.hl7");
    let output = directory.join("output.json");
    std::fs::write(&input, "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rPID|1").unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_hl7-2-from-er7-into-json"))
        .arg("--output")
        .arg(&output)
        .arg("--")
        .arg(&input)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(
        std::fs::read_to_string(&output)
            .unwrap()
            .contains("\"PID.1\": \"1\"")
    );
    std::fs::remove_dir_all(directory).unwrap();
}

/// The spec's ORM^O01 example (with an ORC/OBR order so the message is a
/// complete ORM_O01), checked against the exact expected JSON document,
/// including the `ORM_O01.PATIENT` / `ORM_O01.ORDER` group nesting.
#[test]
fn golden_orm_o01() {
    let er7 = "MSH|^~\\&|hphis||EPIC||20131011093851||ORM^O01|14AAACVDD|P|2.5\r\
               PID|1||241900||MEDIANO^FOUAZ\r\
               ORC|NW|ORD1\r\
               OBR|1|ORD1||24331-1^Lipid Panel^LN";
    let expected = r#"{
  "ORM_O01": {
    "MSH": {
      "MSH.1": "|",
      "MSH.2": "^~\\&",
      "MSH.3": {
        "HD.1": "hphis"
      },
      "MSH.5": {
        "HD.1": "EPIC"
      },
      "MSH.7": {
        "TS.1": "20131011093851"
      },
      "MSH.9": {
        "MSG.1": "ORM",
        "MSG.2": "O01"
      },
      "MSH.10": "14AAACVDD",
      "MSH.11": {
        "PT.1": "P"
      },
      "MSH.12": {
        "VID.1": "2.5"
      }
    },
    "ORM_O01.PATIENT": {
      "PID": {
        "PID.1": "1",
        "PID.3": {
          "CX.1": "241900"
        },
        "PID.5": {
          "XPN.1": {
            "FN.1": "MEDIANO"
          },
          "XPN.2": "FOUAZ"
        }
      }
    },
    "ORM_O01.ORDER": {
      "ORC": {
        "ORC.1": "NW",
        "ORC.2": {
          "EI.1": "ORD1"
        }
      },
      "ORM_O01.ORDER_DETAIL": {
        "OBR": {
          "OBR.1": "1",
          "OBR.2": {
            "EI.1": "ORD1"
          },
          "OBR.4": {
            "CE.1": "24331-1",
            "CE.2": "Lipid Panel",
            "CE.3": "LN"
          }
        }
      }
    }
  }
}
"#;
    assert_eq!(convert(er7).unwrap(), expected);
}

/// The spec's PID sample: PID|1||241900||TEST^FOUAZ.
#[test]
fn spec_pid_sample() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rPID|1||241900||TEST^FOUAZ";
    let json = convert(er7).unwrap();
    assert!(json.contains("\"PID.1\": \"1\""));
    assert!(json.contains("\"CX.1\": \"241900\""));
    assert!(json.contains("\"FN.1\": \"TEST\""));
    assert!(json.contains("\"XPN.2\": \"FOUAZ\""));
    assert!(json.contains("\"XXX_X01\": {"));
}

#[test]
fn oru_r01_grouping() {
    let er7 = "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000||ORU^R01|MSG00042|P|2.5\r\
               PID|1||444333222^^^ACME^MR||EVERYWOMAN^EVE\r\
               PV1|1|O\r\
               ORC|RE|ORD776655\r\
               OBR|1|ORD776655|LAB2233|24331-1^Lipid Panel^LN\r\
               OBX|1|NM|2093-3^Cholesterol^LN||187|mg/dL|<200|N|||F\r\
               OBX|2|CE|10331-7^Rh Type^LN||D^Rh positive^LN|||N|||F\r\
               NTE|1||Fasting sample.";
    let json = convert(er7).unwrap();
    assert!(json.contains("\"ORU_R01\": {"));
    assert!(json.contains("\"ORU_R01.PATIENT_RESULT\": {"));
    assert!(json.contains("\"ORU_R01.PATIENT\": {"));
    assert!(json.contains("\"ORU_R01.VISIT\": {"));
    // Two OBX observations -> one array under ORU_R01.OBSERVATION, and the
    // NTE nests inside the second observation's object, not a sibling array.
    assert!(json.contains("\"ORU_R01.OBSERVATION\": ["));
    assert_eq!(json.matches("\"OBX\": {").count(), 2);
    assert!(json.contains("\"NTE.3\": \"Fasting sample.\""));
    // JSON strings don't need `<`/`>` escaped, unlike XML.
    assert!(json.contains("\"OBX.7\": \"<200\""));
}

/// OBX-5's key names come from the value type declared in OBX-2.
#[test]
fn obx5_type_follows_obx2() {
    let er7 = "MSH|^~\\&|LAB||||20260814||ORU^R01|1|P|2.5\r\
               PID|1\r\
               OBR|1\r\
               OBX|1|CE|X||A^B\r\
               OBX|2|NM|Y||42";
    let json = convert(er7).unwrap();
    assert!(json.contains(
        "\"OBX.5\": {\n                \"CE.1\": \"A\",\n                \"CE.2\": \"B\""
    ));
    assert!(json.contains("\"OBX.5\": \"42\""));
}

/// A message that does not fit its declared structure (here: a Z-segment)
/// renders flat, and unknown segments get positional generic key names.
#[test]
fn falls_back_to_flat_on_structure_mismatch() {
    let er7 = "MSH|^~\\&|APP||||20260814||ORM^O01|1|P|2.5\r\
               PID|1\r\
               ORC|NW\r\
               ZDS|1.2.840^app^DICOM";
    let json = convert(er7).unwrap();
    assert!(!json.contains("ORM_O01.PATIENT"));
    assert!(json.contains("\"ZDS\": {"));
    assert!(json.contains("\"ZDS.1.1\": \"1.2.840\""));
    assert!(json.contains("\"ZDS.1.2\": \"app\""));
}

/// The --flat option disables grouping even for well-formed messages.
#[test]
fn flat_option_disables_grouping() {
    let er7 = "MSH|^~\\&|APP||||20260814||ORM^O01|1|P|2.5\rPID|1\rORC|NW";
    let json = convert_with_options(
        er7,
        Options {
            flat: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!json.contains("ORM_O01.PATIENT"));
    assert!(json.contains("\"PID.1\": \"1\""));
}

/// The --compact option emits single-line JSON with no insignificant
/// whitespace.
#[test]
fn compact_option_emits_single_line() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rPID|1";
    let json = convert_with_options(
        er7,
        Options {
            compact: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(json.lines().count(), 1);
    assert!(json.contains("\"XXX_X01\":{\"MSH\":"));
    assert!(!json.contains(' '));
}

/// Field repetitions (~) collapse into a JSON array under one key.
#[test]
fn repetitions_become_an_array() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rPID|1||111~222";
    let json = convert(er7).unwrap();
    assert!(json.contains("\"PID.3\": ["));
    assert!(json.contains("\"CX.1\": \"111\""));
    assert!(json.contains("\"CX.1\": \"222\""));
}

/// Subcomponents of a composite component use its own type's names,
/// e.g. the assigning authority (HD) inside a CX identifier.
#[test]
fn subcomponents_use_component_type_names() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\r\
               PID|1||123^^^HOSP&1.2.3.4&ISO";
    let json = convert(er7).unwrap();
    assert!(json.contains(
        "\"CX.4\": {\n          \"HD.1\": \"HOSP\",\n          \"HD.2\": \"1.2.3.4\",\n          \
         \"HD.3\": \"ISO\"\n        }"
    ));
}

/// The HL7® explicit null `""` becomes JSON `null`.
#[test]
fn explicit_null_becomes_json_null() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rPID|1|\"\"";
    let json = convert(er7).unwrap();
    assert!(json.contains("\"PID.2\": null"));
}

#[test]
fn escaped_quote_pairs_stay_text_at_every_leaf_depth() {
    let message = concat!(
        "MSH|^~\\&|APP\r",
        r#"ZTX|\X2222\~""|\X2222\^""|""&\X2222\"#,
        "\r",
        r#"PID|||\X2222\^^^""&\X2222\"#,
    );
    let json = convert_with_options(
        message,
        Options {
            compact: true,
            flat: true,
        },
    )
    .unwrap();
    for expected in [
        r#""ZTX.1":["\"\"",null]"#,
        r#""ZTX.2":{"ZTX.2.1":"\"\"","ZTX.2.2":null}"#,
        r#""ZTX.3.1":{"ZTX.3.1.1":null,"ZTX.3.1.2":"\"\""}"#,
        r#""CX.1":"\"\"""#,
        r#""CX.4":{"HD.1":null,"HD.2":"\"\""}"#,
    ] {
        assert!(json.contains(expected), "{expected} missing from {json}");
    }
}

/// Escape sequences decode to delimiter characters; JSON needs no escaping
/// for `&`, `^`, `~` (unlike XML, which must escape `&`).
#[test]
fn er7_escapes_decode() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rNTE|1||A\\T\\B \\F\\ C\\S\\D";
    let json = convert(er7).unwrap();
    assert!(json.contains("\"NTE.3\": \"A&B | C^D\""));
}

/// MSH-9.3, when present, wins as the message structure / root key.
#[test]
fn msh9_3_names_the_root() {
    let er7 = "MSH|^~\\&|APP||||20260814||ADT^A08^ADT_A01|1|P|2.5\r\
               EVN|A08|20260814\r\
               PID|1\r\
               PV1|1|O";
    let json = convert(er7).unwrap();
    assert!(json.contains("\"ADT_A01\": {"));
}

#[test]
fn splits_batches_into_messages() {
    let text = "FHS|^~\\&|X\rBHS|^~\\&|X\r\
                MSH|^~\\&|A||||1||ACK|1|P|2.5\rMSA|AA|1\r\
                MSH|^~\\&|B||||2||ACK|2|P|2.5\rMSA|AA|2\r\
                BTS|1\rFTS|1";
    let messages = split_messages(text);
    assert_eq!(messages.len(), 2);
    assert!(messages[0].starts_with("MSH|^~\\&|A"));
    assert!(messages[1].starts_with("MSH|^~\\&|B"));
    let json = convert(&messages[1]).unwrap();
    assert!(json.contains("\"ACK\": {"));
    assert!(json.contains("\"MSA.1\": \"AA\""));
}

/// A segment key carries no `.`, however lenient `er7` was about accepting
/// one in a segment ID.
///
/// The reverse sibling crate has no message-structure grammar: it tells a
/// group key from a segment key by the `.` in a group's
/// `{structure}.{group}` name. Emitting `"Z.1"` for a segment would hand it
/// something it must read as a group, and the segment and every value in it
/// would vanish silently.
#[test]
fn a_segment_key_never_carries_a_dot() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rZ.1|value1|value2";
    let json = convert(er7).unwrap();
    assert!(json.contains("\"Z1\""), "{json}");
    assert!(!json.contains("\"Z.1\""), "{json}");
    assert!(json.contains("\"Z1.1\": \"value1\""), "{json}");
}

#[test]
fn unknown_components_and_subcomponents_keep_positional_names() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rZDS|a&b&&c^d&e";
    let json = convert(er7).unwrap();
    assert!(json.contains("\"ZDS.1.1.1\": \"a\""), "{json}");
    assert!(json.contains("\"ZDS.1.1.2\": \"b\""), "{json}");
    assert!(json.contains("\"ZDS.1.1.4\": \"c\""), "{json}");
    assert!(json.contains("\"ZDS.1.2.1\": \"d\""), "{json}");
    assert!(json.contains("\"ZDS.1.2.2\": \"e\""), "{json}");
}

const TWO_OBSERVATIONS: &str = "MSH|^~\\&|LAB||||20260814||ORU^R01|1|P|2.5\r\
PID|1||ID1\r\
OBR|1|ORD1\r\
OBX|1|NM|A^A||1\r\
NTE|1||note for A\r\
OBX|2|NM|B^B||2\r\
NTE|1||note for B";

#[test]
fn order_loss_is_reported_for_flat_and_for_ungroupable_messages() {
    let defaults = Options::default();
    let flat = Options {
        flat: true,
        ..Options::default()
    };
    // Grouped: each note stays inside its observation group.
    assert!(preserves_segment_order(TWO_OBSERVATIONS, defaults).unwrap());
    // Flat: all OBX, then all NTE — a note moves to the wrong observation.
    assert!(!preserves_segment_order(TWO_OBSERVATIONS, flat).unwrap());
    // A trailing local segment defeats grouping, with default options.
    let with_local = format!("{TWO_OBSERVATIONS}\rZXX|1");
    assert!(!preserves_segment_order(&with_local, defaults).unwrap());
    // Flat is harmless when every name is already one adjacent run.
    assert!(
        preserves_segment_order(
            "MSH|^~\\&|A||||20260814||XXX^X01|1|P|2.5\rPID|1\rPID|2\rPV1|1",
            flat
        )
        .unwrap()
    );
    assert!(preserves_segment_order("", defaults).is_err());
}

#[test]
fn grouped_adt_roles_across_a_visit_lose_order() {
    let message = "MSH|^~\\&|APP||||20260814||ADT^A01|1|P|2.5\rEVN|1\rPID|1\rROL|patient\rPV1|1\rROL|visit\rPR1|1\rROL|procedure";
    let json = convert(message).unwrap();
    assert!(json.contains("\"ADT_A01.PROCEDURE\""));
    assert!(json.find("\"visit\"").unwrap() < json.find("\"PV1\"").unwrap());
    assert!(!preserves_segment_order(message, Options::default()).unwrap());

    let output = run_cli(&["--require-order"], message);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("message 1")
    );
}

#[test]
fn order_uses_rendered_segment_keys() {
    let header = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5";
    for (segments, preserved) in [
        ("Z.1|first\rZZZ|middle\rZ1|last", false),
        ("Z.1|first\rZ1|second\rZ.1|third", true),
    ] {
        let message = format!("{header}\r{segments}");
        assert_eq!(
            preserves_segment_order(&message, Options::default()).unwrap(),
            preserved
        );
    }
}

#[test]
fn require_order_fails_the_cli_only_when_order_would_be_lost() {
    assert!(
        run_cli(&["--require-order"], TWO_OBSERVATIONS)
            .status
            .success()
    );
    let output = run_cli(&["--require-order", "--flat"], TWO_OBSERVATIONS);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("message 1: the JSON cannot keep its segments")
    );
    assert!(run_cli(&["--flat"], TWO_OBSERVATIONS).status.success());
    assert!(!run_cli(&["--require-order"], "").status.success());
}

#[test]
fn converting_with_the_order_check_agrees_with_the_two_calls() {
    use hl7_2_from_er7_into_json::{
        Options, convert_preserving_order, convert_with_options, preserves_segment_order,
    };
    let kept = "MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rPID|1";
    let lost = "MSH|^~\\&|A||||1||ZZZ^Z01|1|P|2.5\rNTE|1\rPID|1\rNTE|2";
    for message in [kept, lost] {
        let options = Options::default();
        let expected = preserves_segment_order(message, options)
            .unwrap()
            .then(|| convert_with_options(message, options).unwrap());
        assert_eq!(
            convert_preserving_order(message, options).unwrap(),
            expected
        );
    }
    assert!(
        convert_preserving_order(lost, Options::default())
            .unwrap()
            .is_none()
    );
    assert!(convert_preserving_order("", Options::default()).is_err());
}

#[test]
fn the_cli_takes_a_file_name_without_a_separator() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_hl7-2-from-er7-into-json"))
        .arg("samples/oru_r01.hl7")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(!output.stdout.is_empty());
}

#[test]
fn a_grouped_message_that_keeps_its_order_says_so() {
    let message = "MSH|^~\\&|A||||1||ORU^R01|1|P|2.5\rPID|1\rOBR|1\rOBX|1\rNTE|1";
    let json = hl7_2_from_er7_into_json::convert(message).unwrap();
    assert!(json.contains("ORU_R01.OBSERVATION"), "{json}");
    assert!(
        hl7_2_from_er7_into_json::preserves_segment_order(message, Default::default()).unwrap()
    );
}

#[test]
fn a_group_one_level_deep_is_checked_for_order_too() {
    let message = "MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rEVN|A01\rPID|1\rPV1|1\rPR1|1";
    let json = hl7_2_from_er7_into_json::convert(message).unwrap();
    assert!(json.contains("ADT_A01.PROCEDURE"), "{json}");
    assert!(
        hl7_2_from_er7_into_json::preserves_segment_order(message, Default::default()).unwrap()
    );
}

#[test]
fn a_segment_with_no_fields_is_an_empty_array() {
    let message = "MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rEVN\rPID|\"\"\rZAA\rZAA|1";
    let json = hl7_2_from_er7_into_json::convert(message).unwrap();
    let compact: String = json.split_whitespace().collect();
    assert!(compact.contains(r#""EVN":[]"#), "{compact}");
    assert!(compact.contains(r#""ZAA":[[],{"#), "{compact}");
    // The explicit null stays null.
    assert!(compact.contains(r#""PID.1":null"#), "{compact}");
}

#[test]
fn mrg_6_is_cx_and_mrg_7_is_xpn() {
    let er7 = "MSH|^~\\&|A|B|C|D|20261207||ADT^A40|1|P|2.5\rMRG||||||VISIT01|FAMILY^GIVEN";
    let json = convert(er7).unwrap();
    let compact: String = json.split_whitespace().collect();
    assert!(
        compact.contains(r#""MRG.6":{"CX.1":"VISIT01"}"#),
        "{compact}"
    );
    assert!(
        compact.contains(r#""MRG.7":{"XPN.1":{"FN.1":"FAMILY"},"XPN.2":"GIVEN"}"#),
        "{compact}"
    );
}

#[test]
fn converts_against_a_supplied_dictionary_and_cli_flag() {
    use hl7_2_from_er7_into_json::{
        convert_preserving_order_with_dictionary, convert_with_dictionary,
        preserves_segment_order_with_dictionary,
    };

    let json_dict = r#"{
        "inherits": "2.5",
        "segments": {"ZPD": ["XPN"]},
        "aliases": {"ZXX_Z01": "ZXX_FLOW"},
        "structures": {
            "ZXX_FLOW": [
                {"segment": "MSH", "required": true},
                {"group": "LOCAL", "required": true, "items": [{"segment": "ZPD", "required": true}]}
            ]
        }
    }"#;
    let dictionary = hl7_2::Dictionary::from_json(json_dict, "vendor").unwrap();
    let er7 = "MSH|^~\\&|A||||1||ZXX^Z01|1|P|2.5\rZPD|FAMILY^GIVEN";
    let options = Options {
        flat: false,
        compact: true,
    };
    let out = convert_with_dictionary(er7, &dictionary, options).unwrap();
    assert!(out.contains(r#""ZXX_FLOW":{"MSH":"#), "{out}");
    assert!(
        out.contains(
            r#""ZXX_FLOW.LOCAL":{"ZPD":{"ZPD.1":{"XPN.1":{"FN.1":"FAMILY"},"XPN.2":"GIVEN"}}}"#
        ),
        "{out}"
    );
    assert!(preserves_segment_order_with_dictionary(er7, &dictionary, options).unwrap());
    assert_eq!(
        convert_preserving_order_with_dictionary(er7, &dictionary, options).unwrap(),
        Some(out.clone())
    );

    let directory = std::env::temp_dir().join(format!("hl7-er7-json-dict-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let dict_path = directory.join("vendor.json");
    let bad_dict_path = directory.join("bad.json");
    std::fs::write(&dict_path, json_dict).unwrap();
    std::fs::write(&bad_dict_path, "not json").unwrap();

    let path = dict_path.to_str().unwrap();
    for args in [
        &["--compact", "--dictionary", path][..],
        &["--compact", "--dictionary", path, "--require-order"][..],
    ] {
        let ok = run_cli(args, er7);
        assert!(ok.status.success(), "{ok:?}");
        assert_eq!(String::from_utf8(ok.stdout).unwrap(), out);
    }

    for bad_args in [
        &["--dictionary"][..],
        &[
            "--dictionary",
            directory.join("missing.json").to_str().unwrap(),
        ][..],
        &["--dictionary", bad_dict_path.to_str().unwrap()][..],
    ] {
        let failed = run_cli(bad_args, er7);
        assert!(!failed.status.success(), "{bad_args:?}");
        assert!(failed.stdout.is_empty());
        if let Some(path) = bad_args.get(1) {
            assert!(String::from_utf8_lossy(&failed.stderr).contains(path));
        }
    }
    std::fs::remove_dir_all(directory).unwrap();
}
