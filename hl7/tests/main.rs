//! Each feature re-exports its crate: these fail to compile if one does not.
#![allow(unused_imports, reason = "importing a re-export is the check")]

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

/// The fake generator's messages are the wrapper's own `v2` messages.
#[cfg(all(feature = "fake", feature = "v2"))]
#[test]
fn a_fake_message_is_a_v2_message() {
    let message: v2::Message = hl7::fake::Generator::new(1, v2::Version::V2_5)
        .message(hl7::fake::Kind::AdtA01)
        .expect("builds");
    assert_eq!(message.structure_id(), "ADT_A01");
}
