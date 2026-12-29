//! Each feature re-exports its crate: these fail to compile if one does not.
#![allow(unused_imports, reason = "importing a re-export is the check")]

#[cfg(feature = "cli")]
const _: fn() -> std::process::ExitCode = hl7::cli::run;
#[cfg(feature = "convert")]
use hl7::convert::{er7_to_json, er7_to_xml, json_to_er7, xml_to_er7};
#[cfg(feature = "dictionary")]
use hl7::dictionary;
#[cfg(feature = "mllp")]
use hl7::mllp;
#[cfg(feature = "redact")]
use hl7::redact;
#[cfg(feature = "serde")]
use hl7::serde;
#[cfg(feature = "soap-v2")]
use hl7::soap_v2;
#[cfg(feature = "soap-v3")]
use hl7::soap_v3;
#[cfg(feature = "v2")]
use hl7::v2;
#[cfg(feature = "v3")]
use hl7::v3;

/// The umbrella exposes the converter's error type, including the tree error.
#[cfg(feature = "convert")]
#[test]
fn json_tree_errors_are_reexported() {
    let error: json_to_er7::Hl7Error = hl7_2_from_json_into_er7::Hl7Error::MisplacedValue;
    assert!(matches!(error, json_to_er7::Hl7Error::MisplacedValue));
}

/// The fake generator's messages are the wrapper's own `v2` messages.
#[cfg(all(feature = "fake", feature = "v2"))]
#[test]
fn a_fake_message_is_a_v2_message() {
    let message: v2::Message = hl7::fake::Generator::new(1, v2::Version::V2_5)
        .message(hl7::fake::Kind::AdtA01)
        .expect("builds");
    assert_eq!(message.structure_id(), "ADT_A01");
}

/// Both derives work with `hl7` as the only dependency, in the documented form.
#[cfg(feature = "derive")]
#[test]
fn the_v2_derives_resolve_through_the_wrapper() {
    use hl7::v2::{FromHl7, ToHl7};

    #[derive(FromHl7, ToHl7)]
    #[hl7(crate = hl7::v2)]
    struct Patient {
        #[hl7("PID-5.1")]
        family: String,
    }

    let mut message =
        v2::parse("MSH|^~\\&|A||||1||ADT^A01|1|P|2.5\rPID|1||||SMITH").expect("parses");
    let mut patient = Patient::from_hl7(&message).expect("reads");
    patient.family.push('E');
    patient.to_hl7(&mut message).expect("writes");
    assert!(message.to_er7().ends_with("SMITHE"));
}

#[cfg(feature = "derive-v3")]
#[test]
fn the_v3_derive_resolves_through_the_wrapper() {
    use hl7::v3::FromElement;

    #[derive(FromElement)]
    #[element(crate = hl7::v3)]
    struct Author {
        #[element("classCode")]
        class_code: String,
    }

    let element = v3::xml::parse(r#"<author classCode="ASSIGNED"/>"#).expect("parses");
    let author = Author::from_element(&element).expect("reads");
    assert_eq!(author.class_code, "ASSIGNED");
}

/// `full` adds features and weakens nothing: MLLP framing stays strict unless
/// `mllp-noncompliance` is named.
#[test]
fn full_leaves_mllp_framing_strict() {
    let manifest = include_str!("../Cargo.toml");
    let (_, full) = manifest
        .split_once("\nfull = [")
        .expect("has a full feature");
    let (full, _) = full.split_once(']').expect("the list ends");
    assert!(full.contains("\"cli\""), "{full}");
    assert!(full.contains("\"mllp-clock\""), "{full}");
    assert!(!full.contains("mllp-noncompliance"), "{full}");
}
