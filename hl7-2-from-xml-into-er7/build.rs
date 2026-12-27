// Git with core.symlinks=false checks the link out as a one-line path.
// Cargo packages contain the actual source and never need the sibling.
#![forbid(unsafe_code)]

fn main() -> std::io::Result<()> {
    println!("cargo::rustc-check-cfg=cfg(escape_link_as_text)");
    println!("cargo::rerun-if-changed=src/escape.rs");
    let source = std::fs::read_to_string("src/escape.rs")?;
    if source.trim() == "../../hl7-2-from-json-into-er7/src/escape.rs" {
        println!("cargo::rustc-cfg=escape_link_as_text");
    }
    Ok(())
}
