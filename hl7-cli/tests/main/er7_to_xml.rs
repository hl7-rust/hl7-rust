//! `hl7 convert er7-to-xml`: moved from hl7-2-from-er7-into-xml (`tests/main.rs`) with the command line.

use std::io::Write;
use std::process::{Output, Stdio};

fn run_cli(args: &[&str], stdin: &str) -> Output {
    let mut child = crate::hl7(&["convert", "er7-to-xml"])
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
    let output = run_cli(&["--flat", "-"], message);
    assert!(output.status.success());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("<PID.1>1</PID.1>")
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
        &["--dictionary"][..],
        &["first", "second"][..],
        &["first", "-"][..],
    ] {
        let output = run_cli(args, "");
        assert!(!output.status.success());
        assert!(String::from_utf8(output.stderr).unwrap().contains("error:"));
    }
    assert!(!run_cli(&[], "not a message").status.success());
    assert!(!run_cli(&[], "").status.success());
    let missing_dict = run_cli(&["--dictionary", "missing.json"], message);
    assert!(!missing_dict.status.success());
    assert!(missing_dict.stdout.is_empty());
    assert!(String::from_utf8_lossy(&missing_dict.stderr).contains("missing.json"));

    let directory =
        std::env::temp_dir().join(format!("hl7-er7-xml-cli-errors-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let invalid_dictionary = directory.join("invalid.json");
    std::fs::write(&invalid_dictionary, "{").unwrap();
    let invalid_dict_out = run_cli(
        &["--dictionary", invalid_dictionary.to_str().unwrap()],
        message,
    );
    assert!(!invalid_dict_out.status.success());
    assert!(invalid_dict_out.stdout.is_empty());
    assert!(
        String::from_utf8_lossy(&invalid_dict_out.stderr)
            .contains(invalid_dictionary.to_str().unwrap())
    );
    assert!(
        !run_cli(&["--output", directory.to_str().unwrap()], message)
            .status
            .success()
    );
    let output = crate::hl7(&["convert", "er7-to-xml"])
        .stdin(Stdio::from(std::fs::File::open(&directory).unwrap()))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        !crate::hl7(&["convert", "er7-to-xml"])
            .arg(&directory)
            .output()
            .unwrap()
            .status
            .success()
    );

    let mut child = crate::hl7(&["convert", "er7-to-xml"])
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
fn cli_uses_a_dictionary_and_output_file() {
    let directory = std::env::temp_dir().join(format!("hl7-er7-xml-cli-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let input = directory.join("input.hl7");
    let dictionary = directory.join("dictionary.json");
    let output = directory.join("output.xml");
    std::fs::write(&input, "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rPID|1").unwrap();
    // PID-2 is required, so only the schema shape writes it when it is empty.
    std::fs::write(
        &dictionary,
        r#"{"inherits":"2.5","segments":{"PID":["SI",{"type":"ST","required":true}]}}"#,
    )
    .unwrap();
    let unshaped = crate::hl7(&["convert", "er7-to-xml", "--dictionary"])
        .arg(&dictionary)
        .arg(&input)
        .output()
        .unwrap();
    assert!(unshaped.status.success());
    assert!(
        !String::from_utf8(unshaped.stdout)
            .unwrap()
            .contains("<PID.2")
    );
    let result = crate::hl7(&["convert", "er7-to-xml"])
        .arg("--dictionary")
        .arg(&dictionary)
        .arg("--schema-shape")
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
    let xml = std::fs::read_to_string(&output).unwrap();
    assert!(xml.contains("<PID.1>1</PID.1>"), "{xml}");
    assert!(xml.contains("<PID.2/>"), "{xml}");
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_cli_takes_a_file_name_without_a_separator() {
    let output = crate::hl7(&["convert", "er7-to-xml"])
        .arg("../hl7-2-from-er7-into-xml/samples/oru_r01.hl7")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(!output.stdout.is_empty());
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
