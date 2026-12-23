//! No input makes redaction panic, and nothing comes out that the
//! specification does not allow, as `tests/oracle` judges it.

#![no_main]

use hl7_2_redact::{Policy, Unrecognised, redact};
use libfuzzer_sys::fuzz_target;

#[path = "../../tests/oracle/mod.rs"]
mod oracle;

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else {
        return;
    };
    oracle::check(text, &redact(text));

    // Give the fuzzer a readable header, so it spends its time on the rest.
    for header in ["MSH|^~\\&|", "BHS|^~\\&|LAB\r"] {
        let message = format!("{header}{text}");
        oracle::check(&message, &redact(&message));
    }

    let refuse = Policy::accept_all()
        .reject("PID", [5])
        .on_unrecognised(Unrecognised::Refuse);
    if let Err(refused) = refuse.try_redact(text) {
        assert_eq!(refused.payload_length(), text.len());
    }
});
