//! A change detector for the bundled dictionaries' field and component types.
//!
//! `field_types.snapshot` is a copy of the tables as they stand, taken from the
//! tables themselves. It is **not** independent evidence that any type is
//! right: it only makes a change to one visible, so that it is made on
//! purpose and reviewed. Checking the types against HL7® schemas is a
//! separate, open task.
//!
//! After an intended change, rewrite the snapshot with
//! `HL7_UPDATE_FIELD_TYPES=1 cargo test -p hl7-core field_types` and review
//! the difference.

use std::collections::BTreeSet;
use std::fmt::Write;

use hl7_core::v2::{Dictionary, Version};

/// One line for each segment and composite type of `dictionary`, as
/// `segment PID SI CX ...`.
fn lines(dictionary: &Dictionary) -> BTreeSet<String> {
    let segments = dictionary.segment_names().map(|name| {
        let types = dictionary.segment_fields(name).unwrap();
        format!("segment {name} {}", types.join(" "))
    });
    let types = dictionary.type_names().map(|name| {
        let components = dictionary.composite_components(name).unwrap();
        format!("type {name} {}", components.join(" "))
    });
    segments.chain(types).collect()
}

/// Release 2.5 in full, then for every other release the lines it adds
/// (`+`) and drops (`-`) relative to 2.5.
fn render() -> String {
    let base = lines(&Version::V2_5.dictionary().unwrap());
    let mut out = String::new();
    for line in &base {
        writeln!(out, "2.5 {line}").unwrap();
    }
    for &version in hl7_core::v2::version::ALL {
        let release = lines(&version.dictionary().unwrap());
        for line in base.difference(&release) {
            writeln!(out, "{version} -{line}").unwrap();
        }
        for line in release.difference(&base) {
            writeln!(out, "{version} +{line}").unwrap();
        }
    }
    out
}

#[test]
fn bundled_field_types_change_only_on_purpose() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/main/field_types.snapshot"
    );
    let actual = render();
    if std::env::var_os("HL7_UPDATE_FIELD_TYPES").is_some() {
        std::fs::write(path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(path)
        .unwrap_or_default()
        .replace('\r', "");
    let was: BTreeSet<&str> = expected.lines().collect();
    let is: BTreeSet<&str> = actual.lines().collect();
    let removed: Vec<_> = was.difference(&is).collect();
    let added: Vec<_> = is.difference(&was).collect();
    assert!(
        expected == actual,
        "the bundled types differ from tests/main/field_types.snapshot\n\
         no longer true: {removed:#?}\nnot in the snapshot: {added:#?}"
    );
}
