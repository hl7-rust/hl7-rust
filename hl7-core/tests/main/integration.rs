//! Black-box tests through the public API and the command line.
//!
//! Unit tests next to each module cover that module's rules; these cover
//! what crosses module boundaries — the three modes over one message, the
//! version machinery over real dictionaries, round trips, and the CLI
//! contract.

use hl7_core::v2::{Builder, Dictionary, Options, Severity, Version};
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
    let message = hl7_core::v2::parse(ORU).unwrap();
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
fn dictionary_errors_identify_the_unexpected_member() {
    use hl7_core::v2::dictionary::Error;

    let base = Dictionary::from_json(
        r#"{"description":"test","segments":{"ZPD":["PRIVATE"]},"types":{"PRIVATE":["ST"]}}"#,
        "base",
    )
    .unwrap();
    for (text, expected) in [
        (r#"{"segements":{}}"#, "segements"),
        (
            r#"{"segments":{"ZPD":[{"type":"ST","repeat":true}]}}"#,
            "segments.ZPD[0].repeat",
        ),
        (
            r#"{"types":{"PRIVATE":{"2":{"typo":"ST"}}}}"#,
            "types.PRIVATE.2.typo",
        ),
        (
            r#"{"segments":{"ZPD":{"1":"ST","01":"NM"}}}"#,
            "segments.ZPD.01",
        ),
        (
            r#"{"structures":{"X":[{"segment":"MSH","group":"G"}]}}"#,
            "structures.X[0].group",
        ),
        (
            r#"{"structures":{"X":[{"segment":"PID","items":[]}]}}"#,
            "structures.X[0].items",
        ),
        (
            r#"{"structures":{"X":[{"group":"G","item":[]}]}}"#,
            "structures.X[0].item",
        ),
        (
            r#"{"structures":{"X":[{"group":"G","items":[{"segment":"ZPD","requried":true}]}]}}"#,
            "structures.X[0].items[0].requried",
        ),
    ] {
        for result in [
            Dictionary::from_json(text, "test"),
            Dictionary::from_json_over(text, "test", &base),
        ] {
            let error = result.unwrap_err();
            assert!(
                matches!(&error, Error::Field { path, .. } if path == expected),
                "{error}"
            );
        }
    }
    assert_eq!(base.field_type("ZPD", 1), Some("PRIVATE"));
}

#[test]
fn batch_splitting_keeps_headerless_fragments_for_diagnosis() {
    use hl7_core::v2::{Error, parse, split_messages};

    let ack = "MSH|^~\\&|A||||20260814||ACK|1|P|2.5\rMSA|AA|1";
    let batch = format!("  PID|1\nNTE|1\n{ack}\rBTS|1\rPID|2\rFTS|1");
    let parts = split_messages(&batch);
    assert_eq!(parts, ["PID|1\rNTE|1", ack, "PID|2"]);
    assert!(matches!(parse(&parts[0]), Err(Error::MissingMsh)));
    assert!(parse(&parts[1]).is_ok());
    assert!(matches!(parse(&parts[2]), Err(Error::MissingMsh)));
    assert_eq!(split_messages("BHS|^~\\&\rBTS|0"), Vec::<String>::new());
}

#[test]
fn schema_mode_teaches_the_parser_one_vendors_dialect() {
    let text = "MSH|^~\\&|ACME||||20260814080000||ADT^A01|1|P|2.5\r\
                EVN|A01|20260814075900\r\
                PID|1||9\r\
                PV1|1|I\r\
                ZAC|7|SMITH^JOHN|20260814";

    // Without a schema the vendor's segment is still readable, positionally.
    let message = hl7_core::v2::parse(text).unwrap();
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
    let message = hl7_core::v2::parse_with_options(text, &options).unwrap();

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
        raw: hl7_core::v2::Raw,
    }

    impl hl7_core::v2::FromHl7 for Result {
        fn from_hl7(
            message: &hl7_core::v2::Message,
        ) -> std::result::Result<Result, hl7_core::v2::Error> {
            Ok(Result {
                code: hl7_core::v2::FromHl7Value::from_hl7_value(message, "OBX-3.1")?,
                value: hl7_core::v2::FromHl7Value::from_hl7_value(message, "OBX-5")?,
                raw: hl7_core::v2::Raw::new(message.clone()),
            })
        }
    }

    let result: Result = hl7_core::v2::parse(ORU).unwrap().decode().unwrap();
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
    for &version in hl7_core::v2::version::ALL {
        let text = format!("MSH|^~\\&|A||||20260814||ACK^A01|1|P|{version}\rMSA|AA|1");
        let message = hl7_core::v2::parse(&text).unwrap();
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

    impl hl7_core::v2::FromHl7Text for Identifier {
        fn from_hl7_text(text: &str, _path: &str) -> Result<Self, hl7_core::v2::Error> {
            Ok(Self(text.to_owned()))
        }
    }

    impl hl7_core::v2::ToHl7Text for Identifier {
        fn to_hl7_text(&self) -> Option<String> {
            Some(self.0.clone())
        }
    }

    #[derive(Debug, PartialEq, hl7_core::v2::FromHl7, hl7_core::v2::ToHl7)]
    struct Identifiers {
        #[hl7("PID-2")]
        primary: Identifier,
        #[hl7("PID-3")]
        others: Vec<Identifier>,
        #[hl7("PID-4")]
        alternate: Option<Identifier>,
    }

    let header = "MSH|^~\\&|A||||20260814||ADT^A01|1|P|2.5";
    let source = hl7_core::v2::parse(&format!("{header}\rPID|1|A|B~C\\R\\D")).unwrap();
    let mut identifiers = source.decode::<Identifiers>().unwrap();
    assert_eq!(identifiers.primary.0, "A");
    assert_eq!(
        identifiers.others,
        [Identifier("B".into()), Identifier("C~D".into())]
    );
    assert_eq!(identifiers.alternate, None);

    identifiers.alternate = Some(Identifier("E".into()));
    let output = Builder::from_message(hl7_core::v2::parse(&format!("{header}\rPID|1")).unwrap())
        .encode(&identifiers)
        .build()
        .unwrap();
    assert_eq!(output.to_er7(), format!("{header}\rPID|1|A|B~C\\R\\D|E"));
    assert_eq!(output.decode::<Identifiers>().unwrap(), identifiers);
}

#[test]
fn writing_a_shorter_vector_replaces_existing_repetitions() {
    use hl7_core::v2::ToHl7Value;

    let header = "MSH|^~\\&|A||||20260814||ADT^A01|1|P|2.5";
    let mut message = hl7_core::v2::parse(&format!("{header}\rPID|1||A~B~C|keep")).unwrap();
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
fn a_component_vector_never_moves_a_value_to_another_repetition() {
    use hl7_core::v2::{Error, FromHl7Value, ToHl7Value};

    let header = "MSH|^~\\&|A||||20260814||ADT^A01|1|P|2.5";
    for (field, positions) in [
        (
            "111^^^A^MR~^^^B^SS~333^^^C^DL",
            vec![Some("111"), None, Some("333")],
        ),
        ("~222^^^B^SS", vec![None, Some("222")]),
        ("111~\"\"^x~333", vec![Some("111"), None, Some("333")]),
    ] {
        let text = format!("{header}\rPID|1||{field}");
        let mut message = hl7_core::v2::parse(&text).unwrap();
        // Reading without positions still works, but cannot be written back.
        let bare = Vec::<String>::from_hl7_value(&message, "PID-3.1").unwrap();
        let expected: Vec<&str> = positions.iter().copied().flatten().collect();
        assert_eq!(bare, expected);
        assert!(matches!(
            bare.to_hl7_value(&mut message, "PID-3.1"),
            Err(Error::UnwritablePath(reason)) if !reason.contains("333")
        ));
        assert_eq!(message.to_er7(), text);
        // With positions, every value goes back where it was.
        let placed = Vec::<Option<String>>::from_hl7_value(&message, "PID-3.1").unwrap();
        assert_eq!(
            placed.iter().map(Option::as_deref).collect::<Vec<_>>(),
            positions
        );
        placed.to_hl7_value(&mut message, "PID-3.1").unwrap();
        let after = Vec::<Option<String>>::from_hl7_value(&message, "PID-3.1").unwrap();
        assert_eq!(after, placed);
    }

    let text = format!("{header}\rPID|1||111^^^A^MR~^^^B^SS~333^^^C^DL");
    let mut message = hl7_core::v2::parse(&text).unwrap();
    vec![Some(1_u32), None, Some(3)]
        .to_hl7_value(&mut message, "PID-3.1")
        .unwrap();
    assert_eq!(
        message.to_er7(),
        format!("{header}\rPID|1||1^^^A^MR~^^^B^SS~3^^^C^DL")
    );
    // A repetition too short to have the component keeps its place too.
    let short = format!("{header}\rPID|1||111^x~222~333^y");
    let mut short_message = hl7_core::v2::parse(&short).unwrap();
    let placed = Vec::<Option<String>>::from_hl7_value(&short_message, "PID-3.2").unwrap();
    assert_eq!(placed, [Some("x".to_owned()), None, Some("y".to_owned())]);
    placed.to_hl7_value(&mut short_message, "PID-3.2").unwrap();
    assert_eq!(short_message.to_er7(), short);
    // Adding or removing entries must not re-pair the values that stay.
    let write = |field: &str, path: &str, list: &[&str]| {
        let before = format!("{header}\rPID|1||{field}");
        let mut message = hl7_core::v2::parse(&before).unwrap();
        let list: Vec<String> = list.iter().map(|text| (*text).to_owned()).collect();
        match list.to_hl7_value(&mut message, path) {
            Ok(()) => message.to_er7().rsplit('|').next().map(str::to_owned),
            Err(error) => {
                assert!(matches!(error, Error::UnwritablePath(_)), "{error}");
                assert_eq!(message.to_er7(), before);
                None
            }
        }
    };
    for (field, path, list) in [
        // The first was removed.
        ("111^^^A~222^^^B", "PID-3.1", &["222"][..]),
        ("111~222^^^B", "PID-3.1", &["222"]),
        ("111^^^A~222", "PID-3.1", &["222"]),
        ("111^^^A~^^^B~333^^^C", "PID-3.1", &["333"]),
        ("1&A~2&B", "PID-3.1.1", &["2"]),
        // One was put in front.
        ("111^^^A~222^^^B", "PID-3.1", &["0", "111", "222"]),
        // One was added, and would land on another authority.
        ("111^^^A~^^^B", "PID-3.1", &["111", "NEW"]),
        ("1&A~&B", "PID-3.1.1", &["1", "NEW"]),
    ] {
        assert_eq!(write(field, path, list), None, "{field} {list:?}");
    }
    for (field, path, list, after) in [
        ("111^^^A~222^^^B", "PID-3.1", &["111"][..], "111^^^A~^^^B"),
        ("111^^^A~222^^^B", "PID-3.1", &["9", "222"], "9^^^A~222^^^B"),
        (
            "111^^^A~222^^^B",
            "PID-3.1",
            &["222", "222"],
            "222^^^A~222^^^B",
        ),
        (
            "111^^^A~222^^^B",
            "PID-3.1",
            &["111", "222", "3"],
            "111^^^A~222^^^B~3",
        ),
        // With no value there before, the list is all there is to go by.
        ("^^^A~^^^B", "PID-3.1", &["1", "2"], "1^^^A~2^^^B"),
        // With nothing beside the values, moving one changes nothing else.
        ("111~222", "PID-3.1", &["222"], "222~"),
        ("111~", "PID-3.1", &["111", "2"], "111~2"),
    ] {
        assert_eq!(
            write(field, path, list).as_deref(),
            Some(after),
            "{field} {list:?}"
        );
    }
    // An empty string, and a list that stops at the gap, move nothing.
    for list in [vec!["7", "", "9"], vec!["7"], vec![]] {
        let mut message = hl7_core::v2::parse(&text).unwrap();
        let list: Vec<String> = list.into_iter().map(str::to_owned).collect();
        list.to_hl7_value(&mut message, "PID-3.1").unwrap();
        assert_eq!(message.get("PID-3[2].1").unwrap().as_deref(), Some(""));
    }
    // A whole-field path has no siblings to be paired with.
    let mut message = hl7_core::v2::parse(&format!("{header}\rPID|1||A~~C")).unwrap();
    let list = Vec::<String>::from_hl7_value(&message, "PID-3").unwrap();
    list.to_hl7_value(&mut message, "PID-3").unwrap();
    assert_eq!(message.repetitions("PID-3").unwrap(), ["A", "C"]);
}

#[test]
fn a_vector_gathered_from_several_segments_is_not_written_into_the_first() {
    use hl7_core::v2::{Error, FromHl7Value, ToHl7Value};

    let text = "MSH|^~\\&|A||||20260814||ORU^R01|1|P|2.5\rOBX|1|NM|A^a||7\rOBX|2|NM|B^b||8~9";
    let mut message = hl7_core::v2::parse(text).unwrap();
    let all = Vec::<Option<String>>::from_hl7_value(&message, "OBX-5").unwrap();
    assert_eq!(all, ["7", "8", "9"].map(|text| Some(text.to_owned())));
    let bare = Vec::<String>::from_hl7_value(&message, "OBX-5").unwrap();
    for refused in [
        all.to_hl7_value(&mut message, "OBX-5"),
        bare.to_hl7_value(&mut message, "OBX-5"),
    ] {
        assert!(matches!(refused, Err(Error::UnwritablePath(reason)) if reason.contains("OBX[1]")));
    }
    assert_eq!(message.to_er7(), text);
    vec![Some(1_u32), Some(2)]
        .to_hl7_value(&mut message, "OBX[2]-5")
        .unwrap();
    assert!(
        message
            .to_er7()
            .ends_with("OBX|1|NM|A^a||7\rOBX|2|NM|B^b||1~2")
    );
    // One occurrence is read without the others.
    let second = Vec::<Option<String>>::from_hl7_value(&message, "OBX[2]-5").unwrap();
    assert_eq!(second, [Some("1".to_owned()), Some("2".to_owned())]);
    // A path that already names the repetition reads that one.
    let one = Vec::<Option<String>>::from_hl7_value(&message, "OBX[2]-5[2]").unwrap();
    assert_eq!(one, [Some("2".to_owned())]);
    let part = Vec::<Option<String>>::from_hl7_value(&message, "OBX-3.1.1").unwrap();
    assert_eq!(part, [Some("A".to_owned()), Some("B".to_owned())]);
}

#[test]
fn writing_a_component_vector_preserves_sibling_values() {
    use hl7_core::v2::ToHl7Value;

    let header = "MSH|^~\\&|A||||20260814||ADT^A01|1|P|2.5";
    let mut message = hl7_core::v2::parse(&format!(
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
                hl7_core::v2::parse_with_options(&wire, &options).unwrap_err(),
                hl7_core::v2::Error::BadVersion(declared.to_owned())
            );
        }
    }
}

#[test]
fn message_timestamp_follows_the_declared_release() {
    for &version in hl7_core::v2::version::ALL {
        let wire =
            |timestamp: &str| format!("MSH|^~\\&|||||{timestamp}||ACK|1|P|{version}\rMSA|AA|1");
        let composite = version < Version::V2_6;
        let valid = wire("20240229153000+0100");
        let message = hl7_core::v2::parse_with_options(&valid, &Options::new().strict()).unwrap();
        assert_eq!(message.to_er7(), valid, "v{version}");
        assert_eq!(
            message.type_of("MSH-7").unwrap().as_deref(),
            Some(if composite { "TS" } else { "DTM" }),
            "v{version}"
        );

        let legacy = wire("20240229^D");
        assert_eq!(
            hl7_core::v2::parse_with_options(&legacy, &Options::new().strict()).is_ok(),
            composite,
            "v{version} timestamp with a precision component"
        );
        let invalid = hl7_core::v2::parse(&wire("20260230")).unwrap();
        let path = if composite {
            "MSH[1]-7[1].1"
        } else {
            "MSH[1]-7[1]"
        };
        assert!(
            matches!(invalid.validate().as_slice(), [finding]
                if finding.kind == hl7_core::v2::validate::Kind::ValueFormat && finding.path == path),
            "v{version} invalid calendar date"
        );
    }
}

#[test]
fn a_release_difference_changes_how_a_field_reads() {
    // MSH-12 is a plain ID before v2.3.1 and the VID composite after, so
    // the same header reads differently under each.
    let text = "MSH|^~\\&|A||||20260814||ACK^A01|1|P|2.5\rMSA|AA|1";
    let modern = hl7_core::v2::parse(text).unwrap();
    assert_eq!(modern.type_of("MSH-12").unwrap().as_deref(), Some("VID"));

    let options = Options::new().with_version(Version::V2_3);
    let old = hl7_core::v2::parse_with_options(text, &options).unwrap();
    assert_eq!(old.type_of("MSH-12").unwrap().as_deref(), Some("ID"));
    // And v2.3 has no SFT segment at all, where v2.5 does.
    assert!(modern.dictionary().segment_fields("SFT").is_some());
    assert!(old.dictionary().segment_fields("SFT").is_none());
}

#[test]
fn the_segments_added_to_v2_5_are_typed_and_follow_the_release() {
    const ADDED: [&str; 13] = [
        "ACC", "CTD", "DB1", "DRG", "FT1", "GT1", "IN2", "IN3", "PDA", "TQ1", "TQ2", "UB1", "UB2",
    ];
    let header = "MSH|^~\\&|A||||20260814||ACK^A01|1|P|";
    let message = hl7_core::v2::parse(&format!("{header}2.5\rACC|20260101|C^Fall")).unwrap();
    assert_eq!(message.type_of("ACC-2").unwrap().as_deref(), Some("CE"));
    let dictionary = message.dictionary();
    for name in ADDED {
        let fields = dictionary.segment_fields(name).unwrap();
        for number in 1..=fields.len() {
            let data_type = dictionary.field_type(name, number).unwrap();
            // Every composite a new segment names has its components.
            let primitive = ["DT", "DTM", "ID", "IS", "NM", "SI", "ST", "TM", "TX"];
            assert!(
                primitive.contains(&data_type) || dictionary.is_composite(data_type),
                "{name}-{number}: {data_type}"
            );
        }
    }
    // Releases older than a segment do not define it.
    for (version, absent) in [
        (Version::V2_4, &["TQ1", "TQ2"][..]),
        (Version::V2_3_1, &["TQ1", "TQ2", "PDA"][..]),
        (Version::V2_3, &["TQ1", "TQ2", "PDA"][..]),
        (
            Version::V2_2,
            &["TQ1", "TQ2", "PDA", "CTD", "DB1", "DRG"][..],
        ),
        (
            Version::V2_1,
            &[
                "TQ1", "TQ2", "PDA", "CTD", "DB1", "DRG", "IN2", "IN3", "UB2",
            ][..],
        ),
    ] {
        let options = Options::new().with_version(version);
        let old = hl7_core::v2::parse_with_options(&format!("{header}2.5"), &options).unwrap();
        for name in ADDED {
            assert_eq!(
                old.dictionary().segment_fields(name).is_none(),
                absent.contains(&name),
                "{version:?} {name}"
            );
        }
    }
}

#[test]
fn reading_modifying_and_writing_round_trips() {
    let message = hl7_core::v2::parse(ORU).unwrap();
    assert_eq!(message.to_er7(), ORU, "an untouched message is unchanged");

    let mut message = message;
    message.set("PID-5.2", "EVELYN").unwrap();
    message.append_segment("NTE").unwrap();
    message.set("NTE[2]-3", "Amended.").unwrap();
    let written = message.to_er7();

    let reread = hl7_core::v2::parse(&written).unwrap();
    assert_eq!(reread.get("PID-5.2").unwrap().as_deref(), Some("EVELYN"));
    assert_eq!(reread.get_all("NTE-3").unwrap().len(), 2);
    assert_eq!(reread.to_er7(), written, "and the change round-trips too");
}

#[test]
fn whole_field_edits_replace_all_repetitions() {
    let header = "MSH|^~\\&|A||||20260814||ADT^A01|1|P|2.5";
    let original = hl7_core::v2::parse(&format!("{header}\rPID|1||old~stale|keep")).unwrap();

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
    let mut message = hl7_core::v2::parse(&format!("{header}\rPID#1##old%stale")).unwrap();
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
    assert_eq!(message.raw(), hl7_core::v2::parse(&wire).unwrap().raw());
}

#[test]
fn new_headers_declare_the_active_delimiters() {
    let first = "MSH#*%!&?#SENDER####20260814##ORU*R01#first#P#2.7";
    let mut message = hl7_core::v2::parse(first).unwrap();
    message.append_segment("BHS").unwrap();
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
    let messages = hl7_core::v2::split_messages(&wire);
    assert_eq!(messages.len(), 2);
    let second = hl7_core::v2::parse(&messages[1]).unwrap();
    assert_eq!(second.separators(), message.separators());
    assert_eq!(second.get("MSH-3").unwrap().as_deref(), Some("NEXT#APP"));
}

#[test]
fn a_quote_delimiter_leaves_no_null_marker() {
    for encoding in ["^~\"&", "^~\\&\""] {
        let input = format!("MSH|{encoding}|A||||20260814||ACK|1|P|2.7\rZTX|\"\"|A^\"\"|A&\"\"");
        let mut message = hl7_core::v2::parse(&input).unwrap();
        let tree = message.tree();
        for path in ["ZTX[1]-1[1]", "ZTX[1]-2[1].2", "ZTX[1]-3[1].1.2"] {
            let node = tree.descendants().find(|n| n.path() == path).unwrap();
            assert_eq!(node.text(), "\"\"");
            assert!(!node.is_null(), "{path}");
            assert_eq!(message.get(path).unwrap().as_deref(), Some("\"\""));
        }
        assert!(matches!(
            message.set_null("ZTX-4"),
            Err(hl7_core::v2::Error::UnwritablePath(_))
        ));
        assert_eq!(message.to_er7(), input);
    }
}

#[test]
fn two_quotation_marks_round_trip_as_text() {
    let quotes = "\"\"";
    let mut message = hl7_core::v2::parse("MSH#*%!&#A####20260814##ADT*A01#1#P#2.5\rZTX").unwrap();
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
    let reread = hl7_core::v2::parse(&wire).unwrap();
    for path in ["ZTX-1", "ZTX-4.1.2", "MSH-9.1", "MSH-9.2"] {
        assert_eq!(reread.get(path).unwrap().as_deref(), Some(quotes), "{path}");
    }
    assert!(wire.ends_with(r##"ZTX#!X2222!#""#""#&!X2222!#a""b"##));
}

#[test]
fn escaped_text_survives_the_whole_trip() {
    let mut message = hl7_core::v2::parse(ORU).unwrap();
    // Every delimiter at once, in one value.
    let awkward = "a|b^c~d\\e&f";
    message.set("NTE-3", awkward).unwrap();
    let written = message.to_er7();
    assert!(
        !written.contains("a|b"),
        "delimiters must be escaped on the wire"
    );
    let reread = hl7_core::v2::parse(&written).unwrap();
    assert_eq!(reread.get("NTE-3").unwrap().as_deref(), Some(awkward));
}

#[test]
fn building_a_reply_to_a_message() {
    let message = hl7_core::v2::parse(ORU).unwrap();
    let ack = hl7_core::v2::builder::acknowledge(&message, "AA", "ACK00001", "20260814080100")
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
        let received = hl7_core::v2::parse(&wire).unwrap();
        let ack = hl7_core::v2::builder::acknowledge(&received, "AA", "ACK1", "20260815")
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
    let received = hl7_core::v2::parse_with_options(ORU, &options).unwrap();
    let ack = hl7_core::v2::builder::acknowledge(&received, "AA", "ACK1", "20260814")
        .unwrap()
        .build()
        .unwrap();

    assert_eq!(ack.get("MSH-9.3").unwrap().as_deref(), Some("LOCAL_ACK"));
    let findings = ack.validate();
    assert!(matches!(findings.as_slice(), [finding]
        if finding.kind == hl7_core::v2::validate::Kind::SegmentMissing && finding.path == "ZRC"));

    let complete = Builder::from_message(ack)
        .segment("ZRC")
        .set("ZRC-1", "1")
        .build_valid()
        .unwrap();
    let reread = hl7_core::v2::parse_with_options(&complete.to_er7(), &options.strict()).unwrap();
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
    // `ZID` missing from inside the group is named; a segment out of order is
    // a mismatch.
    let missing = hl7_core::v2::validate::Kind::SegmentMissing;
    let mismatch = hl7_core::v2::validate::Kind::StructureMismatch;
    for (structure, segments, expected) in [
        ("REQUIRED", "MSA|AA|1\rZID|1", None),
        (
            "REQUIRED",
            "MSA|AA|1\rZEX|1\rZID|1",
            Some((mismatch, Severity::Warning)),
        ),
        (
            "REQUIRED",
            "MSA|AA|1\rZEX|1",
            Some((missing, Severity::Error)),
        ),
        (
            "OPTIONAL",
            "ZID|1\rMSA|AA|1",
            Some((mismatch, Severity::Error)),
        ),
        (
            "OPTIONAL",
            "MSA|AA|1\rZID|1\rZEX|1\rZID|2",
            Some((mismatch, Severity::Error)),
        ),
    ] {
        let text = format!("MSH|^~\\&|A||||20260101||ACK^A01^{structure}|1|P|2.5\r{segments}");
        let message = hl7_core::v2::parse_with_options(&text, &options).unwrap();
        let diagnostics = message.validate();
        assert_eq!(
            diagnostics
                .iter()
                .map(|d| (d.kind, d.severity))
                .collect::<Vec<_>>(),
            expected.as_slice(),
            "{segments:?}"
        );
        assert_eq!(
            hl7_core::v2::parse_with_options(&text, &options.clone().strict()).is_ok(),
            expected.map(|(_, severity)| severity) != Some(Severity::Error)
        );
    }
}

#[test]
fn strict_mode_is_the_difference_between_reporting_and_refusing() {
    // MSA-4 is an NM; "many" is not a number.
    let text = "MSH|^~\\&|A||||20260814||ACK^A01|1|P|2.5\rMSA|AA|1||many";

    let lenient = hl7_core::v2::parse(text).unwrap();
    let diagnostics = lenient.validate();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].severity, Severity::Error);
    // ... and the value is still readable, because reporting is not refusing.
    assert_eq!(lenient.get("MSA-4").unwrap().as_deref(), Some("many"));

    let strict = hl7_core::v2::parse_with_options(text, &Options::new().strict());
    assert!(matches!(strict, Err(hl7_core::v2::Error::Invalid(_))));
}

#[test]
fn a_batch_file_becomes_one_message_each() {
    let batch = std::fs::read_to_string("samples/batch.hl7").unwrap();
    let messages = hl7_core::v2::split_messages(&batch);
    assert_eq!(messages.len(), 2);
    let control_ids: Vec<String> = messages
        .iter()
        .map(|text| {
            hl7_core::v2::parse(text)
                .unwrap()
                .get("MSH-10")
                .unwrap()
                .unwrap()
        })
        .collect();
    assert_eq!(control_ids, ["MSG00001", "MSG00002"]);
}

#[test]
fn the_samples_parse_and_report_what_they_should() {
    for name in ["orm_o01", "oru_r01", "adt_a01"] {
        let text = std::fs::read_to_string(format!("samples/{name}.hl7")).unwrap();
        let message = hl7_core::v2::parse(&text).unwrap();
        assert_eq!(message.to_er7(), hl7_core::v2::split_messages(&text)[0]);
        // The ADT sample carries a Z-segment on purpose: a local extension
        // must not make an otherwise conformant message fail.
        let diagnostics = message.validate();
        let errors: Vec<&hl7_core::v2::Diagnostic> = diagnostics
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
    let reread = hl7_core::v2::parse(&text).unwrap();
    assert_eq!(reread.structure_id(), "ORU_R01");
    assert_eq!(reread.tree().find("XPN.1").unwrap().text(), "EVERYWOMAN");
    assert_eq!(reread.to_er7(), text);
}

#[test]
fn builder_setters_fill_the_appended_segment() {
    let header = "MSH|^~\\&|A||||20260814||ORU^R01|1|P|2.5";
    let original = hl7_core::v2::parse(&format!("{header}\rOBX|1||A\rOBX|2||B")).unwrap();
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
    impl hl7_core::v2::ToHl7 for AppendNote {
        fn to_hl7(&self, message: &mut hl7_core::v2::Message) -> Result<(), hl7_core::v2::Error> {
            message.append_segment("NTE").unwrap();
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

#[test]
fn less_common_message_accessors_and_edges_are_covered() {
    let mut message = hl7_core::v2::parse(ORU).unwrap();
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
        message.to_er7_with(hl7_core::v2::er7::RenderOptions {
            terminator: hl7_core::v2::er7::Terminator::Lf,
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
fn encoded_writes_cannot_create_a_sibling_on_reparse() {
    // Standard separators, then a custom set: field, component, repetition,
    // escape, subcomponent.
    for (header, component, repetition, subcomponent) in [
        ("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5", '^', '~', '&'),
        ("MSH|*%!$|A||||1||ADT*A01|1|P|2.5", '*', '%', '$'),
    ] {
        let original = hl7_core::v2::parse(&format!("{header}\rPID|1||a")).unwrap();
        for (path, refused, allowed) in [
            ("PID-3", vec![], vec![repetition, component, subcomponent]),
            ("PID-3[1]", vec![repetition], vec![component, subcomponent]),
            ("PID-3.1", vec![repetition, component], vec![subcomponent]),
            (
                "PID-3.1.1",
                vec![repetition, component, subcomponent],
                vec![],
            ),
        ] {
            for separator in refused {
                let mut message = original.clone();
                let result = message.set_er7(path, &format!("x{separator}y"));
                assert!(result.is_err(), "{path} accepted {separator}");
                assert_eq!(message.to_er7(), original.to_er7(), "{path}");
            }
            for separator in allowed {
                let mut message = original.clone();
                message.set_er7(path, &format!("x{separator}y")).unwrap();
                let again = hl7_core::v2::parse(&message.to_er7()).unwrap();
                assert_eq!(again.get(path).unwrap(), message.get(path).unwrap());
            }
        }
    }
}

#[test]
fn a_refused_write_leaves_every_byte_alone() {
    let original = hl7_core::v2::parse("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rMSA|AA|1").unwrap();
    for path in [
        "MSA-10001",
        "MSA-9[10001]",
        "MSA-9.10001",
        "MSA-9.1.10001",
        "MSA-9[2].10001",
    ] {
        let mut message = original.clone();
        assert!(message.set(path, "x").is_err(), "{path}");
        assert_eq!(message.to_er7(), original.to_er7(), "{path}");
    }
}

#[test]
fn a_vector_cannot_rewrite_the_header_delimiters() {
    use hl7_core::v2::ToHl7Value;
    let original = hl7_core::v2::parse("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5").unwrap();
    for path in ["MSH-1", "MSH-2"] {
        for values in [Vec::<String>::new(), vec!["x".to_string()]] {
            let mut message = original.clone();
            assert!(values.to_hl7_value(&mut message, path).is_err(), "{path}");
            assert_eq!(message.to_er7(), original.to_er7(), "{path}");
        }
    }
}

#[test]
fn a_non_finite_number_is_refused_before_anything_is_written() {
    use hl7_core::v2::ToHl7Value;
    let mut message =
        hl7_core::v2::parse("MSH|^~\\&|A|B|C|D|202601010000||ADT^A01|1|P|2.5\rPID|1||7~8").unwrap();
    let before = message.to_er7();
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(value.to_hl7_value(&mut message, "PID-3").is_err());
        assert!(Some(value).to_hl7_value(&mut message, "PID-3").is_err());
        assert!(
            vec![1.5, value]
                .to_hl7_value(&mut message, "PID-3")
                .is_err()
        );
        assert!(vec![&value].to_hl7_value(&mut message, "PID-3").is_err());
    }
    assert!(f32::NAN.to_hl7_value(&mut message, "PID-3").is_err());
    assert_eq!(message.to_er7(), before);
    vec![1.5, 2.5].to_hl7_value(&mut message, "PID-3").unwrap();
    assert!(message.to_er7().contains("1.5~2.5"));
}

#[test]
fn a_required_group_cannot_be_left_empty_by_backtracking() {
    let dictionary = hl7_core::v2::Dictionary::from_json(
        r#"{"inherits": "2.5", "structures": {"ZZZ_Z01": [
            {"group": "G", "required": true, "items": [
                {"segment": "NTE"},
                {"segment": "NTE", "required": true}
            ]},
            {"segment": "NTE"}
        ]}}"#,
        "test",
    )
    .unwrap();
    let items = dictionary.structure("ZZZ_Z01").unwrap();
    assert!(hl7_core::v2::structure::group(items, &[]).is_none());
    let one = hl7_core::v2::structure::group(items, &["NTE"]).unwrap();
    assert!(
        matches!(one.as_slice(), [hl7_core::v2::structure::Layout::Group { items, .. }] if items.len() == 1),
        "{one:?}"
    );
}

#[test]
fn the_lab_sample_keeps_one_panels_results_and_note_under_its_order() {
    let message = hl7_core::v2::parse(include_str!("../../samples/oru_r01.hl7")).unwrap();
    assert!(message.validate().is_empty(), "{:?}", message.validate());
    let names: Vec<&str> = message
        .segments()
        .map(|segment| segment.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["MSH", "PID", "PV1", "ORC", "OBR", "NTE", "OBX", "OBX"]
    );
    for (path, expected) in [
        ("OBR-4", "24331-1^Lipid Panel^LN"),
        ("OBX[1]-3", "2093-3^Cholesterol^LN"),
        ("OBX[2]-3", "2085-9^HDL Cholesterol^LN"),
    ] {
        assert_eq!(
            message.get(path).unwrap().as_deref(),
            Some(expected),
            "{path}"
        );
    }
}

/// What a grammar accepts, computed the slow and obvious way: the positions at
/// which `items` can end when they start at `from`.
fn ends(
    items: &[hl7_core::v2::dictionary::Item],
    segments: &[&str],
    from: usize,
) -> std::collections::BTreeSet<usize> {
    use hl7_core::v2::dictionary::Item;
    let mut positions = std::collections::BTreeSet::from([from]);
    for item in items {
        let (required, repeats) = match item {
            Item::Segment {
                required, repeats, ..
            }
            | Item::Group {
                required, repeats, ..
            } => (*required, *repeats),
        };
        // One occurrence; a group occurrence must hold at least one segment.
        let once = |start: usize| match item {
            Item::Segment { name, .. } => (segments.get(start) == Some(&name.as_str()))
                .then_some(start + 1)
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>(),
            Item::Group { items, .. } => ends(items, segments, start)
                .into_iter()
                .filter(|&end| end > start)
                .collect(),
        };
        let mut next = std::collections::BTreeSet::new();
        for &start in &positions {
            let mut reached = once(start);
            if repeats {
                let mut frontier: Vec<usize> = reached.iter().copied().collect();
                while let Some(again) = frontier.pop() {
                    for end in once(again) {
                        if reached.insert(end) {
                            frontier.push(end);
                        }
                    }
                }
            }
            next.extend(reached);
            if !required {
                next.insert(start);
            }
        }
        positions = next;
    }
    positions
}

/// Every segment index in order, and no empty group.
fn indices(layout: &[hl7_core::v2::structure::Layout], found: &mut Vec<usize>) {
    for entry in layout {
        match entry {
            hl7_core::v2::structure::Layout::Segment(index) => found.push(*index),
            hl7_core::v2::structure::Layout::Group { items, .. } => {
                let before = found.len();
                indices(items, found);
                assert!(found.len() > before, "an empty group");
            }
        }
    }
}

fn items_over(
    names: &[&str],
    children: &[Vec<hl7_core::v2::dictionary::Item>],
) -> Vec<hl7_core::v2::dictionary::Item> {
    use hl7_core::v2::dictionary::Item;
    let mut items = Vec::new();
    for (required, repeats) in [(false, false), (false, true), (true, false), (true, true)] {
        for name in names {
            items.push(Item::Segment {
                name: (*name).to_string(),
                required,
                repeats,
            });
        }
        for body in children {
            items.push(Item::Group {
                name: "G".to_string(),
                required,
                repeats,
                items: body.clone(),
            });
        }
    }
    items
}

fn lists(items: &[hl7_core::v2::dictionary::Item]) -> Vec<Vec<hl7_core::v2::dictionary::Item>> {
    let mut lists: Vec<Vec<_>> = items.iter().map(|item| vec![item.clone()]).collect();
    for first in items {
        for second in items {
            lists.push(vec![first.clone(), second.clone()]);
        }
    }
    lists
}

/// Each of `inner` alone, and each behind one of `leaves`.
fn leaf_then(
    leaves: &[hl7_core::v2::dictionary::Item],
    inner: &[hl7_core::v2::dictionary::Item],
) -> Vec<Vec<hl7_core::v2::dictionary::Item>> {
    let mut lists = Vec::new();
    for item in inner {
        lists.push(vec![item.clone()]);
        for leaf in leaves {
            lists.push(vec![leaf.clone(), item.clone()]);
        }
    }
    lists
}

fn agrees(grammar: &[hl7_core::v2::dictionary::Item], sequences: &[Vec<&str>]) {
    for segments in sequences {
        let expected = ends(grammar, segments, 0).contains(&segments.len());
        let layout = hl7_core::v2::structure::group(grammar, segments);
        assert_eq!(layout.is_some(), expected, "{grammar:?} {segments:?}");
        if let Some(layout) = layout {
            let mut found = Vec::new();
            indices(&layout, &mut found);
            assert_eq!(found, (0..segments.len()).collect::<Vec<_>>());
        }
    }
}

#[test]
fn the_structure_matcher_agrees_with_a_simple_one_on_every_small_grammar() {
    let sequences = [
        vec![],
        vec!["A"],
        vec!["B"],
        vec!["A", "A"],
        vec!["A", "B"],
        vec!["B", "A"],
        vec!["A", "A", "A"],
        vec!["A", "B", "A"],
    ];
    // Two names, groups one deep.
    let flat = items_over(&["A", "B"], &[]);
    for second in items_over(&["A", "B"], &lists(&flat)) {
        agrees(std::slice::from_ref(&second), &sequences);
        for first in &flat {
            agrees(&[first.clone(), second.clone()], &sequences);
        }
    }
    // One name, groups two deep, behind an item that competes for it.
    let leaves = items_over(&["A"], &[]);
    let middle = items_over(&["A"], &lists(&leaves));
    for deep in items_over(&[], &leaf_then(&leaves, &middle)) {
        for first in &leaves {
            agrees(&[first.clone(), deep.clone()], &sequences);
        }
    }
}

#[test]
fn a_new_segment_must_have_a_name_that_survives_the_wire() {
    let wire = "MSH|^~\\&|A||||1||ADT^A01|9|P|2.5\rPID|1";
    let mut message = hl7_core::v2::parse(wire).unwrap();
    for name in [
        "",
        "PI",
        "PIDX",
        "pid",
        "1AB",
        "P|D",
        "P^D",
        "PI\r",
        "NTE|x\rMSH",
        "ÄBC",
    ] {
        for refused in [
            message.append_segment(name).map(|_| ()),
            message.insert_segment(1, name).map(|_| ()),
        ] {
            assert!(
                matches!(refused, Err(hl7_core::v2::Error::UnwritablePath(_))),
                "{name:?}"
            );
        }
        assert_eq!(message.to_er7(), wire, "{name:?}");
        let built = hl7_core::v2::Builder::from_message(message.clone())
            .segment(name)
            .build();
        assert!(built.is_err(), "{name:?}");
    }
    for name in ["NTE", "ZPD", "PV1", "MSH", "BHS", "FHS", "Z99"] {
        assert!(message.append_segment(name).is_ok(), "{name}");
    }
}

#[test]
fn mrg_6_and_mrg_7_use_their_v25_types() {
    let message = hl7_core::v2::parse(
        "MSH|^~\\&|A|B|C|D|20261207||ADT^A40|1|P|2.5\rMRG||||||VISIT01|FAMILY^GIVEN",
    )
    .unwrap();
    assert_eq!(message.type_of("MRG-6").unwrap().as_deref(), Some("CX"));
    assert_eq!(message.type_of("MRG-7").unwrap().as_deref(), Some("XPN"));
    let tree = message.tree();
    let mrg6 = tree.find("MRG.6").unwrap();
    assert_eq!(mrg6.child("CX.1").unwrap().text(), "VISIT01");
    assert!(mrg6.child("XPN.1").is_none());
    let mrg7 = tree.find("MRG.7").unwrap();
    assert_eq!(
        mrg7.child("XPN.1")
            .unwrap()
            .child("FN.1")
            .map(|n| n.text())
            .unwrap_or_else(|| mrg7.child("XPN.1").unwrap().text()),
        "FAMILY"
    );
    assert_eq!(mrg7.child("XPN.2").unwrap().text(), "GIVEN");
    assert!(mrg7.child("CX.2").is_none());
}

#[test]
fn a_rejected_vector_write_leaves_every_byte_alone() {
    use hl7_core::v2::ToHl7Value;
    let wire = "MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rZXX|original";
    let original = hl7_core::v2::parse(wire).unwrap();

    let mut message = original.clone();
    let too_many = vec!["replacement".to_string(); 10_001];
    assert!(matches!(
        too_many.to_hl7_value(&mut message, "ZXX-1"),
        Err(hl7_core::v2::Error::UnwritablePath(_))
    ));
    assert_eq!(message.to_er7(), wire);

    let at_limit = vec!["ok".to_string(); 10_000];
    at_limit.to_hl7_value(&mut message, "ZXX-1").unwrap();
    assert_eq!(message.repetitions("ZXX-1").unwrap().len(), 10_000);

    for path in ["ZXX-10001", "ZXX-1.10001", "ZXX-1.1.10001"] {
        let mut message = original.clone();
        assert!(
            matches!(
                Vec::<String>::new().to_hl7_value(&mut message, path),
                Err(hl7_core::v2::Error::UnwritablePath(_))
            ),
            "{path}"
        );
        assert_eq!(message.to_er7(), wire, "{path}");
    }

    let reps = (1..=10_001)
        .map(|i| format!("a^{i}"))
        .collect::<Vec<_>>()
        .join("~");
    let wide_wire = format!("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rZXX|{reps}");
    let mut wide = hl7_core::v2::parse(&wide_wire).unwrap();
    assert!(matches!(
        vec!["x".to_string()].to_hl7_value(&mut wide, "ZXX-1.1"),
        Err(hl7_core::v2::Error::UnwritablePath(_))
    ));
    assert_eq!(wide.to_er7(), wide_wire);

    vec!["x".to_string()]
        .to_hl7_value(&mut wide, "ZXX-1")
        .unwrap();
    assert_eq!(wide.repetitions("ZXX-1").unwrap(), ["x"]);

    Vec::<String>::new()
        .to_hl7_value(&mut wide, "ZXX-1")
        .unwrap();
    Vec::<String>::new()
        .to_hl7_value(&mut wide, "ZXX-1.1")
        .unwrap();
}
