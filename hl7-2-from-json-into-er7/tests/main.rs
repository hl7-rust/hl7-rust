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
use hl7_2_from_json_into_er7::{
    Hl7Error, convert, convert_with_options, er7::RenderOptions, er7::Terminator,
};

#[test]
fn literal_quote_pairs_are_encoded_as_text_at_every_leaf_depth() {
    let json = r#"{"X":{
        "MSH":{"MSH.1":"|","MSH.2":"^~!&"},
        "ZTX":{"ZTX.1":["\"\"",null],"ZTX.2":{"C.1":"\"\"","C.2":null},
               "ZTX.3":{"C.1":{"S.1":null,"S.2":"\"\""}}}
    }}"#;
    assert_eq!(
        convert(json).unwrap(),
        concat!("MSH|^~!&\r", r#"ZTX|!X2222!~""|!X2222!^""|""&!X2222!"#),
    );
}

fn convert_observation(value: &str) -> Result<String, Hl7Error> {
    let document = r#"{"X":{"MSH":{"MSH.1":"|","MSH.2":"^~\\&"},"OBX":{"OBX.5":VALUE}}}"#;
    convert(&document.replace("VALUE", value))
}

#[test]
fn rejects_delimiters_that_change_header_boundaries() {
    for (header, field, encoding) in [
        ("MSH", "|", "^~|"),
        ("FHS", "||", "*%"),
        ("BHS", "", "*%"),
        ("MSH", "|", r"*%?@!\r"),
        ("MSH", "|", r"*%?@!\n"),
    ] {
        let document = format!(
            r#"{{"X":{{"{header}":{{"{header}.1":"{field}","{header}.2":"{encoding}","{header}.3":"APP"}}}}}}"#
        );
        assert!(
            matches!(convert(&document), Err(Hl7Error::BadMshHeader(_))),
            "{document}"
        );
    }
}

#[test]
fn custom_header_delimiters_preserve_field_positions_on_the_wire() {
    for encoding in ["", "*", "*%?@!"] {
        let document =
            format!(r#"{{"X":{{"MSH":{{"MSH.1":"§","MSH.2":"{encoding}","MSH.3":"APP"}}}}}}"#);
        let wire = convert(&document).unwrap();
        assert_eq!(wire, format!("MSH§{encoding}§APP"));
        let reparsed = hl7_2_from_json_into_er7::er7::parse(&wire).unwrap();
        assert_eq!(
            reparsed,
            hl7_2_from_json_into_er7::parse(&document).unwrap()
        );
        assert_eq!(reparsed.query("MSH-3").unwrap().as_deref(), Some("APP"));
    }
}

#[test]
fn unnumbered_values_follow_the_highest_sibling_position() {
    let json = r#"{"X":{
        "MSH":{"MSH.1":"|","MSH.2":"^~\\&"},
        "ZXX":{
            "ZXX.3":"third",
            "ZXX.2":["B","b"],
            "extra":{"T.2":"Y","T.1":{"S.2":"b","S.1":"a","extra":"c"},"extra":"Z"},
            "ZXX.1":"first",
            "ZXX.10001":"last"
        }
    }}"#;
    assert_eq!(
        convert(json).unwrap(),
        "MSH|^~\\&\rZXX|first|B~b|third|a&b&c^Y^Z|last"
    );
}

#[test]
fn literal_and_escaped_multilingual_text_render_identically() {
    let expected = "MSH|^~\\&\rOBX|||||東京 / مختبر / e\u{301} / 𠮷 / �";
    for value in [
        r#""東京 / مختبر / é / 𠮷 / �""#,
        r#""\u6771\u4eac / مختبر / e\u0301 / \ud842\udfb7 / \uFFFD""#,
    ] {
        assert_eq!(convert_observation(value).unwrap(), expected);
    }
}

#[test]
fn strings_that_cannot_be_decoded_return_a_json_error() {
    for value in [
        r#""\ud800""#,
        r#""\udfff""#,
        r#""\ud800\u0041""#,
        r#""\u+041""#,
        r#""\u123""#,
        "\"a\nb\"",
        "\"a\0b\"",
    ] {
        assert!(
            matches!(convert_observation(value), Err(Hl7Error::Json(_))),
            "{value:?}"
        );
    }
}

#[test]
fn numeric_fields_keep_the_exact_json_number_spelling() {
    for value in [
        "0",
        "-0",
        "12",
        "-0.0100",
        "1E+002",
        "12345678901234567890e-999",
    ] {
        assert_eq!(
            convert_observation(value).unwrap(),
            format!("MSH|^~\\&\rOBX|||||{value}")
        );
    }
    for value in [
        "-", "00", "-01", "1.", "1e", "1e+", "3.4.5", "1+2", "+2", ".5",
    ] {
        assert!(
            matches!(convert_observation(value), Err(Hl7Error::Json(_))),
            "{value}"
        );
    }
}

/// The exact converted-JSON document the sibling `hl7-2-from-er7-into-json`
/// crate's own golden test produces from
/// `MSH|^~\&|hphis||EPIC||20131011093851||ORM^O01|14AAACVDD|P|2.5\r\
/// PID|1||241900||MEDIANO^FOUAZ\rORC|NW|ORD1\rOBR|1|ORD1||24331-1^Lipid Panel^LN`
/// — converting it back reproduces that message exactly (`samples/orm_o01.json`).
#[test]
fn golden_orm_o01_round_trips() {
    let json = include_str!("../samples/orm_o01.json");
    let er7 = convert(json).unwrap();
    let expected = "MSH|^~\\&|hphis||EPIC||20131011093851||ORM^O01|14AAACVDD|P|2.5\r\
                    PID|1||241900||MEDIANO^FOUAZ\r\
                    ORC|NW|ORD1\r\
                    OBR|1|ORD1||24331-1^Lipid Panel^LN";
    assert_eq!(er7, expected);
}

/// `samples/oru_r01.json` nests three levels of message-structure groups
/// and repeats both a group (`ORU_R01.OBSERVATION`) and a field
/// (`PID.3`); all of that must flatten and un-array back to the original
/// segment sequence.
#[test]
fn oru_r01_groups_and_arrays_flatten_to_the_original_segment_sequence() {
    let json = include_str!("../samples/oru_r01.json");
    let er7 = convert(json).unwrap();
    assert!(
        er7.starts_with("MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000||ORU^R01|MSG00042|P|2.5\r")
    );
    assert!(er7.contains("\rPID|1||444333222^^^ACME&1.2.3.4&ISO^MR||EVERYWOMAN^EVE^E||19620320|F"));
    assert!(er7.contains("\rPV1|1|O|OP^^^ACME\r"));
    assert!(er7.contains("\rORC|RE|ORD776655\r"));
    assert!(er7.contains("\rOBX|1|NM|2093-3^Cholesterol^LN||187|mg/dL|<200|N|||F\r"));
    assert!(er7.contains("\rOBX|2|NM|2085-9^HDL Cholesterol^LN||55|mg/dL|>40|N|||F"));
    assert!(er7.contains("\rNTE|1||Fasting sample.\rOBX|1|"));
    // No trace of the group wrappers or array shape survives.
    assert!(!er7.contains("ORU_R01"));
}

/// `samples/misc.json` exercises field repetitions (a JSON array), the
/// explicit HL7® null (JSON `null`), decoded delimiter characters that must
/// be re-escaped, a formatting escape sequence that must be left exactly
/// as it was (the forward crate never decodes it), and an unrecognized
/// (Z-)segment using the generic positional names.
#[test]
fn misc_features_round_trip() {
    let json = include_str!("../samples/misc.json");
    let er7 = convert(json).unwrap();
    assert!(er7.contains("\rPID|1||111~222||\"\"\r"));
    assert!(er7.contains(r"NTE|1||A\T\B \F\ C\S\D\.br\next"));
    assert!(er7.ends_with(r"ZDS|1.2.840^app^DICOM"));
}

/// `convert_with_options` chooses the segment terminator and whether the
/// last segment gets one.
#[test]
fn render_options_choose_the_terminator() {
    let json = r#"{"X": {"MSH": {"MSH.1": "|", "MSH.2": "^~\\&"}, "PID": {"PID.1": "1"}}}"#;
    let options = RenderOptions {
        terminator: Terminator::CrLf,
        trailing_terminator: true,
    };
    let er7 = convert_with_options(json, options).unwrap();
    assert_eq!(er7, "MSH|^~\\&\r\nPID|1\r\n");
}

/// `parse` hands back the full `er7::Message`, not just its rendered text,
/// so a caller can query or edit it with `er7`'s own API.
#[test]
fn parse_returns_a_queryable_message() {
    let json = include_str!("../samples/orm_o01.json");
    let message = hl7_2_from_json_into_er7::parse(json).unwrap();
    assert_eq!(message.control_id().as_deref(), Some("14AAACVDD"));
    assert_eq!(
        message.query("PID-5.1").unwrap().as_deref(),
        Some("MEDIANO")
    );
}

#[test]
fn an_empty_array_is_one_segment_with_no_fields() {
    let json = r#"{"ADT_A01":{"MSH":{"MSH.1":"|","MSH.2":"^~\\&"},"EVN":[],"ZAA":[[],{"ZAA.1":"1"}],"PV1":null,"G.X":[]}}"#;
    assert_eq!(
        hl7_2_from_json_into_er7::convert(json).unwrap().trim_end(),
        "MSH|^~\\&\rEVN\rZAA\rZAA|1\rPV1"
    );
}

#[test]
fn misplaced_values_are_rejected_by_tree_and_text_apis() {
    use hl7_2_from_json_into_er7::{json, reconstruct};

    for (field, misplaced) in [
        (r#"[["a","b"],"c"]"#, r#"["a","b"]"#),
        (r#"["c",[["a"]]]"#, r#"[["a"]]"#),
        (r#"{"XPN.1":["a","b"]}"#, r#"["a","b"]"#),
        (r#"{"XPN.1":[["a"]]}"#, r#"["a"]"#),
        (r#"{"XPN.1":{"FN.1":["a","b"]}}"#, r#"["a","b"]"#),
        (r#"{"XPN.1":{"FN.1":{"Z.1":"a"}}}"#, r#"{"Z.1":"a"}"#),
    ] {
        let text = format!(
            r#"{{"X":{{"MSH":{{"MSH.1":"|","MSH.2":"^~\\&"}},"X.G":[{{"PID":{{"PID.1":"é[{{\"","PID.5":{field}}}}}]}}}}"#
        );
        let document = json::parse_document(&text).unwrap();
        assert!(reconstruct::misplaced(&document).is_some());
        let error = reconstruct::reconstruct(&document).unwrap_err();
        assert!(matches!(error, Hl7Error::MisplacedValue));
        assert_eq!(
            error.to_string(),
            "a value where it has no place, such as a list where one value belongs \
             or a plain value where a segment or group belongs"
        );
        assert!(
            matches!(convert(&text),
                Err(Hl7Error::Json(json::JsonError::Malformed(_, at)))
                    if Some(at) == text.find(misplaced)
            ),
            "{field}"
        );
    }
}

/// A segment or a group is an object (spec §3.1). Any other value there has
/// no place in ER7, so it is an error rather than a segment left out.
#[test]
fn a_value_where_a_segment_or_group_belongs_is_rejected_by_tree_and_text_apis() {
    use hl7_2_from_json_into_er7::{json, reconstruct};

    for (entry, misplaced) in [
        (r#""PID":"SMITH""#, r#""SMITH""#),
        (r#""NTE":[{"NTE.1":"1"},5]"#, "5]"),
        (r#""PID":[[{"PID.1":"1"}]]"#, r#"[{"PID.1""#),
        (r#""X.G":"SMITH""#, r#""SMITH""#),
        (r#""X.G":[{"NTE":{}},true]"#, "true"),
        (r#""X.G":[[{"NTE":{}}]]"#, r#"[{"NTE""#),
        (r#""NTE":5"#, "5}"),
    ] {
        let text = format!(r#"{{"X":{{"MSH":{{"MSH.1":"|","MSH.2":"^~\\&"}},{entry}}}}}"#);
        let document = json::parse_document(&text).unwrap();
        assert!(reconstruct::misplaced(&document).is_some(), "{entry}");
        assert!(
            matches!(
                reconstruct::reconstruct(&document),
                Err(Hl7Error::MisplacedValue)
            ),
            "{entry}"
        );
        assert!(
            matches!(convert(&text),
                Err(Hl7Error::Json(json::JsonError::Malformed(_, at)))
                    if Some(at) == text.find(misplaced)
            ),
            "{entry}: {:?}",
            convert(&text)
        );
    }
}

#[test]
fn an_opening_header_that_holds_nothing_is_a_bad_header() {
    // `null` passes the shape check that refuses other plain values, so the
    // header reader is what has to refuse it.
    assert!(matches!(
        convert(r#"{"ACK":{"MSH":null}}"#),
        Err(Hl7Error::BadMshHeader(_))
    ));
}
