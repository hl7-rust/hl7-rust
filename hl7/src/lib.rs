//! Health Level Seven (HL7®) for Rust.
//!
//! HL7 is not one standard but a family of them, and they have little in
//! common beyond the name and the problem: v2 is delimited text, v3 is
//! XML, the HL7® FHIR® standard is resources over HTTP. So this crate is
//! organized by standard, one module each, and the module you want is the
//! version your senders speak:
//!
//! - `v2` — HL7 v2, releases 2.1 through 2.9. The format most healthcare
//!   data still moves in.
//! - `v3` — HL7 v3: the Reference Information Model, and the
//!   three-level message envelope built from it. A foundation, not a full
//!   implementation — see that module's own documentation for scope.
//!
//! ## Features
//!
//! `v2` and `v3` are on by default; everything else is opt-in.
//!
//! | Feature | Adds |
//! | ------- | ---- |
//! | `v2`, `v3` | `hl7::v2`, `hl7::v3` |
//! | `derive` | `#[derive(FromHl7, ToHl7)]`, for v2 |
//! | `derive-v3` | `#[derive(FromElement)]`, for v3 |
//! | `cli` | `hl7::cli`: the `hl7` command, as a library |
//! | `fake` | `hl7::fake`: synthetic test messages |
//! | `mllp`, `mllp-clock`, `mllp-noncompliance` | `hl7::mllp` and its options |
//! | `redact` | `hl7::redact`: mask a message before logging it |
//! | `soap-v2`, `soap-v3` | `hl7::soap_v2`, `hl7::soap_v3` |
//! | `convert` | `hl7::convert`: ER7 to and from JSON and XML |
//! | `dictionary` | `hl7::dictionary`: XSD to JSON dictionary |
//! | `serde` | `hl7::serde`, for whichever of `v2` and `v3` are on |
//! | `full` | all of the above, except `mllp-noncompliance` |
//!
//! `mllp-noncompliance` makes `hl7::mllp` read frames leniently by default,
//! which can cut a message short without an error. Turn it on by name, or
//! better, use `Tolerance::lenient()` for the one sender that needs it.
//!
//! ```
//! # #[cfg(feature = "v2")]
//! # fn main() -> Result<(), hl7::v2::Error> {
//! use hl7::v2;
//!
//! let message = v2::parse("MSH|^~\\&|LAB||EPIC||20240101||ORU^R01|1|P|2.5\r\
//!                          PID|1||241900||SMITH^JOHN")?;
//! assert_eq!(message.structure_id(), "ORU_R01");
//! assert_eq!(message.get("PID-5.1")?.as_deref(), Some("SMITH"));
//! # Ok(())
//! # }
//! # #[cfg(not(feature = "v2"))]
//! # fn main() {}
//! ```
//!
//! Each module is its own crate underneath — `hl7::v2` is the `hl7-core`
//! crate, `hl7::v3` is `hl7-core`, both re-exported here — so a caller who
//! wants only one standard can depend on that crate directly instead of
//! this umbrella:
//!
//! ```toml
//! [dependencies]
//! hl7-core = "0.2"
//! ```
//!
//! When using `#[derive(FromHl7)]` / `#[derive(ToHl7)]` through this umbrella
//! crate (`hl7 = { version = "0.11", features = ["derive"] }`), annotate the
//! struct with `#[hl7(crate = hl7::v2)]` so generated paths resolve through
//! `hl7::v2` rather than a direct `::hl7_core::v2` dependency. For
//! `#[derive(FromElement)]` (feature `derive-v3`), that is
//! `#[element(crate = hl7::v3)]`.
//!
//! Nothing lives at the root but the modules. A name that means one thing
//! in v2 means another in FHIR — a "message", a "segment", a "code" — and
//! flattening them into one namespace would only invite mixing them up.
//!
//! Serde support is opt-in: without the `serde` feature, neither this crate
//! nor the crates behind `v2` and `v3` depend on `serde`.
//!
//! See `hl7::v2` for everything HL7 v2, and `hl7-core`'s `spec/index.md` for the
//! normative specification of it.
//!
//! # Trademarks
//!
//! HL7®, and FHIR® are the registered trademarks of Health Level Seven
//! International and their use of these trademarks does not constitute an
//! endorsement by HL7.

// No `unsafe` anywhere in this crate, enforced rather than merely true:
// `forbid` cannot be lifted by an `allow` further down, so this is a
// property a reviewer can rely on without reading the sources. See
// SECURITY.md.
#![forbid(unsafe_code)]
#![warn(missing_docs, clippy::pedantic)]

#[cfg(feature = "v2")]
pub use hl7_core::v2;
#[cfg(feature = "v3")]
pub use hl7_core::v3;

#[cfg(feature = "mllp")]
pub use hl7_2_mllp as mllp;
#[cfg(feature = "redact")]
pub use hl7_2_redact as redact;
#[cfg(feature = "soap-v2")]
pub use hl7_2_soap as soap_v2;
#[cfg(feature = "soap-v3")]
pub use hl7_3_soap as soap_v3;
#[cfg(feature = "cli")]
pub use hl7_cli as cli;
#[cfg(feature = "fake")]
pub use hl7_fake as fake;
#[cfg(feature = "serde")]
pub use serde_hl7 as serde;

/// Conversion between HL7 v2's encodings.
#[cfg(feature = "convert")]
pub mod convert {
    pub use hl7_2_from_er7_into_json as er7_to_json;
    pub use hl7_2_from_er7_into_xml as er7_to_xml;
    pub use hl7_2_from_json_into_er7 as json_to_er7;
    pub use hl7_2_from_xml_into_er7 as xml_to_er7;
}

#[cfg(feature = "dictionary")]
pub use hl7_2_from_xsd_into_json_dictionary as dictionary;
