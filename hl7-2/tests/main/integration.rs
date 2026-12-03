//! Black-box tests through the public API and the command line.
//!
//! Unit tests next to each module cover that module's rules; these cover
//! what crosses module boundaries — the three modes over one message, the
//! version machinery over real dictionaries, round trips, and the CLI
//! contract.

use hl7_2::{Builder, Dictionary, Options, Severity, Version};
use std::sync::Arc;

/// A lab result message: two results, a specimen, and a note.
const ORU: &str = "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000||ORU^R01|MSG00042|P|2.5\r\
                   PID|1||444333222^^^ACME&1.2.3.4&ISO^MR||EVERYWOMAN^EVE^E||19620320|F\r\
                   PV1|1|O|OP^^^ACME\r\
                   ORC|RE|ORD776655\r\
                   OBR|1|ORD776655|LAB2233|24331-1^Lipid Panel^LN|||20260813071500\r\
                   OBX|1|NM|2093-3^Cholesterol^LN||187|mg/dL|<200|N|||F\r\
                   OBX|2|CE|10331-7^Rh Type^LN||D^Rh positive^LN|||N|||F\r\
                   NTE|1||Fasting sample.";

#[test]
fn generic_mode_reads_a_message_nobody_described_in_advance() {
    let message = hl7_2::parse(ORU).unwrap();
    let tree = message.tree();

    assert_eq!(tree.name(), "ORU_R01");
    assert_eq!(message.version(), Version::V2_5);

    // Named by data type where the dictionary knows one ...
    assert_eq!(tree.find("XPN.1").unwrap().text(), "EVERYWOMAN");
    // ... and reachable by path from anywhere in the tree.
    let second_result = tree.find_all("OBX").nth(1).unwrap();
    assert_eq!(
        second_result.child("OBX.5").unwrap().text(),
        "D^Rh positive^LN"
    );
    assert_eq!(second_result.path(), "OBX[2]");

    // Grouping puts each OBX under its OBR.
    let result = tree.child("ORU_R01.PATIENT_RESULT").unwrap();
    let order = result.child("ORU_R01.ORDER_OBSERVATION").unwrap();
    assert_eq!(order.find_all("OBX").count(), 2);
    // And the flat reading is still one call away.
    assert_eq!(message.tree_with_options(false).find_all("OBX").count(), 2);
}

#[test]
fn schema_mode_teaches_the_parser_one_vendors_dialect() {
    let text = "MSH|^~\\&|ACME||||20260814080000||ADT^A01|1|P|2.5\r\
                EVN|A01|20260814075900\r\
                PID|1||9\r\
                PV1|1|I\r\
                ZAC|7|SMITH^JOHN|20260814";

    // Without a schema the vendor's segment is still readable, positionally.
    let message = hl7_2::parse(text).unwrap();
    let zac = message.tree().find("ZAC").unwrap().clone();
    assert_eq!(
        zac.child("ZAC.2").unwrap().child("ZAC.2.1").unwrap().text(),
        "SMITH"
    );
    assert_eq!(message.type_of("ZAC-2").unwrap(), None);

    // With one, it reads like any standard segment — and the schema is
    // JSON loaded at runtime, so adding a field is a config change.
    let dictionary = Dictionary::from_json(
        r#"{
            "inherits": "2.5",
            "segments": { "ZAC": ["SI", "XPN", "DT"] },
            "structures": {
                "ADT_A01": [
                    {"segment": "MSH", "required": true},
                    {"segment": "EVN", "required": true},
                    {"segment": "PID", "required": true},
                    {"segment": "PV1", "required": true},
                    {"segment": "ZAC", "repeats": true}
                ]
            }
        }"#,
        "acme",
    )
    .unwrap();
    let options = Options::new().with_dictionary(Arc::new(dictionary));
    let message = hl7_2::parse_with_options(text, &options).unwrap();

    assert_eq!(message.type_of("ZAC-2").unwrap().as_deref(), Some("XPN"));
    assert_eq!(message.tree().find("XPN.2").unwrap().text(), "JOHN");
    // The vendor's own structure now validates, Z-segment and all.
    assert_eq!(message.validate(), []);
}

#[test]
fn struct_mode_keeps_the_generic_escape_hatch_on_the_same_object() {
    // The shape `#[derive(FromHl7)]` writes; see the derive crate's tests
    // for the macro itself.
    struct Result {
        code: String,
        value: Option<String>,
        raw: hl7_2::Raw,
    }

    impl hl7_2::FromHl7 for Result {
        fn from_hl7(message: &hl7_2::Message) -> std::result::Result<Result, hl7_2::Error> {
            Ok(Result {
                code: hl7_2::FromHl7Value::from_hl7_value(message, "OBX-3.1")?,
                value: hl7_2::FromHl7Value::from_hl7_value(message, "OBX-5")?,
                raw: hl7_2::Raw::new(message.clone()),
            })
        }
    }

    let result: Result = hl7_2::parse(ORU).unwrap().decode().unwrap();
    assert_eq!(result.code, "2093-3");
    assert_eq!(result.value.as_deref(), Some("187"));
    // The field the struct does not model, without a second parse.
    assert_eq!(
        result.raw.get("OBX[2]-5.2").unwrap().as_deref(),
        Some("Rh positive")
    );
    assert_eq!(result.raw.tree().find_all("OBX").count(), 2);
}

#[test]
fn every_bundled_release_reads_a_message_that_declares_it() {
    for &version in hl7_2::version::ALL {
        let text = format!("MSH|^~\\&|A||||20260814||ACK^A01|1|P|{version}\rMSA|AA|1");
        let message = hl7_2::parse(&text).unwrap();
        assert_eq!(message.version(), version, "MSH-12 said {version}");
        assert_eq!(message.structure_id(), "ACK");
        assert_eq!(message.get("MSA-1").unwrap().as_deref(), Some("AA"));
        assert_eq!(message.validate(), [], "v{version} rejected a plain ACK");
    }
}

#[cfg(feature = "derive")]
#[test]
fn derived_fields_use_custom_scalar_conversions() {
    #[derive(Debug, PartialEq)]
    struct Identifier(String);

    impl hl7_2::FromHl7Text for Identifier {
        fn from_hl7_text(text: &str, _path: &str) -> Result<Self, hl7_2::Error> {
            Ok(Self(text.to_owned()))
        }
    }

    impl hl7_2::ToHl7Text for Identifier {
        fn to_hl7_text(&self) -> Option<String> {
            Some(self.0.clone())
        }
    }

    #[derive(Debug, PartialEq, hl7_2::FromHl7, hl7_2::ToHl7)]
    struct Identifiers {
        #[hl7("PID-2")]
        primary: Identifier,
        #[hl7("PID-3")]
        others: Vec<Identifier>,
        #[hl7("PID-4")]
        alternate: Option<Identifier>,
    }

    let header = "MSH|^~\\&|A||||20260814||ADT^A01|1|P|2.5";
    let source = hl7_2::parse(&format!("{header}\rPID|1|A|B~C\\R\\D")).unwrap();
    let mut identifiers = source.decode::<Identifiers>().unwrap();
    assert_eq!(identifiers.primary.0, "A");
    assert_eq!(
        identifiers.others,
        [Identifier("B".into()), Identifier("C~D".into())]
    );
    assert_eq!(identifiers.alternate, None);

    identifiers.alternate = Some(Identifier("E".into()));
    let output = Builder::from_message(hl7_2::parse(&format!("{header}\rPID|1")).unwrap())
        .encode(&identifiers)
        .build()
        .unwrap();
    assert_eq!(output.to_er7(), format!("{header}\rPID|1|A|B~C\\R\\D|E"));
    assert_eq!(output.decode::<Identifiers>().unwrap(), identifiers);
}

#[test]
fn writing_a_shorter_vector_replaces_existing_repetitions() {
    use hl7_2::ToHl7Value;

    let header = "MSH|^~\\&|A||||20260814||ADT^A01|1|P|2.5";
    let mut message = hl7_2::parse(&format!("{header}\rPID|1||A~B~C|keep")).unwrap();
    vec!["D~E".to_owned()]
        .to_hl7_value(&mut message, "PID-3")
        .unwrap();
    assert_eq!(message.to_er7(), format!("{header}\rPID|1||D\\R\\E|keep"));
    assert_eq!(message.repetitions("PID-3").unwrap(), ["D~E"]);

    let empty = Vec::<String>::new();
    empty.to_hl7_value(&mut message, "PID-3").unwrap();
    empty.to_hl7_value(&mut message, "PID-20").unwrap();
    empty.to_hl7_value(&mut message, "NK1-2").unwrap();
    assert_eq!(message.to_er7(), format!("{header}\rPID|1|||keep"));
    assert!(message.repetitions("PID-3").unwrap().is_empty());
}

#[test]
fn writing_a_component_vector_preserves_sibling_values() {
    use hl7_2::ToHl7Value;

    let header = "MSH|^~\\&|A||||20260814||ADT^A01|1|P|2.5";
    let mut message = hl7_2::parse(&format!(
        "{header}\rPID|1||untouched\rPID|2||A&1^x~B&2^y~C^z"
    ))
    .unwrap();
    vec![9_u32]
        .to_hl7_value(&mut message, "PID[2]-3.1.2")
        .unwrap();
    assert_eq!(
        message.to_er7(),
        format!("{header}\rPID|1||untouched\rPID|2||A&9^x~B&^y~C^z")
    );

    Vec::<String>::new()
        .to_hl7_value(&mut message, "PID[2]-3.1")
        .unwrap();
    assert_eq!(
        message.to_er7(),
        format!("{header}\rPID|1||untouched\rPID|2||^x~^y~^z")
    );
}

#[test]
fn rejects_malformed_release_numbers_before_selecting_a_dictionary() {
    for declared in [
        "2.5beta",
        "3x.0",
        "2.5.1x",
        "2.5.",
        "3..1",
        "2.5.1.0",
        "+3.0",
        "2.+5",
        "2.5.-1",
        "2.5.１",
        "2.4294967296",
    ] {
        let wire = format!("MSH|^~\\&|A||||20260814||ACK^A01|1|P|{declared}\rMSA|AA|1");
        assert_eq!(Version::nearest(declared), None, "{declared}");
        for options in [Options::new(), Options::new().with_version(Version::V2_5)] {
            assert_eq!(
                hl7_2::parse_with_options(&wire, &options).unwrap_err(),
                hl7_2::Error::BadVersion(declared.to_owned())
            );
        }
    }
}

#[test]
fn message_timestamp_follows_the_declared_release() {
    for &version in hl7_2::version::ALL {
        let wire =
            |timestamp: &str| format!("MSH|^~\\&|||||{timestamp}||ACK|1|P|{version}\rMSA|AA|1");
        let composite = version < Version::V2_6;
        let valid = wire("20240229153000+0100");
        let message = hl7_2::parse_with_options(&valid, &Options::new().strict()).unwrap();
        assert_eq!(message.to_er7(), valid, "v{version}");
        assert_eq!(
            message.type_of("MSH-7").unwrap().as_deref(),
            Some(if composite { "TS" } else { "DTM" }),
            "v{version}"
        );

        let legacy = wire("20240229^D");
        assert_eq!(
            hl7_2::parse_with_options(&legacy, &Options::new().strict()).is_ok(),
            composite,
            "v{version} timestamp with a precision component"
        );
        let invalid = hl7_2::parse(&wire("20260230")).unwrap();
        let path = if composite {
            "MSH[1]-7[1].1"
        } else {
            "MSH[1]-7[1]"
        };
        assert!(
            matches!(invalid.validate().as_slice(), [finding]
                if finding.kind == hl7_2::validate::Kind::ValueFormat && finding.path == path),
            "v{version} invalid calendar date"
        );
    }
}

#[test]
fn a_release_difference_changes_how_a_field_reads() {
    // MSH-12 is a plain ID before v2.3.1 and the VID composite after, so
    // the same header reads differently under each.
    let text = "MSH|^~\\&|A||||20260814||ACK^A01|1|P|2.5\rMSA|AA|1";
    let modern = hl7_2::parse(text).unwrap();
    assert_eq!(modern.type_of("MSH-12").unwrap().as_deref(), Some("VID"));

    let options = Options::new().with_version(Version::V2_3);
    let old = hl7_2::parse_with_options(text, &options).unwrap();
    assert_eq!(old.type_of("MSH-12").unwrap().as_deref(), Some("ID"));
    // And v2.3 has no SFT segment at all, where v2.5 does.
    assert!(modern.dictionary().segment_fields("SFT").is_some());
    assert!(old.dictionary().segment_fields("SFT").is_none());
}

#[test]
fn reading_modifying_and_writing_round_trips() {
    let message = hl7_2::parse(ORU).unwrap();
    assert_eq!(message.to_er7(), ORU, "an untouched message is unchanged");

    let mut message = message;
    message.set("PID-5.2", "EVELYN").unwrap();
    message.append_segment("NTE");
    message.set("NTE[2]-3", "Amended.").unwrap();
    let written = message.to_er7();

    let reread = hl7_2::parse(&written).unwrap();
    assert_eq!(reread.get("PID-5.2").unwrap().as_deref(), Some("EVELYN"));
    assert_eq!(reread.get_all("NTE-3").unwrap().len(), 2);
    assert_eq!(reread.to_er7(), written, "and the change round-trips too");
}

#[test]
fn whole_field_edits_replace_all_repetitions() {
    let header = "MSH|^~\\&|A||||20260814||ADT^A01|1|P|2.5";
    let original = hl7_2::parse(&format!("{header}\rPID|1||old~stale|keep")).unwrap();

    let mut message = original.clone();
    message.set("PID-3", "new~id").unwrap();
    assert_eq!(message.repetitions("PID-3").unwrap(), ["new~id"]);
    assert_eq!(
        message.to_er7(),
        format!("{header}\rPID|1||new\\R\\id|keep")
    );

    let mut message = original.clone();
    message.set_null("PID-3").unwrap();
    assert!(message.segment("PID").unwrap().field(3).unwrap().is_null());
    assert_eq!(message.to_er7(), format!("{header}\rPID|1||\"\"|keep"));

    let mut message = original;
    message.clear("PID-3").unwrap();
    assert!(message.repetitions("PID-3").unwrap().is_empty());
    assert_eq!(message.to_er7(), format!("{header}\rPID|1|||keep"));
}

#[test]
fn encoded_field_edits_use_the_declared_separators() {
    let header = "MSH#*%!&#A####20260814##ADT*A01#1#P#2.5";
    let mut message = hl7_2::parse(&format!("{header}\rPID#1##old%stale")).unwrap();
    message
        .set_er7("PID-3", "first%%id!R!2*code&local%")
        .unwrap();
    assert_eq!(
        message.repetitions("PID-3").unwrap(),
        ["first", "", "id%2*code&local", ""]
    );
    assert_eq!(
        message.get("PID-3[3].2.2").unwrap().as_deref(),
        Some("local")
    );

    message.set_er7("PID-3[2]", "edited*part").unwrap();
    message.set("PID-3.1", "updated").unwrap();
    let wire = format!("{header}\rPID#1##updated%edited*part%id!R!2*code&local%");
    assert_eq!(message.to_er7(), wire);
    assert_eq!(message.raw(), hl7_2::parse(&wire).unwrap().raw());
}

#[test]
fn new_headers_declare_the_active_delimiters() {
    let first = "MSH#*%!&?#SENDER####20260814##ORU*R01#first#P#2.7";
    let mut message = hl7_2::parse(first).unwrap();
    message.append_segment("BHS");
    message.insert_segment(1, "FHS").unwrap();
    let message = Builder::from_message(message)
        .segment("MSH")
        .set("MSH-3", "NEXT#APP")
        .set("MSH-12", "2.7")
        .build()
        .unwrap();
    let wire = message.to_er7();
    assert_eq!(
        wire,
        format!("{first}\rFHS#*%!&?\rBHS#*%!&?\rMSH#*%!&?#NEXT!F!APP#########2.7")
    );
    let messages = hl7_2::split_messages(&wire);
    assert_eq!(messages.len(), 2);
    let second = hl7_2::parse(&messages[1]).unwrap();
    assert_eq!(second.separators(), message.separators());
    assert_eq!(second.get("MSH-3").unwrap().as_deref(), Some("NEXT#APP"));
}

#[test]
fn two_quotation_marks_round_trip_as_text() {
    let quotes = "\"\"";
    let mut message = hl7_2::parse("MSH#*%!&#A####20260814##ADT*A01#1#P#2.5\rZTX").unwrap();
    message.set("ZTX-1", quotes).unwrap();
    message.set_null("ZTX-2").unwrap();
    message.set_er7("ZTX-3", quotes).unwrap();
    let message = Builder::from_message(message)
        .message_type(quotes, quotes)
        .set("ZTX-4.1.2", quotes)
        .set("ZTX-5", "a\"\"b")
        .build()
        .unwrap();
    let wire = message.to_er7();
    let reread = hl7_2::parse(&wire).unwrap();
    for path in ["ZTX-1", "ZTX-4.1.2", "MSH-9.1", "MSH-9.2"] {
        assert_eq!(reread.get(path).unwrap().as_deref(), Some(quotes), "{path}");
    }
    assert!(wire.ends_with(r##"ZTX#!X2222!#""#""#&!X2222!#a""b"##));
}

#[test]
fn escaped_text_survives_the_whole_trip() {
    let mut message = hl7_2::parse(ORU).unwrap();
    // Every delimiter at once, in one value.
    let awkward = "a|b^c~d\\e&f";
    message.set("NTE-3", awkward).unwrap();
    let written = message.to_er7();
    assert!(
        !written.contains("a|b"),
        "delimiters must be escaped on the wire"
    );
    let reread = hl7_2::parse(&written).unwrap();
    assert_eq!(reread.get("NTE-3").unwrap().as_deref(), Some(awkward));
}

#[test]
fn building_a_reply_to_a_message() {
    let message = hl7_2::parse(ORU).unwrap();
    let ack = hl7_2::builder::acknowledge(&message, "AA", "ACK00001", "20260814080100")
        .unwrap()
        .build_valid()
        .unwrap();
    assert_eq!(ack.structure_id(), "ACK");
    assert_eq!(ack.get("MSA-2").unwrap().as_deref(), Some("MSG00042"));
    assert_eq!(ack.get("MSH-5.1").unwrap().as_deref(), Some("LAB"));
    assert_eq!(
        ack.to_er7(),
        "MSH|^~\\&|EHR|CLINIC|LAB|ACME|20260814080100||ACK^R01^ACK|ACK00001|P|2.5\r\
         MSA|AA|MSG00042"
    );
}

#[test]
fn acknowledgements_copy_the_complete_processing_id() {
    for processing_id in ["T*A", "D*", "*R", "P", "", r#""""#, "T*X!S!Y"] {
        let wire = format!("MSH#*%!&#LAB##EHR##20260814##ORU*R01#MSG1#{processing_id}#2.5");
        let received = hl7_2::parse(&wire).unwrap();
        let ack = hl7_2::builder::acknowledge(&received, "AA", "ACK1", "20260815")
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(
            ack.to_er7(),
            format!(
                "MSH#*%!&#EHR##LAB##20260815##ACK*R01*ACK#ACK1#{processing_id}#2.5\rMSA#AA#MSG1"
            )
        );
    }
}

#[test]
fn acknowledgements_use_the_received_messages_dictionary() {
    let dictionary = Dictionary::from_json(
        r#"{
            "inherits": "2.5",
            "aliases": {"ACK_R01": "LOCAL_ACK"},
            "structures": {"LOCAL_ACK": ["MSH", "MSA", {"segment": "ZRC", "required": true}]},
            "segments": {"ZRC": ["SI"]}
        }"#,
        "local",
    )
    .unwrap();
    let options = Options::new().with_dictionary(Arc::new(dictionary));
    let received = hl7_2::parse_with_options(ORU, &options).unwrap();
    let ack = hl7_2::builder::acknowledge(&received, "AA", "ACK1", "20260814")
        .unwrap()
        .build()
        .unwrap();

    assert_eq!(ack.get("MSH-9.3").unwrap().as_deref(), Some("LOCAL_ACK"));
    let findings = ack.validate();
    assert!(matches!(findings.as_slice(), [finding]
        if finding.kind == hl7_2::validate::Kind::SegmentMissing && finding.path == "ZRC"));

    let complete = Builder::from_message(ack)
        .segment("ZRC")
        .set("ZRC-1", "1")
        .build_valid()
        .unwrap();
    let reread = hl7_2::parse_with_options(&complete.to_er7(), &options.strict()).unwrap();
    assert_eq!(reread.structure_id(), "LOCAL_ACK");
    assert_eq!(reread.get("MSA-2").unwrap().as_deref(), Some("MSG00042"));
}

#[test]
fn strict_mode_checks_z_segments_named_in_the_structure() {
    let dictionary = Dictionary::from_json(
        r#"{
            "inherits": "2.5",
            "segments": {"ZEX": ["ST"]},
            "structures": {
                "REQUIRED": ["MSH", {"group": "LOCAL", "required": true, "items": [
                    {"segment": "MSA", "required": true}, {"segment": "ZID", "required": true}
                ]}],
                "OPTIONAL": ["MSH", "MSA", "ZID"]
            }
        }"#,
        "local",
    )
    .unwrap();
    let options = Options::new().with_dictionary(Arc::new(dictionary));
    for (structure, segments, expected) in [
        ("REQUIRED", "MSA|AA|1\rZID|1", None),
        (
            "REQUIRED",
            "MSA|AA|1\rZEX|1\rZID|1",
            Some(Severity::Warning),
        ),
        ("REQUIRED", "MSA|AA|1\rZEX|1", Some(Severity::Error)),
        ("OPTIONAL", "ZID|1\rMSA|AA|1", Some(Severity::Error)),
        (
            "OPTIONAL",
            "MSA|AA|1\rZID|1\rZEX|1\rZID|2",
            Some(Severity::Error),
        ),
    ] {
        let text = format!("MSH|^~\\&|A||||20260101||ACK^A01^{structure}|1|P|2.5\r{segments}");
        let message = hl7_2::parse_with_options(&text, &options).unwrap();
        let diagnostics = message.validate();
        assert_eq!(
            diagnostics
                .iter()
                .map(|d| (d.kind, d.severity))
                .collect::<Vec<_>>(),
            expected
                .map(|severity| (hl7_2::validate::Kind::StructureMismatch, severity))
                .as_slice(),
            "{segments:?}"
        );
        assert_eq!(
            hl7_2::parse_with_options(&text, &options.clone().strict()).is_ok(),
            expected != Some(Severity::Error)
        );
    }
}

#[test]
fn strict_mode_is_the_difference_between_reporting_and_refusing() {
    // MSA-4 is an NM; "many" is not a number.
    let text = "MSH|^~\\&|A||||20260814||ACK^A01|1|P|2.5\rMSA|AA|1||many";

    let lenient = hl7_2::parse(text).unwrap();
    let diagnostics = lenient.validate();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].severity, Severity::Error);
    // ... and the value is still readable, because reporting is not refusing.
    assert_eq!(lenient.get("MSA-4").unwrap().as_deref(), Some("many"));

    let strict = hl7_2::parse_with_options(text, &Options::new().strict());
    assert!(matches!(strict, Err(hl7_2::Error::Invalid(_))));
}

#[test]
fn a_batch_file_becomes_one_message_each() {
    let batch = std::fs::read_to_string("samples/batch.hl7").unwrap();
    let messages = hl7_2::split_messages(&batch);
    assert_eq!(messages.len(), 2);
    let control_ids: Vec<String> = messages
        .iter()
        .map(|text| hl7_2::parse(text).unwrap().get("MSH-10").unwrap().unwrap())
        .collect();
    assert_eq!(control_ids, ["MSG00001", "MSG00002"]);
}

#[test]
fn the_samples_parse_and_report_what_they_should() {
    for name in ["orm_o01", "oru_r01", "adt_a01"] {
        let text = std::fs::read_to_string(format!("samples/{name}.hl7")).unwrap();
        let message = hl7_2::parse(&text).unwrap();
        assert_eq!(message.to_er7(), hl7_2::split_messages(&text)[0]);
        // The ADT sample carries a Z-segment on purpose: a local extension
        // must not make an otherwise conformant message fail.
        let diagnostics = message.validate();
        let errors: Vec<&hl7_2::Diagnostic> = diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
            .collect();
        assert!(errors.is_empty(), "sample {name}: {errors:?}");
    }
}

#[test]
fn a_builder_makes_a_message_from_nothing_that_parses_back() {
    let message = Builder::new(Version::V2_5)
        .unwrap()
        .message_type("ORU", "R01")
        .control_id("MSG1")
        .timestamp("20260814080000")
        .sending("LAB", "ACME")
        .receiving("EHR", "CLINIC")
        .segment("PID")
        .set("PID-3.1", "444333222")
        .set("PID-5.1.1", "EVERYWOMAN")
        .segment("OBR")
        .set("OBR-1", "1")
        .segment("OBX")
        .set("OBX-1", "1")
        .set("OBX-2", "NM")
        .set("OBX-5", "187")
        .build_valid()
        .unwrap();

    let text = message.to_er7();
    let reread = hl7_2::parse(&text).unwrap();
    assert_eq!(reread.structure_id(), "ORU_R01");
    assert_eq!(reread.tree().find("XPN.1").unwrap().text(), "EVERYWOMAN");
    assert_eq!(reread.to_er7(), text);
}

#[test]
fn builder_setters_fill_the_appended_segment() {
    let header = "MSH|^~\\&|A||||20260814||ORU^R01|1|P|2.5";
    let original = hl7_2::parse(&format!("{header}\rOBX|1||A\rOBX|2||B")).unwrap();
    let message = Builder::from_message(original)
        .set("OBX-3", "original")
        .segment("OBX")
        .set("OBX-1", "3")
        .set_er7("OBX.3", "code^label")
        .set("OBX[2]-3", "updated")
        .set("OBX-5[2]", "x|y")
        .segment("NTE")
        .set("NTE-1", "1")
        .set("OBX-2", "ST")
        .build()
        .unwrap();
    assert_eq!(
        message.to_er7(),
        format!("{header}\rOBX|1|ST|original\rOBX|2||updated\rOBX|3||code^label||~x\\F\\y\rNTE|1")
    );
}

#[test]
fn whole_message_encoding_ends_the_builders_segment_selection() {
    struct AppendNote;
    impl hl7_2::ToHl7 for AppendNote {
        fn to_hl7(&self, message: &mut hl7_2::Message) -> Result<(), hl7_2::Error> {
            message.append_segment("NTE");
            message.set("NTE[3]-1", "3")
        }
    }

    let message = Builder::new(Version::V2_5)
        .unwrap()
        .segment("NTE")
        .set("NTE-1", "1")
        .segment("NTE")
        .set("NTE-1", "2")
        .encode(&AppendNote)
        .set("NTE-3", "first note")
        .build()
        .unwrap();
    assert!(
        message
            .to_er7()
            .ends_with("\rNTE|1||first note\rNTE|2\rNTE|3")
    );
}

// ---- command line -------------------------------------------------------

/// Run the CLI binary with `arguments` and this input, returning
/// (exit status, stdout).
fn cli(arguments: &[&str], input: &str) -> (i32, String) {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new(env!("CARGO_BIN_EXE_hl7-v2"))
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
    let batch = std::fs::read_to_string("samples/batch.hl7").unwrap();
    let (status, out) = cli(&["-q", "MSH-10"], &batch);
    assert_eq!((status, out.as_str()), (0, "MSG00001\nMSG00002\n"));
    let (status, trees) = cli(&[], &batch);
    assert_eq!(status, 0);
    assert!(trees.contains("\n\n"), "{trees}");

    let (status, out) = cli(
        &["-d", "samples/acme.json", "--flat", "-q", "ZAC-2.2"],
        "MSH|^~\\&|ACME||||20260814||ADT^A01|1|P|2.5\rZAC|7|SMITH^JOHN",
    );
    assert_eq!((status, out.as_str()), (0, "JOHN\n"));
}

#[test]
fn the_cli_reports_bad_usage_without_a_stack_trace() {
    let (status, out) = cli(&["--nonsense"], ORU);
    assert_eq!((status, out.as_str()), (1, ""));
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
    assert!(out.contains("Usage: hl7-v2"), "{out}");
}

#[test]
fn the_cli_reports_an_unknown_option_and_hides_paths_unless_asked() {
    use std::process::{Command, Stdio};

    let run = |arguments: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_hl7-v2"))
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
        assert!(stderr.contains("unknown option"), "{option}: {stderr}");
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
    assert!(version.starts_with("hl7-v2 "));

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
    let result = std::process::Command::new(env!("CARGO_BIN_EXE_hl7-v2"))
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

    let directory_input = std::fs::File::open(&directory).unwrap();
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_hl7-v2"))
        .stdin(std::process::Stdio::from(directory_input))
        .status()
        .unwrap();
    assert!(!status.success());

    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_hl7-v2"))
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
    for args in [
        &["--query"][..],
        &["--set"][..],
        &["--set", "PID-8"][..],
        &["--null"][..],
        &["--hl7-version"][..],
        &["--hl7-version", "9.9"][..],
        &["--dictionary"][..],
        &["--dictionary", "missing.json"][..],
        &["--output"][..],
        &["first.hl7", "second.hl7"][..],
    ] {
        assert_eq!(cli(args, ORU).0, 1, "{args:?}");
    }
    assert_eq!(cli(&[], "not a message").0, 1);
    assert_eq!(cli(&[], "").0, 1);
    assert_eq!(cli(&["--set", "PID-0=x"], ORU).0, 1);
    assert_eq!(cli(&["--strict"], "MSH|^~\\&|A||||1||ACK^A01|1|P|2.5").0, 1);
}

#[test]
fn less_common_message_accessors_and_edges_are_covered() {
    let mut message = hl7_2::parse(ORU).unwrap();
    assert!(message.raw_mut().segment("MSH").is_some());
    assert_eq!(message.segments().count(), 8);
    assert!(message.segment("PID").is_some());
    assert!(message.segment_at("OBX", 2).is_some());
    assert_eq!(message.repetitions("OBX").unwrap().len(), 2);
    assert_eq!(message.repetitions("OBX[2]-5.2").unwrap(), ["Rh positive"]);
    assert_eq!(message.type_of("OBX").unwrap(), None);
    assert_eq!(message.type_of("ZZZ-1").unwrap(), None);
    assert_eq!(message.type_of("OBX[9]-5").unwrap(), None);
    assert_eq!(message.type_of("OBX[2]-5").unwrap().as_deref(), Some("CE"));
    assert_eq!(
        message.repetitions("OBX[2]-5").unwrap(),
        ["D^Rh positive^LN"]
    );
    message.clear("PID-5.9").unwrap();
    message.clear("PID-5.1.9").unwrap();
    message.clear("PID-5.9.1").unwrap();
    assert_eq!(message.to_string(), message.to_er7());
    assert_eq!(
        message.to_er7_with(hl7_2::er7::RenderOptions {
            terminator: hl7_2::er7::Terminator::Lf,
            trailing_terminator: true,
        }),
        message.to_er7().replace('\r', "\n") + "\n"
    );
    assert!(message.remove_segment("MSH", 1).is_none());
    assert!(message.remove_segment("OBX", 9).is_none());
    assert_eq!(message.remove_segment("OBX", 2).unwrap().name, "OBX");
    assert!(message.into_raw().segment("MSH").is_some());
}

#[test]
fn redact_keeps_message_text_out_of_check_output_and_errors() {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let run = |arguments: &[&str], input: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_hl7-v2"))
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
    assert!(out.contains("warning segment-unknown ?[1]"), "{out}");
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
