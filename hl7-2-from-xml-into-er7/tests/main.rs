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
use hl7_2_from_xml_into_er7::{convert, convert_with_options, er7::RenderOptions, er7::Terminator};

#[test]
fn rejects_delimiters_that_change_header_boundaries() {
    for (header, field, encoding) in [
        ("MSH", "|", "^~|"),
        ("FHS", "||", "*%"),
        ("BHS", "", "*%"),
        ("MSH", "|", "*%?@!&#13;"),
        ("MSH", "|", "*%?@!&#10;"),
    ] {
        let document = format!(
            "<X><{header}><{header}.1>{field}</{header}.1><{header}.2>{encoding}</{header}.2>\
             <{header}.3>APP</{header}.3></{header}></X>"
        );
        assert!(
            matches!(
                convert(&document),
                Err(hl7_2_from_xml_into_er7::Hl7Error::BadMshHeader(_))
            ),
            "{document}"
        );
    }
}

#[test]
fn custom_header_delimiters_preserve_field_positions_on_the_wire() {
    for encoding in ["", "*", "*%?@!"] {
        let document = format!(
            "<X><MSH><MSH.1>§</MSH.1><MSH.2>{encoding}</MSH.2><MSH.3>APP</MSH.3></MSH></X>"
        );
        let wire = convert(&document).unwrap();
        assert_eq!(wire, format!("MSH§{encoding}§APP"));
        let reparsed = hl7_2_from_xml_into_er7::er7::parse(&wire).unwrap();
        assert_eq!(reparsed, hl7_2_from_xml_into_er7::parse(&document).unwrap());
        assert_eq!(reparsed.query("MSH-3").unwrap().as_deref(), Some("APP"));
    }
}

#[test]
fn unnumbered_values_follow_the_highest_sibling_position() {
    let xml = r"<X>
        <MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH>
        <ZXX>
            <ZXX.3>third</ZXX.3>
            <ZXX.2>B</ZXX.2><ZXX.2>b</ZXX.2>
            <extra>
                <T.2>Y</T.2>
                <T.1><S.2>b</S.2><S.1>a</S.1><extra>c</extra></T.1>
                <extra>Z</extra>
            </extra>
            <ZXX.1>first</ZXX.1>
            <ZXX.10001>last</ZXX.10001>
        </ZXX>
    </X>";
    assert_eq!(
        convert(xml).unwrap(),
        "MSH|^~\\&\rZXX|first|B~b|third|a&b&c^Y^Z|last"
    );
}

/// The exact v2.xml document the sibling `hl7-2-from-er7-into-xml`
/// crate's own golden test produces from
/// `MSH|^~\&|hphis||EPIC||20131011093851||ORM^O01|14AAACVDD|P|2.5\r\
/// PID|1||241900||MEDIANO^FOUAZ\rORC|NW|ORD1\rOBR|1|ORD1||24331-1^Lipid Panel^LN`
/// — converting it back reproduces that message exactly (`samples/orm_o01.xml`).
#[test]
fn golden_orm_o01_round_trips() {
    let xml = include_str!("../samples/orm_o01.xml");
    let er7 = convert(xml).unwrap();
    let expected = "MSH|^~\\&|hphis||EPIC||20131011093851||ORM^O01|14AAACVDD|P|2.5\r\
                    PID|1||241900||MEDIANO^FOUAZ\r\
                    ORC|NW|ORD1\r\
                    OBR|1|ORD1||24331-1^Lipid Panel^LN";
    assert_eq!(er7, expected);
}

/// `samples/oru_r01.xml` nests three levels of message-structure groups
/// (`PATIENT_RESULT` / `PATIENT` or `ORDER_OBSERVATION` / `OBSERVATION`),
/// and repeats `OBX`; all of that group nesting must be flattened away and
/// the repeated segment preserved as two separate `OBX` lines.
#[test]
fn oru_r01_groups_flatten_to_the_original_segment_sequence() {
    let xml = include_str!("../samples/oru_r01.xml");
    let er7 = convert(xml).unwrap();
    assert!(
        er7.starts_with("MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000||ORU^R01|MSG00042|P|2.5\r")
    );
    assert!(er7.contains("\rPID|1||444333222^^^ACME&1.2.3.4&ISO^MR||EVERYWOMAN^EVE^E||19620320|F"));
    assert!(er7.contains("\rPV1|1|O|OP^^^ACME\r"));
    assert!(er7.contains("\rORC|RE|ORD776655\r"));
    assert!(er7.contains("\rOBX|1|NM|2093-3^Cholesterol^LN||187|mg/dL|<200|N|||F\r"));
    assert!(er7.contains("\rOBX|2|NM|2085-9^HDL Cholesterol^LN||55|mg/dL|>40|N|||F"));
    assert!(er7.contains("\rNTE|1||Fasting sample.\rOBX|1|"));
    // No trace of the group wrappers survives.
    assert!(!er7.contains("ORU_R01"));
}

/// `samples/misc.xml` exercises field repetitions (as sibling elements),
/// the explicit HL7® null (a self-closing element), decoded delimiter
/// characters that must be re-escaped, a formatting escape sequence that
/// must be left exactly as it was (the forward crate never decodes it),
/// and an unrecognized (Z-)segment using the generic positional names.
#[test]
fn misc_features_round_trip() {
    let xml = include_str!("../samples/misc.xml");
    let er7 = convert(xml).unwrap();
    assert!(er7.contains("\rPID|1||111~222||\"\"\r"));
    assert!(er7.contains(r"NTE|1||A\T\B \F\ C\S\D\.br\next"));
    assert!(er7.ends_with(r"ZDS|1.2.840^app^DICOM"));
}

/// `convert_with_options` chooses the segment terminator and whether the
/// last segment gets one.
#[test]
fn render_options_choose_the_terminator() {
    let xml =
        r#"<X><MSH><MSH.1>|</MSH.1><MSH.2>^~\&amp;</MSH.2></MSH><PID><PID.1>1</PID.1></PID></X>"#;
    let options = RenderOptions {
        terminator: Terminator::CrLf,
        trailing_terminator: true,
    };
    let er7 = convert_with_options(xml, options).unwrap();
    assert_eq!(er7, "MSH|^~\\&\r\nPID|1\r\n");
}

/// `parse` hands back the full `er7::Message`, not just its rendered text,
/// so a caller can query or edit it with `er7`'s own API.
#[test]
fn parse_returns_a_queryable_message() {
    let xml = include_str!("../samples/orm_o01.xml");
    let message = hl7_2_from_xml_into_er7::parse(xml).unwrap();
    assert_eq!(message.control_id().as_deref(), Some("14AAACVDD"));
    assert_eq!(
        message.query("PID-5.1").unwrap().as_deref(),
        Some("MEDIANO")
    );
}

/// A v2.xml document may bind `urn:hl7-org:v2xml` to a prefix
/// (`<ns0:MSH>`) instead of making it the default namespace — the choice
/// belongs to whatever serialized the document and says nothing about the
/// message. Every one of the golden samples must therefore convert to
/// exactly the same ER7 with a prefix on every tag as without one.
#[test]
fn a_prefixed_namespace_converts_identically_to_a_default_one() {
    for xml in [
        include_str!("../samples/orm_o01.xml"),
        include_str!("../samples/oru_r01.xml"),
        include_str!("../samples/misc.xml"),
    ] {
        let prefixed = with_namespace_prefix(xml, "ns0");
        assert!(prefixed.contains("<ns0:MSH>"), "{prefixed}");
        assert_eq!(convert(&prefixed).unwrap(), convert(xml).unwrap());
    }
}

/// Rewrite a v2.xml document the way a serializer using a prefixed
/// namespace declaration would: every element tag gains `prefix:`, and the
/// default-namespace declaration becomes a binding for that prefix. The
/// XML declaration and any comment or `DOCTYPE` are left alone.
fn with_namespace_prefix(xml: &str, prefix: &str) -> String {
    let mut out = String::with_capacity(xml.len());
    let mut rest = xml;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        out.push('<');
        rest = &rest[open + 1..];
        if rest.starts_with('?') || rest.starts_with('!') {
            continue;
        }
        if let Some(after_slash) = rest.strip_prefix('/') {
            out.push('/');
            rest = after_slash;
        }
        out.push_str(prefix);
        out.push(':');
    }
    out.push_str(rest);
    out.replace("xmlns=", &format!("xmlns:{prefix}="))
}

/// The CLI takes at most one input, and `-` is an input like any other.
///
/// Before the guard, `prog file.xml -` silently replaced the named file
/// with standard input: the converter ran, exited zero, and converted
/// something the caller had not asked for.
#[test]
fn a_second_input_is_an_error_even_when_it_is_a_dash() {
    use std::process::{Command, Stdio};

    let run = |args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_hl7-2-from-xml-into-er7"))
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
        ["samples/misc.xml", "-"].as_slice(),
        ["-", "samples/misc.xml"].as_slice(),
        ["-", "-"].as_slice(),
        ["samples/misc.xml", "samples/misc.xml"].as_slice(),
    ] {
        let (ok, stderr) = run(args);
        assert!(!ok, "{args:?} was accepted");
        assert!(
            stderr.contains("more than one input file given"),
            "{args:?} reported {stderr:?}"
        );
    }

    // One input still works, from either form.
    assert!(run(&["samples/misc.xml"]).0);
}

#[test]
fn cli_converts_the_same_sample_from_a_file_and_stdin() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let binary = env!("CARGO_BIN_EXE_hl7-2-from-xml-into-er7");
    let from_file = Command::new(binary)
        .arg("--")
        .arg("samples/orm_o01.xml")
        .output()
        .expect("failed to run the CLI with a file");
    assert!(from_file.status.success(), "{from_file:?}");

    let input = std::fs::read("samples/orm_o01.xml").unwrap();
    let mut child = Command::new(binary)
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to run the CLI with stdin");
    child.stdin.take().unwrap().write_all(&input).unwrap();
    let from_stdin = child.wait_with_output().unwrap();
    assert!(from_stdin.status.success(), "{from_stdin:?}");

    assert_eq!(from_stdin.stdout, from_file.stdout);
    assert!(from_file.stdout.windows(5).any(|bytes| bytes == b"\rPID|"));
}

#[test]
fn cli_options_output_and_usage_errors_are_covered() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let binary = env!("CARGO_BIN_EXE_hl7-2-from-xml-into-er7");
    for flag in ["--help", "--version"] {
        assert!(
            Command::new(binary)
                .arg(flag)
                .output()
                .unwrap()
                .status
                .success()
        );
    }
    let help =
        String::from_utf8(Command::new(binary).arg("--help").output().unwrap().stdout).unwrap();
    assert!(help.contains("HL7®"), "{help}");
    assert!(
        help.contains("are the registered trademarks of Health Level Seven"),
        "{help}"
    );
    let unknown = Command::new(binary)
        .arg("--unknown")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        String::from_utf8(unknown.stderr)
            .unwrap()
            .contains("unknown option")
    );
    for args in [
        &["--unknown"][..],
        &["--output"][..],
        &["--terminator"][..],
        &["--terminator", "other"][..],
        &["missing.xml"][..],
    ] {
        assert!(
            !Command::new(binary)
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
    let result = Command::new(binary)
        .arg("--terminator")
        .arg("crlf")
        .arg("--trailing-terminator")
        .arg("samples/misc.xml")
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
        Command::new(binary)
            .arg("--terminator")
            .arg("lf")
            .arg("samples/misc.xml")
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(
        Command::new(binary)
            .arg("--terminator")
            .arg("cr")
            .arg("samples/misc.xml")
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(
        !Command::new(binary)
            .arg("samples/misc.xml")
            .arg("--output")
            .arg(&directory)
            .output()
            .unwrap()
            .status
            .success()
    );
    let result = Command::new(binary)
        .stdin(Stdio::from(std::fs::File::open(&directory).unwrap()))
        .output()
        .unwrap();
    assert!(!result.status.success());

    let mut invalid = Command::new(binary)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    invalid.stdin.take().unwrap().write_all(b"not xml").unwrap();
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
    let mut closed = Command::new(binary)
        .arg(&large_input)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    drop(closed.stdout.take());
    assert!(!closed.wait().unwrap().success());
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn a_second_document_is_refused_rather_than_dropped() {
    let one = |id: &str| {
        format!(
            "<?xml version=\"1.0\"?>\n<ACK><MSH><MSH.1>|</MSH.1><MSH.2>^~\\&amp;</MSH.2>\
             <MSH.10>{id}</MSH.10></MSH></ACK>\n"
        )
    };
    let both = format!("{}{}", one("ACK1"), one("ACK2"));
    assert!(matches!(
        hl7_2_from_xml_into_er7::convert(&both),
        Err(hl7_2_from_xml_into_er7::Hl7Error::Xml(_))
    ));
    let trailing = format!("{}<!-- done -->\n<?app x?>\n", one("ACK1"));
    assert!(hl7_2_from_xml_into_er7::convert(&trailing).is_ok());
}

#[test]
fn hex_escapes_written_by_the_forward_crate_are_kept() {
    for (declared, escape) in [("^~\\&amp;", '\\'), ("^~!&amp;", '!')] {
        for hex in ["X2222", "X01"] {
            let value = format!("a{escape}{hex}{escape}b");
            let xml = format!(
                "<ACK><MSH><MSH.1>|</MSH.1><MSH.2>{declared}</MSH.2></MSH>\
                 <NTE><NTE.3>{value}</NTE.3></NTE></ACK>"
            );
            let er7 = hl7_2_from_xml_into_er7::convert(&xml).unwrap();
            assert!(er7.ends_with(&format!("NTE|||{value}")), "{er7}");
        }
    }
}
