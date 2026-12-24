//! `hl7 fake` (spec §3).

use crate::v2::cli;

/// Run `hl7` with these arguments and no input, returning
/// (exit status, stdout, stderr).
fn fake(arguments: &[&str]) -> (i32, String, String) {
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
fn the_cli_fakes_the_same_messages_for_the_same_seed() {
    let arguments = ["fake", "--count", "20", "--seed", "42", "--type", "ORU^R01"];
    let (status, first, _) = fake(&arguments);
    assert_eq!(status, 0);
    let (_, second, _) = fake(&arguments);
    assert_eq!(first, second);
    let (_, other, _) = fake(&["fake", "--count", "20", "--seed", "43", "--type", "ORU^R01"]);
    assert_ne!(first, other);
    // A run that was told its seed has nothing to say about it.
    assert_eq!(fake(&arguments).2, "");
}

#[test]
fn a_run_without_a_seed_is_new_and_names_the_seed_that_repeats_it() {
    let arguments = ["fake", "--count", "3", "-v", "2.3"];
    let (status, first, named) = fake(&arguments);
    assert_eq!(status, 0);
    let (_, second, named_second) = fake(&arguments);
    assert_ne!(first, second);
    assert_ne!(named, named_second);

    // The seed is in the note twice, and is all that is needed to repeat it.
    let seed = named
        .strip_prefix("hl7: seed ")
        .and_then(|rest| rest.split_once(';'))
        .map(|(seed, _)| seed)
        .unwrap();
    assert_eq!(
        named,
        format!("hl7: seed {seed}; add --seed {seed} to repeat this run\n")
    );
    let again = [&arguments[..], &["--seed", seed]].concat();
    assert_eq!(fake(&again), (0, first, String::new()));
}

#[test]
fn a_closed_standard_error_does_not_stop_a_run_without_a_seed() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let output = crate::hl7(&["fake"]).stderr(writer).output().unwrap();
    assert!(output.status.success());
    assert!(output.stdout.starts_with(b"MSH|"));
}

#[test]
fn the_cli_fakes_every_type_in_turn_unless_told_which() {
    let (status, out, _) = fake(&["fake", "--count", "10"]);
    assert_eq!(status, 0);
    let messages = hl7_core::v2::split_messages(&out);
    let triggers: Vec<(String, String)> = messages
        .iter()
        .map(|text| {
            let message = hl7_core::v2::parse(text).unwrap();
            let part = |path| message.get(path).unwrap().unwrap();
            (part("MSH-9.1"), part("MSH-9.2"))
        })
        .collect();
    let kinds = hl7_fake::Kind::ALL.map(|kind| {
        let (code, trigger) = kind.code_and_trigger();
        (code.to_string(), trigger.to_string())
    });
    assert_eq!(triggers, [kinds.clone(), kinds].concat());
    // One type is still one type.
    let (_, out, _) = fake(&["fake", "--count", "4", "--type", "ADT^A04"]);
    assert_eq!(out.matches("|ADT^A04^ADT_A01|").count(), 4);
}

#[test]
fn the_cli_fakes_test_messages_that_read_back() {
    let (status, out, _) = fake(&[
        "fake", "--count", "6", "--seed", "9", "--type", "ADT^A01", "--type", "ORM_O01", "--type",
        "ORU^R01",
    ]);
    assert_eq!(status, 0);
    let messages = hl7_core::v2::split_messages(&out);
    assert_eq!(messages.len(), 6);
    assert_eq!(out.lines().count(), 6, "one message per line");
    let structures = ["ADT_A01", "ORM_O01", "ORU_R01"];
    for (index, text) in messages.iter().enumerate() {
        let message = hl7_core::v2::parse(text).unwrap();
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
    // What fake writes, the reader takes straight back.
    let (status, checked) = cli(&["--check"], &out);
    assert_eq!((status, checked.as_str()), (0, "ok\nok\nok\nok\nok\nok\n"));

    let (status, out, _) = fake(&["fake", "-v", "2.3", "--type", "ADT^A08"]);
    assert_eq!(status, 0);
    assert_eq!(
        hl7_core::v2::parse(&out)
            .unwrap()
            .get("MSH-12")
            .unwrap()
            .as_deref(),
        Some("2.3")
    );
}

#[test]
fn the_cli_fake_rejects_bad_usage_and_writes_files() {
    for arguments in [
        &["fake", "--count", "0"][..],
        &["fake", "--count", "many"][..],
        &["fake", "--type", "ADT^A99"][..],
        &["fake", "--seed", "-1"][..],
        &["fake", "--hl7-version", "9.9"][..],
        &["fake", "input.hl7"][..],
        &["fake", "--er7"][..],
    ] {
        let (status, out, err) = fake(arguments);
        assert_eq!(status, 2, "{arguments:?}");
        assert!(out.is_empty(), "{arguments:?}");
        assert!(err.contains("error:"), "{arguments:?}: {err}");
    }
    let directory = std::env::temp_dir().join(format!("hl7-fake-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("generated.hl7");
    let seeded = ["fake", "--count", "3", "--seed", "5"];
    let (status, out, _) = fake(&[&seeded[..], &["-o", path.to_str().unwrap()]].concat());
    assert_eq!((status, out.as_str()), (0, ""));
    let written = std::fs::read_to_string(&path).unwrap();
    assert_eq!(written, fake(&seeded).1);
    let unwritable = directory.join("missing").join("generated.hl7");
    assert_eq!(fake(&["fake", "-o", unwritable.to_str().unwrap()]).0, 1);
    std::fs::remove_dir_all(directory).unwrap();
}

/// Runs `hl7 fake` writing into a pipe whose reading end is already
/// closed, so every write fails, and returns its status and standard error.
fn fake_into_a_closed_pipe(count: &str) -> (i32, String) {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let output = crate::hl7(&["fake", "--count", count])
        .stdout(writer)
        .output()
        .unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn the_cli_fake_reports_a_failed_write_while_generating_or_at_the_end() {
    // Many messages: the buffer fills, and a write inside the loop fails.
    let (status, error) = fake_into_a_closed_pipe("10000");
    assert_eq!(status, 1, "{error}");
    assert!(error.contains("hl7: error: cannot write output"), "{error}");
    // One message fits in the buffer, so the final flush is what fails.
    let (status, error) = fake_into_a_closed_pipe("1");
    assert_eq!(status, 1, "{error}");
    assert!(error.contains("hl7: error: cannot write output"), "{error}");
}
