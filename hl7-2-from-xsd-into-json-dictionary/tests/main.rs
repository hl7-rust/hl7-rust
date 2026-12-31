//! End-to-end: the sample schemas in `samples/example/` in, a dictionary
//! out, and that dictionary loaded by the crate that has to read it.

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

use hl7_2_from_xsd_into_json_dictionary::{Item, Options, convert_directory};
use std::path::PathBuf;

fn samples() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("samples/example")
}

fn document() -> hl7_2_from_xsd_into_json_dictionary::Document {
    convert_directory(&samples(), &Options::default()).expect("the sample schemas convert")
}

fn temporary_directory(label: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("hl7-xsd-json-{label}-{}", std::process::id()));
    if path.exists() {
        std::fs::remove_dir_all(&path).unwrap();
    }
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn reads_the_release_from_the_base_file_prefix() {
    assert_eq!(document().version.as_deref(), Some("2.5"));
}

#[test]
fn a_composite_lists_its_component_data_types() {
    let document = document();
    // Primitives resolve through their `.CONTENT` simpleContent extension.
    assert_eq!(
        document.types.get("HD").map(Vec::as_slice),
        Some(["IS".to_string(), "ST".to_string(), "ID".to_string()].as_slice())
    );
    // CX.4 resolves through complexContent to HD and stays in position four.
    assert_eq!(document.types["CX"], ["ST", "", "", "HD"]);
    // The dotted helper types are not data types and are not listed.
    assert!(!document.types.contains_key("HD.1.CONTENT"));
    assert!(!document.types.contains_key("PID.CONTENT"));
}

#[test]
fn a_segment_carries_its_field_types_and_cardinality() {
    let document = document();
    // Positions are field numbers, not declaration order: the sample
    // declares PID.1, PID.3 and PID.5, so index 1 (PID-2) stays unstated.
    let pid = &document.segments["PID"];
    assert_eq!(pid.len(), 5);
    assert_eq!(pid[0].data_type, "SI");
    assert!(!pid[0].required && !pid[0].repeats);
    assert_eq!(pid[1].data_type, "");
    assert_eq!(pid[2].data_type, "CX");
    assert!(pid[2].required, "an absent minOccurs is 1");
    assert!(pid[2].repeats, "maxOccurs=unbounded");
    assert_eq!(pid[4].data_type, "ST");

    // A field number the schema skips is left unstated rather than guessed.
    let msh = &document.segments["MSH"];
    assert_eq!(msh.len(), 10);
    assert_eq!(msh[3].data_type, ""); // MSH.4 is not declared
    assert_eq!(msh[6].data_type, "TS"); // MSH.7 is
}

#[test]
fn unresolved_wrappers_preserve_positions_and_cardinality() {
    let dir = temporary_directory("unresolved");
    std::fs::write(
        dir.join("2_5_types.xsd"),
        r#"<schema>
            <complexType name="LOCAL"><sequence>
                <element ref="LOCAL.1"/><element ref="LOCAL.2"/><element ref="LOCAL.3"/>
            </sequence></complexType>
            <element name="LOCAL.1" type="LOCAL.1.CONTENT"/>
            <element name="LOCAL.2" type="LOOP"/>
            <complexType name="LOOP"><simpleContent><extension base="LOOP"/></simpleContent></complexType>
            <element name="LOCAL.3" type="ST"/>
        </schema>"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("2_5_fields.xsd"),
        r#"<schema>
            <element name="ZED.1" type="ZED.1.CONTENT"/>
            <complexType name="ZED.1.CONTENT"><complexContent>
                <extension base="MISSING.CONTENT"/>
            </complexContent></complexType>
            <element name="ZED.2" type="LOCAL"/>
        </schema>"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("2_5_segments.xsd"),
        r#"<schema><complexType name="ZED.CONTENT"><sequence>
            <element ref="ZED.1" maxOccurs="unbounded"/><element ref="ZED.2"/>
        </sequence></complexType></schema>"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("EXAMPLE.xsd"),
        r#"<schema><include schemaLocation="2_5_segments.xsd"/>
            <complexType name="EXAMPLE.CONTENT"><sequence><element ref="ZED"/></sequence></complexType>
        </schema>"#,
    )
    .unwrap();
    let document = convert_directory(&dir, &Options::default()).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
    let dictionary = hl7_core::v2::Dictionary::from_json(&document.to_json(), "example").unwrap();
    assert_eq!(dictionary.field_type("ZED", 1), None);
    let cardinality = dictionary.field_cardinality("ZED", 1);
    assert!(cardinality.required && cardinality.repeats);
    assert_eq!(dictionary.field_type("ZED", 2), Some("LOCAL"));
    assert_eq!(
        dictionary.composite_components("LOCAL").unwrap(),
        ["", "", "ST"]
    );
}

#[test]
fn a_segment_with_no_declared_fields_is_left_out() {
    // Hxx is HL7's arbitrary-Z-segment placeholder: an empty sequence.
    assert!(!document().segments.contains_key("Hxx"));
}

#[test]
fn a_structure_keeps_its_groups_and_their_cardinality() {
    let document = document();
    let items = &document.structures["ADT_A39"];
    assert!(
        matches!(&items[0], Item::Segment { name, required, .. } if name == "MSH" && *required)
    );
    match &items[2] {
        Item::Group {
            name,
            required,
            repeats,
            items,
        } => {
            assert_eq!(name, "PATIENT", "the structure prefix is stripped");
            assert!(*required && *repeats);
            assert!(matches!(&items[0], Item::Segment { name, .. } if name == "PID"));
            assert!(matches!(&items[1], Item::Segment { name, .. } if name == "MRG"));
        }
        segment @ Item::Segment { .. } => panic!("expected a group, got {segment:?}"),
    }
}

#[test]
fn options_add_what_the_schemas_cannot_say() {
    let mut options = Options {
        name: Some("example".into()),
        inherits: Some("2.5".into()),
        version: Some("2.5.1".into()),
        ..Default::default()
    };
    options.aliases.insert("ADT_A40".into(), "ADT_A39".into());
    let document = convert_directory(&samples(), &options).unwrap();
    assert_eq!(document.version.as_deref(), Some("2.5.1"));
    assert_eq!(document.inherits.as_deref(), Some("2.5"));
    assert_eq!(document.aliases["ADT_A40"], "ADT_A39");
    let loaded = hl7_core::v2::Dictionary::from_json(&document.to_json(), "example").unwrap();
    assert_eq!(loaded.structure_id("ADT", "A40"), "ADT_A39");
    assert!(document.description.unwrap().starts_with("example: "));
}

#[test]
fn converting_only_some_structures() {
    let mut options = Options {
        structures: vec!["ADT_A39".into()],
        ..Default::default()
    };
    assert_eq!(
        convert_directory(&samples(), &options)
            .unwrap()
            .structures
            .len(),
        1
    );

    options.structures = vec!["ADT_A01".into()];
    let error = convert_directory(&samples(), &options).unwrap_err();
    assert!(error.to_string().contains("ADT_A01"), "{error}");
}

/// The whole point: what this crate writes, `hl7-core` reads.
#[test]
fn the_dictionary_loads_in_the_crate_that_consumes_it() {
    let json = document().to_json();
    let dictionary = hl7_core::v2::Dictionary::from_json(&json, "example")
        .unwrap_or_else(|error| panic!("generated dictionary did not load: {error}"));

    assert_eq!(dictionary.version(), Some("2.5"));
    assert_eq!(dictionary.field_type("PID", 3), Some("CX"));
    assert_eq!(
        dictionary.composite_components("CX").unwrap(),
        ["ST", "", "", "HD"]
    );

    // Cardinality survives the round trip, which is what schema mode needs.
    let cardinality = dictionary.field_cardinality("PID", 3);
    assert!(cardinality.required && cardinality.repeats);
    assert_eq!(
        dictionary.field_cardinality("PID", 1),
        hl7_core::v2::dictionary::Cardinality::default()
    );

    // And so does the structure, groups included.
    let items = dictionary.structure("ADT_A39").expect("ADT_A39 is defined");
    assert_eq!(items[2].name(), "PATIENT");
    assert!(items[2].can_start("PID"));

    let message = hl7_core::v2::parse_with_options(
        "MSH|^~\\&|||||20260101||ADT^A39|1|P|2.5\rPID|||123^^^LAB&42&ISO",
        &hl7_core::v2::Options::new().with_dictionary(std::sync::Arc::new(dictionary)),
    )
    .unwrap();
    let tree = message.tree();
    let authority = tree.find("CX.4").unwrap();
    assert_eq!(authority.child("HD.1").unwrap().text(), "LAB");
    assert_eq!(authority.child("HD.3").unwrap().text(), "ISO");
}

#[test]
fn reports_a_directory_it_cannot_read_as_a_dictionary() {
    let error =
        convert_directory(&PathBuf::from("no/such/directory"), &Options::default()).unwrap_err();
    assert!(error.to_string().contains("no/such/directory"), "{error}");
}

#[test]
fn reports_each_schema_directory_failure_with_context() {
    use hl7_2_from_xsd_into_json_dictionary::{Error, xml};

    let io_error = std::io::Error::new(std::io::ErrorKind::NotFound, "gone");
    let xml_error = xml::parse("<").unwrap_err();
    for (error, fragment) in [
        (
            Error::Io(PathBuf::from("missing.xsd"), io_error),
            "missing.xsd",
        ),
        (
            Error::Xml(PathBuf::from("broken.xsd"), xml_error),
            "broken.xsd",
        ),
        (
            Error::NoPrefix(PathBuf::from("schemas")),
            "no structure schema includes",
        ),
        (
            Error::NoStructure(PathBuf::from("ADT_A01.xsd"), "ADT_A01".into()),
            "ADT_A01.CONTENT",
        ),
        (
            Error::UnknownStructure("ADT_A99".into()),
            "no schema for structure ADT_A99",
        ),
    ] {
        assert!(error.to_string().contains(fragment), "{error}");
    }

    let no_prefix = temporary_directory("no-prefix");
    std::fs::write(no_prefix.join("ADT_A01.xsd"), "<schema/>").unwrap();
    assert!(matches!(
        convert_directory(&no_prefix, &Options::default()),
        Err(Error::NoPrefix(_))
    ));
    std::fs::remove_dir_all(no_prefix).unwrap();

    let malformed = temporary_directory("malformed");
    std::fs::write(malformed.join("ADT_A01.xsd"), "<").unwrap();
    assert!(matches!(
        convert_directory(&malformed, &Options::default()),
        Err(Error::Xml(_, _))
    ));
    std::fs::remove_dir_all(malformed).unwrap();

    let missing_structure = temporary_directory("missing-structure");
    std::fs::write(
        missing_structure.join("ADT_A01.xsd"),
        r#"<schema><include schemaLocation="2_5_segments.xsd"/></schema>"#,
    )
    .unwrap();
    for suffix in ["_types.xsd", "_fields.xsd", "_segments.xsd"] {
        std::fs::write(missing_structure.join(format!("2_5{suffix}")), "<schema/>").unwrap();
    }
    assert!(matches!(
        convert_directory(&missing_structure, &Options::default()),
        Err(Error::NoStructure(_, id)) if id == "ADT_A01"
    ));
    std::fs::remove_dir_all(missing_structure).unwrap();
}

/// Write each file into a new directory named for `label`.
fn schema_set(label: &str, files: &[(&str, &str)]) -> PathBuf {
    let directory = temporary_directory(label);
    for (name, body) in files {
        std::fs::write(directory.join(name), format!("<schema>{body}</schema>")).unwrap();
    }
    directory
}

/// The layout of the published v2.xml schemas (spec §2): the fields schema
/// includes its types from `datatypes.xsd`, `messages.xsd` only gathers the
/// structures, and `batch.xsd` describes the batch envelope.
#[test]
fn converts_the_published_file_layout() {
    let directory = schema_set(
        "published-layout",
        &[
            (
                "datatypes.xsd",
                r#"<complexType name="HD"><sequence><element ref="HD.1"/></sequence></complexType>
                   <complexType name="HD.1.CONTENT"><simpleContent><extension base="IS"/></simpleContent></complexType>
                   <element name="HD.1" type="HD.1.CONTENT"/>"#,
            ),
            (
                "fields.xsd",
                r#"<include schemaLocation="datatypes.xsd"/>
                   <element name="MSH.1" type="HD"/>"#,
            ),
            (
                "segments.xsd",
                r#"<include schemaLocation="fields.xsd"/>
                   <complexType name="MSH.CONTENT"><sequence><element ref="MSH.1"/></sequence></complexType>"#,
            ),
            (
                "ACK.xsd",
                r#"<include schemaLocation="segments.xsd"/>
                   <complexType name="ACK.CONTENT"><sequence><element ref="MSH"/></sequence></complexType>"#,
            ),
            (
                "messages.xsd",
                r#"<include schemaLocation="ACK.xsd"/>
                   <group name="ALLMESSAGES.CONTENT"><choice><element ref="ACK"/></choice></group>"#,
            ),
            (
                "batch.xsd",
                r#"<include schemaLocation="segments.xsd"/>
                   <complexType name="BATCH.CONTENT"><sequence><element ref="MSH"/></sequence></complexType>"#,
            ),
        ],
    );
    let document = convert_directory(&directory, &Options::default()).unwrap();
    assert_eq!(document.types["HD"], ["IS"]);
    assert_eq!(document.segments["MSH"][0].data_type, "HD");
    assert_eq!(document.structures.keys().collect::<Vec<_>>(), ["ACK"]);
    std::fs::remove_dir_all(directory).unwrap();
}

/// A structure past the depth or size limit is reported as such, not as one
/// the schema does not declare.
#[test]
fn a_structure_past_the_limits_says_which_limit() {
    let chain: String = (0..=64)
        .map(|i| {
            format!(
                r#"<complexType name="ACK.G{i}.CONTENT"><sequence><element ref="ACK.G{}"/></sequence></complexType>"#,
                i + 1
            )
        })
        .collect();
    let structure = format!(
        r#"<include schemaLocation="segments.xsd"/>
           <complexType name="ACK.CONTENT"><sequence><element ref="ACK.G0"/></sequence></complexType>{chain}"#
    );
    let directory = schema_set(
        "past-limits",
        &[
            ("types.xsd", ""),
            ("fields.xsd", ""),
            ("segments.xsd", ""),
            ("ACK.xsd", &structure),
        ],
    );
    let error = convert_directory(&directory, &Options::default())
        .unwrap_err()
        .to_string();
    assert!(!error.contains("declares no"), "{error}");
    assert!(error.contains("64 levels"), "{error}");
    assert!(error.contains("50000 items"), "{error}");
    std::fs::remove_dir_all(directory).unwrap();
}

/// A message names a file or an option value on one line.
#[test]
fn error_messages_escape_control_characters() {
    use hl7_2_from_xsd_into_json_dictionary::Error;

    assert_eq!(
        Error::UnknownStructure("a\nb".into()).to_string(),
        r"no schema for structure a\nb"
    );
}
