//! Integration tests: the `hl7` command's contract (`spec/index.md`),
//! through the built binary. Each module holds one subcommand's tests,
//! most of them moved here with the command line from the library crate
//! that used to ship it.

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

#[path = "main/er7_to_json.rs"]
mod er7_to_json;
#[path = "main/er7_to_xml.rs"]
mod er7_to_xml;
#[path = "main/generate.rs"]
mod generate;
#[path = "main/json_to_er7.rs"]
mod json_to_er7;
#[path = "main/top_level.rs"]
mod top_level;
#[path = "main/v2.rs"]
mod v2;
#[path = "main/xml_to_er7.rs"]
mod xml_to_er7;
#[path = "main/xsd_to_dictionary.rs"]
mod xsd_to_dictionary;

/// The `hl7` binary, with `subcommand` (e.g. `["convert", "er7-to-json"]`)
/// as its first arguments.
pub fn hl7(subcommand: &[&str]) -> std::process::Command {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_hl7"));
    command.args(subcommand);
    command
}
