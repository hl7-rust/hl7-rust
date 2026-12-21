//! `hl7 convert xsd-to-dictionary`: moved from hl7-2-from-xsd-into-json-dictionary (`tests/main.rs`) with the command line.

use std::path::PathBuf;
use std::process::Stdio;

fn samples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../hl7-2-from-xsd-into-json-dictionary/samples/example")
}

#[test]
fn cli_contract_covers_conversion_and_argument_errors() {
    let samples = samples();
    let directory = std::env::temp_dir().join(format!("hl7-xsd-json-cli-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let output_path = directory.join("dictionary.json");

    let output = crate::hl7(&["convert", "xsd-to-dictionary"])
        .arg("--name")
        .arg("example")
        .arg("--version-id")
        .arg("2.5.1")
        .arg("--inherits")
        .arg("2.5")
        .arg("--alias")
        .arg("ADT_A40=ADT_A39")
        .arg("--structure")
        .arg("ADT_A39")
        .arg("--output")
        .arg(&output_path)
        .arg("--")
        .arg(&samples)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let json = std::fs::read_to_string(&output_path).unwrap();
    assert!(json.contains(r#""version": "2.5.1""#));
    assert!(json.contains(r#""ADT_A40": "ADT_A39""#));

    for flag in ["--help", "--version"] {
        assert!(
            crate::hl7(&["convert", "xsd-to-dictionary"])
                .arg(flag)
                .output()
                .unwrap()
                .status
                .success()
        );
    }
    let help = String::from_utf8(
        crate::hl7(&["convert", "xsd-to-dictionary"])
            .arg("--help")
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    assert!(help.contains("HL7®"), "{help}");
    assert!(
        help.contains("are the registered trademarks of Health Level Seven"),
        "{help}"
    );
    for args in [
        vec!["--unknown"],
        vec!["--output"],
        vec!["--name"],
        vec!["--version-id"],
        vec!["--inherits"],
        vec!["--structure"],
        vec!["--alias"],
        vec!["--alias", "invalid"],
        vec!["first", "second"],
    ] {
        let output = crate::hl7(&["convert", "xsd-to-dictionary"])
            .args(args)
            .output()
            .unwrap();
        assert!(!output.status.success());
    }
    assert!(
        !crate::hl7(&["convert", "xsd-to-dictionary"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(
        !crate::hl7(&["convert", "xsd-to-dictionary"])
            .arg("missing-directory")
            .output()
            .unwrap()
            .status
            .success()
    );

    let output = crate::hl7(&["convert", "xsd-to-dictionary"])
        .arg(&samples)
        .arg("--output")
        .arg(&directory)
        .output()
        .unwrap();
    assert!(!output.status.success(), "writing to a directory must fail");

    let mut child = crate::hl7(&["convert", "xsd-to-dictionary"])
        .arg(&samples)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    assert!(
        !child.wait().unwrap().success(),
        "a closed stdout must fail"
    );

    std::fs::remove_dir_all(directory).unwrap();
}

fn run_xsd(args: &[&str]) -> std::process::Output {
    crate::hl7(&["convert", "xsd-to-dictionary"])
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn the_command_line_names_what_is_wrong_with_an_argument() {
    let stderr = |args: &[&str]| String::from_utf8(run_xsd(args).stderr).unwrap();
    let samples = samples();
    let directory = samples.to_str().unwrap();
    // An option it does not know is an unknown option, not a directory.
    assert!(stderr(&["--unknown", directory]).contains("unexpected argument '--unknown'"));
    // A lone dash is a directory name, not an option.
    assert!(!stderr(&["-"]).contains("unexpected argument"));
    // An alias needs both sides.
    for alias in ["=STRUCTURE", "CODE_TRIGGER=", "no-equals"] {
        let message = stderr(&["--alias", alias, directory]);
        assert!(
            message.contains("expected CODE_TRIGGER=STRUCTURE"),
            "{alias}: {message}"
        );
    }
    assert!(
        run_xsd(&["--alias", "ADT_A04=ADT_A01", directory])
            .status
            .success()
    );
}
