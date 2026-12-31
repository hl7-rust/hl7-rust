//! Black-box tests through the public API only: one realistic interaction
//! parsed from XML and pushed through every type in the crate, the
//! guarantees in spec §4, and the manifest and spec self-checks.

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

use serde_hl7_v3::{
    Act, ActRelationship, Cd, ControlAct, Ed, Element, Entity, Ii, Ivl, Message, NullFlavor,
    Participation, Pq, Role, RoleLink,
};

/// A patient-registry query, the kind of interaction v3 was actually
/// deployed for. Synthetic throughout.
const QUERY: &str = r#"
<PRPA_IN201305UV02 xmlns="urn:hl7-org:v3">
  <id root="2.16.840.1.113883.19.5" extension="MSG00042"/>
  <creationTime value="20260815081500"/>
  <interactionId root="2.16.840.1.113883.1.6" extension="PRPA_IN201305UV02"/>
  <processingCode code="P"/>
  <sender typeCode="SND">
    <device classCode="DEV" determinerCode="INSTANCE"><id root="2.16.840.1.113883.19.5.1"/></device>
  </sender>
  <receiver typeCode="RCV">
    <device classCode="DEV" determinerCode="INSTANCE"><id root="2.16.840.1.113883.19.5.2"/></device>
  </receiver>
  <controlActProcess classCode="CACT" moodCode="EVN">
    <code code="PRPA_TE201305UV02" codeSystem="2.16.840.1.113883.1.6"/>
    <subject>
      <patient classCode="PAT">
        <id root="2.16.840.1.113883.19.5" extension="444333222"/>
        <statusCode code="active"/>
        <effectiveTime value="20260101"/>
        <patientPerson classCode="PSN" determinerCode="INSTANCE">
          <name nullFlavor="MSK"/>
        </patientPerson>
      </patient>
    </subject>
  </controlActProcess>
</PRPA_IN201305UV02>"#;

fn round_trip<T>(value: &T) -> T
where
    T: serde::Serialize + serde::de::DeserializeOwned,
{
    let json = serde_json::to_string(value).expect("serializes");
    let back: T = serde_json::from_str(&json).expect("deserializes");
    // S14 says *any* Serde format, so a non-self-describing one too:
    // postcard reads a struct positionally, through `visit_seq`.
    let bytes = postcard::to_allocvec(value).expect("serializes positionally");
    let positional: T = postcard::from_bytes(&bytes).expect("deserializes positionally");
    assert_eq!(
        serde_json::to_string(&positional).unwrap(),
        json,
        "the positional round trip changed the value"
    );
    back
}

#[test]
fn a_whole_message_round_trips_through_a_non_self_describing_format() {
    let message = Message::parse(QUERY).unwrap();
    let bytes = postcard::to_allocvec(&message).unwrap();
    let back: Message = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(back, message);
    let strict: serde_hl7_v3::Strict<Message> = postcard::from_bytes(&bytes).unwrap();
    assert_eq!(strict.0, message);
    // A positional record that ends early is an invalid_length error, even
    // where the missing field is optional on the named (map) path.
    let error = serde_json::from_str::<Ii>(r#"["1"]"#).unwrap_err();
    assert!(error.to_string().contains("invalid length 1"), "{error}");
    // A truncated record is an error, not a default-filled value.
    assert!(postcard::from_bytes::<Message>(&bytes[..bytes.len() / 2]).is_err());
}

#[test]
fn nesting_round_trips_up_to_the_documented_limits() {
    let nested = |depth: usize| {
        let mut element = hl7_core::v3::xml::Element::default();
        for _ in 1..depth {
            element = hl7_core::v3::xml::Element {
                children: vec![element],
                ..hl7_core::v3::xml::Element::default()
            };
        }
        serde_hl7_v3::Element(element)
    };
    let json = |depth| serde_json::to_string(&nested(depth)).unwrap();
    let read = serde_json::from_str::<serde_hl7_v3::Element>(&json(63)).unwrap();
    assert_eq!(read.0, nested(63).0);
    assert!(serde_json::from_str::<serde_hl7_v3::Element>(&json(64)).is_err());

    let bytes = |depth| postcard::to_allocvec(&nested(depth)).unwrap();
    let read = postcard::from_bytes::<serde_hl7_v3::Element>(&bytes(128)).unwrap();
    assert_eq!(read.0, nested(128).0);
    assert!(postcard::from_bytes::<serde_hl7_v3::Element>(&bytes(129)).is_err());
}

#[test]
fn the_sample_message_serializes_to_the_documented_shape() {
    let message = Message::parse(QUERY).unwrap();
    let json = serde_json::to_value(&message).unwrap();
    assert_eq!(json["id"]["root"], "2.16.840.1.113883.19.5");
    assert_eq!(json["id"]["extension"], "MSG00042");
    assert_eq!(json["creationTime"], "20260815081500");
    assert_eq!(json["interactionId"]["extension"], "PRPA_IN201305UV02");
    assert_eq!(json["sender"]["name"], "device");
    assert_eq!(json["sender"]["attributes"]["classCode"], "DEV");
    assert_eq!(json["sender"]["children"][0]["name"], "id");
    assert_eq!(json["controlAct"]["classCode"], "CACT");
    assert_eq!(
        json["controlAct"]["code"]["codeSystem"],
        "2.16.840.1.113883.1.6"
    );
    let domain = &json["controlAct"]["domain"];
    assert_eq!(domain["name"], "patient");
    assert_eq!(
        domain["children"][3]["children"][0]["attributes"]["nullFlavor"],
        "MSK"
    );
}

#[test]
fn every_type_round_trips_through_pretty_json() {
    // S14. Pretty-printing changes only whitespace between tokens.
    let message = Message::parse(QUERY).unwrap();
    let json = serde_json::to_string_pretty(&message).unwrap();
    let back: Message = serde_json::from_str(&json).unwrap();
    assert_eq!(back, message);

    let domain = message
        .control_act
        .as_ref()
        .unwrap()
        .domain
        .as_ref()
        .unwrap();
    let element = Element(domain.clone());
    assert_eq!(round_trip(&element), element);

    let role = Role(hl7_core::v3::rim::Role::from_element(domain));
    assert_eq!(role.class_code, "PAT");
    assert_eq!(round_trip(&role), role);
    let act = Act(hl7_core::v3::rim::Act::from_element(domain));
    assert_eq!(round_trip(&act), act);
    let person = Entity(hl7_core::v3::rim::Entity::from_element(
        domain.child("patientPerson").unwrap(),
    ));
    assert_eq!(person.class_code, "PSN");
    assert_eq!(round_trip(&person), person);

    let participation = Participation(hl7_core::v3::rim::Participation {
        type_code: "AUT".into(),
        time: Some("20260101".into()),
        function_code: Some(hl7_core::v3::Cd {
            code: "PCP".into(),
            code_system: None,
            display_name: Some("primary care".into()),
        }),
    });
    assert_eq!(round_trip(&participation), participation);
    let relationship = ActRelationship(hl7_core::v3::rim::ActRelationship {
        type_code: "COMP".into(),
        inversion_ind: Some(true),
    });
    assert_eq!(round_trip(&relationship), relationship);
    let link = RoleLink(hl7_core::v3::rim::RoleLink {
        type_code: "DIRAUTH".into(),
    });
    assert_eq!(round_trip(&link), link);

    let control_act = ControlAct(message.control_act.clone().unwrap());
    assert_eq!(round_trip(&control_act), control_act);
    let ii = Ii(message.id.clone().unwrap());
    assert_eq!(round_trip(&ii), ii);
    let cd = Cd(control_act.code.clone().unwrap());
    assert_eq!(round_trip(&cd), cd);
    let ivl = Ivl(hl7_core::v3::Ivl {
        value: None,
        low: Some("20260101".into()),
        high: Some("20261231".into()),
    });
    assert_eq!(round_trip(&ivl), ivl);
    let pq = Pq(hl7_core::v3::Pq {
        value: Some("5".into()),
        unit: Some("mg".into()),
    });
    assert_eq!(round_trip(&pq), pq);
    let ed = Ed(hl7_core::v3::Ed {
        media_type: Some("text/plain".into()),
        representation: None,
        text: Some("note".into()),
    });
    assert_eq!(round_trip(&ed), ed);
    let flavor = NullFlavor(hl7_core::v3::NullFlavor::of(domain.find("name").unwrap()).unwrap());
    assert_eq!(
        flavor.0,
        hl7_core::v3::NullFlavor::Unrecognized("MSK".into())
    );
    assert_eq!(round_trip(&flavor), flavor);
}

#[test]
fn public_wrapper_conversions_and_mutation_are_exercised() {
    let mut act = Act::from(hl7_core::v3::rim::Act {
        class_code: "ACT".into(),
        ..Default::default()
    });
    act.mood_code = "EVN".into();
    let inner: hl7_core::v3::rim::Act = act.into();
    assert_eq!(inner.mood_code, "EVN");

    let wrapper = NullFlavor::from(hl7_core::v3::NullFlavor::Unknown);
    assert_eq!(*wrapper, hl7_core::v3::NullFlavor::Unknown);
    assert_eq!(wrapper.to_string(), "UNK");
    let inner: hl7_core::v3::NullFlavor = wrapper.into();
    assert_eq!(inner, hl7_core::v3::NullFlavor::Unknown);
}

#[test]
fn absent_and_empty_stay_distinct() {
    // §4.4: `None` is `null`, `Some("")` is `""`, never merged.
    let none = Ii(hl7_core::v3::Ii {
        root: "1".into(),
        extension: None,
    });
    let empty = Ii(hl7_core::v3::Ii {
        root: "1".into(),
        extension: Some(String::new()),
    });
    assert_eq!(
        serde_json::to_string(&none).unwrap(),
        r#"{"root":"1","extension":null}"#
    );
    assert_eq!(
        serde_json::to_string(&empty).unwrap(),
        r#"{"root":"1","extension":""}"#
    );
    assert_eq!(round_trip(&none), none);
    assert_eq!(round_trip(&empty), empty);
    assert_ne!(none, empty);
}

#[test]
fn error_messages_still_name_the_missing_field() {
    let err = serde_json::from_str::<Ii>(r#"{"extension":"7"}"#).unwrap_err();
    assert!(err.to_string().contains("root"), "{err}");
    let err = serde_json::from_str::<Element>(r#"{"attributes":{}}"#).unwrap_err();
    assert!(err.to_string().contains("name"), "{err}");
}

#[test]
fn every_object_wrapper_is_written_by_the_macro() {
    // S15: fourteen object types, fourteen `object_wrapper!` invocations,
    // and no hand-written `impl Serialize` for a struct anywhere in src/.
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut invocations = 0;
    let mut hand_written_struct_impls = 0;
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if name == "object.rs" {
            continue;
        }
        invocations += text.matches("object_wrapper! {").count();
        if name != "null_flavor.rs" && name != "strict.rs" {
            hand_written_struct_impls += text.matches("impl Serialize for").count()
                + text.matches("impl<'de> Deserialize<'de> for").count();
        }
    }
    assert_eq!(invocations, 14, "one macro invocation per object type");
    assert_eq!(
        hand_written_struct_impls, 0,
        "no hand-written struct impls beside the macro"
    );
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
    // S1 (spec §3.1).
    assert_eq!(
        manifest_dependencies("[dependencies]"),
        [
            r#"serde = "1""#,
            r#"hl7-core = { version = "0.3.0", path = "../hl7-core", default-features = false, features = ["v3"] }"#
        ]
    );
}

#[test]
fn no_format_crate_is_a_runtime_dependency() {
    // S2 (spec §3.2).
    let runtime = manifest_dependencies("[dependencies]").join(" ");
    for format in [
        "serde_json",
        "serde_yaml",
        "toml",
        "ciborium",
        "postcard",
        "quick-xml",
    ] {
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
    let declared = rule_ids(include_str!("../spec/index.md"));
    let covered = rule_ids(include_str!("../spec/07-testing-strategy/index.md"));

    assert_eq!(declared.len(), 15, "the rule index should hold S1–S15");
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
    let fields = [(1, json!("7")), (0, json!("1.2.3"))];
    let ii: Ii = by_index(&fields).unwrap();
    assert_eq!(
        (ii.root.as_str(), ii.extension.as_deref()),
        ("1.2.3", Some("7"))
    );
    assert_eq!(by_index::<serde_hl7_v3::Strict<Ii>>(&fields).unwrap().0, ii);

    // Nested objects and arrays behind an index.
    let act: Act = by_index(&[
        (0, json!("OBS")),
        (1, json!("EVN")),
        (2, json!([{"root": "1.2.3"}])),
    ])
    .unwrap();
    assert_eq!(act.id[0].root, "1.2.3");

    // An index past the last field is an unknown field, like any other.
    let fields = [(0, json!("1.2.3")), (2, json!(1))];
    assert!(by_index::<Ii>(&fields).is_ok());
    let error = by_index::<serde_hl7_v3::Strict<Ii>>(&fields).unwrap_err();
    assert!(error.to_string().contains("unknown field"), "{error}");
    // A field named twice is still a duplicate.
    let error = by_index::<Ii>(&[(0, json!("a")), (0, json!("b"))]).unwrap_err();
    assert!(error.to_string().contains("duplicate"), "{error}");
}

/// `value` is written as exactly `json`, and `json` is read back as `value`,
/// tolerantly and strictly. The text is written out here rather than taken from
/// the crate, so a key that moves to another field is seen.
fn wire<T>(value: &T, json: &str)
where
    T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    serde_hl7_v3::Strict<T>: serde::de::DeserializeOwned,
{
    assert_eq!(serde_json::to_string(value).unwrap(), json);
    assert_eq!(&serde_json::from_str::<T>(json).unwrap(), value, "{json}");
    let strict: serde_hl7_v3::Strict<T> = serde_json::from_str(json).unwrap();
    assert_eq!(&strict.0, value, "{json}");
}

fn some(text: &str) -> Option<String> {
    Some(text.to_string())
}

fn ii(root: &str, extension: &str) -> hl7_core::v3::Ii {
    hl7_core::v3::Ii {
        root: root.to_string(),
        extension: some(extension),
    }
}

fn cd(code: &str) -> hl7_core::v3::Cd {
    hl7_core::v3::Cd {
        code: code.to_string(),
        code_system: some("cs"),
        display_name: some("dn"),
    }
}

fn leaf(name: &str) -> hl7_core::v3::xml::Element {
    hl7_core::v3::xml::Element {
        name: name.to_string(),
        ..hl7_core::v3::xml::Element::default()
    }
}

#[test]
fn every_data_type_has_its_documented_wire_form() {
    wire(&Ii(ii("r", "e")), r#"{"root":"r","extension":"e"}"#);
    wire(
        &Cd(cd("c")),
        r#"{"code":"c","codeSystem":"cs","displayName":"dn"}"#,
    );
    wire(
        &Ivl(hl7_core::v3::Ivl {
            value: some("v"),
            low: some("l"),
            high: some("h"),
        }),
        r#"{"value":"v","low":"l","high":"h"}"#,
    );
    wire(
        &Pq(hl7_core::v3::Pq {
            value: some("v"),
            unit: some("u"),
        }),
        r#"{"value":"v","unit":"u"}"#,
    );
    wire(
        &Ed(hl7_core::v3::Ed {
            media_type: some("m"),
            representation: some("r"),
            text: some("t"),
        }),
        r#"{"mediaType":"m","representation":"r","text":"t"}"#,
    );
    let mut element = leaf("n");
    element.attributes.insert("k".to_string(), "v".to_string());
    element.text = "t".to_string();
    element.children = vec![leaf("child")];
    wire(
        &Element(element),
        r#"{"name":"n","attributes":{"k":"v"},"text":"t","children":[{"name":"child","attributes":{},"text":"","children":[]}]}"#,
    );
}

#[test]
fn every_rim_class_has_its_documented_wire_form() {
    wire(
        &Act(hl7_core::v3::rim::Act {
            class_code: "cc".into(),
            mood_code: "mc".into(),
            id: vec![ii("r", "e")],
            code: Some(cd("code")),
            status_code: Some(cd("status")),
            effective_time: some("et"),
            text: some("t"),
        }),
        r#"{"classCode":"cc","moodCode":"mc","id":[{"root":"r","extension":"e"}],"code":{"code":"code","codeSystem":"cs","displayName":"dn"},"statusCode":{"code":"status","codeSystem":"cs","displayName":"dn"},"effectiveTime":"et","text":"t"}"#,
    );
    wire(
        &Entity(hl7_core::v3::rim::Entity {
            class_code: "cc".into(),
            determiner_code: some("dc"),
            id: vec![ii("r", "e")],
            code: Some(cd("code")),
            name: some("n"),
        }),
        r#"{"classCode":"cc","determinerCode":"dc","id":[{"root":"r","extension":"e"}],"code":{"code":"code","codeSystem":"cs","displayName":"dn"},"name":"n"}"#,
    );
    wire(
        &Role(hl7_core::v3::rim::Role {
            class_code: "cc".into(),
            id: vec![ii("r", "e")],
            code: Some(cd("code")),
            status_code: Some(cd("status")),
            effective_time: some("et"),
        }),
        r#"{"classCode":"cc","id":[{"root":"r","extension":"e"}],"code":{"code":"code","codeSystem":"cs","displayName":"dn"},"statusCode":{"code":"status","codeSystem":"cs","displayName":"dn"},"effectiveTime":"et"}"#,
    );
    wire(
        &Participation(hl7_core::v3::rim::Participation {
            type_code: "tc".into(),
            time: some("t"),
            function_code: Some(cd("function")),
        }),
        r#"{"typeCode":"tc","time":"t","functionCode":{"code":"function","codeSystem":"cs","displayName":"dn"}}"#,
    );
    wire(
        &ActRelationship(hl7_core::v3::rim::ActRelationship {
            type_code: "tc".into(),
            inversion_ind: Some(true),
        }),
        r#"{"typeCode":"tc","inversionInd":true}"#,
    );
    wire(
        &RoleLink(hl7_core::v3::rim::RoleLink {
            type_code: "tc".into(),
        }),
        r#"{"typeCode":"tc"}"#,
    );
}

#[test]
fn the_envelope_has_its_documented_wire_form() {
    let control_act = hl7_core::v3::ControlAct {
        class_code: "cc".into(),
        mood_code: "mc".into(),
        code: Some(cd("code")),
        domain: Some(leaf("domain")),
    };
    let control_act_json = r#"{"classCode":"cc","moodCode":"mc","code":{"code":"code","codeSystem":"cs","displayName":"dn"},"domain":{"name":"domain","attributes":{},"text":"","children":[]}}"#;
    wire(&ControlAct(control_act.clone()), control_act_json);
    wire(
        &Message(hl7_core::v3::Message {
            id: Some(ii("r1", "e1")),
            creation_time: some("ct"),
            interaction_id: Some(ii("r2", "e2")),
            sender: Some(leaf("sender")),
            receiver: Some(leaf("receiver")),
            control_act: Some(control_act),
        }),
        &format!(
            r#"{{"id":{{"root":"r1","extension":"e1"}},"creationTime":"ct","interactionId":{{"root":"r2","extension":"e2"}},"sender":{{"name":"sender","attributes":{{}},"text":"","children":[]}},"receiver":{{"name":"receiver","attributes":{{}},"text":"","children":[]}},"controlAct":{control_act_json}}}"#
        ),
    );
}

#[test]
fn every_null_flavor_has_its_documented_wire_form() {
    use hl7_core::v3::NullFlavor as Flavor;
    for (flavor, json) in [
        (Flavor::NoInformation, r#""NI""#),
        (Flavor::Unknown, r#""UNK""#),
        (Flavor::AskedButUnknown, r#""ASKU""#),
        (Flavor::NotAsked, r#""NASK""#),
        (Flavor::TemporarilyUnavailable, r#""NAV""#),
        (Flavor::NotApplicable, r#""NA""#),
        (Flavor::Other, r#""OTH""#),
        (Flavor::Unrecognized("MSK".to_string()), r#""MSK""#),
    ] {
        let value = NullFlavor(flavor);
        assert_eq!(serde_json::to_string(&value).unwrap(), json);
        assert_eq!(serde_json::from_str::<NullFlavor>(json).unwrap(), value);
    }
}
