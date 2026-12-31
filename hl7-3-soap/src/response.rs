//! The reply a receiver sends, and how a sender reads one.
//!
//! HL7® v3 has an unambiguous answer to "did that get through?", the same
//! way v2's MSA-1 does: `acknowledgement/typeCode` inside an
//! `MCCI_IN000002UV01` (Master Information Composite / Control Act
//! acknowledgement interaction) — the real HL7 v3 acknowledgement message,
//! not a convention this crate invented. SOAP still leaves three places to
//! look and no agreement between implementations about which is
//! authoritative, so this module reads all three, in the order that cannot
//! be talked out of a rejection: the HTTP status, then a SOAP `Fault`, then
//! the acknowledgement's own `typeCode`.

use crate::xml;

/// The interaction a receiver answers with on success.
pub const ACK_INTERACTION: &str = "MCCI_IN000002UV01";

/// HL7's acknowledgement type codes that mean accepted — `AA` (application
/// accept) and `CA` (enhanced-mode commit accept). Shared with v2's MSA-1,
/// which draws from the same conceptual vocabulary.
const ACCEPTED: [&str; 2] = ["AA", "CA"];

/// What a response says happened to the message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The receiver has the message.
    Accepted,
    /// The receiver does not, and says why.
    Rejected(String),
}

impl Outcome {
    /// Whether the message got through.
    #[must_use]
    pub fn is_accepted(&self) -> bool {
        matches!(self, Outcome::Accepted)
    }
}

/// Build the success acknowledgement for a received message.
///
/// `control_id` is the extension of the `id` the original message carried
/// ([`crate::message::control_id`]) — `targetMessage/id` echoes it back so
/// the sender can match the acknowledgement to the message it answers, the
/// same purpose MSA-2 serves in v2.
///
/// The `id` carries no `root`, which a strict v3 reader requires; use
/// [`success_with_root`] to echo it.
#[must_use]
pub fn success(control_id: &str) -> String {
    success_with_root("", control_id)
}

/// [`success`], naming the answered message by both parts of its `id`:
/// `root` ([`crate::message::control_id_root`]) and `extension`
/// ([`crate::message::control_id`]). An empty part is left out.
///
/// ```
/// let reply = hl7_3_soap::response::success_with_root("2.16.840.1", "CTRL7");
/// assert!(reply.contains(r#"<id root="2.16.840.1" extension="CTRL7"/>"#));
/// ```
#[must_use]
pub fn success_with_root(root: &str, control_id: &str) -> String {
    let mut attributes = String::new();
    if !root.is_empty() {
        attributes = format!(r#" root="{}""#, xml::escape(root));
    }
    // Without a root, `extension` is written even when empty, as before.
    if root.is_empty() || !control_id.is_empty() {
        attributes = format!(r#"{attributes} extension="{}""#, xml::escape(control_id));
    }
    format!(
        concat!(
            r#"<soapenv:Envelope xmlns:soapenv="{}">"#,
            "<soapenv:Body>",
            r#"<{} xmlns="urn:hl7-org:v3">"#,
            "<acknowledgement>",
            r#"<typeCode code="AA"/>"#,
            "<targetMessage>",
            "<id{}/>",
            "</targetMessage>",
            "</acknowledgement>",
            "</{}>",
            "</soapenv:Body>",
            "</soapenv:Envelope>",
        ),
        crate::fault::SOAP_NS,
        ACK_INTERACTION,
        attributes,
        ACK_INTERACTION,
    )
}

/// Decide what an HTTP response says about the message.
///
/// The order is the point:
///
/// 1. **A non-success status is a rejection.** Whatever the body says, the
///    transport already said no.
/// 2. **A `Fault` element anywhere is a rejection**, even under HTTP 200. Some
///    stacks answer 200 and put the refusal in the body; believing the
///    status there would lose messages silently.
/// 3. **`acknowledgement/typeCode/@code` decides**, when the interface
///    returns one: `AA`/`CA` accepted, anything else rejected.
/// 4. **Otherwise accepted.** A bare 200 with an empty or unrecognised body
///    is what a minimal endpoint returns, and treating that as failure
///    would resend every message forever.
///
/// Anything after the response document is a rejection too: it may be the
/// refusal, and believing only the first document would hide it. So is a body
/// that begins as markup and is not well-formed XML, such as a document cut
/// short.
#[must_use]
pub fn evaluate(status: u16, body: &str) -> Outcome {
    if !(200..300).contains(&status) {
        return Outcome::Rejected(format!("HTTP {status}"));
    }

    let root = match xml::parse_single(body) {
        Ok(root) => root,
        // One document and then something else. What follows may be a refusal,
        // so the first document cannot be believed on its own.
        Err(_) if xml::parse(body).is_ok() => {
            return Outcome::Rejected("content after the response document".to_string());
        }
        // Markup that cannot be read may be a refusal cut short.
        Err(_) if starts_as_markup(body) => {
            return Outcome::Rejected("the response is not well-formed XML".to_string());
        }
        // Text that is not markup: nothing here contradicts the transport, and
        // rule 4 applies.
        Err(_) => return Outcome::Accepted,
    };

    // Which of two bodies the peer meant is unknowable, and one may be a
    // refusal.
    if root.local_name() == "Envelope" && root.children_named("Body").nth(1).is_some() {
        return Outcome::Rejected("multiple Body elements".to_string());
    }
    // Looked for in the whole document, not only the `Body`: a peer that puts
    // its fault in the wrong place has still refused the message.
    if let Some(fault) = root.find("Fault") {
        let code = fault
            .child("faultcode")
            .map_or_default(|element| element.text.trim());
        let reason = fault
            .child("faultstring")
            .map_or_default(|element| element.text.trim());
        return Outcome::Rejected(match (code.is_empty(), reason.is_empty()) {
            (true, true) => "SOAP fault".to_string(),
            (true, false) => reason.to_string(),
            (false, true) => code.to_string(),
            (false, false) => format!("{code}: {reason}"),
        });
    }
    let Some(scope) = body_scope(&root) else {
        return Outcome::Accepted;
    };

    let mut acks = Vec::new();
    acknowledgements(scope, &mut acks);
    for acknowledgement in &acks {
        match ack_type_code(acknowledgement) {
            Err(reason) => return Outcome::Rejected(reason.to_string()),
            Ok(code) if !ACCEPTED.contains(&code) => {
                return Outcome::Rejected(format!("typeCode {code}"));
            }
            Ok(_) => {}
        }
    }
    if acks.len() > 1 {
        return Outcome::Rejected("multiple acknowledgement elements".to_string());
    }

    Outcome::Accepted
}

/// The single `typeCode/@code` child of `acknowledgement`, or an error when
/// multiple `typeCode` children make the acknowledgement ambiguous.
fn ack_type_code(acknowledgement: &xml::Element) -> Result<&str, &'static str> {
    let mut codes = acknowledgement.children_named("typeCode");
    let Some(first) = codes.next() else {
        return Ok("");
    };
    if codes.next().is_some() {
        return Err("multiple typeCode elements");
    }
    Ok(first.attribute("code").unwrap_or_default())
}

/// Whether `body` sets out to be XML: its first character is `<`, leaving
/// aside a byte order mark and white space.
fn starts_as_markup(body: &str) -> bool {
    body.trim_start_matches(|c: char| c == '\u{feff}' || c.is_whitespace())
        .starts_with('<')
}

/// The element that carries the SOAP response payload: the unique direct
/// `Body` child when `root` is a SOAP `Envelope`, or `root` itself for a bare
/// payload. An `Envelope` with zero or multiple `Body` children yields `None`,
/// so `<Header>` elements can never masquerade as a body.
fn body_scope(root: &xml::Element) -> Option<&xml::Element> {
    if root.local_name() != "Envelope" {
        return Some(root);
    }
    let mut bodies = root.children_named("Body");
    let body = bodies.next()?;
    bodies.next().is_none().then_some(body)
}

/// Which positive acknowledgement a receiver gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AckCode {
    /// `AA`: the application accepted the message.
    Application,
    /// `CA`: the receiver committed to it (enhanced mode) but has not
    /// necessarily processed it.
    Commit,
}

/// What a response positively says about one message, apart from whether the
/// transport succeeded.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Evidence {
    /// The positive `acknowledgement/typeCode/@code` found, if any. A
    /// negative code, a fault or an absent acknowledgement is `None`; use
    /// [`evaluate`] for the reason.
    pub code: Option<AckCode>,
    /// The `targetMessage/id/@root` naming the identifier scheme, if any.
    pub control_id_root: Option<String>,
    /// The `targetMessage/id/@extension` the acknowledgement says it
    /// answers, if it names one.
    pub control_id: Option<String>,
}

/// Read the acknowledgement evidence out of a response body.
///
/// Unlike [`evaluate`], an empty or unrecognised body is *not* accepted
/// here: it yields no evidence.
#[must_use]
pub fn evidence(body: &str) -> Evidence {
    let Ok(root) = xml::parse_single(body) else {
        return Evidence::default();
    };
    if root.find("Fault").is_some() {
        return Evidence::default();
    }
    body_scope(&root).map_or_else(Evidence::default, evidence_in_scope)
}

fn evidence_in_scope(scope: &xml::Element) -> Evidence {
    // Exactly one `acknowledgement` inside the SOAP `Body`: the code and the
    // target message must come from the same one, and several would leave it
    // open which of them answers the message.
    let mut found = Vec::new();
    acknowledgements(scope, &mut found);
    let [acknowledgement] = found.as_slice() else {
        return Evidence::default();
    };
    let code = match ack_type_code(acknowledgement) {
        Ok("AA") => Some(AckCode::Application),
        Ok("CA") => Some(AckCode::Commit),
        _ => None,
    };
    let id =
        only_child(acknowledgement, "targetMessage").and_then(|target| only_child(target, "id"));
    let control_id_root = id
        .and_then(|id| id.attribute("root"))
        .map(str::trim)
        .filter(|root| !root.is_empty())
        .map(str::to_string);
    let control_id = id
        .and_then(|id| id.attribute("extension"))
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string);
    Evidence {
        code,
        control_id_root,
        control_id,
    }
}

/// The one direct child with this local name, or `None` when there are none or
/// several: which of several the peer meant is unknowable.
fn only_child<'a>(element: &'a xml::Element, name: &'a str) -> Option<&'a xml::Element> {
    let mut children = element.children_named(name);
    let child = children.next()?;
    children.next().is_none().then_some(child)
}

/// Every `acknowledgement` element under `element`, itself included.
fn acknowledgements<'a>(element: &'a xml::Element, found: &mut Vec<&'a xml::Element>) {
    if element.local_name() == "acknowledgement" {
        found.push(element);
    }
    for child in &element.children {
        acknowledgements(child, found);
    }
}

fn correlated_evidence(status: u16, body: &str) -> Result<Evidence, Outcome> {
    if !(200..300).contains(&status) {
        return Err(Outcome::Rejected(format!("HTTP {status}")));
    }
    let Ok(root) = xml::parse_single(body) else {
        return Err(Outcome::Rejected(
            "no positive acknowledgement in the response".to_string(),
        ));
    };
    // `evaluate`'s reasons quote the peer's fault and status text, which can
    // echo the message; this API's reasons are fixed strings.
    if root.find("Fault").is_some() {
        return Err(Outcome::Rejected("SOAP fault".to_string()));
    }
    let Some(scope) = body_scope(&root) else {
        return Err(Outcome::Rejected(
            "no positive acknowledgement in the response".to_string(),
        ));
    };
    let mut acks = Vec::new();
    acknowledgements(scope, &mut acks);
    if acks
        .iter()
        .any(|ack| !ack_type_code(ack).is_ok_and(|code| ACCEPTED.contains(&code)))
    {
        return Err(Outcome::Rejected(
            "negative acknowledgement in the response".to_string(),
        ));
    }
    let found = evidence_in_scope(scope);
    if found.code.is_none() {
        return Err(Outcome::Rejected(
            "no positive acknowledgement in the response".to_string(),
        ));
    }
    Ok(found)
}

/// Decide whether a response is a *correlated* acknowledgement of the
/// message whose control ID is `expected`.
///
/// [`evaluate`] believes a bare 2xx, which suits a sender that only needs
/// the transport to have worked. A sender that clears an outbound queue on
/// the answer needs more, so this accepts only when all of these hold:
///
/// - [`evaluate`] accepts the response (no failing status, no fault);
/// - the body carries a positive acknowledgement ([`evidence`]); and
/// - its `targetMessage/id` names `expected` as the message it answers.
///
/// Anything else is a rejection with a reason that never quotes the
/// message's own text. Use [`evaluate_correlated_with_root`] when the
/// interface spans multiple identifier roots or sends root-only IDs.
#[must_use]
pub fn evaluate_correlated(status: u16, body: &str, expected: &str) -> Outcome {
    let found = match correlated_evidence(status, body) {
        Ok(found) => found,
        Err(rejected) => return rejected,
    };
    match found.control_id.as_deref() {
        None => Outcome::Rejected("the acknowledgement does not name a message".to_string()),
        Some(id) if id == expected => Outcome::Accepted,
        Some(_) => Outcome::Rejected("the acknowledgement answers a different message".to_string()),
    }
}

/// [`evaluate_correlated`], comparing both parts of `targetMessage/id`:
/// `@root` against `expected_root` and `@extension` against
/// `expected_control_id`.
///
/// When `expected_control_id` is `None` (or `Some("")`), the acknowledgement
/// must omit `@extension` (as in root-only HL7 v3 IDs). Rejections return
/// fixed log-safe strings without quoting message text.
#[must_use]
pub fn evaluate_correlated_with_root(
    status: u16,
    body: &str,
    expected_root: &str,
    expected_control_id: Option<&str>,
) -> Outcome {
    let found = match correlated_evidence(status, body) {
        Ok(found) => found,
        Err(rejected) => return rejected,
    };
    if found.control_id_root.is_none() && found.control_id.is_none() {
        return Outcome::Rejected("the acknowledgement does not name a message".to_string());
    }
    let expected_ext = expected_control_id.filter(|id| !id.is_empty());
    if found.control_id_root.as_deref() == Some(expected_root)
        && found.control_id.as_deref() == expected_ext
    {
        Outcome::Accepted
    } else {
        Outcome::Rejected("the acknowledgement answers a different message".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_success_response_names_the_message_it_answers() {
        let body = success("CTRL7");
        let root = xml::parse(&body).unwrap();
        assert_eq!(root.find("typeCode").unwrap().attribute("code"), Some("AA"));
        assert_eq!(
            root.find("targetMessage")
                .unwrap()
                .child("id")
                .unwrap()
                .attribute("extension"),
            Some("CTRL7")
        );
        assert_eq!(evaluate(200, &body), Outcome::Accepted);
    }

    #[test]
    fn a_control_id_cannot_break_out_of_the_response() {
        let body = success("a<b>&c");
        assert!(body.contains("a&lt;b&gt;&amp;c"));
        assert_eq!(
            xml::parse(&body)
                .unwrap()
                .find("targetMessage")
                .unwrap()
                .child("id")
                .unwrap()
                .attribute("extension"),
            Some("a<b>&c")
        );
    }

    #[test]
    fn a_failing_status_is_a_rejection_whatever_the_body_says() {
        assert_eq!(
            evaluate(500, &success("1")),
            Outcome::Rejected("HTTP 500".into())
        );
        assert!(!evaluate(404, "").is_accepted());
    }

    #[test]
    fn a_fault_under_http_200_is_still_a_rejection() {
        let body = crate::Fault::validation("bad interaction").to_envelope();
        assert_eq!(
            evaluate(200, &body),
            Outcome::Rejected("soapenv:Client.Validation: bad interaction".into())
        );
        assert_eq!(
            evaluate(200, "<Envelope><Body><Fault/></Body></Envelope>"),
            Outcome::Rejected("SOAP fault".into())
        );
        assert_eq!(
            evaluate(
                200,
                "<Envelope><Body><Fault><faultstring>reason</faultstring></Fault></Body></Envelope>",
            ),
            Outcome::Rejected("reason".into())
        );
        assert_eq!(
            evaluate(
                200,
                "<Envelope><Body><Fault><faultcode>Code</faultcode></Fault></Body></Envelope>",
            ),
            Outcome::Rejected("Code".into())
        );
    }

    #[test]
    fn an_hl7_acknowledgement_type_code_decides_when_one_is_returned() {
        let with_code = |code: &str| {
            format!(
                "<Envelope><Body><MCCI_IN000002UV01><acknowledgement>\
                 <typeCode code=\"{code}\"/></acknowledgement></MCCI_IN000002UV01></Body></Envelope>"
            )
        };
        assert!(evaluate(200, &with_code("AA")).is_accepted());
        assert!(evaluate(200, &with_code("CA")).is_accepted());
        assert!(!evaluate(200, &with_code("AE")).is_accepted());
        assert!(!evaluate(200, &with_code("AR")).is_accepted());
        assert_eq!(
            evaluate(200, &with_code("AE")),
            Outcome::Rejected("typeCode AE".into())
        );
        // Missing typeCode, multiple typeCodes, or multiple acknowledgements are rejected.
        let missing = "<Envelope><Body><MCCI_IN000002UV01><acknowledgement/></MCCI_IN000002UV01></Body></Envelope>";
        assert_eq!(
            evaluate(200, missing),
            Outcome::Rejected("typeCode ".into())
        );
        let multi_code = "<Envelope><Body><MCCI_IN000002UV01><acknowledgement>\
                          <typeCode code=\"AA\"/><typeCode code=\"AR\"/></acknowledgement>\
                          </MCCI_IN000002UV01></Body></Envelope>";
        assert_eq!(
            evaluate(200, multi_code),
            Outcome::Rejected("multiple typeCode elements".into())
        );
        assert_eq!(evidence(multi_code).code, None);
        let two_acks = "<Envelope><Body><MCCI_IN000002UV01>\
                        <acknowledgement><typeCode code=\"AA\"/></acknowledgement>\
                        <acknowledgement><typeCode code=\"AA\"/></acknowledgement>\
                        </MCCI_IN000002UV01></Body></Envelope>";
        assert_eq!(
            evaluate(200, two_acks),
            Outcome::Rejected("multiple acknowledgement elements".into())
        );
    }

    #[test]
    fn a_minimal_endpoint_that_says_nothing_is_believed() {
        assert!(evaluate(200, "").is_accepted());
        assert!(evaluate(202, "OK").is_accepted());
        assert!(evaluate(200, "<Envelope><Body/></Envelope>").is_accepted());
    }
}

#[cfg(test)]
mod correlated_tests {
    use super::*;

    fn ack(code: &str, id: &str) -> String {
        format!(
            "<Envelope><Body><MCCI_IN000002UV01><acknowledgement><typeCode code=\"{code}\"/>\
             <targetMessage><id extension=\"{id}\"/></targetMessage></acknowledgement>\
             </MCCI_IN000002UV01></Body></Envelope>"
        )
    }

    #[test]
    fn only_a_positive_acknowledgement_naming_the_message_is_accepted() {
        assert_eq!(
            evaluate_correlated(200, &success("M1"), "M1"),
            Outcome::Accepted
        );
        assert_eq!(
            evaluate_correlated(200, &ack("CA", "M1"), "M1"),
            Outcome::Accepted
        );
        assert_eq!(
            evaluate_correlated(200, &ack("AA", "OTHER"), "M1"),
            Outcome::Rejected("the acknowledgement answers a different message".into())
        );
        assert_eq!(
            evaluate_correlated(200, &ack("AA", ""), "M1"),
            Outcome::Rejected("the acknowledgement does not name a message".into())
        );
        assert!(!evaluate_correlated(200, &ack("AE", "M1"), "M1").is_accepted());
    }

    #[test]
    fn silence_a_fault_and_a_failing_status_are_not_correlated_acknowledgements() {
        let none = Outcome::Rejected("no positive acknowledgement in the response".into());
        assert_eq!(evaluate_correlated(200, "", "M1"), none);
        assert_eq!(
            evaluate_correlated(200, "<Envelope><Body/></Envelope>", "M1"),
            none
        );
        assert_eq!(evaluate_correlated(200, "not xml <", "M1"), none);
        assert!(evaluate(200, "").is_accepted());
        let fault = crate::Fault::validation("bad").to_envelope();
        assert!(!evaluate_correlated(200, &fault, "M1").is_accepted());
        assert!(!evaluate_correlated(503, &success("M1"), "M1").is_accepted());
    }

    #[test]
    fn evidence_distinguishes_commit_from_application_acceptance() {
        assert_eq!(evidence(&ack("AA", "M1")).code, Some(AckCode::Application));
        assert_eq!(evidence(&ack("CA", "M1")).code, Some(AckCode::Commit));
        assert_eq!(evidence(&ack("AR", "M1")).code, None);
        assert_eq!(evidence(&ack("AA", "M1")).control_id.as_deref(), Some("M1"));
        assert_eq!(evidence("").control_id, None);
    }

    #[test]
    fn evidence_comes_from_one_acknowledgement_in_the_body() {
        let none = Outcome::Rejected("no positive acknowledgement in the response".into());
        let one = "<acknowledgement><typeCode code=\"AA\"/>\
                   <targetMessage><id extension=\"M1\"/></targetMessage></acknowledgement>";
        let other = "<acknowledgement><typeCode code=\"AA\"/>\
                     <targetMessage><id extension=\"M2\"/></targetMessage></acknowledgement>";
        // Two acknowledgements, so neither is the answer.
        let two = format!(
            "<Envelope><Body><MCCI_IN000002UV01>{one}{other}</MCCI_IN000002UV01></Body></Envelope>"
        );
        assert_eq!(evaluate_correlated(200, &two, "M1"), none);
        // An acknowledgement outside the body is no evidence.
        let outside = format!("<Envelope><Header>{one}</Header><Body/></Envelope>");
        assert_eq!(evaluate_correlated(200, &outside, "M1"), none);
        assert_eq!(evidence(one).control_id.as_deref(), Some("M1"));
        // A nested Body inside Header cannot override a negative Body, and
        // an Envelope with no Body never falls back to Header.
        let spoofed = format!(
            "<Envelope><Header><x:Body>{one}</x:Body></Header>\
             <Body><MCCI_IN000002UV01><acknowledgement><typeCode code=\"AE\"/>\
             <targetMessage><id extension=\"M1\"/></targetMessage></acknowledgement>\
             </MCCI_IN000002UV01></Body></Envelope>"
        );
        assert!(!evaluate_correlated(200, &spoofed, "M1").is_accepted());
        let header_only = format!("<Envelope><Header>{one}</Header></Envelope>");
        assert_eq!(evidence(&header_only), Evidence::default());
        assert_eq!(evaluate_correlated(200, &header_only, "M1"), none);
        assert!(evaluate(200, &header_only).is_accepted());
    }

    #[test]
    fn correlated_reasons_never_quote_the_peer() {
        let fault = crate::Fault::validation("PATIENTMARK is wrong").to_envelope();
        assert!(
            matches!(evaluate(200, &fault), Outcome::Rejected(reason) if reason.contains("MARK"))
        );
        assert_eq!(
            evaluate_correlated(200, &fault, "M1"),
            Outcome::Rejected("SOAP fault".into())
        );
        assert_eq!(
            evaluate_correlated(200, &ack("MARK", "M1"), "M1"),
            Outcome::Rejected("negative acknowledgement in the response".into())
        );
        assert_eq!(
            evaluate_correlated(503, "", "M1"),
            Outcome::Rejected("HTTP 503".into())
        );
    }
}

#[cfg(test)]
mod two_body_tests {
    use super::*;

    #[test]
    fn an_envelope_with_two_bodies_is_not_accepted() {
        let body = "<Envelope><Body/><Body><Fault/></Body></Envelope>";
        assert_eq!(
            evaluate(200, body),
            Outcome::Rejected("multiple Body elements".into())
        );
        assert!(!evaluate_correlated(200, body, "1").is_accepted());
    }
}

#[cfg(test)]
mod root_tests {
    use super::*;

    #[test]
    fn the_reply_names_the_message_by_the_parts_it_was_given() {
        let id = |reply: String| {
            let start = reply.find("<id").unwrap_or_default();
            reply
                .chars()
                .skip(start)
                .take_while(|&c| c != '>')
                .collect::<String>()
        };
        assert_eq!(id(success("9")), r#"<id extension="9"/"#);
        assert_eq!(id(success("")), r#"<id extension=""/"#);
        assert_eq!(
            id(success_with_root("1.2", "9")),
            r#"<id root="1.2" extension="9"/"#
        );
        assert_eq!(id(success_with_root("1.2", "")), r#"<id root="1.2"/"#);
        assert_eq!(id(success_with_root("a\"b", "")), r#"<id root="a&quot;b"/"#);
        assert!(evaluate_correlated(200, &success_with_root("1.2", "9"), "9").is_accepted());

        assert_eq!(
            evaluate_correlated_with_root(
                200,
                &success_with_root("1.2.3", "7"),
                "1.2.3",
                Some("7")
            ),
            Outcome::Accepted
        );
        assert_eq!(
            evaluate_correlated_with_root(
                200,
                &success_with_root("1.2.4", "7"),
                "1.2.3",
                Some("7")
            ),
            Outcome::Rejected("the acknowledgement answers a different message".into())
        );
        assert_eq!(
            evaluate_correlated_with_root(
                200,
                &success_with_root("1.2.3", "8"),
                "1.2.3",
                Some("7")
            ),
            Outcome::Rejected("the acknowledgement answers a different message".into())
        );
        assert_eq!(
            evaluate_correlated_with_root(200, &success_with_root("1.2.3", "7"), "1.2.3", None),
            Outcome::Rejected("the acknowledgement answers a different message".into())
        );

        let root_only = success_with_root("1.2.3", "");
        assert_eq!(
            evaluate_correlated_with_root(200, &root_only, "1.2.3", None),
            Outcome::Accepted
        );
        assert_eq!(
            evaluate_correlated_with_root(200, &root_only, "1.2.3", Some("")),
            Outcome::Accepted
        );
        assert_eq!(
            evaluate_correlated_with_root(200, &root_only, "1.2.4", None),
            Outcome::Rejected("the acknowledgement answers a different message".into())
        );
        assert_eq!(
            evaluate_correlated_with_root(200, &root_only, "1.2.3", Some("7")),
            Outcome::Rejected("the acknowledgement answers a different message".into())
        );
        assert_eq!(
            evaluate_correlated_with_root(200, &root_only, "", None),
            Outcome::Rejected("the acknowledgement answers a different message".into())
        );

        assert_eq!(
            evaluate_correlated_with_root(200, &success("7"), "1.2.3", Some("7")),
            Outcome::Rejected("the acknowledgement answers a different message".into())
        );
        assert_eq!(
            evaluate_correlated_with_root(200, &success(""), "1.2.3", None),
            Outcome::Rejected("the acknowledgement does not name a message".into())
        );
        assert_eq!(
            evaluate_correlated_with_root(503, &root_only, "1.2.3", None),
            Outcome::Rejected("HTTP 503".into())
        );
        assert_eq!(
            evidence(&success_with_root(" 1.2.3 ", " 7 "))
                .control_id_root
                .as_deref(),
            Some("1.2.3")
        );
    }
}

#[cfg(test)]
mod whole_document_tests {
    use super::*;

    const NONE: &str = "no positive acknowledgement in the response";

    #[test]
    fn nothing_after_the_response_document_is_ignored() {
        let accepted = success("1");
        let fault = crate::Fault::server("PATIENTMARK").to_envelope();
        for body in [
            format!("{accepted}{fault}"),
            format!("{accepted}{accepted}"),
            format!("{accepted} trailing"),
        ] {
            assert_eq!(
                evaluate(200, &body),
                Outcome::Rejected("content after the response document".into())
            );
            assert_eq!(evidence(&body), Evidence::default());
            assert_eq!(
                evaluate_correlated(200, &body, "1"),
                Outcome::Rejected(NONE.into())
            );
        }
        let padded = format!("<?xml version=\"1.0\"?>{accepted}\r\n<!-- done -->\n");
        assert!(evaluate(200, &padded).is_accepted());
        assert!(evaluate_correlated(200, &padded, "1").is_accepted());
    }

    #[test]
    fn a_fault_outside_the_body_is_still_a_rejection() {
        let accepted = success("1");
        let beside = accepted.replace("<soapenv:Body>", "<Fault/><soapenv:Body>");
        let in_header =
            accepted.replace("<soapenv:Body>", "<Header><Fault/></Header><soapenv:Body>");
        let no_body = "<Envelope><Fault><faultstring>no</faultstring></Fault></Envelope>";
        for body in [beside.as_str(), in_header.as_str(), no_body] {
            assert_ne!(body, accepted);
            assert!(!evaluate(200, body).is_accepted(), "{body}");
            assert_eq!(evidence(body), Evidence::default(), "{body}");
            assert_eq!(
                evaluate_correlated(200, body, "1"),
                Outcome::Rejected("SOAP fault".into()),
                "{body}"
            );
        }
    }

    #[test]
    fn an_acknowledgement_naming_several_messages_names_none() {
        for ids in [
            r#"<targetMessage><id extension="1"/></targetMessage><targetMessage><id extension="2"/></targetMessage>"#,
            r#"<targetMessage><id extension="1"/><id extension="2"/></targetMessage>"#,
        ] {
            let body = format!(r#"<acknowledgement><typeCode code="AA"/>{ids}</acknowledgement>"#);
            assert_eq!(evidence(&body).control_id, None);
            for expected in ["1", "2"] {
                assert_eq!(
                    evaluate_correlated(200, &body, expected),
                    Outcome::Rejected("the acknowledgement does not name a message".into())
                );
            }
        }
    }
}

#[cfg(test)]
mod cut_short_tests {
    use super::*;

    const UNREADABLE: &str = "the response is not well-formed XML";

    #[test]
    fn markup_that_cannot_be_read_is_not_accepted() {
        let fault = crate::Fault::validation("bad").to_envelope();
        let success = success("1");
        // Each document cut at every point before its last byte.
        for whole in [&fault, &success] {
            for cut in (1..whole.len()).filter_map(|end| whole.get(..end)) {
                for body in [cut.to_string(), format!("\u{feff}\r\n {cut}")] {
                    assert_eq!(
                        evaluate(200, &body),
                        Outcome::Rejected(UNREADABLE.into()),
                        "{body}"
                    );
                    assert!(!evaluate_correlated(200, &body, "1").is_accepted());
                }
            }
        }
        // Text that is not markup says nothing against the status (rule 4).
        for body in ["", " \r\n", "OK", "received: 1 < 2"] {
            assert!(evaluate(200, body).is_accepted(), "{body}");
        }
    }
}
