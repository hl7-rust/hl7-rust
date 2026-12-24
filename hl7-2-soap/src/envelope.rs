//! Reading a SOAP envelope, and writing one.
//!
//! An envelope carries exactly one business payload in its body. That is
//! not a SOAP rule — SOAP permits several — but it is the rule every HL7®
//! SOAP interface actually operates on, and enforcing it turns an ambiguous
//! request into a clear rejection rather than a silent choice of the first
//! child.
//!
//! Every failure here is a [`Fault`], because every one of them is
//! something the receiver has to tell the sender.

use crate::fault::{Fault, SOAP_NS};
use crate::xml::{self, Element};

/// A parsed SOAP envelope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    root: Element,
}

/// Parse a SOAP envelope.
///
/// ```
/// let envelope = hl7_2_soap::parse(
///     r#"<soapenv:Envelope xmlns:soapenv="http://schemas.xmlsoap.org/soap/envelope/">
///          <soapenv:Body><ADT_A05><MSH><MSH.10>1</MSH.10></MSH></ADT_A05></soapenv:Body>
///        </soapenv:Envelope>"#,
/// )?;
/// assert_eq!(envelope.payload()?.local_name(), "ADT_A05");
/// # Ok::<(), hl7_2_soap::Fault>(())
/// ```
///
/// # Errors
///
/// A `Client` fault (HTTP 400) when the input is not one well-formed XML
/// document, or when its root element is not an `Envelope`. Both are the
/// sender's to fix, which is why neither is retryable. Anything after the
/// envelope, such as a second envelope, is refused rather than dropped.
pub fn parse(xml_text: &str) -> Result<Envelope, Fault> {
    let root =
        xml::parse_single(xml_text).map_err(|_| Fault::client("Malformed SOAP XML request."))?;
    if root.local_name() != "Envelope" {
        return Err(Fault::client("SOAP Envelope element is missing."));
    }
    Ok(Envelope { root })
}

impl Envelope {
    /// The envelope element itself.
    #[must_use]
    pub fn root(&self) -> &Element {
        &self.root
    }

    /// The `Header`, if the sender included one.
    #[must_use]
    pub fn header(&self) -> Option<&Element> {
        self.root.child("Header")
    }

    /// The `Body`.
    ///
    /// # Errors
    ///
    /// A `Client` fault when the envelope has no `Body` or more than one.
    pub fn body(&self) -> Result<&Element, Fault> {
        let mut bodies = self.root.children_named("Body");
        let body = bodies
            .next()
            .ok_or_else(|| Fault::client("SOAP Body element is missing."))?;
        if bodies.next().is_some() {
            return Err(Fault::client(
                "SOAP Envelope must contain a single Body element.",
            ));
        }
        Ok(body)
    }

    /// The single business payload element inside the body.
    ///
    /// A body with no children, or with more than one, is a fault: a
    /// receiver that picked the first would process something the sender
    /// did not necessarily mean to send. So is a payload in neither of the
    /// two forms in [`crate::message`], such as a v2.xml message inside the
    /// ER7 operation element.
    ///
    /// # Errors
    ///
    /// A `Client` fault when there is no `Body`, when the body holds
    /// anything other than exactly one element, or when that element is in
    /// neither form.
    pub fn payload(&self) -> Result<&Element, Fault> {
        let body = self.body()?;
        match body.children.as_slice() {
            [only] => {
                crate::message::check_form(only)?;
                Ok(only)
            }
            _ => Err(Fault::client(
                "SOAP Body must contain exactly one business payload element.",
            )),
        }
    }
}

/// Wrap an already-serialized XML payload in a request envelope.
///
/// The payload is inserted as XML, not escaped, because it *is* markup —
/// this is the carriage an HL7 v2.xml interface uses, where the body holds
/// the message's own elements. See [`crate::message::wrap_er7`] for the
/// other convention.
#[must_use]
pub fn wrap_xml(payload_xml: &str) -> String {
    format!(
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            r#"<soapenv:Envelope xmlns:soapenv="{}">"#,
            "<soapenv:Header/>",
            "<soapenv:Body>{}</soapenv:Body>",
            "</soapenv:Envelope>",
        ),
        SOAP_NS,
        strip_xml_declaration(payload_xml),
    )
}

/// Strip a leading UTF-8 BOM and `<?xml ...?>` declaration before embedding a
/// document inside `<soapenv:Body>`, so wrapping standalone XML documents
/// produces well-formed SOAP.
fn strip_xml_declaration(xml: &str) -> &str {
    let trimmed = xml.trim_start_matches('\u{feff}').trim_start();
    if let Some(after) = trimmed.strip_prefix("<?xml")
        && after.starts_with(|c: char| c.is_whitespace() || c == '?')
        && let Some((_, rest)) = after.split_once("?>")
    {
        return rest.trim_start();
    }
    trimmed
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENVELOPE: &str = r#"<?xml version="1.0"?>
        <soapenv:Envelope xmlns:soapenv="http://schemas.xmlsoap.org/soap/envelope/">
          <soapenv:Header/>
          <soapenv:Body>
            <ADT_A05 xmlns="urn:hl7-org:v2xml"><MSH><MSH.10>CTRL1</MSH.10></MSH></ADT_A05>
          </soapenv:Body>
        </soapenv:Envelope>"#;

    #[test]
    fn reads_the_payload_out_of_the_body() {
        let envelope = parse(ENVELOPE).unwrap();
        assert_eq!(envelope.root().local_name(), "Envelope");
        assert_eq!(envelope.payload().unwrap().local_name(), "ADT_A05");
        assert!(envelope.header().is_some());
    }

    #[test]
    fn a_body_with_no_single_payload_is_a_fault() {
        let none = parse(r#"<Envelope><Body></Body></Envelope>"#).unwrap();
        assert_eq!(none.payload().unwrap_err().status, 400);

        let two = parse(r#"<Envelope><Body><A/><B/></Body></Envelope>"#).unwrap();
        assert!(
            two.payload()
                .unwrap_err()
                .reason
                .contains("exactly one business payload")
        );
    }

    #[test]
    fn the_header_is_there_only_when_the_sender_sent_one() {
        let with =
            parse(r#"<Envelope><Header><Auth/></Header><Body><X/></Body></Envelope>"#).unwrap();
        assert_eq!(
            with.header().map(|header| header.name.as_str()),
            Some("Header")
        );
        let without = parse(r#"<Envelope><Body><X/></Body></Envelope>"#).unwrap();
        assert!(without.header().is_none());
    }

    #[test]
    fn a_missing_body_is_a_fault() {
        let envelope = parse(r#"<Envelope><Header/></Envelope>"#).unwrap();
        assert!(envelope.body().unwrap_err().reason.contains("Body"));

        let duplicate =
            parse(r#"<Envelope><Body><A/></Body><Body><B/></Body></Envelope>"#).unwrap();
        assert!(duplicate.body().unwrap_err().reason.contains("single Body"));
        assert!(duplicate.payload().is_err());
    }

    #[test]
    fn something_that_is_not_an_envelope_is_a_fault() {
        assert!(
            parse("<NotAnEnvelope/>")
                .unwrap_err()
                .reason
                .contains("Envelope")
        );
        assert!(
            parse("not xml at all")
                .unwrap_err()
                .reason
                .contains("Malformed")
        );
    }

    #[test]
    fn a_wrapped_payload_round_trips() {
        let envelope = wrap_xml("<ADT_A05><MSH><MSH.10>9</MSH.10></MSH></ADT_A05>");
        let parsed = parse(&envelope).unwrap();
        assert_eq!(parsed.payload().unwrap().local_name(), "ADT_A05");

        let with_prolog =
            wrap_xml("\u{feff}<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<ADT_A05/>");
        let parsed = parse(&with_prolog).unwrap();
        assert_eq!(parsed.payload().unwrap().local_name(), "ADT_A05");
        assert_eq!(with_prolog.matches("<?xml").count(), 1);
        let minimal_prolog = wrap_xml("<?xml?><ADT_A05/>");
        assert_eq!(
            parse(&minimal_prolog)
                .unwrap()
                .payload()
                .unwrap()
                .local_name(),
            "ADT_A05"
        );
    }
}

#[cfg(test)]
mod declaration_tests {
    use super::*;

    #[test]
    fn only_the_xml_declaration_is_stripped() {
        assert_eq!(strip_xml_declaration("<?xml version=\"1.0\"?><A/>"), "<A/>");
        assert_eq!(strip_xml_declaration("<?xml?><A/>"), "<A/>");
        let styled = "<?xml-stylesheet href=\"a\"?><A/>";
        assert_eq!(strip_xml_declaration(styled), styled);
    }
}

#[cfg(test)]
mod single_document_tests {
    use super::*;

    #[test]
    fn a_second_envelope_is_refused_rather_than_dropped() {
        let one = wrap_xml("<A/>");
        for text in [
            format!("{one}{one}"),
            format!("{one}<B/>"),
            format!("{one}x"),
        ] {
            assert_eq!(
                parse(&text).unwrap_err(),
                Fault::client("Malformed SOAP XML request.")
            );
        }
        assert!(parse(&format!("{one}\n<!-- end -->\n")).is_ok());
    }
}
