//! Read one synthetic ER7 message for the website inspector. The output
//! contains the decoded values, so never supply real patient data.
#![forbid(unsafe_code)]

use hl7_core::v2::{self, Error};
use serde_hl7_v2::Node;
use std::io::{self, Read};

const LIMIT: usize = 16 * 1024;

fn inspect(text: &str) -> Result<(&'static str, Node), &'static str> {
    if text.len() > LIMIT {
        return Err("Use a message of at most 16 KiB.");
    }
    let message = v2::parse(text).map_err(|error| match error {
        Error::MissingVersion | Error::BadVersion(_) => "Check the version in MSH-12.",
        Error::BadMshHeader(_) => "Check the delimiters in MSH-1 and MSH-2.",
        _ => "Start the message with an MSH header.",
    })?;
    if message
        .segments()
        .skip(1)
        .any(|s| matches!(s.name.as_str(), "MSH" | "FHS" | "BHS" | "BTS" | "FTS"))
    {
        return Err("Inspect one message at a time, without batch envelopes.");
    }
    if message.segments().any(|s| s.name.len() > 16) {
        return Err("Use segment names of at most 16 bytes.");
    }
    let tree = message.tree_with_options(false);
    if tree.descendants().count() >= 1024 {
        return Err("Use a smaller message with at most 1,024 tree nodes.");
    }
    Ok((message.version().as_str(), Node(tree)))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = String::new();
    io::stdin().take(16_385).read_to_string(&mut input)?;
    match inspect(&input) {
        Ok(result) => serde_json::to_writer(io::stdout().lock(), &result)?,
        Err(reason) => serde_json::to_writer(io::stdout().lock(), reason)?,
    }
    Ok(())
}
