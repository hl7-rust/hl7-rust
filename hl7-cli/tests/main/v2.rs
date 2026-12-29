//! `hl7 v2`: moved from hl7-core (`tests/main/integration.rs`) with the command line.

/// A lab result message: two results, a specimen, and a note.
const ORU: &str = "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000||ORU^R01|MSG00042|P|2.5\r\
                   PID|1||444333222^^^ACME&1.2.3.4&ISO^MR||EVERYWOMAN^EVE^E||19620320|F\r\
                   PV1|1|O|OP^^^ACME\r\
                   ORC|RE|ORD776655\r\
                   OBR|1|ORD776655|LAB2233|24331-1^Lipid Panel^LN|||20260813071500\r\
                   OBX|1|NM|2093-3^Cholesterol^LN||187|mg/dL|<200|N|||F\r\
                   OBX|2|CE|10331-7^Rh Type^LN||D^Rh positive^LN|||N|||F\r\
                   NTE|1||Fasting sample.";

/// Run the CLI binary with `arguments` and this input, returning
/// (exit status, stdout).
pub(crate) fn cli(arguments: &[&str], input: &str) -> (i32, String) {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = crate::hl7(&["v2"])
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the binary is built before its integration tests run");
    // A CLI given bad usage (the case this helper exists to test) exits
    // before it ever reads stdin, and closes that end of the pipe on the
    // way out. Whether this write lands before or after that close is a
    // race decided by process scheduling, not by anything this test
    // controls — so a BrokenPipe here means "the child didn't want the
    // input," which is a real, exercised outcome, not a test failure.
    // What the test actually asserts on is the exit status and stdout
    // below, which `wait_with_output` reports correctly either way.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    let output = child.wait_with_output().unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stdout).unwrap(),
    )
}

#[test]
fn the_cli_renders_a_v26_acknowledgement() {
    let input = "MSH|^~\\&|||||20240229||ACK|1|P|2.6\r\nMSA|AA|1\r\n";
    let (status, tree) = cli(&["--tree"], input);
    assert_eq!(status, 0);
    assert_eq!(
        tree,
        include_str!("snapshots/ack-v26-tree.txt").replace("\r\n", "\n")
    );
    let (status, er7) = cli(&["--er7", "--set", "MSA-2=A|B"], input);
    assert_eq!(status, 0);
    assert_eq!(er7, "MSH|^~\\&|||||20240229||ACK|1|P|2.6\rMSA|AA|A\\F\\B\n");
}

#[test]
fn the_cli_prints_a_tree_by_default() {
    let (status, out) = cli(&[], ORU);
    assert_eq!(status, 0);
    assert!(out.starts_with("ORU_R01\n"), "{out}");
    assert!(out.contains("      XPN.1 = EVERYWOMAN"), "{out}");
    assert!(out.contains("ORU_R01.ORDER_OBSERVATION"), "{out}");

    let (status, explicit) = cli(&["--tree", "-"], ORU);
    assert_eq!(status, 0);
    assert_eq!(explicit, out);

    let (_, flat) = cli(&["--flat"], ORU);
    assert!(!flat.contains("ORDER_OBSERVATION"), "{flat}");
    assert!(flat.contains("XPN.1 = EVERYWOMAN"), "{flat}");
}

#[test]
fn the_cli_queries_sets_and_checks() {
    let (status, out) = cli(&["-q", "OBX-5"], ORU);
    assert_eq!((status, out.as_str()), (0, "187\nD^Rh positive^LN\n"));

    let (status, out) = cli(&["-s", "PID-8=M", "-e"], ORU);
    assert_eq!(status, 0);
    assert!(out.contains("|19620320|M\r"), "{out}");

    // The first output wins, and one given twice counts where it came last.
    let (_, out) = cli(&["-e", "-q", "OBX-5"], ORU);
    assert!(out.starts_with("MSH|"), "{out}");
    let (_, out) = cli(&["-e", "-q", "OBX-5", "-e"], ORU);
    assert!(out.starts_with("187\n"), "{out}");

    let (status, out) = cli(&["--check"], ORU);
    assert_eq!((status, out.as_str()), (0, "ok\n"));

    // Exit status 2 marks a message that failed its check, so a shell
    // pipeline can act on it.
    let bad = "MSH|^~\\&|A||||20260814||ACK^A01|1|P|2.5";
    let (status, out) = cli(&["--check"], bad);
    assert_eq!(status, 2);
    assert!(
        out.contains("error: MSA: structure ACK requires a MSA segment"),
        "{out}"
    );
}

#[test]
fn the_cli_reads_a_batch_and_a_dictionary() {
    let batch = std::fs::read_to_string("../hl7-core/samples/batch.hl7").unwrap();
    let (status, out) = cli(&["-q", "MSH-10"], &batch);
    assert_eq!((status, out.as_str()), (0, "MSG00001\nMSG00002\n"));
    let (status, trees) = cli(&[], &batch);
    assert_eq!(status, 0);
    assert!(trees.contains("\n\n"), "{trees}");

    let (status, out) = cli(
        &[
            "-d",
            "../hl7-core/samples/acme.json",
            "--flat",
            "-q",
            "ZAC-2.2",
        ],
        "MSH|^~\\&|ACME||||20260814||ADT^A01|1|P|2.5\rZAC|7|SMITH^JOHN",
    );
    assert_eq!((status, out.as_str()), (0, "JOHN\n"));
}

#[test]
fn a_file_can_be_edited_in_place() {
    let directory = std::env::temp_dir().join(format!("hl7-in-place-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("m.hl7");
    std::fs::write(&path, ORU).unwrap();
    let file = path.to_str().unwrap();
    let edit = |change: &str| cli(&["--er7", "--set", change, "-o", file, file], "").0;
    assert_eq!(edit("PID-8=M"), 0);
    let edited = std::fs::read_to_string(&path).unwrap();
    assert!(edited.contains("|19620320|M\r"), "{edited}");
    // A failed edit leaves the file as it was, and nothing beside it.
    assert_eq!(edit("ZZZ-1=M"), 1);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), edited);
    assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn er7_output_warns_when_batch_segments_are_left_out() {
    let batch = "../hl7-core/samples/batch.hl7";
    let warned = |arguments: &[&str]| {
        let output = crate::hl7(&["v2"]).args(arguments).output().unwrap();
        assert_eq!(output.status.code(), Some(0));
        String::from_utf8(output.stderr).unwrap()
    };
    assert!(warned(&["--er7", batch]).starts_with("hl7: warning: the batch segments"));
    // Nothing is lost by reading, or from a file that is not a batch.
    assert_eq!(warned(&["-q", "MSH-10", batch]), "");
    assert_eq!(warned(&["--er7", "../hl7-core/samples/oru_r01.hl7"]), "");
}

#[test]
fn the_cli_reports_bad_usage_without_a_stack_trace() {
    // A usage error exits with clap's status, 2, and prints nothing on
    // standard output (spec §2).
    let (status, out) = cli(&["--nonsense"], ORU);
    assert_eq!((status, out.as_str()), (2, ""));
    let (status, _) = cli(&["-q", "PID-0"], ORU);
    assert_eq!(status, 1);
    let (status, _) = cli(&["/nonexistent/hl7-input-file.hl7"], "");
    assert_eq!(status, 1);
    let (status, _) = cli(&["-o", "/nonexistent-dir-hl7/out.hl7"], ORU);
    assert_eq!(status, 1);
    let (status, tree) = cli(&[], "MSH|^~\\&|A||||20240101||ACK|1|P|2.5\rMSA|AA|1|\"\"");
    assert_eq!(status, 0);
    assert!(tree.contains("= \"\""), "{tree}");
    let (status, out) = cli(&["--help"], "");
    assert_eq!(status, 0);
    assert!(out.contains("Usage: hl7 v2"), "{out}");
    assert!(out.contains("HL7®"), "{out}");
    assert!(
        out.contains("are the registered trademarks of Health Level Seven"),
        "{out}"
    );
}

#[test]
fn the_cli_reports_an_unknown_option_and_hides_paths_unless_asked() {
    use std::process::Stdio;

    let run = |arguments: &[&str]| {
        crate::hl7(&["v2"])
            .args(arguments)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    };
    // A dash and a letter is an unknown option, even a two-character one.
    for option in ["-x", "--nope"] {
        let output = run(&[option]);
        assert!(!output.status.success());
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(stderr.contains("unexpected argument"), "{option}: {stderr}");
        assert_eq!(output.status.code(), Some(2), "{option}");
    }
    // The tree shows paths only on request.
    let (_, tree) = cli(&[], ORU);
    assert!(!tree.contains("  ["), "{tree}");
    let (_, with_paths) = cli(&["--paths"], ORU);
    assert!(with_paths.contains("  ["), "{with_paths}");
}

#[test]
fn the_cli_exercises_remaining_options_and_file_io() {
    let (status, version) = cli(&["--version"], "");
    assert_eq!(status, 0);
    assert!(version.contains(env!("CARGO_PKG_VERSION")), "{version}");

    let (status, tree) = cli(&["--paths"], ORU);
    assert_eq!(status, 0);
    assert!(tree.contains("[PID[1]-5[1].1]"), "{tree}");

    let (status, er7) = cli(&["--null", "PID-8", "--er7"], ORU);
    assert_eq!(status, 0);
    assert!(er7.contains("|19620320|\"\"\r"), "{er7}");

    let (status, out) = cli(&["--hl7-version", "2.4", "--query", "MSH-12"], ORU);
    assert_eq!((status, out.as_str()), (0, "2.5\n"));

    let directory = std::env::temp_dir().join(format!("hl7-v2-cli-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let input = directory.join("input.hl7");
    let output = directory.join("output.txt");
    std::fs::write(&input, ORU).unwrap();
    let invalid_dictionary = directory.join("invalid.json");
    std::fs::write(&invalid_dictionary, "not json").unwrap();
    assert_eq!(
        cli(&["--dictionary", invalid_dictionary.to_str().unwrap()], ORU).0,
        1
    );
    let result = crate::hl7(&["v2"])
        .arg("--query")
        .arg("MSH-10")
        .arg("--output")
        .arg(&output)
        .arg("--")
        .arg(&input)
        .output()
        .unwrap();
    assert!(result.status.success());
    assert_eq!(std::fs::read_to_string(&output).unwrap(), "MSG00042\n");

    let result = crate::hl7(&["v2", "--check", "--set", "MSH-10=", "-o"])
        .arg(&output)
        .arg(&input)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(2));
    assert!(result.stdout.is_empty());
    let diagnostics = std::fs::read_to_string(&output).unwrap();
    assert!(diagnostics.contains("error: MSH-10:"), "{diagnostics}");

    let directory_input = std::fs::File::open(&directory).unwrap();
    let status = crate::hl7(&["v2"])
        .stdin(std::process::Stdio::from(directory_input))
        .status()
        .unwrap();
    assert!(!status.success());

    let mut child = crate::hl7(&["v2"])
        .arg("--er7")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    let mut stdin = child.stdin.take().unwrap();
    use std::io::Write as _;
    for _ in 0..3000 {
        stdin.write_all(ORU.as_bytes()).unwrap();
        stdin.write_all(b"\r").unwrap();
    }
    drop(stdin);
    assert!(!child.wait().unwrap().success());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn the_cli_rejects_missing_or_invalid_option_values() {
    // Usage errors clap rejects exit 2 (spec §2).
    for args in [
        &["--query"][..],
        &["--set"][..],
        &["--set", "PID-8"][..],
        &["--null"][..],
        &["--hl7-version"][..],
        &["--hl7-version", "9.9"][..],
        &["--dictionary"][..],
        &["--output"][..],
        &["first.hl7", "second.hl7"][..],
    ] {
        assert_eq!(cli(args, ORU).0, 2, "{args:?}");
    }
    // A dictionary that cannot be read is a run-time failure, 1.
    assert_eq!(cli(&["--dictionary", "missing.json"], ORU).0, 1);
    assert_eq!(cli(&[], "not a message").0, 1);
    assert_eq!(cli(&[], "").0, 1);
    assert_eq!(cli(&["--set", "PID-0=x"], ORU).0, 1);
    assert_eq!(cli(&["--strict"], "MSH|^~\\&|A||||1||ACK^A01|1|P|2.5").0, 1);
}

#[test]
fn redact_keeps_message_text_out_of_check_output_and_errors() {
    use std::io::Write;
    use std::process::Stdio;

    let run = |arguments: &[&str], input: &str| {
        let mut child = crate::hl7(&["v2"])
            .args(arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8(output.stdout).unwrap(),
            String::from_utf8(output.stderr).unwrap(),
        )
    };
    let unknown = "MSH|^~\\&|A||||20240101||ZMARK^Q01|1|P|2.5\rQQMARK|x\rOBX|1|NM|X||MARKVALUE\r";
    let (code, out, err) = run(&["--check"], unknown);
    assert_eq!(code, 2);
    assert!(out.contains("MARK"), "without --redact the text is quoted");
    assert!(err.is_empty());

    let (code, out, err) = run(&["--check", "--redact"], unknown);
    assert_eq!(code, 2);
    assert!(!out.contains("MARK") && !err.contains("MARK"), "{out}{err}");
    assert!(out.contains("error segment-unknown ?[1]"), "{out}");
    assert!(out.contains("error value-format OBX[1]-5[1]"), "{out}");

    let strict = "MSH|^~\\&|A||||20240101||ORU^R01|1|P|2.5\rOBX|1|NM|X||MARKVALUE\r";
    let (code, out, err) = run(&["--strict", "-R"], strict);
    assert_eq!(code, 1);
    assert!(out.is_empty());
    assert!(!err.contains("MARK"), "{err}");
    assert!(err.contains("error value-format OBX[1]-5[1]"), "{err}");

    let (code, _, err) = run(&["--redact"], "garbage MARKTEXT");
    assert_eq!(code, 1);
    assert!(!err.contains("MARK"), "{err}");
    assert!(err.contains("details withheld"), "{err}");
}

#[test]
fn strict_mode_also_checks_what_the_edits_wrote() {
    let input = "MSH|^~\\&|A||||20260101||ACK^A01|1|P|2.5\rMSA|AA|1";
    for redact in [false, true] {
        let mut arguments = vec!["--strict", "--set", "MSH-7=SECRET", "--er7"];
        if redact {
            arguments.push("--redact");
        }
        assert_eq!(cli(&arguments, input), (1, String::new()), "{redact}");
    }
    let (status, output) = cli(&["--strict", "--set", "MSH-7=20260102", "--er7"], input);
    assert_eq!(status, 0);
    assert!(output.contains("20260102"));
}

#[test]
fn the_cli_takes_a_file_name_without_a_separator() {
    let (status, output) = cli(
        &["--query", "MSH-10", "../hl7-core/samples/oru_r01.hl7"],
        "",
    );
    assert_eq!((status, output.as_str()), (0, "MSG00042\n"));
}

#[test]
fn edits_are_only_validated_in_strict_mode() {
    let input = "MSH|^~\\&|A||||20260101||ACK^A01|1|P|2.5\rMSA|AA|1";
    let (status, output) = cli(&["--set", "MSH-7=SECRET", "--er7"], input);
    assert_eq!(status, 0);
    assert!(output.contains("SECRET"));
}

#[test]
fn strict_mode_revalidates_header_and_release_edits() {
    let input = "MSH|^~\\&|A||||20261207^D||ACK^A01|1|P|2.5\rMSA|AA|CTRL";
    assert_eq!(cli(&["--strict", "--er7"], input).0, 0);

    for bad_version in ["2.6", "bad"] {
        for redact in [false, true] {
            let set = format!("MSH-12={bad_version}");
            let mut args = vec!["--strict", "--er7", "--set", &set];
            if redact {
                args.push("--redact");
            }
            let output = crate::hl7(&["v2"])
                .args(&args)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .and_then(|mut child| {
                    use std::io::Write as _;
                    child.stdin.take().unwrap().write_all(input.as_bytes())?;
                    child.wait_with_output()
                })
                .unwrap();
            assert_eq!(output.status.code(), Some(1), "{bad_version} {redact}");
            assert!(output.stdout.is_empty());
            if redact && bad_version == "bad" {
                let stderr = String::from_utf8(output.stderr).unwrap();
                assert!(!stderr.contains("bad"), "{stderr}");
                assert!(stderr.contains("details withheld"), "{stderr}");
            }
        }
    }

    let (status, er7) = cli(
        &[
            "--strict",
            "--er7",
            "--set",
            "MSH-12=2.6",
            "--set",
            "MSH-7=20261207",
        ],
        input,
    );
    assert_eq!(status, 0);
    assert_eq!(cli(&["--strict", "--er7"], &er7).0, 0);

    let (status, tree) = cli(
        &[
            "--strict",
            "--tree",
            "--set",
            "MSH-12=2.6",
            "--set",
            "MSH-7=20261207",
        ],
        input,
    );
    assert_eq!(status, 0);
    assert!(tree.contains("MSH.7 = 20261207"), "{tree}");
    assert!(!tree.contains("TS.1"), "{tree}");

    // The permissive writer still allows an incomplete edit.
    assert_eq!(cli(&["--null", "MSH-12", "--er7"], input).0, 0);
}

#[test]
fn check_uses_the_edited_release() {
    let input = "MSH|^~\\&|A||||20260101^D||ACK^A01|1|T|2.5\rMSA|AA|1";
    let (status, output) = cli(&["--set", "MSH-12=2.6", "--check"], input);
    assert_eq!(status, 2);
    assert!(output.contains("MSH[1]-7[1]"), "{output}");
    let (_, edited) = cli(&["--set", "MSH-12=2.6", "--er7"], input);
    assert_eq!(cli(&["--check"], &edited), (status, output));
    assert_eq!(
        cli(&["--set", "MSH-12=2.6", "-v", "2.5", "--check"], input).0,
        0
    );
    assert_eq!(cli(&["--null", "MSH-12", "--check"], input).0, 1);
    assert_eq!(
        cli(&["--set", "MSH-12=bad", "--check", "--redact"], input).0,
        1
    );
}

#[test]
fn the_cli_rejects_a_second_input_when_one_is_stdin() {
    let input = "MSH|^~\\&|A||||1||ACK^A01|MSG1|P|2.5\rMSA|AA|1";
    let (status, out) = cli(&["--query", "MSH-10", "-"], input);
    assert_eq!((status, out.as_str()), (0, "MSG1\n"));

    let directory = std::env::temp_dir().join(format!("hl7-v2-stdin-dup-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let out_file = directory.join("should-not-exist.txt");
    let out_str = out_file.to_str().unwrap();

    for args in [
        &[
            "--query",
            "MSH-10",
            "-o",
            out_str,
            "missing-audit-fixture.hl7",
            "-",
        ][..],
        &[
            "--query",
            "MSH-10",
            "-o",
            out_str,
            "-",
            "missing-audit-fixture.hl7",
        ][..],
        &["--query", "MSH-10", "-o", out_str, "-", "-"][..],
    ] {
        let mut child = crate::hl7(&["v2"])
            .args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        use std::io::Write as _;
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        let output = child.wait_with_output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(!out_file.exists(), "output file created for {args:?}");
    }
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn redact_masks_the_tree_queries_and_er7() {
    let input = "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260101|KEY|ADT^A01|MRN42|P|2.5\r\
        EVN|A01|20260101\r\
        PID|1||241900^^^ACME~777^^^OTHER||SMITH^JOHN||19700101|M\r\
        PV1|1|I\rNTE|1||a note\nLEE, John DOB 01/01/1970\r";
    let hidden = |text: &str| {
        for value in [
            "SMITH", "JOHN", "John", "241900", "777", "1970", "KEY", "MRN42", "note", "LEE",
        ] {
            assert!(!text.contains(value), "{value} in {text}");
        }
    };

    let (status, er7) = cli(&["--redact", "--er7"], input);
    assert_eq!(status, 0);
    assert_eq!(
        er7,
        "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260101|***|ADT^A01|***|P|2.5\r\
         EVN|***|***\rPID|***||***||***||***|***\rPV1|***|***\rNTE|***||***\r***\n"
    );

    for layout in [&[][..], &["--flat"], &["--paths"]] {
        let (status, tree) = cli(&[&["--redact"], layout].concat(), input);
        assert_eq!(status, 0);
        hidden(&tree);
        assert!(tree.contains("= ACME") && tree.contains("= ***"), "{tree}");
    }

    // One line for each value, as without --redact, and kept values as sent.
    for (path, expected) in [
        ("PID-3.1", "***\n***\n"),
        ("PID-5", "***\n"),
        ("PID-5.2", "***\n"),
        ("MSH-10", "***\n"),
        ("MSH-4", "ACME\n"),
        ("MSH-9.2", "A01\n"),
    ] {
        let lines = cli(&["--query", path], input).1.lines().count();
        let (status, value) = cli(&["--redact", "--query", path], input);
        assert_eq!((status, value.as_str()), (0, expected), "{path}");
        assert_eq!(value.lines().count(), lines, "{path}");
    }
    let absent = cli(&["--query", "PID-19"], input);
    assert_eq!(cli(&["--redact", "--query", "PID-19"], input), absent);

    // An empty value among hidden ones still shows as empty.
    let gap = "MSH|^~\\&|A||||20260101||ADT^A01|1|P|2.5\rPID|1||9~~8^SMITH";
    let plain = cli(&["--query", "PID-3.1"], gap).1;
    assert_eq!(plain, "9\n\n8\n");
    let redacted = cli(&["--redact", "--query", "PID-3.1"], gap).1;
    assert_eq!(redacted, "***\n\n***\n");

    // An edit is a value too, and strict mode judges the message, not the mask.
    let valid = "MSH|^~\\&|A||||20260101||ACK^A01|1|P|2.5\rMSA|AA|1";
    let edited = ["--strict", "--redact", "--set", "MSA-3=SMITH", "--er7"];
    let (status, er7) = cli(&edited, valid);
    assert_eq!(status, 0);
    assert_eq!(
        er7,
        "MSH|^~\\&|A||||20260101||ACK^A01|***|P|2.5\rMSA|***|***|***\n"
    );

    // A mask is never read as a delimiter.
    let star = "MSH|^*\\&|A||||20260101||ACK^A01|1|P|2.5\rPID|1||9||SMITH^JOHN";
    let (status, er7) = cli(&["--redact", "--er7"], star);
    assert_eq!(status, 0);
    assert!(er7.ends_with("\rPID|XXX||XXX||XXX\n"), "{er7}");
}

#[test]
fn redact_refuses_what_it_cannot_mask() {
    // A space as the field separator: a message can be read that way, but a
    // stray one would cut text in the wrong places, so nothing is shown.
    let input = "MSH ^~\\& A    20260101  ACK^A01 1 P 2.5\rPID 1  SMITH";
    assert_eq!(
        cli(&["--query", "PID-3"], input),
        (0, "SMITH\n".to_string())
    );
    for output in [&["--tree"][..], &["--er7"], &["--query", "PID-3"]] {
        let arguments = [&["--redact"], output].concat();
        assert_eq!(cli(&arguments, input), (1, String::new()), "{output:?}");
    }

    // An edit that leaves a header no reader accepts.
    let input = "MSH|^~\\&|A||||20260101||ACK^A01|1|P|2.5\rMSA|AA|1";
    let edit = ["--set", "MSH-12=bad", "--er7"];
    assert_eq!(cli(&edit, input).0, 0);
    let redacted = [&["--redact"], &edit[..]].concat();
    assert_eq!(cli(&redacted, input), (1, String::new()));
}

#[test]
fn a_message_cannot_control_the_terminal() {
    // A screen-clearing sequence and a right-to-left override, sent as they
    // are and as ER7 hexadecimal, and a segment name holding a color.
    let input = "MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\r\
        PID|1||9||DOE\u{202e}X^A\x1b[2JB||\\X0A1B\\\rZ\x1b[1|q\r";
    let shown = |text: &str| !text.contains(['\x1b', '\u{202e}']);

    let (status, tree) = cli(&["--paths"], input);
    assert_eq!(status, 0);
    assert!(shown(&tree), "{tree:?}");
    assert!(tree.contains("= DOE\\u{202e}X"), "{tree}");
    assert!(tree.contains("= A\\u{1b}[2JB"), "{tree}");
    // A line break inside a value does not start a line of the tree.
    assert!(tree.contains("= \\n\\u{1b}"), "{tree}");
    assert!(tree.contains("Z\\u{1b}[1.1 = q"), "{tree}");

    let (_, checked) = cli(&["--check"], input);
    assert!(shown(&checked), "{checked:?}");
    assert!(
        checked.contains("error: Z\\u{1b}[1[1]: a segment ID"),
        "{checked}"
    );

    // A pipe is for programs, and gets the value itself.
    let (_, value) = cli(&["--query", "PID-5.2"], input);
    assert_eq!(value, "A\x1b[2JB\n");

    // An error quotes what it could not read.
    let output = crate::hl7(&["v2", "no\x1b[31mfile"]).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    let error = String::from_utf8(output.stderr).unwrap();
    assert!(error.contains("no\\u{1b}[31mfile"), "{error:?}");
}
