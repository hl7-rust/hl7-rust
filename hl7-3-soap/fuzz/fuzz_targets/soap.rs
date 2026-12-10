//! Reading a request or a response is total, and the correlated reader never
//! accepts what the plain one refuses (spec §6.1).

#![no_main]

use hl7_3_soap::response::{
    evaluate, evaluate_correlated, evaluate_correlated_with_root, evidence,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &str| {
    if let Ok(envelope) = hl7_3_soap::parse(data) {
        let _ = envelope.header();
        let _ = envelope.body();
        let _ = envelope.payload();
    }
    let found = evidence(data);
    for status in [200, 500] {
        let plain = evaluate(status, data);
        let id = found.control_id.as_deref().unwrap_or("1");
        if evaluate_correlated(status, data, id).is_accepted() {
            assert!(plain.is_accepted());
            assert!(found.code.is_some());
        }
        let root = found.control_id_root.as_deref().unwrap_or("1.2.3");
        if evaluate_correlated_with_root(status, data, root, found.control_id.as_deref())
            .is_accepted()
        {
            assert!(plain.is_accepted());
            assert!(found.code.is_some());
        }
    }
});
