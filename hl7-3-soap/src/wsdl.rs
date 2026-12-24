//! Describing the endpoint to client tooling.
//!
//! A WSDL is what `SoapUI`, .NET's `svcutil` and Java's `wsimport` read to
//! generate a client. Serving it from the endpoint itself, with the address
//! filled in from the request that asked for it, means the document is
//! always right for the environment it came from — no hand-edited copy per
//! environment, and no support call about a client pointed at dev.
//!
//! It has one operation for each interaction the interface takes, and the
//! request is the interaction element itself, directly in the SOAP body: the
//! only form [`crate::Envelope::payload`] accepts, so a client generated from
//! it sends something the receiver reads.
//!
//! An interaction is declared with any content rather than importing HL7®'s own
//! v3 schemas. Those schemas are large, cross-reference each other by
//! relative path, and break the moment the WSDL is saved somewhere else —
//! which is exactly what happens when someone imports it into a client
//! tool. The real structural check belongs on the server, against the
//! schemas it holds; the WSDL's job is to describe the *contract*.

use crate::fault::{Fault, SOAP_NS};
use crate::response::ACK_INTERACTION;
use crate::xml;

/// The namespace every HL7 v3 message is in.
const V3_NS: &str = "urn:hl7-org:v3";

/// The namespace the generated service is defined in, when the caller does
/// not name one.
///
/// A target namespace identifies *your* service, not this crate, so a
/// deployment with existing clients should pass its own to
/// [`for_address_in`] — the generated clients are bound to whatever it was
/// when they were generated, and changing it breaks them. This default
/// exists so the common case needs no decision, not because it is right for
/// everyone.
pub const TARGET_NS: &str = "urn:hl7-3-soap:service";

/// The WSDL for an endpoint at `address`.
///
/// `address` is the full URL clients should POST to, as the serving
/// application knows it — typically rebuilt from the request's host header
/// so it matches however the endpoint was reached. `interactions` is the
/// list given to [`crate::message::check`].
///
/// ```
/// use hl7_3_soap::wsdl;
///
/// let document = wsdl::for_address(
///     "https://hub.example.nhs.uk/soap",
///     &["PRPA_IN201305UV02".to_string()],
/// )?;
/// assert!(document.contains(r#"location="https://hub.example.nhs.uk/soap""#));
/// assert!(document.contains(r#"<operation name="SendPRPA_IN201305UV02">"#));
/// # Ok::<(), hl7_3_soap::Fault>(())
/// ```
///
/// # Errors
///
/// A `Server.Configuration` fault when `interactions` is empty, or holds a name
/// that cannot be an element name. An empty list tells
/// [`crate::message::check`] to accept everything, which a WSDL cannot
/// describe.
pub fn for_address(address: &str, interactions: &[String]) -> Result<String, Fault> {
    for_address_in(address, TARGET_NS, interactions)
}

/// The WSDL for an endpoint at `address`, in a target namespace of your
/// own.
///
/// Use this when the service already has clients: they are bound to the
/// namespace they were generated against, and serving a different one
/// silently stops matching them.
///
/// ```
/// use hl7_3_soap::wsdl;
///
/// let document = wsdl::for_address_in(
///     "https://hub.example.nhs.uk/soap",
///     "urn:example:hl7-soap-server",
///     &["PRPA_IN201305UV02".to_string()],
/// )?;
/// assert!(document.contains(r#"targetNamespace="urn:example:hl7-soap-server""#));
/// # Ok::<(), hl7_3_soap::Fault>(())
/// ```
///
/// # Errors
///
/// As [`for_address`].
pub fn for_address_in(
    address: &str,
    target_namespace: &str,
    interactions: &[String],
) -> Result<String, Fault> {
    let interactions = element_names(interactions)?;
    let mut elements: String = interactions.iter().map(|name| open_element(name)).collect();
    // One element has one declaration. An interface that also takes
    // acknowledgements may be sent fuller ones than this crate writes, so
    // there the open declaration serves both.
    if !interactions.contains(&ACK_INTERACTION) {
        elements.push_str(&render_template(
            ACK_TYPE,
            &[("ACK_INTERACTION", ACK_INTERACTION)],
        ));
    }
    let requests = message_requests(&interactions);
    let escaped_ns = xml::escape(target_namespace);
    let escaped_address = xml::escape(address);
    let mut messages = String::new();
    let mut operations = String::new();
    let mut bindings = String::new();
    for (operation, element) in &requests {
        let values = [
            ("OPERATION", operation.as_str()),
            ("ELEMENT", element.as_str()),
            ("TARGET_NS", escaped_ns.as_str()),
        ];
        messages.push_str(&render_template(REQUEST_MESSAGE, &values));
        operations.push_str(&render_template(PORT_OPERATION, &values));
        bindings.push_str(&render_template(BINDING_OPERATION, &values));
    }
    Ok(render_template(
        TEMPLATE,
        &[
            ("TARGET_NS", escaped_ns.as_str()),
            ("MESSAGE_NS", V3_NS),
            ("ELEMENTS", elements.as_str()),
            ("ACK_INTERACTION", ACK_INTERACTION),
            ("MESSAGES", messages.as_str()),
            ("OPERATIONS", operations.as_str()),
            ("BINDINGS", bindings.as_str()),
            ("ADDRESS", escaped_address.as_str()),
        ],
    ))
}

/// The names to describe, each once, in the order given.
fn element_names(names: &[String]) -> Result<Vec<&str>, Fault> {
    if names.is_empty() {
        return Err(Fault::configuration(
            "A WSDL needs the list of interactions the interface accepts.",
        ));
    }
    let mut unique: Vec<&str> = Vec::with_capacity(names.len());
    for name in names {
        if !is_element_name(name) {
            return Err(Fault::configuration(format!(
                "'{name}' is not an interaction name."
            )));
        }
        if !unique.contains(&name.as_str()) {
            unique.push(name);
        }
    }
    Ok(unique)
}

/// Whether `name` can name an XML element. HL7's own names are all ASCII
/// letters, digits, and underscores, so nothing wider is needed.
fn is_element_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// One operation name and request element for each message.
fn message_requests(names: &[&str]) -> Vec<(String, String)> {
    names
        .iter()
        .map(|name| (format!("Send{name}"), format!("v3:{name}")))
        .collect()
}

/// The declaration of a message whose content the server checks.
fn open_element(name: &str) -> String {
    render_template(OPEN_TYPE, &[("NAME", name)])
}

/// Replace `@KEY@` placeholders in a single left-to-right pass so a
/// substituted value containing another `@KEY@` token is never expanded.
fn render_template(template: &str, replacements: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some((before, after_at)) = rest.split_once('@') {
        out.push_str(before);
        if let Some((key, after_key)) = after_at.split_once('@')
            && let Some(&(_, value)) = replacements.iter().find(|&&(k, _)| k == key)
        {
            out.push_str(value);
            rest = after_key;
        } else {
            out.push('@');
            rest = after_at;
        }
    }
    out.push_str(rest);
    out
}

/// The acknowledgement, with the parts [`crate::response::success_with_root`]
/// writes.
const ACK_TYPE: &str = r#"      <xsd:element name="@ACK_INTERACTION@">
        <xsd:complexType>
          <xsd:sequence>
            <xsd:element name="acknowledgement">
              <xsd:complexType>
                <xsd:sequence>
                  <xsd:element name="typeCode">
                    <xsd:complexType>
                      <xsd:attribute name="code" type="xsd:string" use="required"/>
                    </xsd:complexType>
                  </xsd:element>
                  <xsd:element name="targetMessage">
                    <xsd:complexType>
                      <xsd:sequence>
                        <xsd:element name="id">
                          <xsd:complexType>
                            <xsd:attribute name="root" type="xsd:string"/>
                            <xsd:attribute name="extension" type="xsd:string"/>
                          </xsd:complexType>
                        </xsd:element>
                      </xsd:sequence>
                    </xsd:complexType>
                  </xsd:element>
                </xsd:sequence>
              </xsd:complexType>
            </xsd:element>
          </xsd:sequence>
        </xsd:complexType>
      </xsd:element>
"#;

/// A message with any content. Spelled out rather than `xsd:anyType`, which
/// means the same but leaves some client generators no place to put the
/// content.
const OPEN_TYPE: &str = r###"      <xsd:element name="@NAME@">
        <xsd:complexType>
          <xsd:sequence>
            <xsd:any namespace="##any" processContents="lax" minOccurs="0" maxOccurs="unbounded"/>
          </xsd:sequence>
          <xsd:anyAttribute namespace="##any" processContents="lax"/>
        </xsd:complexType>
      </xsd:element>
"###;

/// One request message, one operation, and its binding: repeated for each
/// message the interface takes.
const REQUEST_MESSAGE: &str = r#"  <message name="@OPERATION@Request">
    <part name="body" element="@ELEMENT@"/>
  </message>
"#;
const PORT_OPERATION: &str = r#"    <operation name="@OPERATION@">
      <input message="tns:@OPERATION@Request"/>
      <output message="tns:Acknowledgement"/>
    </operation>
"#;
const BINDING_OPERATION: &str = r#"    <operation name="@OPERATION@">
      <soap:operation soapAction="@TARGET_NS@/@OPERATION@"/>
      <input><soap:body use="literal"/></input>
      <output><soap:body use="literal"/></output>
    </operation>
"#;

/// The document, with `@NAME@` where a value goes.
///
/// Substitution rather than `format!` because the template is XML: it is
/// read alongside the documents it describes far more often than it is
/// edited, and doubling every brace to please a format string would make
/// it worse at the thing it is mostly for.
const TEMPLATE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<definitions name="Hl7V3SoapServer"
             targetNamespace="@TARGET_NS@"
             xmlns:tns="@TARGET_NS@"
             xmlns:v3="@MESSAGE_NS@"
             xmlns:soap="http://schemas.xmlsoap.org/wsdl/soap/"
             xmlns:xsd="http://www.w3.org/2001/XMLSchema"
             xmlns="http://schemas.xmlsoap.org/wsdl/">

  <types>
    <xsd:schema targetNamespace="@MESSAGE_NS@" elementFormDefault="qualified">
      <!-- A request's content is deliberately open here; the server validates
           it against the HL7 v3 schemas it holds. -->
@ELEMENTS@    </xsd:schema>
  </types>

@MESSAGES@  <message name="Acknowledgement">
    <part name="body" element="v3:@ACK_INTERACTION@"/>
  </message>

  <portType name="Hl7V3SoapServerPortType">
@OPERATIONS@  </portType>

  <binding name="Hl7V3SoapServerBinding" type="tns:Hl7V3SoapServerPortType">
    <soap:binding style="document" transport="http://schemas.xmlsoap.org/soap/http"/>
@BINDINGS@  </binding>

  <service name="Hl7V3SoapServer">
    <port name="Hl7V3SoapServerPort" binding="tns:Hl7V3SoapServerBinding">
      <soap:address location="@ADDRESS@"/>
    </port>
  </service>
</definitions>
"#;

/// The SOAP envelope namespace the generated contract is bound to, for a
/// caller that wants to state it alongside.
#[must_use]
pub fn envelope_namespace() -> &'static str {
    SOAP_NS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(names: &[&str]) -> Vec<String> {
        names.iter().map(ToString::to_string).collect()
    }

    /// Each operation's name and the element its request message names.
    fn described_requests(wsdl: &str) -> Vec<(String, String)> {
        let root = xml::parse(wsdl).unwrap();
        root.find("portType")
            .unwrap()
            .children_named("operation")
            .map(|operation| {
                let input = operation.child("input").unwrap();
                let wanted = xml::local_name(input.attribute("message").unwrap());
                let message = root
                    .children_named("message")
                    .find(|message| message.attribute("name") == Some(wanted))
                    .unwrap();
                let part = message.child("part").unwrap();
                (
                    operation.attribute("name").unwrap().to_string(),
                    part.attribute("element").unwrap().to_string(),
                )
            })
            .collect()
    }

    #[test]
    fn the_address_is_the_one_that_was_asked_for() {
        for address in [
            "http://localhost:8080/soap",
            "https://prod.example.nhs.uk/soap",
        ] {
            let wsdl = for_address(address, &names(&["PRPA_IN201305UV02"])).unwrap();
            assert!(wsdl.contains(&format!(r#"location="{address}""#)));
        }
    }

    #[test]
    fn an_address_cannot_break_the_document() {
        let accepted = names(&["PRPA_IN201305UV02"]);
        let accepted = accepted.as_slice();
        let wsdl = for_address(r#"http://x/"><evil/>"#, accepted).unwrap();
        assert!(!wsdl.contains("<evil/>"));
        assert!(xml::parse(&wsdl).is_ok());

        let literal_token =
            for_address_in("https://real.example/soap", "urn:@ADDRESS@", accepted).unwrap();
        assert!(literal_token.contains(r#"targetNamespace="urn:@ADDRESS@""#));
        assert!(literal_token.contains(r#"soapAction="urn:@ADDRESS@/SendPRPA_IN201305UV02""#));
        assert_eq!(render_template("a@UNKNOWN@b", &[("X", "1")]), "a@UNKNOWN@b");
    }

    #[test]
    fn it_is_well_formed_and_complete() {
        assert_eq!(envelope_namespace(), SOAP_NS);
        let wsdl = for_address("http://localhost/soap", &names(&["PRPA_IN201305UV02"])).unwrap();
        let root = xml::parse(&wsdl).unwrap();
        assert_eq!(root.local_name(), "definitions");
        assert!(root.find("binding").is_some());
        assert!(root.find("service").is_some());
        assert!(!wsdl.replace("urn:@", "").contains('@'), "{wsdl}");
    }

    #[test]
    fn each_interaction_is_one_operation_and_the_code_reads_its_request() {
        let accepted = names(&[
            "PRPA_IN201305UV02",
            "PRPA_IN201306UV02",
            "PRPA_IN201305UV02",
        ]);
        let wsdl = for_address("http://localhost/soap", &accepted).unwrap();
        let requests = described_requests(&wsdl);
        assert_eq!(
            requests,
            [
                (
                    "SendPRPA_IN201305UV02".to_string(),
                    "v3:PRPA_IN201305UV02".to_string()
                ),
                (
                    "SendPRPA_IN201306UV02".to_string(),
                    "v3:PRPA_IN201306UV02".to_string()
                ),
            ]
        );
        for (_, element) in requests {
            assert_eq!(
                wsdl.matches(&format!(
                    r#"<xsd:element name="{}""#,
                    xml::local_name(&element)
                ))
                .count(),
                1
            );
            let request = crate::wrap_xml(&format!(r#"<{element} xmlns:v3="{V3_NS}"/>"#));
            let envelope = crate::parse(&request).unwrap();
            crate::message::check(envelope.payload().unwrap(), &accepted, &[]).unwrap();
        }
    }

    #[test]
    fn the_acknowledgement_is_declared_once() {
        let declared = format!(r#"<xsd:element name="{ACK_INTERACTION}""#);
        let wsdl = for_address("http://localhost/soap", &names(&["PRPA_IN201305UV02"])).unwrap();
        assert!(wsdl.contains(&format!(r#"element="v3:{ACK_INTERACTION}""#)));
        assert!(wsdl.contains(r#"<xsd:element name="typeCode">"#), "{wsdl}");
        assert_eq!(wsdl.matches(&declared).count(), 1);

        // Taken as a request too, it is the open declaration.
        let wsdl = for_address("http://localhost/soap", &names(&[ACK_INTERACTION])).unwrap();
        assert!(!wsdl.contains("typeCode"), "{wsdl}");
        assert_eq!(wsdl.matches(&declared).count(), 1);
    }

    #[test]
    fn a_list_a_wsdl_cannot_describe_is_a_configuration_fault() {
        for (list, reason) in [
            (vec![], "needs the list"),
            (names(&["PRPA_IN201305UV02", ""]), "'' is not"),
            (names(&["1A"]), "'1A' is not"),
            (names(&["A B"]), "'A B' is not"),
        ] {
            let fault = for_address("http://localhost/soap", &list).unwrap_err();
            assert_eq!(fault.status, 500);
            assert!(fault.reason.contains(reason), "{}", fault.reason);
        }
    }
}
