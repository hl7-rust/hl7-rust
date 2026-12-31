//! Mask an HL7® v2 message before it is logged.
//!
//! An HL7 v2 message is almost entirely patient detail, and a log is read by
//! more people, and kept for longer, than the message store. This crate goes
//! between them: it keeps the message's shape and its routing fields, and
//! replaces everything else with `***`.
//!
//! ```
//! use hl7_2_redact::redact;
//!
//! let message = "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000|KEY|ORU^R01|MSG42|P|2.5\r\
//!                PID|1||241900^^^ACME||SMITH^JOHN||19700101|M\r\
//!                NTE|1||first line\nSMITH, John DOB 01/01/1970";
//!
//! assert_eq!(
//!     redact(message),
//!     "MSH|^~\\&|LAB|ACME|EHR|CLINIC|20260814080000|***|ORU^R01|***|P|2.5\r\
//!      PID|***||***||***||***|***\r\
//!      NTE|***||***\r\
//!      ***"
//! );
//! ```
//!
//! # What is kept
//!
//! Every field is either **accepted**, so it is kept, or **rejected**, so a
//! mask replaces it. A [`Policy`] decides which: it has a default, and
//! exceptions you name.
//!
//! | | By default | You name | Use when |
//! |---|---|---|---|
//! | [`Policy::routing_metadata`] | rejects | nothing | logging a message; what [`redact`] uses |
//! | [`Policy::reject_all`] | rejects | what to accept | you want to choose what is kept |
//! | [`Policy::accept_all`] | accepts | what to reject | the message is already known to be safe |
//!
//! Prefer a policy that rejects by default. When a sender adds a field nobody
//! expected, that policy masks it, and the other publishes it.
//!
//! ```
//! use hl7_2_redact::Policy;
//!
//! let policy = Policy::routing_metadata().accept("EVN", [1]);
//! assert_eq!(
//!     policy.redact("MSH|^~\\&|LAB\rEVN|A01|20260814080000"),
//!     "MSH|^~\\&|LAB\rEVN|A01|***"
//! );
//! ```
//!
//! # A line is not always a segment
//!
//! A line break inside a free-text field makes the rest of the note look like
//! a new segment, with the text where the segment's name should be. So a name
//! is kept only when HL7 defines it ([`is_standard_segment_name`]) or the
//! policy names it. Name your own Z-segments with
//! [`Policy::keep_segment_name`].
//!
//! # A message that cannot be read
//!
//! JSON, a truncated frame, or a header whose delimiters make no sense is
//! masked whole, because nothing is known about what it holds. So is a header
//! line that holds a control character. [`Unrecognised`] changes that, and
//! [`Policy::try_redact`] reports it.
//!
//! Only `\r` and `\n` end a line. A field that holds a control character or a
//! line separator, or that ends in a segment name after a space or a `\r`
//! written as text, is masked, and so is the rest of its line.
//!
//! # What this is not
//!
//! **It does not de-identify.** It edits by position. A field a policy accepts
//! is kept whatever the sender put in it, and whether the result is anonymous
//! is a judgement for a person to make. To replace patient identifiers and
//! keep a usable message, see
//! [`er7-redact`](https://crates.io/crates/er7-redact).
//!
//! The crate has no dependencies, and no input makes it panic.
//!
//! # Trademarks
//!
//! HL7®, and FHIR® are the registered trademarks of Health Level Seven
//! International and their use of these trademarks does not constitute an
//! endorsement by HL7.

#![forbid(unsafe_code)]
#![warn(missing_docs, clippy::pedantic)]

mod policy;
mod segments;

pub use policy::{
    DEFAULT_MASK, Disposition, Policy, ROUTING_METADATA_MSH_FIELDS, Refusal, Refused, Unrecognised,
    redact, separator_of,
};
pub use segments::is_standard_segment_name;
