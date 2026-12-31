//! Black-box tests through the public API only, exercising the sample
//! messages the sibling `hl7-core` crate tests itself against — read straight
//! from the sibling checkout, so a round trip through this crate is checked
//! against real message shapes, not just literals written for this crate.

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

use serde_hl7_v2::{
    Diagnostic, DiagnosticKind, Message, Node, NodeKind, RedactedDiagnostic, Severity, Strict,
    Version,
};

const ADT: &str = include_str!("../../hl7-core/samples/adt_a01.hl7");
const ORU: &str = include_str!("../../hl7-core/samples/oru_r01.hl7");
const ORM: &str = include_str!("../../hl7-core/samples/orm_o01.hl7");
const VENDOR: &str = include_str!("../../hl7-core/samples/vendor.hl7");

fn round_trips_through_json(text: &str) {
    let message = Message::parse(text).expect("sample parses");
    let json = serde_json::to_string(&message).expect("serializes");
    let back: Message = serde_json::from_str(&json).expect("deserializes");
    assert_eq!(
        back.to_er7(),
        message.to_er7(),
        "ER7 text changed after a JSON round trip"
    );
    assert_eq!(back.version(), message.version(), "release changed");
    assert_eq!(back.structure_id(), message.structure_id());
}

#[test]
fn round_trips_every_sample_from_the_hl7_2_crate() {
    for sample in [ADT, ORU, ORM, VENDOR] {
        round_trips_through_json(sample);
    }
}

#[test]
fn round_trips_pretty_printed_json_too() {
    let message = Message::parse(ORU).unwrap();
    let json = serde_json::to_string_pretty(&message).unwrap();
    let back: Message = serde_json::from_str(&json).unwrap();
    assert_eq!(back.to_er7(), message.to_er7());
}

#[test]
fn round_trips_a_tree_as_detached_nodes() {
    // S4: every public node fact survives recursively. The restored tree is
    // a detached value, not a handle into the parsed Message.
    for sample in [ADT, ORU, ORM, VENDOR] {
        let message = Message::parse(sample).unwrap();
        let tree = Node(message.tree());
        let json = serde_json::to_string(&tree).unwrap();
        let back: Node = serde_json::from_str(&json).unwrap();
        assert_eq!(back, tree);
        assert_eq!(serde_json::to_string(&back).unwrap(), json);
    }
}

#[test]
fn round_trips_through_a_non_self_describing_format() {
    // S17: postcard, like bincode, writes a struct as its fields in order and
    // reads it back through `visit_seq`, never `visit_map`.
    for sample in [ADT, ORU, ORM, VENDOR] {
        let message = Message::parse(sample).unwrap();
        let bytes = postcard::to_allocvec(&message).unwrap();
        let back: Message = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(back.to_er7(), message.to_er7());
        assert_eq!(back.version(), message.version());
        let strict: Strict<Message> = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(strict.to_er7(), message.to_er7());

        let tree = Node(message.tree());
        let bytes = postcard::to_allocvec(&tree).unwrap();
        assert_eq!(postcard::from_bytes::<Node>(&bytes).unwrap(), tree);
        assert_eq!(*postcard::from_bytes::<Strict<Node>>(&bytes).unwrap(), tree);

        let findings: Vec<Diagnostic> = message.validate().into_iter().map(Diagnostic).collect();
        let bytes = postcard::to_allocvec(&findings).unwrap();
        assert_eq!(
            postcard::from_bytes::<Vec<Diagnostic>>(&bytes).unwrap(),
            findings
        );
    }
    // A positional record missing its last field is an invalid_length error;
    // serde_json hands a JSON array to the same visit_seq path.
    let tree = serde_json::to_value(Node(Message::parse(ADT).unwrap().tree())).unwrap();
    let fields: Vec<serde_json::Value> = ["name", "path", "kind", "text", "null"]
        .iter()
        .map(|key| tree[key].clone())
        .collect();
    let error = serde_json::from_value::<Node>(fields.into()).unwrap_err();
    assert!(error.to_string().contains("invalid length 5"), "{error}");
    let error = serde_json::from_str::<Diagnostic>(r#"["Error"]"#).unwrap_err();
    assert!(error.to_string().contains("invalid length 1"), "{error}");
    // A truncated record is an error, not a default.
    let bytes = postcard::to_allocvec(&Message::parse(ADT).unwrap()).unwrap();
    assert!(postcard::from_bytes::<Message>(&bytes[..1]).is_err());
}

#[test]
fn strict_node_converts_back_to_the_plain_wrapper() {
    let tree = Node(Message::parse(ADT).unwrap().tree());
    let json = serde_json::to_string(&tree).unwrap();
    let strict: Strict<Node> = serde_json::from_str(&json).unwrap();
    let back: Node = strict.into();
    assert_eq!(back, tree);
}

#[test]
fn the_explicit_null_is_visible_in_the_tree() {
    // The explicit `""` means "clear this value", never conflated with
    // "not sent" or "sent blank" — er7's R10/R11, visible in the tree as
    // the `null` key.
    let text = "MSH|^~\\&|LAB||EPIC||20240101||ADT^A01|1|P|2.5\rPID|1||\"\"|X";
    let message = Message::parse(text).unwrap();
    let tree = serde_json::to_value(Node(message.tree())).unwrap();
    let pid = tree["children"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["name"] == "PID")
        .expect("PID in tree");
    let fields: Vec<(&str, bool)> = pid["children"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| (n["name"].as_str().unwrap(), n["null"].as_bool().unwrap()))
        .collect();
    assert_eq!(
        fields,
        [("PID.1", false), ("PID.3", true), ("PID.4", false)]
    );
    // PID-2 was sent empty: no node at all, not a node with empty text.
    assert!(!fields.iter().any(|(name, _)| *name == "PID.2"));
}

#[test]
fn diagnostics_round_trip_for_every_sample() {
    for sample in [ADT, ORU, ORM, VENDOR] {
        let message = Message::parse(sample).unwrap();
        let findings: Vec<Diagnostic> = message.validate().into_iter().map(Diagnostic).collect();
        let json = serde_json::to_string(&findings).unwrap();
        let back: Vec<Diagnostic> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, findings);
    }
}

#[test]
fn public_wrapper_conversions_and_mutation_are_exercised() {
    let finding = Message::parse(VENDOR).unwrap().validate().remove(0);
    let mut wrapper = Diagnostic::from(finding.clone());
    assert_eq!(wrapper.to_string(), finding.to_string());
    wrapper.detail.push('!');
    let inner: hl7_core::v2::Diagnostic = wrapper.into();
    assert!(inner.detail.ends_with('!'));

    let node_kind = NodeKind::from(hl7_core::v2::generic::Kind::Segment);
    assert_eq!(*node_kind, hl7_core::v2::generic::Kind::Segment);
    let _: hl7_core::v2::generic::Kind = node_kind.into();

    let severity = Severity::from(hl7_core::v2::Severity::Warning);
    assert_eq!(severity.to_string(), "Warning");
    let _: hl7_core::v2::Severity = severity.into();

    let kind = DiagnosticKind::from(hl7_core::v2::validate::Kind::SegmentUnknown);
    assert_eq!(kind.to_string(), "SegmentUnknown");
    let _: hl7_core::v2::validate::Kind = kind.into();
}

#[test]
fn version_matches_what_the_message_reports() {
    let message = Message::parse(ADT).unwrap();
    let json = serde_json::to_value(&message).unwrap();
    let version: Version = serde_json::from_value(json["version"].clone()).unwrap();
    assert_eq!(version.0, message.version());
}

#[test]
fn error_messages_still_name_the_missing_field() {
    let err = serde_json::from_str::<Message>(r#"{"version":"2.5"}"#).unwrap_err();
    assert!(err.to_string().contains("er7"), "{err}");
}

/// The `[dependencies]` and `[dev-dependencies]` tables of this crate's
/// own manifest, as raw lines.
fn manifest_dependencies(table: &str) -> Vec<String> {
    let manifest = include_str!("../Cargo.toml");
    let mut inside = false;
    let mut lines = Vec::new();
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            inside = line == table;
            continue;
        }
        if !inside || line.is_empty() || line.starts_with('#') {
            continue;
        }
        lines.push(line.to_string());
    }
    lines
}

#[test]
fn the_crate_has_exactly_two_runtime_dependencies() {
    // S1: `serde` is the trait vocabulary this crate implements against and
    // `hl7-core` is the tree it wraps. Both are the point of the crate; a third
    // would be an audit surface for every downstream healthcare project
    // (spec §3.1).
    assert_eq!(
        manifest_dependencies("[dependencies]"),
        [
            r#"serde = "1""#,
            r#"hl7-core = { version = "0.4.0", path = "../hl7-core", default-features = false, features = ["v2"] }"#
        ]
    );
}

#[test]
fn no_format_crate_is_a_runtime_dependency() {
    // S2: this crate is format-agnostic. `serde_json` appears in the tests,
    // the doctests, and the examples because JSON is the easiest format to
    // read on a page — never in `[dependencies]` (spec §3.2).
    let runtime = manifest_dependencies("[dependencies]").join(" ");
    for format in ["serde_json", "serde_yaml", "toml", "ciborium", "postcard"] {
        assert!(
            !runtime.contains(format),
            "{format} is a runtime dependency"
        );
    }
    assert!(
        manifest_dependencies("[dev-dependencies]")
            .iter()
            .any(|line| line.starts_with("serde_json")),
        "serde_json belongs in dev-dependencies, where the tests use it"
    );
}

/// Every `| S<n> |` cell at the start of a table row in `text`.
fn rule_ids(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.strip_prefix("| S"))
        .filter_map(|rest| rest.split_once(" |"))
        .map(|(number, _)| format!("S{number}"))
        .filter(|id| id[1..].chars().all(|c| c.is_ascii_digit()))
        .collect()
}

#[test]
fn every_rule_has_a_coverage_row() {
    // Spec-driven development only works if the spec is the single source
    // of truth. A rule in the index with no row in the §7.1 coverage table
    // is a rule nobody agreed to test, and a row for a rule that no longer
    // exists is a table nobody re-read.
    let declared = rule_ids(include_str!("../spec/index.md"));
    let covered = rule_ids(include_str!("../spec/07-testing-strategy/index.md"));

    let expected: Vec<String> = (1..=17)
        .filter(|number| *number != 14)
        .map(|number| format!("S{number}"))
        .collect();
    assert_eq!(
        declared, expected,
        "the rule index should hold S1–S13 and S15–S17; S14 is retired"
    );
    let missing: Vec<&String> = declared.iter().filter(|s| !covered.contains(s)).collect();
    assert!(missing.is_empty(), "no row in §7.1 for {missing:?}");
    let orphan: Vec<&String> = covered.iter().filter(|s| !declared.contains(s)).collect();
    assert!(
        orphan.is_empty(),
        "§7.1 covers {orphan:?}, which the rule index does not declare"
    );
}

#[test]
fn every_spec_section_is_indexed_and_present() {
    // The section directories and the table of contents drift apart
    // silently: a new section nobody linked, or a link to a section that
    // was renamed. Each section is `<slug>/index.md`, so the slug is the
    // directory name and the link is the slug plus `/index.md`.
    let index = include_str!("../spec/index.md");
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("spec");

    let mut linked: Vec<String> = index
        .match_indices("](")
        .filter_map(|(at, _)| index[at + 2..].split_once(')').map(|(name, _)| name))
        .filter_map(|name| name.strip_suffix("/index.md"))
        .filter(|slug| slug.len() > 3 && slug.as_bytes()[2] == b'-' && !slug.contains('/'))
        .map(str::to_string)
        .collect();
    linked.sort();
    linked.dedup();

    let mut on_disk: Vec<String> = std::fs::read_dir(&directory)
        .expect("spec directory")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|slug| slug.as_bytes()[0].is_ascii_digit())
        .collect();
    on_disk.sort();

    assert_eq!(linked, on_disk, "spec/index.md and spec/ disagree");
}

/// A struct given as a map keyed by field index, as a format that writes
/// integers for field names (packed CBOR) hands it over.
fn by_index<T: serde::de::DeserializeOwned>(
    entries: &[(u64, serde_json::Value)],
) -> Result<T, serde_json::Error> {
    T::deserialize(serde::de::value::MapDeserializer::new(
        entries.iter().cloned(),
    ))
}

#[test]
fn field_keys_may_be_field_indexes() {
    use serde_json::json;
    let er7 = "MSH|^~\\&|LAB|||||||||2.5";
    let fields = [(1, json!(er7)), (0, json!("2.5"))];
    let message: Message = by_index(&fields).unwrap();
    assert_eq!(message.to_er7(), er7);
    assert_eq!(by_index::<Strict<Message>>(&fields).unwrap().to_er7(), er7);

    let fields = [
        (0, json!("PID.5")),
        (1, json!("PID[1]-5[1]")),
        (2, json!("Field")),
        (3, json!("X")),
        (4, json!(true)),
        (5, json!([])),
    ];
    let node: Node = by_index(&fields).unwrap();
    assert_eq!(
        node,
        Node(serde_hl7_v2::v2::Node::new(
            "PID.5",
            "PID[1]-5[1]",
            serde_hl7_v2::v2::generic::Kind::Field,
            "X",
            true,
            vec![],
        ))
    );
    assert_eq!(*by_index::<Strict<Node>>(&fields).unwrap(), node);

    let fields = [
        (0, json!("Error")),
        (1, json!("Header")),
        (2, json!("MSH")),
        (3, json!("why")),
    ];
    let finding: Diagnostic = by_index(&fields).unwrap();
    assert_eq!(
        (finding.path.as_str(), finding.detail.as_str()),
        ("MSH", "why")
    );

    // An index past the last field is an unknown field, like any other.
    let fields = [(0, json!("2.5")), (1, json!(er7)), (2, json!(1))];
    assert!(by_index::<Message>(&fields).is_ok());
    let error = by_index::<Strict<Message>>(&fields).unwrap_err();
    assert!(error.to_string().contains("unknown field"), "{error}");
    // A field named both ways is still a duplicate.
    let error = by_index::<Message>(&[(1, json!(er7)), (1, json!(er7))]).unwrap_err();
    assert!(error.to_string().contains("duplicate"), "{error}");
}

#[test]
fn a_message_that_could_not_be_read_back_does_not_serialize() {
    let header = "MSH|^~\\&|LAB|||||||||2.5";
    for version in ["", "QQMARK"] {
        let mut message = Message::parse(header).unwrap();
        message.set("MSH-12", version).unwrap();
        for result in [
            serde_json::to_string(&message),
            serde_json::to_string(&Strict(message.clone())),
        ] {
            let error = result.expect_err(version).to_string();
            assert!(error.contains("cannot serialize"), "{error}");
            assert!(!error.contains("QQMARK"), "{error}");
        }
        assert!(postcard::to_allocvec(&message).is_err());
    }
    // No header at all.
    let mut message = Message::parse(&format!("{header}\rPID|1")).unwrap();
    message.raw_mut().segments.remove(0);
    assert!(serde_json::to_string(&message).is_err());
    // A release this crate reads as an older one is still readable.
    let mut message = Message::parse(header).unwrap();
    message.set("MSH-12", "2.5.2").unwrap();
    let json = serde_json::to_string(&message).unwrap();
    assert!(serde_json::from_str::<Message>(&json).is_ok(), "{json}");
}

/// `value` is written as exactly `json`, and `json` is read back as `value`.
/// The text is written out here rather than taken from the crate, so a key or
/// a name that changes is seen.
fn wire<T>(value: &T, json: &str)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    assert_eq!(serde_json::to_string(value).unwrap(), json);
    assert_eq!(&serde_json::from_str::<T>(json).unwrap(), value, "{json}");
}

#[test]
fn every_enum_variant_has_its_documented_wire_form() {
    use serde_hl7_v2::v2::{Severity as Level, generic::Kind as Level5, validate::Kind};

    for (kind, json) in [
        (Level5::Group, r#""Group""#),
        (Level5::Segment, r#""Segment""#),
        (Level5::Field, r#""Field""#),
        (Level5::Component, r#""Component""#),
        (Level5::Subcomponent, r#""Subcomponent""#),
    ] {
        wire(&NodeKind(kind), json);
    }
    for (severity, json) in [
        (Level::Error, r#""Error""#),
        (Level::Warning, r#""Warning""#),
    ] {
        wire(&Severity(severity), json);
    }
    for (kind, json) in [
        (Kind::Header, r#""Header""#),
        (Kind::StructureUnknown, r#""StructureUnknown""#),
        (Kind::StructureMismatch, r#""StructureMismatch""#),
        (Kind::SegmentMissing, r#""SegmentMissing""#),
        (Kind::SegmentUnknown, r#""SegmentUnknown""#),
        (Kind::FieldUnknown, r#""FieldUnknown""#),
        (Kind::ComponentUnknown, r#""ComponentUnknown""#),
        (Kind::ValueFormat, r#""ValueFormat""#),
    ] {
        wire(&DiagnosticKind(kind), json);
    }
}

#[test]
fn every_release_has_its_documented_wire_form() {
    use serde_hl7_v2::v2::Version as Release;

    let releases = [
        (Release::V2_1, r#""2.1""#),
        (Release::V2_2, r#""2.2""#),
        (Release::V2_3, r#""2.3""#),
        (Release::V2_3_1, r#""2.3.1""#),
        (Release::V2_4, r#""2.4""#),
        (Release::V2_5, r#""2.5""#),
        (Release::V2_5_1, r#""2.5.1""#),
        (Release::V2_6, r#""2.6""#),
        (Release::V2_7, r#""2.7""#),
        (Release::V2_7_1, r#""2.7.1""#),
        (Release::V2_8, r#""2.8""#),
        (Release::V2_8_1, r#""2.8.1""#),
        (Release::V2_8_2, r#""2.8.2""#),
        (Release::V2_9, r#""2.9""#),
    ];
    assert_eq!(releases.len(), serde_hl7_v2::v2::version::ALL.len());
    for (release, json) in releases {
        wire(&Version(release), json);
    }
}

#[test]
fn every_object_has_its_documented_wire_form() {
    use serde_hl7_v2::v2;

    let er7 = "MSH|^~\\&|LAB|||||||||2.5.1";
    let json = r#"{"version":"2.5.1","er7":"MSH|^~\\&|LAB|||||||||2.5.1"}"#;
    let message = Message::parse(er7).unwrap();
    assert_eq!(serde_json::to_string(&message).unwrap(), json);
    let back: Message = serde_json::from_str(json).unwrap();
    assert_eq!(
        (back.to_er7().as_str(), back.version()),
        (er7, v2::Version::V2_5_1)
    );

    let child = v2::Node::new("c", "cp", v2::generic::Kind::Component, "ct", false, vec![]);
    wire(
        &Node(v2::Node::new(
            "n",
            "p",
            v2::generic::Kind::Field,
            "t",
            true,
            vec![child],
        )),
        r#"{"name":"n","path":"p","kind":"Field","text":"t","null":true,"children":[{"name":"c","path":"cp","kind":"Component","text":"ct","null":false,"children":[]}]}"#,
    );

    let finding = v2::Diagnostic {
        severity: v2::Severity::Warning,
        kind: v2::validate::Kind::FieldUnknown,
        path: "p".to_string(),
        detail: "d".to_string(),
    };
    wire(
        &Diagnostic(finding.clone()),
        r#"{"severity":"Warning","kind":"FieldUnknown","path":"p","detail":"d"}"#,
    );
    assert_eq!(
        serde_json::to_string(&RedactedDiagnostic(finding)).unwrap(),
        r#"{"severity":"Warning","kind":"FieldUnknown","path":"p"}"#
    );
}
