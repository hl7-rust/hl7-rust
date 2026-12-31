//! `hl7 convert json-to-er7`: moved from hl7-2-from-json-into-er7 (`tests/main.rs`) with the command line.

use std::io::Write;
use std::process::{Output, Stdio};

fn run_cli(args: &[&str], stdin: &str) -> Output {
    let mut child = crate::hl7(&["convert", "json-to-er7"])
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
    let json = r#"{"X":{"MSH":{"MSH.1":"|","MSH.2":"^~\\&"},"PID":{"PID.1":"1"}}}"#;
    let output = run_cli(
        &["--terminator", "crlf", "--trailing-terminator", "-"],
        json,
    );
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "MSH|^~\\&\r\nPID|1\r\n"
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
    assert!(run_cli(&["--terminator", "lf"], json).status.success());
    assert!(run_cli(&["--terminator", "cr"], json).status.success());
    let unknown = run_cli(&["--unknown"], "");
    assert!(
        String::from_utf8(unknown.stderr)
            .unwrap()
            .contains("unexpected argument '--unknown'")
    );
    for args in [
        &["--unknown"][..],
        &["--output"][..],
        &["--terminator"][..],
        &["--terminator", "other"][..],
        &["first", "second"][..],
        &["first", "-"][..],
    ] {
        let output = run_cli(args, "");
        assert!(!output.status.success());
        assert!(String::from_utf8(output.stderr).unwrap().contains("error:"));
    }
    assert!(!run_cli(&[], "not json").status.success());

    let directory =
        std::env::temp_dir().join(format!("hl7-json-er7-cli-errors-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    assert!(
        !run_cli(&["--output", directory.to_str().unwrap()], json)
            .status
            .success()
    );
    let output = crate::hl7(&["convert", "json-to-er7"])
        .stdin(Stdio::from(std::fs::File::open(&directory).unwrap()))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        !crate::hl7(&["convert", "json-to-er7"])
            .arg(directory.join("missing.json"))
            .output()
            .unwrap()
            .status
            .success()
    );

    let large_input = directory.join("large.json");
    std::fs::write(
        &large_input,
        format!(
            r#"{{"X":{{"MSH":{{"MSH.1":"|","MSH.2":"^~\\&"}},"OBX":{{"OBX.5":"{}"}}}}}}"#,
            "x".repeat(128 * 1024)
        ),
    )
    .unwrap();
    let mut child = crate::hl7(&["convert", "json-to-er7"])
        .arg(&large_input)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    assert!(!child.wait().unwrap().success());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn cli_reads_and_writes_named_files() {
    let directory = std::env::temp_dir().join(format!("hl7-json-er7-cli-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let input = directory.join("input.json");
    let output = directory.join("output.hl7");
    std::fs::write(
        &input,
        r#"{"X":{"MSH":{"MSH.1":"|","MSH.2":"^~\\&"},"PID":{"PID.1":"1"}}}"#,
    )
    .unwrap();
    let result = crate::hl7(&["convert", "json-to-er7"])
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
    assert_eq!(
        std::fs::read_to_string(&output).unwrap(),
        "MSH|^~\\&\rPID|1"
    );
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_cli_takes_a_file_name_without_a_separator() {
    let output = crate::hl7(&["convert", "json-to-er7"])
        .arg("../hl7-2-from-json-into-er7/samples/oru_r01.json")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(!output.stdout.is_empty());
}

/// A segment or group that is not an object fails the command; nothing is
/// written.
#[test]
fn a_value_where_a_segment_or_group_belongs_fails() {
    for entry in [
        r#""PID":"SMITH""#,
        r#""PID":[[{"PID.1":"1"}]]"#,
        r#""X.G":"SMITH""#,
        r#""NTE":5"#,
    ] {
        let json = format!(r#"{{"X":{{"MSH":{{"MSH.1":"|","MSH.2":"^~\\&"}},{entry}}}}}"#);
        let output = run_cli(&[], &json);
        assert_eq!(output.status.code(), Some(1), "{entry}");
        assert!(output.stdout.is_empty(), "{entry}");
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains("at byte"), "{entry}: {error}");
    }
}
