//! `hl7 generate` (spec §3).

use crate::v2::cli;

/// Run `hl7` with these arguments and no input, returning
/// (exit status, stdout, stderr).
fn generate(arguments: &[&str]) -> (i32, String, String) {
    let output = crate::hl7(&[])
        .args(arguments)
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn the_cli_generates_the_same_messages_for_the_same_seed() {
    let arguments = [
        "generate", "--count", "20", "--seed", "42", "--type", "ORU^R01",
    ];
    let (status, first, _) = generate(&arguments);
    assert_eq!(status, 0);
    let (_, second, _) = generate(&arguments);
    assert_eq!(first, second);
    let (_, other, _) = generate(&[
        "generate", "--count", "20", "--seed", "43", "--type", "ORU^R01",
    ]);
    assert_ne!(first, other);
    // The defaults are a fixed seed too, never the clock.
    assert_eq!(
        generate(&["generate"]).1,
        generate(&["generate", "--seed", "0"]).1
    );
}

#[test]
fn the_cli_generates_test_messages_that_read_back() {
    let (status, out, _) = generate(&[
        "generate", "--count", "6", "--seed", "9", "--type", "ADT^A01", "--type", "ORM_O01",
        "--type", "ORU^R01",
    ]);
    assert_eq!(status, 0);
    let messages = hl7_2::split_messages(&out);
    assert_eq!(messages.len(), 6);
    assert_eq!(out.lines().count(), 6, "one message per line");
    let structures = ["ADT_A01", "ORM_O01", "ORU_R01"];
    for (index, text) in messages.iter().enumerate() {
        let message = hl7_2::parse(text).unwrap();
        assert_eq!(message.structure_id(), structures[index % 3], "{text}");
        assert_eq!(message.get("MSH-11").unwrap().as_deref(), Some("T"));
        assert_eq!(message.get("MSH-4").unwrap().as_deref(), Some("SYNTHETIC"));
        assert_eq!(
            message.get("PID-3.4").unwrap().as_deref(),
            Some("SYNTHETIC")
        );
        let control = format!("SYN{:08}", index + 1);
        assert_eq!(
            message.get("MSH-10").unwrap().as_deref(),
            Some(control.as_str())
        );
    }
    // What generate writes, the reader takes straight back.
    let (status, checked) = cli(&["--check"], &out);
    assert_eq!((status, checked.as_str()), (0, "ok\nok\nok\nok\nok\nok\n"));

    let (status, out, _) = generate(&["generate", "-v", "2.3", "--type", "ADT^A08"]);
    assert_eq!(status, 0);
    assert_eq!(
        hl7_2::parse(&out)
            .unwrap()
            .get("MSH-12")
            .unwrap()
            .as_deref(),
        Some("2.3")
    );
}

#[test]
fn the_cli_generate_rejects_bad_usage_and_writes_files() {
    for arguments in [
        &["generate", "--count", "0"][..],
        &["generate", "--count", "many"][..],
        &["generate", "--type", "ADT^A99"][..],
        &["generate", "--seed", "-1"][..],
        &["generate", "--hl7-version", "9.9"][..],
        &["generate", "input.hl7"][..],
        &["generate", "--er7"][..],
    ] {
        let (status, out, err) = generate(arguments);
        assert_eq!(status, 2, "{arguments:?}");
        assert!(out.is_empty(), "{arguments:?}");
        assert!(err.contains("error:"), "{arguments:?}: {err}");
    }
    let directory = std::env::temp_dir().join(format!("hl7-v2-generate-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("generated.hl7");
    let (status, out, _) = generate(&["generate", "--count", "3", "-o", path.to_str().unwrap()]);
    assert_eq!((status, out.as_str()), (0, ""));
    let written = std::fs::read_to_string(&path).unwrap();
    assert_eq!(written, generate(&["generate", "--count", "3"]).1);
    let unwritable = directory.join("missing").join("generated.hl7");
    assert_eq!(
        generate(&["generate", "-o", unwritable.to_str().unwrap()]).0,
        1
    );
    std::fs::remove_dir_all(directory).unwrap();
}

/// Runs `hl7 generate` writing into a pipe whose reading end is already
/// closed, so every write fails, and returns its status and standard error.
fn generate_into_a_closed_pipe(count: &str) -> (i32, String) {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let output = crate::hl7(&["generate", "--count", count])
        .stdout(writer)
        .output()
        .unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn the_cli_generate_reports_a_failed_write_while_generating_or_at_the_end() {
    // Many messages: the buffer fills, and a write inside the loop fails.
    let (status, error) = generate_into_a_closed_pipe("10000");
    assert_eq!(status, 1, "{error}");
    assert!(error.contains("hl7: error: cannot write output"), "{error}");
    // One message fits in the buffer, so the final flush is what fails.
    let (status, error) = generate_into_a_closed_pipe("1");
    assert_eq!(status, 1, "{error}");
    assert!(error.contains("hl7: error: cannot write output"), "{error}");
}
