//! Loads dictionaries generated from a local NHS Wales corpus.
//!
//! The corpus is not part of this repository and is not public, so the test is
//! ignored by default: it is reported as not run, rather than passing without
//! having looked at anything. Point `HL7_2_NHS_DICTIONARIES` at a directory of
//! `<flow>/dictionary.json` files and run
//! `cargo test -p hl7-core nhs_dictionaries -- --ignored`. Asked to run without
//! a corpus, it fails.

use std::fs;
use std::path::PathBuf;

/// Where the corpus lives.
fn corpus() -> PathBuf {
    let path = std::env::var_os("HL7_2_NHS_DICTIONARIES")
        .map(PathBuf::from)
        .expect("set HL7_2_NHS_DICTIONARIES to a dictionary corpus");
    assert!(path.is_dir(), "HL7_2_NHS_DICTIONARIES is not a directory");
    path
}

#[test]
#[ignore = "needs a private corpus: set HL7_2_NHS_DICTIONARIES"]
fn nhs_dictionaries_load() {
    let root = corpus();
    let mut loaded = 0;
    for flow in ["chemo", "mosaiq", "paris", "phw", "pims", "wds"] {
        let file = root.join(flow).join("dictionary.json");
        if !file.is_file() {
            eprintln!("skipping {flow}: no {}", file.display());
            continue;
        }
        let text = fs::read_to_string(&file).unwrap();
        let dictionary = hl7_core::v2::Dictionary::from_json(&text, flow)
            .unwrap_or_else(|e| panic!("{flow}: {e}"));
        let structures: Vec<_> = dictionary.structure_ids().collect();
        println!(
            "{flow}: version={:?} types={} segments={} structures={:?} PID-3={:?} card(PID,3)={:?} card(MSH,7)={:?}",
            dictionary.version(),
            dictionary.type_names().count(),
            dictionary.segment_names().count(),
            structures,
            dictionary.field_type("PID", 3),
            dictionary.field_cardinality("PID", 3),
            dictionary.field_cardinality("MSH", 7),
        );
        assert!(!structures.is_empty(), "{flow}: no structures");
        loaded += 1;
    }
    assert!(loaded > 0, "no dictionary under any known flow directory");
}
