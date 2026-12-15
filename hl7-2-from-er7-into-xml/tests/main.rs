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
use hl7_2_from_er7_into_xml::{
    Options, convert, convert_with_dictionary, convert_with_options, split_messages,
};
use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run_cli(args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_hl7-2-from-er7-into-xml"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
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
            .contains("unknown option: --unknown")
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
    let output = Command::new(env!("CARGO_BIN_EXE_hl7-2-from-er7-into-xml"))
        .stdin(Stdio::from(std::fs::File::open(&directory).unwrap()))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        !Command::new(env!("CARGO_BIN_EXE_hl7-2-from-er7-into-xml"))
            .arg(&directory)
            .output()
            .unwrap()
            .status
            .success()
    );

    let mut child = Command::new(env!("CARGO_BIN_EXE_hl7-2-from-er7-into-xml"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    child
        .stdin
        .take()
        .unwrap()
        .write_all(message.as_bytes())
        .unwrap();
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
    std::fs::write(&dictionary, r#"{"inherits":"2.5"}"#).unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_hl7-2-from-er7-into-xml"))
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
    assert!(
        std::fs::read_to_string(&output)
            .unwrap()
            .contains("<PID.1>1</PID.1>")
    );
    std::fs::remove_dir_all(directory).unwrap();
}

/// The spec's ORM^O01 example (with an ORC/OBR order so the message is a
/// complete ORM_O01), checked against the exact expected v2.xml document,
/// including the `ORM_O01.PATIENT` / `ORM_O01.ORDER` group nesting.
#[test]
fn golden_orm_o01() {
    let er7 = "MSH|^~\\&|hphis||EPIC||20131011093851||ORM^O01|14AAACVDD|P|2.5\r\
               PID|1||241900||MEDIANO^FOUAZ\r\
               ORC|NW|ORD1\r\
               OBR|1|ORD1||24331-1^Lipid Panel^LN";
    let expected = r#"<?xml version="1.0" encoding="UTF-8"?>
<ORM_O01 xmlns="urn:hl7-org:v2xml">
  <MSH>
    <MSH.1>|</MSH.1>
    <MSH.2>^~\&amp;</MSH.2>
    <MSH.3>
      <HD.1>hphis</HD.1>
    </MSH.3>
    <MSH.5>
      <HD.1>EPIC</HD.1>
    </MSH.5>
    <MSH.7>
      <TS.1>20131011093851</TS.1>
    </MSH.7>
    <MSH.9>
      <MSG.1>ORM</MSG.1>
      <MSG.2>O01</MSG.2>
    </MSH.9>
    <MSH.10>14AAACVDD</MSH.10>
    <MSH.11>
      <PT.1>P</PT.1>
    </MSH.11>
    <MSH.12>
      <VID.1>2.5</VID.1>
    </MSH.12>
  </MSH>
  <ORM_O01.PATIENT>
    <PID>
      <PID.1>1</PID.1>
      <PID.3>
        <CX.1>241900</CX.1>
      </PID.3>
      <PID.5>
        <XPN.1>
          <FN.1>MEDIANO</FN.1>
        </XPN.1>
        <XPN.2>FOUAZ</XPN.2>
      </PID.5>
    </PID>
  </ORM_O01.PATIENT>
  <ORM_O01.ORDER>
    <ORC>
      <ORC.1>NW</ORC.1>
      <ORC.2>
        <EI.1>ORD1</EI.1>
      </ORC.2>
    </ORC>
    <ORM_O01.ORDER_DETAIL>
      <OBR>
        <OBR.1>1</OBR.1>
        <OBR.2>
          <EI.1>ORD1</EI.1>
        </OBR.2>
        <OBR.4>
          <CE.1>24331-1</CE.1>
          <CE.2>Lipid Panel</CE.2>
          <CE.3>LN</CE.3>
        </OBR.4>
      </OBR>
    </ORM_O01.ORDER_DETAIL>
  </ORM_O01.ORDER>
</ORM_O01>
"#;
    assert_eq!(convert(er7).unwrap(), expected);
}

/// The spec's PID sample: PID|1||241900||TEST^FOUAZ.
#[test]
fn spec_pid_sample() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rPID|1||241900||TEST^FOUAZ";
    let xml = convert(er7).unwrap();
    let expected_pid = "  <PID>\n    <PID.1>1</PID.1>\n    <PID.3>\n      <CX.1>241900</CX.1>\n    \
                        </PID.3>\n    <PID.5>\n      <XPN.1>\n        <FN.1>TEST</FN.1>\n      \
                        </XPN.1>\n      <XPN.2>FOUAZ</XPN.2>\n    </PID.5>\n  </PID>\n";
    assert!(xml.contains(expected_pid), "got:\n{xml}");
    assert!(xml.contains("<XXX_X01 xmlns=\"urn:hl7-org:v2xml\">"));
}

#[test]
fn oru_r01_grouping() {
    let er7 = "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000||ORU^R01|MSG00042|P|2.5\r\
               PID|1||444333222^^^ACME^MR||EVERYWOMAN^EVE\r\
               PV1|1|O\r\
               ORC|RE|ORD776655\r\
               OBR|1|ORD776655|LAB2233|24331-1^Lipid Panel^LN\r\
               OBX|1|NM|2093-3^Cholesterol^LN||187|mg/dL|<200|N|||F\r\
               OBX|2|CE|10331-7^Rh Type^LN||D^Rh positive^LN|||N|||F\r\
               NTE|1||Fasting sample.";
    let xml = convert(er7).unwrap();
    assert!(xml.contains("<ORU_R01 xmlns=\"urn:hl7-org:v2xml\">"));
    assert!(xml.contains("<ORU_R01.PATIENT_RESULT>"));
    assert!(xml.contains("<ORU_R01.PATIENT>"));
    assert!(xml.contains("<ORU_R01.VISIT>"));
    assert!(xml.contains("<ORU_R01.ORDER_OBSERVATION>"));
    // Two OBX observation groups; the NTE nests inside the second one.
    assert_eq!(xml.matches("<ORU_R01.OBSERVATION>").count(), 2);
    assert!(xml.contains("<NTE.3>Fasting sample.</NTE.3>"));
    // OBX-7 reference range "<200" is XML-escaped.
    assert!(xml.contains("<OBX.7>&lt;200</OBX.7>"));
}

/// OBX-5's element names come from the value type declared in OBX-2.
#[test]
fn obx5_type_follows_obx2() {
    let er7 = "MSH|^~\\&|LAB||||20260814||ORU^R01|1|P|2.5\r\
               PID|1\r\
               OBR|1\r\
               OBX|1|CE|X||A^B\r\
               OBX|2|NM|Y||42";
    let xml = convert(er7).unwrap();
    assert!(xml.contains("<OBX.5>\n            <CE.1>A</CE.1>\n            <CE.2>B</CE.2>"));
    assert!(xml.contains("<OBX.5>42</OBX.5>"));
}

/// A message that does not fit its declared structure (here: a Z-segment)
/// renders flat, and unknown segments get positional generic names.
#[test]
fn falls_back_to_flat_on_structure_mismatch() {
    let er7 = "MSH|^~\\&|APP||||20260814||ORM^O01|1|P|2.5\r\
               PID|1\r\
               ORC|NW\r\
               ZDS|1.2.840^app^DICOM";
    let xml = convert(er7).unwrap();
    assert!(!xml.contains("ORM_O01.PATIENT"));
    assert!(xml.contains("<ZDS>"));
    assert!(xml.contains("<ZDS.1.1>1.2.840</ZDS.1.1>"));
    assert!(xml.contains("<ZDS.1.2>app</ZDS.1.2>"));
}

/// The --flat option disables grouping even for well-formed messages.
#[test]
fn flat_option_disables_grouping() {
    let er7 = "MSH|^~\\&|APP||||20260814||ORM^O01|1|P|2.5\rPID|1\rORC|NW";
    let xml = convert_with_options(
        er7,
        Options {
            flat: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(!xml.contains("ORM_O01.PATIENT"));
    assert!(xml.contains("<PID.1>1</PID.1>"));
}

/// Field repetitions (~) become repeated sibling elements.
#[test]
fn repetitions_become_sibling_elements() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rPID|1||111~222";
    let xml = convert(er7).unwrap();
    assert_eq!(xml.matches("<PID.3>").count(), 2);
    assert!(xml.contains("<CX.1>111</CX.1>"));
    assert!(xml.contains("<CX.1>222</CX.1>"));
}

/// Blank repetitions are absent outside schema-shape mode rather than
/// becoming empty sibling elements.
#[test]
fn blank_repetitions_are_skipped() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rPID|1||111~~222";
    let xml = convert(er7).unwrap();
    assert_eq!(xml.matches("<PID.3>").count(), 2, "{xml}");
    assert!(xml.contains("<CX.1>111</CX.1>"), "{xml}");
    assert!(xml.contains("<CX.1>222</CX.1>"), "{xml}");
}

/// Subcomponents of a composite component use its own type's names,
/// e.g. the assigning authority (HD) inside a CX identifier.
#[test]
fn subcomponents_use_component_type_names() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\r\
               PID|1||123^^^HOSP&1.2.3.4&ISO";
    let xml = convert(er7).unwrap();
    assert!(xml.contains(
        "<CX.4>\n        <HD.1>HOSP</HD.1>\n        <HD.2>1.2.3.4</HD.2>\n        \
         <HD.3>ISO</HD.3>\n      </CX.4>"
    ));
}

/// The HL7® explicit null `""` keeps its literal text, and an empty value
/// is the thing that produces an empty element — the XML Encoding Rules
/// give the two opposite meanings, so they must not share an encoding.
#[test]
fn explicit_null_keeps_its_literal_text() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rPID|1|\"\"|^b";
    let xml = convert(er7).unwrap();
    assert!(xml.contains("<PID.2>\"\"</PID.2>"), "{xml}");
    // PID-3.1 is empty, not null, so it is the one that stays empty.
    assert!(!xml.contains("<CX.1>"), "{xml}");
}

/// Escape sequences decode to delimiter characters and XML-escape cleanly.
#[test]
fn er7_escapes_decode() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rNTE|1||A\\T\\B \\F\\ C\\S\\D";
    let xml = convert(er7).unwrap();
    assert!(xml.contains("<NTE.3>A&amp;B | C^D</NTE.3>"));
}

#[test]
fn field_text_preserves_cr_lf_and_crlf_through_xml_line_ending_normalization() {
    let message = concat!("MSH|^~\\&|APP\r", r"NTE|1||A\X0D\B\X0A\C\X0D0A\D\T\#13;",);
    let xml = convert(message).unwrap();
    assert!(
        xml.contains("<NTE.3>A&#13;B\nC&#13;\nD&amp;#13;</NTE.3>"),
        "{xml}"
    );
}

/// MSH-9.3, when present, wins as the message structure / root name.
#[test]
fn msh9_3_names_the_root() {
    let er7 = "MSH|^~\\&|APP||||20260814||ADT^A08^ADT_A01|1|P|2.5\r\
               EVN|A08|20260814\r\
               PID|1\r\
               PV1|1|O";
    let xml = convert(er7).unwrap();
    assert!(xml.contains("<ADT_A01 xmlns=\"urn:hl7-org:v2xml\">"));
}

#[test]
fn splits_batches_into_messages() {
    let text = "FHS|^~\\&|X\rBHS|^~\\&|X\r\
                MSH|^~\\&|A||||1||ACK|1|P|2.5\rMSA|AA|1\r\
                MSH|^~\\&|B||||2||ACK|2|P|2.5\rMSA|AA|2\r\
                BTS|1\rFTS|1";
    let messages = split_messages(text);
    assert_eq!(messages.len(), 2);
    assert!(messages[0].starts_with("MSH|^~\\&|A"));
    assert!(messages[1].starts_with("MSH|^~\\&|B"));
    let xml = convert(&messages[1]).unwrap();
    assert!(xml.contains("<ACK xmlns=\"urn:hl7-org:v2xml\">"));
    assert!(xml.contains("<MSA.1>AA</MSA.1>"));
}

// --------------------------------------------------------------------------
// Schema mode: the dictionary decides the document's shape.
// --------------------------------------------------------------------------

/// A dictionary that states cardinality the way a generated one does.
fn schema_dictionary() -> hl7_2::Dictionary {
    hl7_2::Dictionary::from_json(
        r#"{
             "inherits": "2.5",
             "segments": {
               "PID": [
                 "SI",
                 {"type": "CX", "required": true},
                 {"type": "CX", "repeats": true},
                 "CX",
                 {"type": "XPN", "required": true}
               ]
             }
           }"#,
        "test",
    )
    .unwrap()
}

fn schema_convert(er7: &str) -> String {
    convert_with_dictionary(
        er7,
        &schema_dictionary(),
        Options {
            schema_shape: true,
            ..Default::default()
        },
    )
    .unwrap()
}

const HEADER: &str = "MSH|^~\\&|APP||||1||ADT^A01^ADT_A01|1|P|2.5\r";

#[test]
fn a_required_field_is_written_even_when_the_message_leaves_it_empty() {
    // PID-2 and PID-5 are required; the message supplies neither. Each is
    // written as the full tree its data type declares, because the schema
    // requires those elements too, not just the field element around them.
    let xml = schema_convert(&format!("{HEADER}PID|1"));
    assert!(xml.contains("<PID.2>"), "{xml}");
    assert!(xml.contains("<CX.1/>"), "{xml}");
    assert!(xml.contains("<PID.5>"), "{xml}");
    assert!(xml.contains("<XPN.1>"), "{xml}"); // XPN.1 is an FN, so it nests
    assert!(xml.contains("<FN.1/>"), "{xml}");
    // PID-4 is optional and empty, so it is not written at all.
    assert!(!xml.contains("<PID.4"), "{xml}");
}

#[test]
fn every_component_a_composite_declares_is_written() {
    // HD.1/HD.2/HD.3 are all `minOccurs="1"` in the HL7 schemas, so a
    // CX.4 carrying only an HD.1 still writes the other two.
    let xml = schema_convert(&format!("{HEADER}PID|1||700001^^^169^PI"));
    assert!(
        xml.contains("<HD.1>169</HD.1><HD.2/><HD.3/>") || xml.contains("<HD.2/>"),
        "{xml}"
    );
    let cx: Vec<_> = (1..=10).map(|n| format!("<CX.{n}")).collect();
    for tag in &cx {
        assert!(xml.contains(tag.as_str()), "missing {tag} in {xml}");
    }
}

#[test]
fn a_field_that_cannot_repeat_keeps_its_repetition_separator_as_text() {
    // PID-4 does not repeat, so `A~B` stays one element...
    let xml = schema_convert(&format!("{HEADER}PID|1||x|A~B"));
    assert_eq!(xml.matches("<PID.4>").count(), 1, "{xml}");
    assert!(xml.contains("A~B"), "{xml}");
    // ...while PID-3, which does repeat, becomes two.
    let xml = schema_convert(&format!("{HEADER}PID|1||A~B"));
    assert_eq!(xml.matches("<PID.3>").count(), 2, "{xml}");
    assert!(!xml.contains("A~B"), "{xml}");
}

fn flat_convert(er7: &str) -> String {
    convert_with_dictionary(er7, &schema_dictionary(), Options::default()).unwrap()
}

#[test]
fn schema_primitive_fields_and_components_keep_separators_as_text() {
    // Custom subcomponent separator @ and escape character !.
    let message = "MSH#*%!@#APP\rPID#1##A@@B!F!C@";
    let schema = schema_convert(message);
    assert!(schema.contains("<CX.1>A@@B#C@</CX.1>"), "{schema}");
    let table = flat_convert(message);
    assert!(table.contains("<CX.1.1>A</CX.1.1>"), "{table}");
    assert!(table.contains("<CX.1.3>B#C</CX.1.3>"), "{table}");

    let message = format!(r#"{HEADER}PID|A^""&B||C&""&D"#);
    let xml = schema_convert(&message);
    assert!(xml.contains(r#"<PID.1>A^""&amp;B</PID.1>"#), "{xml}");
    assert!(xml.contains(r#"<CX.1>C&amp;""&amp;D</CX.1>"#), "{xml}");
}

#[test]
fn an_empty_leading_repetition_is_written_only_in_schema_mode() {
    // PID-3 repeats; `~900001` says there are two, the first empty. The
    // schema counts elements, so it keeps both; the message-driven reading
    // skips the empty one.
    let message = format!("{HEADER}PID|1||~900001");
    assert_eq!(schema_convert(&message).matches("<PID.3>").count(), 2);
    assert_eq!(flat_convert(&message).matches("<PID.3>").count(), 1);
}

#[test]
fn a_field_of_only_separators_is_not_occupied() {
    // PID-4 is optional. `^^` is three empty components, which is saying
    // nothing, so no element is written for it in either reading.
    let message = format!("{HEADER}PID|1||x|^^");
    assert!(
        !schema_convert(&message).contains("<PID.4"),
        "{}",
        schema_convert(&message)
    );
    assert!(!flat_convert(&message).contains("<PID.4"));
}

#[test]
fn components_the_value_does_not_reach_are_written_only_in_schema_mode() {
    // PID-5 is an XPN; only its first component is supplied.
    let message = format!("{HEADER}PID|1||||Smith");
    assert!(
        schema_convert(&message).contains("<XPN.2/>"),
        "{}",
        schema_convert(&message)
    );
    assert!(
        !flat_convert(&message).contains("<XPN.2"),
        "{}",
        flat_convert(&message)
    );
    // An empty component in the middle is not written unless the schema
    // requires the position, and a later one is.
    let message = format!("{HEADER}PID|1||||Smith^^Q");
    let flat = flat_convert(&message);
    assert!(!flat.contains("<XPN.2"), "{flat}");
    assert!(flat.contains("<XPN.3>Q</XPN.3>"), "{flat}");
}

#[test]
fn subcomponents_the_value_does_not_reach_are_written_only_in_schema_mode() {
    // CX.4 is an HD with three subcomponents; only the first is supplied.
    let message = format!("{HEADER}PID|1||700001^^^169^PI");
    let squash = |xml: String| xml.split_whitespace().collect::<String>();
    let schema = squash(schema_convert(&message));
    assert!(
        schema.contains("<CX.4><HD.1>169</HD.1><HD.2/><HD.3/></CX.4>"),
        "{schema}"
    );
    let flat = squash(flat_convert(&message));
    assert!(flat.contains("<CX.4><HD.1>169</HD.1></CX.4>"), "{flat}");
}

#[test]
fn no_element_is_written_for_a_field_the_dictionary_does_not_declare() {
    // The dictionary stops at PID-5, so a PID-6 in the message is not
    // written: the schema the output is validated against has no place
    // for it.
    let xml = schema_convert(&format!("{HEADER}PID|1||||Smith^John|extra"));
    assert!(xml.contains("<PID.5>"), "{xml}");
    assert!(!xml.contains("<PID.6"), "{xml}");
}

#[test]
fn without_schema_shape_the_message_still_decides() {
    // The same dictionary, read as a table rather than as a schema: no
    // padding, no gating, and nothing dropped.
    let xml = convert_with_dictionary(
        &format!("{HEADER}PID|1||||Smith^John|extra"),
        &schema_dictionary(),
        Options::default(),
    )
    .unwrap();
    assert!(!xml.contains("<PID.2/>"), "{xml}");
    assert!(xml.contains("<PID.6>extra</PID.6>"), "{xml}");
}

#[test]
fn a_dialect_dictionary_names_elements_its_own_way() {
    // A vendor that redefines PID-3 as a plain string gets a leaf where the
    // standard would have nested CX components.
    let dictionary = hl7_2::Dictionary::from_json(
        r#"{"inherits": "2.5", "segments": {"PID": {"3": "ST"}}}"#,
        "vendor",
    )
    .unwrap();
    let xml = convert_with_dictionary(
        &format!("{HEADER}PID|1||abc"),
        &dictionary,
        Options::default(),
    )
    .unwrap();
    assert!(xml.contains("<PID.3>abc</PID.3>"), "{xml}");
    assert!(!xml.contains("<CX.1>"), "{xml}");
}

/// A segment ID is written with no `.` in it, however lenient `er7` was
/// about accepting one.
///
/// The reverse sibling crate has no message-structure grammar: it tells a
/// group element from a segment element by the `.` in a group's
/// `{structure}.{group}` name. Emitting `<Z.1>` for a segment would hand it
/// something it must read as a group, and flattening a group keeps its
/// children — so the segment and every value in it would vanish silently.
#[test]
fn a_segment_id_never_carries_a_dot() {
    let er7 = "MSH|^~\\&|APP||||20260814||XXX^X01|1|P|2.5\rZ.1|value1|value2";
    let xml = convert(er7).unwrap();
    assert!(xml.contains("<Z1>"), "{xml}");
    assert!(!xml.contains("<Z.1>"), "{xml}");
    // The field elements below it are still `{segment}.{position}`.
    assert!(xml.contains("<Z1.1>value1</Z1.1>"), "{xml}");
}

#[test]
fn literal_quotes_and_control_bytes_use_the_messages_escape_character() {
    for (encoding, escape) in [("^~\\&", '\\'), ("^~!&", '!')] {
        let header = format!("MSH|{encoding}|A||||1||ORU^R01|1|P|2.5");
        let quotes = format!("{escape}X2222{escape}");
        let control = format!("a{escape}X01{escape}b");
        // Literal quotes, as a hex escape in ER7, are not the explicit null.
        for (value, expected) in [(&quotes, &quotes), (&control, &control)] {
            let xml =
                hl7_2_from_er7_into_xml::convert(&format!("{header}\rNTE|1||{value}")).unwrap();
            assert!(xml.contains(&format!(">{expected}<")), "{value}: {xml}");
        }
        let null = hl7_2_from_er7_into_xml::convert(&format!("{header}\rNTE|1||\"\"")).unwrap();
        assert!(null.contains(">\"\"<"), "{null}");
        // The same inside a composite and its subcomponents.
        let xml = hl7_2_from_er7_into_xml::convert(&format!(
            "{header}\rPID|1||||{quotes}&{control}^{quotes}"
        ))
        .unwrap();
        assert!(!xml.contains(">\"\"<"), "{xml}");
        assert!(xml.contains(&format!(">{control}<")), "{xml}");
    }
}

#[test]
fn schema_shape_keeps_literal_quotes_apart_from_the_null() {
    let dictionary = hl7_2::Dictionary::from_json(
        r#"{"inherits": "2.5", "segments": {"PID": {"3": "ST"}}}"#,
        "vendor",
    )
    .unwrap();
    for (value, expected) in [("\\X2222\\", "\\X2222\\"), ("\"\"", "\"\""), ("a^b", "a^b")] {
        let xml = hl7_2_from_er7_into_xml::convert_with_dictionary(
            &format!("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rPID|||{value}"),
            &dictionary,
            hl7_2_from_er7_into_xml::Options {
                schema_shape: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            xml.contains(&format!("<PID.3>{expected}</PID.3>")),
            "{value}: {xml}"
        );
    }
}

#[test]
fn schema_shape_keeps_a_null_component_null() {
    let xml = schema_convert(&format!("{HEADER}PID|1||||SMITH^\"\""));
    assert!(xml.contains(">\"\"<"), "{xml}");
    let xml = schema_convert(&format!("{HEADER}PID|1||||SMITH^\\X2222\\"));
    assert!(xml.contains(">\\X2222\\<"), "{xml}");
}

#[test]
fn the_cli_takes_a_file_name_without_a_separator() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_hl7-2-from-er7-into-xml"))
        .arg("samples/oru_r01.hl7")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(!output.stdout.is_empty());
}

#[test]
fn mrg_6_is_cx_and_mrg_7_is_xpn() {
    let er7 = "MSH|^~\\&|A|B|C|D|20261207||ADT^A40|1|P|2.5\rMRG||||||VISIT01|FAMILY^GIVEN";
    let xml = convert(er7).unwrap();
    assert!(
        xml.contains("<MRG.6>\n      <CX.1>VISIT01</CX.1>\n    </MRG.6>"),
        "{xml}"
    );
    assert!(
        xml.contains(
            "<MRG.7>\n      <XPN.1>\n        <FN.1>FAMILY</FN.1>\n      </XPN.1>\n      <XPN.2>GIVEN</XPN.2>\n    </MRG.7>"
        ),
        "{xml}"
    );
}
