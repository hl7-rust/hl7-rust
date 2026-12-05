//! Deserializing untrusted JSON is total, and what is accepted serializes to
//! something that is accepted again, unchanged.

#![no_main]

use libfuzzer_sys::fuzz_target;
use serde::{Serialize, de::DeserializeOwned};
use serde_hl7_v2::{Diagnostic, Message, Node, Strict, Version};

fn stable<T: Serialize + DeserializeOwned>(data: &[u8]) {
    let Ok(value) = serde_json::from_slice::<T>(data) else {
        return;
    };
    let written = serde_json::to_string(&value).expect("serializes");
    let again: T = serde_json::from_str(&written).expect("reads back");
    assert_eq!(serde_json::to_string(&again).expect("serializes"), written);
}

fuzz_target!(|data: &[u8]| {
    stable::<Message>(data);
    stable::<Node>(data);
    stable::<Diagnostic>(data);
    stable::<Version>(data);
    let _ = serde_json::from_slice::<Strict<Message>>(data);
});
