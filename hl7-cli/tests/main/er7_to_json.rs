//! `hl7 convert er7-to-json`: moved from hl7-2-from-er7-into-json (`tests/main.rs`) with the command line.

use hl7_2_from_er7_into_json::{Options, convert, preserves_segment_order};
use std::io::Write;
use std::process::{Output, Stdio};

fn run_cli(args: &[&str], stdin: &str) -> Output {
    let mut child = crate::hl7(&["convert", "er7-to-json"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The command may refuse its arguments and exit before reading.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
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
            .contains("unexpected argument '--unknown'")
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
    let output = crate::hl7(&["convert", "er7-to-json"])
        .stdin(Stdio::from(std::fs::File::open(&directory).unwrap()))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        !crate::hl7(&["convert", "er7-to-json"])
            .arg(directory.join("missing.hl7"))
            .output()
            .unwrap()
            .status
            .success()
    );

    let mut child = crate::hl7(&["convert", "er7-to-json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    // The command may refuse its arguments and exit before reading.
    let _ = child.stdin.take().unwrap().write_all(message.as_bytes());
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
    let result = crate::hl7(&["convert", "er7-to-json"])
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

const TWO_OBSERVATIONS: &str = "MSH|^~\\&|LAB||||20260814||ORU^R01|1|P|2.5\r\
PID|1||ID1\r\
OBR|1|ORD1\r\
OBX|1|NM|A^A||1\r\
NTE|1||note for A\r\
OBX|2|NM|B^B||2\r\
NTE|1||note for B";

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
fn the_cli_takes_a_file_name_without_a_separator() {
    let output = crate::hl7(&["convert", "er7-to-json"])
        .arg("../hl7-2-from-er7-into-json/samples/oru_r01.hl7")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(!output.stdout.is_empty());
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
    let dictionary = hl7_core::v2::Dictionary::from_json(json_dict, "vendor").unwrap();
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

#[test]
fn default_dictionary_names_v25_components() {
    // Even a message declaring 2.6 uses the default conversion dictionary.
    // MSH-7 is TS in 2.5 and DTM in 2.6.
    let message = "MSH|^~\\&|A||||20261227||ADT^A01|1|T|2.6\rPID|1||||FAMILY^GIVEN";
    let output = run_cli(&["--compact", "--flat"], message);
    assert!(output.status.success(), "{output:?}");
    let json = String::from_utf8(output.stdout).unwrap();
    assert!(json.contains(r#""MSH.7":{"TS.1":"20261227"}"#), "{json}");
    assert!(json.contains(r#""XPN.1":{"FN.1":"FAMILY"}"#), "{json}");
}

/// Spec §4: batch segments belong to no message, so leaving them out is said
/// on standard error. The converted documents and the exit status are those of
/// the messages alone.
#[test]
fn batch_segments_that_are_left_out_are_reported() {
    let message = "MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rPID|1\r";
    let alone = run_cli(&[], message);
    assert!(alone.status.success());
    assert!(alone.stderr.is_empty());

    let batch = run_cli(&[], &format!("BHS|^~\\&\r{message}BTS|1\r"));
    assert!(batch.status.success());
    assert_eq!(batch.stdout, alone.stdout);
    assert_eq!(
        String::from_utf8(batch.stderr).unwrap(),
        "hl7: warning: the batch segments (FHS, BHS, BTS, FTS) are not part of any message \
         and were left out\n"
    );
}
