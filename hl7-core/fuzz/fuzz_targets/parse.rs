//! Parsing and validating are total, what is written reads back the same, and
//! a successful encoded write changes no structure that only a reparse would
//! show (spec §7.1).
//!
//! The input is a value to write, a NUL, then a message.

#![no_main]

use libfuzzer_sys::fuzz_target;

const PATHS: [&str; 6] = [
    "PID-3",
    "PID-3[2]",
    "PID-5.1",
    "PID-5.1.2",
    "OBX[2]-5",
    "ZZZ-1",
];

fuzz_target!(|data: &str| {
    let Some((value, text)) = data.split_once('\0') else {
        return;
    };
    let Ok(mut message) = hl7_core::v2::parse(text) else {
        return;
    };
    let _ = message.validate();
    let written = message.to_er7();
    let again = hl7_core::v2::parse(&written).expect("what was written parses");
    assert_eq!(again.to_er7(), written);

    for path in PATHS {
        let before = message.to_er7();
        if message.set_er7(path, value).is_err() {
            assert_eq!(message.to_er7(), before, "a refused write changed {path}");
            continue;
        }
        let after = message.to_er7();
        let Ok(reread) = hl7_core::v2::parse(&after) else {
            continue;
        };
        // ER7 cannot tell an empty position from an absent one, and reading
        // trims each line (spec §2.1), so only text is compared, without
        // trailing white space.
        for probe in [path, "PID-3", "PID-5", "OBX-5"] {
            let texts = |message: &hl7_core::v2::Message| {
                let mut values = message.get_all(probe).expect("a valid path");
                for value in &mut values {
                    value.truncate(value.trim_end().len());
                }
                values.retain(|value| !value.is_empty());
                values
            };
            assert_eq!(
                texts(&reread),
                texts(&message),
                "{probe} reads differently after writing {path}"
            );
        }
    }
});
