//! The `hl7` command itself (spec §1).

#[test]
fn the_command_lists_its_subcommands_and_needs_one() {
    let output = crate::hl7(&["--help"]).output().unwrap();
    assert!(output.status.success());
    let help = String::from_utf8(output.stdout).unwrap();
    for subcommand in ["v2", "fake", "convert"] {
        assert!(help.contains(subcommand), "{help}");
    }
    assert!(
        help.contains("are the registered trademarks of Health Level Seven"),
        "{help}"
    );

    let output = crate::hl7(&["convert", "--help"]).output().unwrap();
    let help = String::from_utf8(output.stdout).unwrap();
    for conversion in [
        "er7-to-json",
        "er7-to-xml",
        "json-to-er7",
        "xml-to-er7",
        "xsd-to-dictionary",
    ] {
        assert!(help.contains(conversion), "{help}");
    }

    let version = crate::hl7(&["--version"]).output().unwrap();
    assert!(version.status.success());
    assert!(
        String::from_utf8(version.stdout)
            .unwrap()
            .starts_with("hl7 ")
    );

    // A bare `hl7` asks what it can do, so it gets `--help`, not an error.
    let bare = crate::hl7(&[]).output().unwrap();
    assert_eq!(bare.status.code(), Some(0), "{bare:?}");
    assert!(bare.stderr.is_empty(), "{bare:?}");
    let long = crate::hl7(&["--help"]).output().unwrap();
    assert_eq!(
        String::from_utf8(bare.stdout).unwrap(),
        String::from_utf8(long.stdout).unwrap()
    );

    // A missing or unknown subcommand is a usage error: clap's status, 2.
    for arguments in [
        &["v3"][..],
        &["convert"][..],
        &["convert", "er7-to-csv"][..],
    ] {
        let output = crate::hl7(arguments).output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{arguments:?}");
        assert!(output.stdout.is_empty(), "{arguments:?}");
    }
}

#[test]
fn every_help_page_has_examples_and_the_trademark_notice() {
    for subcommand in [
        &[][..],
        &["v2"][..],
        &["fake"][..],
        &["convert"][..],
        &["convert", "er7-to-json"][..],
        &["convert", "er7-to-xml"][..],
        &["convert", "json-to-er7"][..],
        &["convert", "xml-to-er7"][..],
        &["convert", "xsd-to-dictionary"][..],
    ] {
        let output = crate::hl7(subcommand).arg("--help").output().unwrap();
        assert!(output.status.success(), "{subcommand:?}");
        let help = String::from_utf8(output.stdout).unwrap();
        assert!(help.contains("Examples:\n  hl7 "), "{subcommand:?}: {help}");
        assert!(
            help.contains("are the registered trademarks of Health Level Seven"),
            "{subcommand:?}: {help}"
        );
        // -h stays short: no examples.
        let short = crate::hl7(subcommand).arg("-h").output().unwrap();
        let short = String::from_utf8(short.stdout).unwrap();
        assert!(!short.contains("Examples:"), "{subcommand:?}: {short}");
    }
}

#[test]
fn a_dash_is_standard_output() {
    let directory = std::env::temp_dir().join(format!("hl7-dash-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let run = |arguments: &[&str]| {
        let output = crate::hl7(arguments)
            .current_dir(&directory)
            .output()
            .unwrap();
        assert!(output.status.success(), "{arguments:?}");
        output.stdout
    };
    std::fs::write(directory.join("m.hl7"), run(&["fake"])).unwrap();
    for arguments in [
        &["fake", "--seed", "1"][..],
        &["v2", "--er7", "m.hl7"][..],
        &["convert", "er7-to-json", "m.hl7"][..],
    ] {
        let dashed = [arguments, &["-o", "-"][..]].concat();
        assert_eq!(run(&dashed), run(arguments), "{arguments:?}");
    }
    assert!(!directory.join("-").exists());
    std::fs::remove_dir_all(directory).unwrap();
}

/// Exercise stdout detection with a pseudoterminal even when CI is piped.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_real_terminal_gets_separate_lines() {
    let mut script = std::process::Command::new("script");
    #[cfg(target_os = "linux")]
    script.env("HL7_BIN", env!("CARGO_BIN_EXE_hl7")).args([
        "-qec",
        r#""$HL7_BIN" fake --seed 7"#,
        "/dev/null",
    ]);
    #[cfg(target_os = "macos")]
    script.args([
        "-q",
        "/dev/null",
        env!("CARGO_BIN_EXE_hl7"),
        "fake",
        "--seed",
        "7",
    ]);
    let result = match script.output() {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return,
        result => result.unwrap(),
    };
    assert!(result.status.success(), "{result:?}");
    let shown = String::from_utf8(result.stdout)
        .unwrap()
        .replace("\r\n", "\n");
    assert!(shown.contains("\nPID|"), "{shown:?}");
    assert!(shown.ends_with("\n\n"), "{shown:?}");
}

#[test]
fn a_closed_standard_error_keeps_the_exit_status() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let status = crate::hl7(&["v2", "no-such-file.hl7"])
        .stderr(writer)
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
}

fn convert(command: &str, flat: bool, input: &str) -> String {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = crate::hl7(&["convert", command])
        .args(flat.then_some("--flat"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "{command}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn invalid_input_does_not_replace_output() {
    let dir = std::env::temp_dir().join(format!("hl7-bad-input-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("out"), "original").unwrap();
    std::fs::write(
        dir.join("dict.json"),
        r#"{"segments":{"ZTX":[{"type":"ST","repeat":true}]}}"#,
    )
    .unwrap();
    let ack = "MSH|^~\\&|A||||20260814||ACK|1|P|2.5\rMSA|AA|1";
    let batch = format!("{ack}\rBTS|1\rPID|2");
    for command in [
        &["v2"][..],
        &["convert", "er7-to-json"],
        &["convert", "er7-to-xml"],
    ] {
        for (text, options, problem) in [
            (
                ack,
                &["--dictionary", "dict.json"][..],
                "segments.ZTX[0].repeat",
            ),
            (batch.as_str(), &[][..], "message 2"),
        ] {
            std::fs::write(dir.join("input"), text).unwrap();
            let result = crate::hl7(command)
                .current_dir(&dir)
                .args(options)
                .args(["-o", "out", "input"])
                .output()
                .unwrap();
            assert_eq!(result.status.code(), Some(1), "{result:?}");
            assert!(
                String::from_utf8_lossy(&result.stderr).contains(problem),
                "{result:?}"
            );
            assert_eq!(
                std::fs::read_to_string(dir.join("out")).unwrap(),
                "original"
            );
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn quote_delimiters_keep_literal_data() {
    use std::io::Write;
    use std::process::Stdio;

    for encoding in ["^~\"&", "^~\\&\""] {
        let input =
            format!("MSH|{encoding}|A||||20260814||ACK|1|P|2.7\rMSA|AA|1\rZTX|\"\"|A^\"\"|A&\"\"");
        for (forward, reverse) in [("er7-to-json", "json-to-er7"), ("er7-to-xml", "xml-to-er7")] {
            let document = convert(forward, true, &input);
            let output = convert(reverse, false, &document);
            let message = hl7_core::v2::parse(&output).unwrap();
            for path in ["ZTX-1", "ZTX-2.2", "ZTX-3.1.2"] {
                assert_eq!(
                    message.get(path).unwrap().as_deref(),
                    Some("\"\""),
                    "{output:?}"
                );
            }
        }

        let mut child = crate::hl7(&["v2", "--er7", "--null", "ZTX-2"])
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
        let result = child.wait_with_output().unwrap();
        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert!(result.stdout.is_empty());
        assert!(String::from_utf8_lossy(&result.stderr).contains("cannot encode null"));
    }
}

#[test]
fn xml_round_trip_limitations() {
    let message = |id: &str| {
        format!(
            "MSH|^~\\&|A|B|C|D|20261226||ADT^A01|1|T|2.5\r\
             EVN|A01|20261226\rPID|1||{id}||A^B\rPV1|1|O"
        )
    };
    for flat in [false, true] {
        for (original, returned) in [("AA~~BB", "AA~BB"), (r"\E\X01\E\", r"\X01\")] {
            let xml = convert("er7-to-xml", flat, &message(original));
            assert_eq!(xml, convert("er7-to-xml", flat, &message(returned)));
            assert_eq!(convert("xml-to-er7", false, &xml), message(returned));
        }
    }
}

#[test]
fn nested_nulls_keep_their_level() {
    for (forward, reverse) in [("er7-to-json", "json-to-er7"), ("er7-to-xml", "xml-to-er7")] {
        for flat in [false, true] {
            for (component, sub) in [('^', '&'), ('%', '@')] {
                let input = format!(
                    "MSH|{component}~\\{sub}|A|B|C|D|20261226||ADT{component}A01|1|T|2.5\r\
                     EVN|A01|20261226\rPID|1|\"\"|\"\"{component}||\"\"{sub}~\"\"{component}B|~\"\"|~\"\"{sub}\rPV1|1|O"
                );
                let document = convert(forward, flat, &input);
                let output = convert(reverse, false, &document);
                assert_eq!(output, input, "{forward} flat={flat}\n{document}");
                let message = er7::parse(&output).unwrap();
                let pid = message.segment("PID").unwrap();
                assert!(pid.field(2).unwrap().is_null());
                let id = pid.field(3).unwrap();
                assert!(!id.is_null());
                assert!(id.repetition(1).unwrap().component(1).unwrap().is_null());
                let names = pid.field(5).unwrap();
                let family = names.repetition(1).unwrap().component(1).unwrap();
                assert!(!family.is_null());
                assert!(family.subcomponent(1).unwrap().is_null());
                assert!(names.repetition(2).unwrap().component(1).unwrap().is_null());
                assert!(!pid.field(6).unwrap().is_null());
                assert_eq!(convert(forward, flat, &output), document);
            }
        }
    }
}

#[test]
fn migration_table_commands_run() {
    let readme = include_str!("../../README.md");
    assert!(readme.contains("cargo install hl7-cli --locked"));
    for (former, replacement) in [
        ("hl7-v2", "v2"),
        ("hl7-2-from-er7-into-json", "convert er7-to-json"),
        ("hl7-2-from-er7-into-xml", "convert er7-to-xml"),
        ("hl7-2-from-json-into-er7", "convert json-to-er7"),
        ("hl7-2-from-xml-into-er7", "convert xml-to-er7"),
        (
            "hl7-2-from-xsd-into-json-dictionary",
            "convert xsd-to-dictionary",
        ),
    ] {
        let row = format!("| `{former} …` | `hl7 {replacement} …` |");
        assert!(readme.contains(&row), "{row}");
        let help = crate::hl7(&[])
            .args(replacement.split_whitespace())
            .arg("--help")
            .output()
            .unwrap();
        assert!(help.status.success(), "{replacement}");
        assert!(
            String::from_utf8(help.stdout)
                .unwrap()
                .contains(&format!("Usage: hl7 {replacement} "))
        );
    }
}

#[cfg(unix)]
#[test]
fn build_example_propagates_failures() {
    let recipe = include_str!("../../EXAMPLES.md")
        .split_once("```bash\n")
        .unwrap();
    let script = format!(
        r#"
hl7() {{
  if [ "$1" = fake ]; then
    case "$SCENARIO" in
      invalid) printf 'MSH|^~\\&|A||||20261227||ACK^A01|1|T|2.5\rMSA|AA|1\rBADNAME|1\r' ;;
      producer) "$BIN" fake --seed 7 --count 1 && return 7 ;;
      valid) "$BIN" "$@" --seed 7 ;;
    esac
  else
    "$BIN" "$@"
  fi
}}
{}
"#,
        recipe.1.split_once("```").unwrap().0
    );
    for (scenario, status) in [("valid", 0), ("invalid", 1), ("producer", 1)] {
        let out = std::process::Command::new("bash")
            .args(["-c", &script])
            .env("BIN", env!("CARGO_BIN_EXE_hl7"))
            .env("SCENARIO", scenario)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(status), "{scenario}: {out:?}");
        assert_eq!(
            String::from_utf8(out.stderr)
                .unwrap()
                .contains("message generation or validation failed"),
            status != 0
        );
    }
}

/// Every value of `er7_text` that is not blank, in order.
fn values(er7_text: &str) -> Vec<String> {
    let message = er7::parse(er7_text).unwrap();
    message
        .segments
        .iter()
        .flat_map(|s| &s.fields)
        .flat_map(|f| &f.repetitions)
        .flat_map(|r| &r.components)
        .flat_map(|c| &c.subcomponents)
        .map(|s| s.value(&message.separators).trim().to_string())
        .filter(|value| !value.is_empty())
        .collect()
}

/// Both trips of one pair of converters give the same values back.
fn assert_values_survive(source: &str, trip: impl Fn(&str) -> String) {
    let source = er7::parse(source).unwrap().to_er7();
    let once = trip(&source);
    let twice = trip(&once);
    assert_eq!(values(&source), values(&once), "{source:?} -> {once:?}");
    assert_eq!(values(&once), values(&twice), "{once:?} -> {twice:?}");
}

/// A form feed declared as the escape character, through JSON.
#[test]
fn a_form_feed_escape_character_survives_a_json_round_trip() {
    assert_values_survive("MSH\0]\u{1}\u{c}\0\0\0\t\0\0\0S\u{c}\0\0", |text| {
        let json = hl7_2_from_er7_into_json::convert_preserving_order(
            text,
            hl7_2_from_er7_into_json::Options::default(),
        )
        .unwrap()
        .unwrap();
        hl7_2_from_json_into_er7::convert(&json).unwrap()
    });
}

/// A space declared as the escape character, through v2.xml.
#[test]
fn a_space_escape_character_survives_an_xml_round_trip() {
    assert_values_survive("BHS[.- \"[.- \"", |text| {
        let xml = hl7_2_from_er7_into_xml::convert(text).unwrap();
        hl7_2_from_xml_into_er7::convert(&xml).unwrap()
    });
}

/// The command keeps a declared white-space delimiter too.
#[test]
fn the_command_keeps_a_declared_white_space_delimiter() {
    let directory = std::env::temp_dir().join(format!("hl7-space-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("m.hl7");
    std::fs::write(
        &path,
        "MSH|^~\u{c}&|A||||1||ADT^A01|1|P|2.5\rNTE|1||a\u{c}F\u{c}\r",
    )
    .unwrap();
    for (conversion, expected) in [
        ("er7-to-json", r#""NTE.3": "a|""#),
        ("er7-to-xml", ">a|</NTE.3>"),
    ] {
        let output = crate::hl7(&["convert", conversion])
            .arg(&path)
            .output()
            .unwrap();
        assert!(output.status.success(), "{conversion}");
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(text.contains(expected), "{conversion}: {text}");
    }
    std::fs::remove_dir_all(directory).unwrap();
}

/// The round-trip recipe in `EXAMPLES.md` reports no difference for a message
/// that survives the trip, however its lines end.
#[cfg(unix)]
#[test]
fn the_round_trip_example_reports_no_false_difference() {
    let examples = include_str!("../../EXAMPLES.md");
    let recipe = examples.split_once("# A round trip").unwrap().1;
    let recipe = recipe.split_once("\n```").unwrap().0;
    let script = format!("hl7() {{ \"$BIN\" \"$@\"; }}\n#{recipe}\n");
    let message = [
        "MSH|^~\\&|APP||||20261227||ADT^A01|1|T|2.5",
        "PID|1||7^^^SYNTHETIC||TEST^PATIENT",
        "PV1|1|I",
    ];
    let directory = std::env::temp_dir().join(format!("hl7-recipe-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    for end in ["\r", "\n", "\r\n"] {
        for last in ["", end] {
            std::fs::write(
                directory.join("message.hl7"),
                format!("{}{last}", message.join(end)),
            )
            .unwrap();
            let output = std::process::Command::new("sh")
                .args(["-c", &script])
                .env("BIN", env!("CARGO_BIN_EXE_hl7"))
                .current_dir(&directory)
                .output()
                .unwrap();
            assert!(output.status.success(), "{end:?} {last:?}: {output:?}");
            assert!(output.stdout.is_empty(), "{end:?} {last:?}: {output:?}");
        }
    }
    std::fs::remove_dir_all(directory).unwrap();
}

/// Spec §1: a message on standard error quotes a file name with its control
/// characters escaped, so a name cannot add a line of its own.
#[cfg(unix)]
#[test]
fn a_file_name_cannot_add_a_line_to_standard_error() {
    let directory = std::env::temp_dir().join(format!("hl7-names-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let name = "x\nhl7: forged\u{1b}";
    let schemas = directory.join("schemas");
    std::fs::create_dir_all(&schemas).unwrap();
    std::fs::write(schemas.join(format!("{name}.xsd")), "<not xml").unwrap();
    let missing = directory.join(name);
    let missing = missing.to_str().unwrap();
    let under_missing = format!("{missing}/out");
    std::fs::write(
        directory.join("m.hl7"),
        "MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\r",
    )
    .unwrap();
    std::fs::write(directory.join("m.json"), r#"{"X":{"MSH":{"MSH.1":"|"}}}"#).unwrap();
    // A dictionary that is read and refused, under the hostile name.
    let dictionary = directory.join(format!("{name}.json"));
    std::fs::write(&dictionary, "{").unwrap();
    let dictionary = dictionary.to_str().unwrap();
    let schemas = schemas.to_str().unwrap();

    for arguments in [
        vec!["v2", missing],
        vec!["v2", "-d", missing, "m.hl7"],
        vec!["v2", "-d", dictionary, "m.hl7"],
        vec!["v2", "-o", &under_missing, "m.hl7"],
        vec!["fake", "-o", &under_missing],
        vec!["convert", "er7-to-json", missing],
        vec!["convert", "er7-to-json", "-d", missing, "m.hl7"],
        vec!["convert", "er7-to-xml", "-d", dictionary, "m.hl7"],
        vec!["convert", "json-to-er7", "-o", &under_missing, "m.json"],
        vec!["convert", "xsd-to-dictionary", missing],
        vec!["convert", "xsd-to-dictionary", schemas],
        // Usage errors quote arguments too.
        vec!["convert", "er7-to-json", "m.hl7", name],
        vec!["v2", "m.hl7", name],
    ] {
        let output = crate::hl7(&arguments)
            .current_dir(&directory)
            .output()
            .unwrap();
        assert!(!output.status.success(), "{arguments:?}");
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(
            !error.lines().any(|line| line.starts_with("hl7: forged")) && !error.contains('\u{1b}'),
            "{arguments:?}: {error:?}"
        );
        assert!(
            error.contains("x\\nhl7: forged"),
            "{arguments:?}: {error:?}"
        );
    }
    std::fs::remove_dir_all(directory).unwrap();
}
