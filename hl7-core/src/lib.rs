//! The logic behind the `hl7` crate: one module per Health Level Seven
//! (HL7®) standard, each behind a feature, both on by default.
//!
//! - `v2` — HL7 v2, releases 2.1 through 2.9.
//! - `v3` — HL7 v3: the Reference Information Model and the message
//!   envelope built from it. A foundation, not a full implementation.
//!
//! Most users want the `hl7` crate, which re-exports these as `hl7::v2` and
//! `hl7::v3` and adds the rest of the workspace by feature.
//!
//! # Trademarks
//!
//! HL7®, and FHIR® are the registered trademarks of Health Level Seven
//! International and their use of these trademarks does not constitute an
//! endorsement by HL7.

#![forbid(unsafe_code)]
#![warn(missing_docs, clippy::pedantic)]

#[cfg(feature = "v2")]
pub mod v2;
#[cfg(feature = "v3")]
pub mod v3;
