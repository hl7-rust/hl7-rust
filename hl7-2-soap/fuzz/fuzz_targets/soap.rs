//! Reading a request or a response is total, and the correlated reader never
//! accepts what the plain one refuses (spec §6.1).

#![no_main]

use hl7_2_soap::response::{evaluate, evaluate_correlated, evidence};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &str| {
    if let Ok(envelope) = hl7_2_soap::parse(data) {
        let _ = envelope.header();
        let _ = envelope.body();
        if let Ok(payload) = envelope.payload() {
            // An accepted ER7 operation always holds text to read (spec §4).
            let is_operation = payload.local_name() == hl7_2_soap::message::OPERATION;
            assert_eq!(hl7_2_soap::message::er7(payload).is_some(), is_operation);
        }
    }
    let found = evidence(data);
    for status in [200, 500] {
        let plain = evaluate(status, data);
        let id = found.control_id.as_deref().unwrap_or("1");
        if evaluate_correlated(status, data, id).is_accepted() {
            assert!(plain.is_accepted());
            assert!(found.code.is_some());
        }
    }
});
