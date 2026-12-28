//! The `hl7` binary. Everything it does is in the library, [`hl7_cli::run`].
#![forbid(unsafe_code)]

fn main() -> std::process::ExitCode {
    hl7_cli::run()
}
