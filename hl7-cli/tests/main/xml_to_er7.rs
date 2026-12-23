//! `hl7 convert xml-to-er7`: moved from hl7-2-from-xml-into-er7 (`tests/main.rs`) with the command line.

/// The CLI takes at most one input, and `-` is an input like any other.
///
/// Before the guard, `prog file.xml -` silently replaced the named file
/// with standard input: the converter ran, exited zero, and converted
/// something the caller had not asked for.
#[test]
fn a_second_input_is_an_error_even_when_it_is_a_dash() {
    use std::process::Stdio;

    let run = |args: &[&str]| {
        let output = crate::hl7(&["convert", "xml-to-er7"])
            .args(args)
            .stdin(Stdio::null())
            .output()
            .expect("failed to run the CLI");
        (
            output.status.success(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    };

    for args in [
        ["../hl7-2-from-xml-into-er7/samples/misc.xml", "-"].as_slice(),
        ["-", "../hl7-2-from-xml-into-er7/samples/misc.xml"].as_slice(),
        ["-", "-"].as_slice(),
        [
            "../hl7-2-from-xml-into-er7/samples/misc.xml",
            "../hl7-2-from-xml-into-er7/samples/misc.xml",
        ]
        .as_slice(),
    ] {
        let (ok, stderr) = run(args);
        assert!(!ok, "{args:?} was accepted");
        assert!(
            stderr.contains("unexpected argument"),
            "{args:?} reported {stderr:?}"
        );
    }

    // One input still works, from either form.
    assert!(run(&["../hl7-2-from-xml-into-er7/samples/misc.xml"]).0);
}

#[test]
fn cli_converts_the_same_sample_from_a_file_and_stdin() {
    use std::io::Write;
    use std::process::Stdio;
    let from_file = crate::hl7(&["convert", "xml-to-er7"])
        .arg("--")
        .arg("../hl7-2-from-xml-into-er7/samples/orm_o01.xml")
        .output()
        .expect("failed to run the CLI with a file");
    assert!(from_file.status.success(), "{from_file:?}");

    let input = std::fs::read("../hl7-2-from-xml-into-er7/samples/orm_o01.xml").unwrap();
    let mut child = crate::hl7(&["convert", "xml-to-er7"])
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run the CLI with stdin");
    // The command may refuse its arguments and exit before reading.
    let _ = child.stdin.take().unwrap().write_all(&input);
    let from_stdin = child.wait_with_output().unwrap();
    assert!(from_stdin.status.success(), "{from_stdin:?}");

    assert_eq!(from_stdin.stdout, from_file.stdout);
    assert!(from_file.stdout.windows(5).any(|bytes| bytes == b"\rPID|"));
}

#[test]
fn cli_options_output_and_usage_errors_are_covered() {
    use std::io::Write;
    use std::process::Stdio;
    for flag in ["--help", "--version"] {
        assert!(
            crate::hl7(&["convert", "xml-to-er7"])
                .arg(flag)
                .output()
                .unwrap()
                .status
                .success()
        );
    }
    let help = String::from_utf8(
        crate::hl7(&["convert", "xml-to-er7"])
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
    let unknown = crate::hl7(&["convert", "xml-to-er7"])
        .arg("--unknown")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        String::from_utf8(unknown.stderr)
            .unwrap()
            .contains("unexpected argument")
    );
    for args in [
        &["--unknown"][..],
        &["--output"][..],
        &["--terminator"][..],
        &["--terminator", "other"][..],
        &["missing.xml"][..],
    ] {
        assert!(
            !crate::hl7(&["convert", "xml-to-er7"])
                .args(args)
                .output()
                .unwrap()
                .status
                .success()
        );
    }

    let directory = std::env::temp_dir().join(format!("hl7-xml-er7-cli-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let output = directory.join("output.hl7");
    let result = crate::hl7(&["convert", "xml-to-er7"])
        .arg("--terminator")
        .arg("crlf")
        .arg("--trailing-terminator")
        .arg("../hl7-2-from-xml-into-er7/samples/misc.xml")
        .arg("--output")
        .arg(&output)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let text = std::fs::read(&output).unwrap();
    assert!(text.ends_with(b"\r\n"));
    assert!(text.windows(6).any(|bytes| bytes == b"\r\nPID|"));
    assert!(
        crate::hl7(&["convert", "xml-to-er7"])
            .arg("--terminator")
            .arg("lf")
            .arg("../hl7-2-from-xml-into-er7/samples/misc.xml")
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(
        crate::hl7(&["convert", "xml-to-er7"])
            .arg("--terminator")
            .arg("cr")
            .arg("../hl7-2-from-xml-into-er7/samples/misc.xml")
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(
        !crate::hl7(&["convert", "xml-to-er7"])
            .arg("../hl7-2-from-xml-into-er7/samples/misc.xml")
            .arg("--output")
            .arg(&directory)
            .output()
            .unwrap()
            .status
            .success()
    );
    let result = crate::hl7(&["convert", "xml-to-er7"])
        .stdin(Stdio::from(std::fs::File::open(&directory).unwrap()))
        .output()
        .unwrap();
    assert!(!result.status.success());

    let mut invalid = crate::hl7(&["convert", "xml-to-er7"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    // The command may refuse its arguments and exit before reading.
    let _ = invalid.stdin.take().unwrap().write_all(b"not xml");
    assert!(!invalid.wait().unwrap().success());

    let large_input = directory.join("large.xml");
    std::fs::write(
        &large_input,
        format!(
            r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH><NTE><NTE.3>{}</NTE.3></NTE></X>"#,
            "x".repeat(128 * 1024)
        ),
    )
    .unwrap();
    let mut closed = crate::hl7(&["convert", "xml-to-er7"])
        .arg(&large_input)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    drop(closed.stdout.take());
    assert!(!closed.wait().unwrap().success());
    std::fs::remove_dir_all(directory).unwrap();
}
