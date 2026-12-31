//! What a SOAP body is carrying, and how to read it.
//!
//! HL7® travels over SOAP in two shapes, and an interface picks one:
//!
//! - **As v2.xml.** The body holds the message's own elements, so the
//!   payload element is named for the message structure
//!   (`<ADT_A05>...</ADT_A05>`). Everything is addressable as XML, which is
//!   why a receiver can validate it against the published schemas.
//! - **As ER7 in a wrapper.** The body holds an operation element with a
//!   single text child carrying the pipe-delimited message, escaped
//!   (`<SendHL7Message><hl7Message>MSH|^~\&amp;|...</hl7Message></SendHL7Message>`).
//!   Nothing inside is addressable; the receiver parses the text.
//!
//! Each has exactly this one form, which is the one [`crate::wsdl`] describes;
//! [`crate::Envelope::payload`] refuses any other.
//!
//! This module reads both, and writes the second. It deliberately does not
//! convert between v2.xml and ER7 — that is what
//! `hl7-2-from-xml-into-er7` and its sibling are for, and a transport
//! crate that also converted formats would be two crates.

use crate::fault::{Fault, SOAP_NS};
use crate::xml::{self, Element};
use std::fmt::Write;

/// The element name the ER7 carriage wraps a message in.
pub const OPERATION: &str = "SendHL7Message";

/// The element name holding the ER7 text.
pub const ER7_ELEMENT: &str = "hl7Message";

/// The message structure a v2.xml payload declares, which is its element
/// name: `ADT_A05` for `<ADT_A05>`.
#[must_use]
pub fn structure_id(payload: &Element) -> &str {
    payload.local_name()
}

/// MSH-10, the message control ID, from a v2.xml payload.
#[must_use]
pub fn control_id(payload: &Element) -> Option<&str> {
    payload.text_at(&["MSH", "MSH.10"])
}

/// The assigning authority a v2.xml payload comes from.
///
/// Tried in the order an interface agreement usually states them: the
/// sending application, then the sending facility, then the authority on
/// the patient identifier. The first that carries a value wins — a message
/// that names none of them cannot be attributed to a system, which is a
/// question of authorization rather than of formatting.
#[must_use]
pub fn assigning_authority(payload: &Element) -> Option<&str> {
    payload
        .text_at(&["MSH", "MSH.3", "HD.1"])
        .or_else(|| payload.text_at(&["MSH", "MSH.4", "HD.1"]))
        .or_else(|| payload.text_at(&["PID", "PID.3", "CX.4", "HD.1"]))
}

/// The ER7 text a payload carries, when the interface uses that carriage.
///
/// Only [`OPERATION`] holding one [`ER7_ELEMENT`] with text, and nothing else,
/// is that carriage. Anything else is `None`.
///
/// The text is trimmed. XML does not preserve the difference between a
/// sender's trailing segment terminator and a serializer's indentation —
/// both are whitespace in a text node — so a reader cannot honour one
/// without inventing the other. Trimming is safe because an ER7 parser
/// accepts a final segment with or without its terminator; what it must
/// not do is see a stray newline as the start of a segment.
#[must_use]
pub fn er7(payload: &Element) -> Option<&str> {
    let [message] = payload.children.as_slice() else {
        return None;
    };
    let text = message.text.trim();
    let one_form = payload.local_name() == OPERATION
        && payload.text.trim().is_empty()
        && message.local_name() == ER7_ELEMENT
        && message.children.is_empty()
        && !text.is_empty();
    one_form.then_some(text)
}

/// Refuse a payload in neither of the two forms, before anything reads it as
/// one of them. The reasons are fixed, so they never quote the message.
pub(crate) fn check_form(payload: &Element) -> Result<(), Fault> {
    if payload.local_name() == OPERATION {
        if er7(payload).is_none() {
            return Err(Fault::client(format!(
                "{OPERATION} must hold one {ER7_ELEMENT} element with the ER7 text. A v2.xml message goes directly in the SOAP Body."
            )));
        }
    } else if payload.child(ER7_ELEMENT).is_some() || !payload.text.trim().is_empty() {
        return Err(Fault::client(format!(
            "ER7 text must be in {ER7_ELEMENT} inside {OPERATION}."
        )));
    }
    Ok(())
}

/// Wrap an ER7 message in a request envelope, in the default target namespace
/// ([`crate::wsdl::TARGET_NS`]).
///
/// The message is escaped, because ER7 uses `&` as its subcomponent
/// separator and would otherwise close the document early. A character XML
/// cannot carry, such as a form feed, is written as the message's own hex
/// escape (`\X0C\`), which an ER7 reader turns back into the character.
///
/// ```
/// let envelope = hl7_2_soap::message::wrap_er7("MSH|^~\\&|APP||||1||ADT^A01|9|P|2.5");
/// let parsed = hl7_2_soap::parse(&envelope)?;
/// let payload = parsed.payload()?;
/// assert_eq!(
///     hl7_2_soap::message::er7(payload),
///     Some("MSH|^~\\&|APP||||1||ADT^A01|9|P|2.5"),
/// );
/// # Ok::<(), hl7_2_soap::Fault>(())
/// ```
#[must_use]
pub fn wrap_er7(er7_text: &str) -> String {
    wrap_er7_in(er7_text, crate::wsdl::TARGET_NS)
}

/// [`wrap_er7`] in the target namespace the receiver's WSDL names, which a
/// strict receiver matches on.
///
/// ```
/// let envelope = hl7_2_soap::message::wrap_er7_in("MSH|^~\\&|APP", "urn:example:hl7");
/// assert!(envelope.contains(r#"<SendHL7Message xmlns="urn:example:hl7">"#));
/// ```
#[must_use]
pub fn wrap_er7_in(er7_text: &str, target_namespace: &str) -> String {
    format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            r#"<soapenv:Envelope xmlns:soapenv="{}">"#,
            "<soapenv:Header/>",
            "<soapenv:Body>",
            r#"<{} xmlns="{}"><{}>{}</{}></{}>"#,
            "</soapenv:Body>",
            "</soapenv:Envelope>",
        ),
        SOAP_NS,
        OPERATION,
        xml::escape(target_namespace),
        ER7_ELEMENT,
        xml::escape(&hex_escaped(er7_text)).replace('\r', "&#xD;"),
        ER7_ELEMENT,
        OPERATION,
    )
}

/// `er7_text` with each character XML cannot carry as an HL7 hex escape of its
/// UTF-8 bytes. Text with no header to declare an escape character is left
/// as it is, and `xml::escape` replaces such characters.
fn hex_escaped(er7_text: &str) -> String {
    let header = ["MSH", "FHS", "BHS"]
        .iter()
        .find_map(|name| er7_text.strip_prefix(name))
        .unwrap_or_default();
    // The field separator, then the component, repetition, and escape
    // characters: a header may stop before the last.
    let escape = header
        .chars()
        .nth(3)
        .filter(|escape| !escape.is_alphanumeric() && !header.starts_with(*escape));
    let Some(escape) = escape else {
        return er7_text.to_string();
    };
    let mut out = String::with_capacity(er7_text.len());
    for character in er7_text.chars() {
        if matches!(character, '\0'..='\u{8}' | '\u{B}' | '\u{C}' | '\u{E}'..='\u{1F}' | '\u{FFFE}' | '\u{FFFF}')
        {
            out.push(escape);
            out.push('X');
            for byte in character.to_string().bytes() {
                // Writing to a `String` cannot fail.
                let _ = write!(out, "{byte:02X}");
            }
            out.push(escape);
        } else {
            out.push(character);
        }
    }
    out
}

/// Check a v2.xml payload against what this interface accepts.
///
/// Both lists come from the interface agreement, not from HL7: a receiver
/// accepts the structures it was built for, from the systems it was told
/// about. An empty list means "no restriction", which is what a receiver
/// with nothing configured has to assume.
///
/// # Errors
///
/// A `Client.Validation` fault (HTTP 400) when the structure is not one the
/// interface accepts, or when authorities are restricted and the payload
/// names none. A `Client.Authorization` fault (HTTP 403) when it names one
/// that is not permitted — a different status because it is a different
/// problem, and the sender should not retry either.
///
/// The fault's reason quotes the payload's element name, or the authority it
/// claims. Treat the reason as message content when logging.
pub fn check(
    payload: &Element,
    allowed_structures: &[String],
    allowed_authorities: &[String],
) -> Result<(), Fault> {
    let structure = structure_id(payload);
    if !allowed_structures.is_empty() && !allowed_structures.iter().any(|a| a == structure) {
        return Err(Fault::validation(format!(
            "Unsupported HL7 message structure '{structure}'. Allowed values: {}",
            listed(allowed_structures)
        )));
    }
    if !allowed_authorities.is_empty() {
        let authority = assigning_authority(payload).ok_or_else(|| {
            Fault::validation("Unable to determine assigning authority from payload.")
        })?;
        if !allowed_authorities.iter().any(|a| a == authority) {
            return Err(Fault::authorization(format!(
                "Assigning authority '{authority}' is not authorised."
            )));
        }
    }
    Ok(())
}

/// Allowed values, in order, for an error message.
fn listed(values: &[String]) -> String {
    let mut sorted: Vec<&str> = values.iter().map(String::as_str).collect();
    sorted.sort_unstable();
    sorted.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    fn payload_of(xml_text: &str) -> Element {
        parse(xml_text).unwrap().payload().unwrap().clone()
    }

    #[test]
    fn a_character_xml_cannot_carry_is_hex_escaped_in_er7() {
        let sent = "MSH|^~\\&|A\rNTE|1||page\u{C}two\u{FFFE}\tend";
        let payload = payload_of(&wrap_er7(sent));
        assert_eq!(
            er7(&payload),
            Some("MSH|^~\\&|A\rNTE|1||page\\X0C\\two\\XEFBFBE\\\tend")
        );
        // The message's own escape character, not always a backslash.
        let payload = payload_of(&wrap_er7("MSH|^~!&|A\u{1}"));
        assert_eq!(er7(&payload), Some("MSH|^~!&|A!X01!"));
        // With no escape character declared, the document is still XML.
        for sent in ["MSH|^~|A\u{1}", "note\u{1}"] {
            let envelope = wrap_er7(sent);
            assert!(!envelope.contains('\u{1}'), "{envelope}");
            assert!(envelope.contains('\u{FFFD}'), "{envelope}");
        }
    }

    #[test]
    fn only_a_structure_rejection_lists_the_allowed_values_in_sorted_order() {
        let payload = payload_of(V2XML);
        let structures = vec!["ZZZ_Z01".to_string(), "ADT_A01".to_string()];
        let fault = check(&payload, &structures, &[]).unwrap_err();
        assert!(
            fault.reason.contains("Allowed values: ADT_A01, ZZZ_Z01"),
            "{}",
            fault.reason
        );
        let authorities = vec!["ZED".to_string(), "ACME".to_string()];
        let fault = check(&payload, &[], &authorities).unwrap_err();
        assert!(!fault.reason.contains("ACME, ZED"), "{}", fault.reason);
    }

    const V2XML: &str = r#"<Envelope><Body>
        <ADT_A05>
          <MSH><MSH.3><HD.1>252</HD.1></MSH.3><MSH.10>CTRL7</MSH.10></MSH>
          <PID><PID.3><CX.4><HD.1>NHS</HD.1></CX.4></PID.3></PID>
        </ADT_A05></Body></Envelope>"#;

    #[test]
    fn reads_a_v2xml_payload() {
        let payload = payload_of(V2XML);
        assert_eq!(structure_id(&payload), "ADT_A05");
        assert_eq!(control_id(&payload), Some("CTRL7"));
        assert_eq!(assigning_authority(&payload), Some("252"));
    }

    #[test]
    fn falls_through_to_the_facility_then_the_patient_identifier() {
        let from_facility = payload_of(
            r#"<Envelope><Body><ADT_A05><MSH><MSH.4><HD.1>FAC</HD.1></MSH.4></MSH></ADT_A05></Body></Envelope>"#,
        );
        assert_eq!(assigning_authority(&from_facility), Some("FAC"));

        let from_pid = payload_of(
            r#"<Envelope><Body><ADT_A05><PID><PID.3><CX.4><HD.1>NHS</HD.1></CX.4></PID.3></PID></ADT_A05></Body></Envelope>"#,
        );
        assert_eq!(assigning_authority(&from_pid), Some("NHS"));

        let from_nowhere = payload_of(r#"<Envelope><Body><ADT_A05/></Body></Envelope>"#);
        assert_eq!(assigning_authority(&from_nowhere), None);
    }

    #[test]
    fn er7_has_one_form_and_any_other_is_refused() {
        let wrapped = payload_of(&wrap_er7("MSH|^~\\&|A|B"));
        assert_eq!(er7(&wrapped), Some("MSH|^~\\&|A|B"));
        // A v2.xml payload is not ER7 carriage, and is not refused.
        assert_eq!(er7(&payload_of(V2XML)), None);

        for (body, reason) in [
            // A v2.xml message in the ER7 operation, alone or in its element.
            ("<SendHL7Message><ADT_A05/></SendHL7Message>", "directly"),
            (
                "<SendHL7Message><hl7Message>MSH|<ADT_A05/></hl7Message></SendHL7Message>",
                "directly",
            ),
            // No message, two messages, or text beside the message.
            ("<SendHL7Message/>", "must hold one"),
            (
                "<SendHL7Message><hl7Message> </hl7Message></SendHL7Message>",
                "must hold one",
            ),
            (
                "<SendHL7Message><hl7Message>MSH|1</hl7Message><hl7Message>MSH|2</hl7Message></SendHL7Message>",
                "must hold one",
            ),
            (
                "<SendHL7Message>MSH|1<hl7Message>MSH|2</hl7Message></SendHL7Message>",
                "must hold one",
            ),
            ("<SendHL7Message>MSH|1</SendHL7Message>", "must hold one"),
            // The right text under the wrong element.
            ("<Anything>MSH|1</Anything>", "inside SendHL7Message"),
            (
                "<sendMessage><hl7Message>MSH|1</hl7Message></sendMessage>",
                "inside SendHL7Message",
            ),
        ] {
            let envelope = parse(&format!("<Envelope><Body>{body}</Body></Envelope>")).unwrap();
            assert_eq!(er7(&envelope.body().unwrap().children[0]), None, "{body}");
            let fault = envelope.payload().unwrap_err();
            assert_eq!(fault.status, 400, "{body}");
            assert!(fault.reason.contains(reason), "{body}: {}", fault.reason);
            assert!(!fault.reason.contains("MSH"), "{}", fault.reason);
        }
    }

    #[test]
    fn the_wrapper_is_in_the_namespace_the_wsdl_names() {
        assert!(wrap_er7("MSH|").contains(&format!(
            r#"<SendHL7Message xmlns="{}"><hl7Message>"#,
            crate::wsdl::TARGET_NS
        )));
        let hostile = wrap_er7_in("MSH|", r#"urn:x"><evil/>"#);
        assert!(!hostile.contains("<evil/>"), "{hostile}");
        assert_eq!(er7(&payload_of(&hostile)), Some("MSH|"));
    }

    #[test]
    fn escaping_survives_the_round_trip() {
        let message = "MSH|^~\\&|A&B|<x>|\"q\"\rPID|1";
        let wrapped = wrap_er7(message);
        assert!(wrapped.contains("&#xD;"), "{wrapped}");
        let payload = payload_of(&wrapped);
        assert_eq!(er7(&payload), Some(message));
    }

    #[test]
    fn checks_the_structure_and_the_authority() {
        let payload = payload_of(V2XML);
        let structures = vec!["ADT_A05".to_string()];
        let authorities = vec!["252".to_string()];
        assert!(check(&payload, &structures, &authorities).is_ok());

        // No restriction configured means no restriction applied.
        assert!(check(&payload, &[], &[]).is_ok());

        let wrong_structure = check(&payload, &["ADT_A39".to_string()], &authorities).unwrap_err();
        assert_eq!(wrong_structure.status, 400);
        assert!(wrong_structure.reason.contains("ADT_A05"));

        let wrong_authority = check(&payload, &structures, &["999".to_string()]).unwrap_err();
        assert_eq!(
            wrong_authority.status, 403,
            "not authorised is not a validation error"
        );
    }

    #[test]
    fn a_payload_with_no_authority_cannot_be_authorised() {
        let payload = payload_of(r#"<Envelope><Body><ADT_A05/></Body></Envelope>"#);
        let error = check(&payload, &[], &["252".to_string()]).unwrap_err();
        assert!(
            error
                .reason
                .contains("Unable to determine assigning authority")
        );
    }
}

#[cfg(test)]
mod disclosure_tests {
    use super::*;

    #[test]
    fn a_403_names_the_sender_but_not_who_else_is_accepted() {
        let payload = crate::parse(r#"<Envelope><Body><ADT_A05><MSH><MSH.3><HD.1>INTRUDER</HD.1></MSH.3></MSH></ADT_A05></Body></Envelope>"#).unwrap();
        let payload = payload.payload().unwrap();
        let allowed = vec!["PARTNER-B".to_string(), "PARTNER-C".to_string()];
        let fault = check(payload, &[], &allowed).unwrap_err();
        assert_eq!(fault.status, 403);
        assert_eq!(
            fault.reason,
            "Assigning authority 'INTRUDER' is not authorised."
        );
    }
}
