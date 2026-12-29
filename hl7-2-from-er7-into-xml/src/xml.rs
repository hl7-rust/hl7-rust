//! Building the v2.xml element tree from parsed segments, and serializing it.

use crate::Hl7Error;
use er7::{Component, Field, Repetition, Segment, Separators, Subcomponent};
use hl7_core::v2::Dictionary;
use hl7_core::v2::dictionary::VARIABLE;
use std::fmt::Write as _;

/// XML namespace of the root element in every document this crate emits.
pub const V2XML_NAMESPACE: &str = "urn:hl7-org:v2xml";

/// One element of the output XML tree. Exactly one of `text` and `kids` is
/// meaningful at a time: a node with children is rendered as a container
/// element, a childless node with `text` as a text-bearing leaf, and a
/// childless node without `text` as a self-closing empty element (used for
/// the HL7® explicit null `""`).
#[derive(Debug, Clone)]
pub struct Node {
    /// XML element name, already sanitized by [`xml_name`].
    pub name: String,
    /// Element text content, when this is a childless, non-null leaf.
    pub text: Option<String>,
    /// Child elements, when this is a container.
    pub kids: Vec<Node>,
}

impl Node {
    /// A container node with no children yet (a group, segment, or group
    /// element such as `<ORM_O01.PATIENT>`).
    pub fn group(name: impl Into<String>) -> Self {
        Node {
            name: name.into(),
            text: None,
            kids: Vec::new(),
        }
    }

    /// A leaf node holding `value`. Only the empty string produces an
    /// element with no text (`<FOO/>`); the HL7 explicit null keeps its
    /// literal two-character text `""`, because the XML Encoding Rules give
    /// the two opposite meanings — an empty element "is treated as not
    /// existing", while `""` instructs the receiver to delete the value.
    pub fn leaf(name: impl Into<String>, value: &str) -> Self {
        let text = if value.is_empty() {
            None
        } else {
            Some(value.to_string())
        };
        Node {
            name: name.into(),
            text,
            kids: Vec::new(),
        }
    }

    /// A leaf node from a subcomponent, preserving the HL7 explicit null `""`.
    fn from_subcomponent(
        name: impl Into<String>,
        sub: &Subcomponent,
        separators: &Separators,
    ) -> Self {
        if sub.is_null() && !separators.is_delimiter('"') {
            Node::leaf(name, er7::message::NULL)
        } else {
            Node::leaf(name, &leaf_text(&sub.value(separators), separators))
        }
    }
}

/// Spell decoded data so that it still reads as data. Text that is literally
/// `""` would read as the explicit null, and XML cannot carry most control
/// characters, so both are written as HL7 hex escapes using the message's own
/// escape character.
fn leaf_text(decoded: &str, separators: &Separators) -> String {
    let mut out = String::with_capacity(decoded.len());
    if decoded == er7::message::NULL {
        er7::escape::Escape::Hex("2222").write_er7(&mut out, separators);
        return out;
    }
    for c in decoded.chars() {
        if is_forbidden_in_xml(c) {
            er7::escape::Escape::Hex(&hex(c)).write_er7(&mut out, separators);
        } else {
            out.push(c);
        }
    }
    out
}

/// XML 1.0 §2.2 forbids the C0 controls other than TAB, LF, and CR, and the
/// non-characters U+FFFE and U+FFFF, even as numeric character references.
fn is_forbidden_in_xml(c: char) -> bool {
    (u32::from(c) < 0x20 && !matches!(c, '\t' | '\n' | '\r'))
        || matches!(c, '\u{fffe}' | '\u{ffff}')
}

/// The UTF-8 bytes of `c` as uppercase hexadecimal.
fn hex(c: char) -> String {
    let mut out = String::new();
    for byte in c.encode_utf8(&mut [0; 4]).as_bytes() {
        let _ = write!(out, "{byte:02X}");
    }
    out
}

/// Keep only characters that are safe in an XML element name **and** that
/// cannot be mistaken for a group.
///
/// This is [`xml_name`] with `.` removed as well, and it is what segment
/// IDs go through. The reverse sibling crate has no message-structure
/// grammar and does not need one: it tells a group element from a segment
/// element by the `.` in a group's `{structure}.{group}` name, which works
/// because real segment IDs never contain one (that crate's spec §3.1).
/// `er7` is lenient about what it accepts as a segment ID, though, so a
/// message can carry `Z.1` — and writing that out as `<Z.1>` would hand
/// the reverse crate something it must read as a group, flattening the
/// segment and every value in it out of existence. Dropping the `.` here
/// keeps the one invariant the pair rests on true by construction.
#[must_use]
pub fn xml_segment_name(s: &str) -> String {
    xml_name(&s.replace('.', ""))
}

/// Keep only characters that are safe in an XML element name.
#[must_use]
pub fn xml_name(s: &str) -> String {
    let cleaned: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        .collect();
    if cleaned
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
    {
        cleaned
    } else {
        format!("X{cleaned}")
    }
}

/// The most empty elements one message may be padded with in schema mode
/// (spec §4a, rule 7).
///
/// The dictionary, not the message, decides how much padding an empty field
/// needs, so a few bytes can ask for a tree of any size when a dictionary's
/// types contain one another. The bundled types need tens of elements a
/// field; this allows for tens of thousands of segments.
pub const MAX_PADDING: usize = 1_000_000;

/// Convert one segment into its `<SEG>` element with typed field children.
///
/// `dictionary` supplies the field data types and, when `schema_shape` is
/// set, what the schema says about how often each field may appear.
/// `separators` is the delimiter set the message declared; it is needed
/// because `er7` stores subcomponent text exactly as it arrived and decodes
/// escape sequences on demand, so decoding happens here, at the point the
/// text becomes XML. `padding` is how many more empty elements the message
/// may be padded with; start each message at [`MAX_PADDING`].
///
/// # Errors
///
/// [`Hl7Error::TooMuchPadding`] when `schema_shape` is set and the segment
/// needs more than `padding` allows.
pub fn segment_to_node(
    seg: &Segment,
    separators: &Separators,
    dictionary: &Dictionary,
    schema_shape: bool,
    padding: &mut usize,
) -> Result<Node, Hl7Error> {
    let seg_name = xml_segment_name(&seg.name);
    let mut node = Node::group(&seg_name);

    // In schema mode the dictionary decides which positions exist, so that a
    // required-but-empty field still gets an element and nothing outside the
    // schema appears. Otherwise the message decides, as it always has.
    let declared = dictionary.segment_fields(&seg.name).map(<[String]>::len);
    let count = match (schema_shape, declared) {
        (true, Some(declared)) => declared,
        _ => seg.fields.len(),
    };

    // `n` is the 1-based field number beside the 0-based `index`, counted
    // by the iterator rather than by `index + 1` (RCA-INT).
    for (index, n) in (0..count).zip(1_usize..) {
        let name = format!("{seg_name}.{n}");
        let data_type = match dictionary.field_type(&seg.name, n) {
            // Decode OBX-2 only when the dictionary asks for OBX-5's type.
            Some(VARIABLE) => dictionary.variable_type(seg, separators),
            other => other,
        };
        let field = seg.fields.get(index);
        let cardinality = dictionary.field_cardinality(&seg.name, n);

        let present = |field: &&Field| {
            if schema_shape {
                !written_text(field, separators).is_empty()
            } else {
                !field.is_empty()
            }
        };

        let Some(field) = field.filter(present) else {
            // A field the schema requires is written even when the message
            // leaves it empty, so its position stays visible to a validator,
            // and it is written as the full tree its data type declares.
            if schema_shape && cardinality.required {
                node.kids
                    .push(declared_empty(&name, data_type, dictionary, 0, padding)?);
            }
            continue;
        };

        // A field the schema does not let repeat keeps its repetition
        // separator as ordinary text: splitting it would emit more elements
        // than the schema allows, and the document would stop validating.
        if schema_shape && !cardinality.repeats && field.repetitions.len() > 1 {
            let joined = flatten(field, separators);
            node.kids.push(repeat_node(
                &name,
                data_type,
                &joined,
                separators,
                dictionary,
                schema_shape,
                padding,
            )?);
            continue;
        }

        // Dropping blank repetitions beside a null can move the deletion
        // to another position or make it apply to the entire field.
        // Scan at most once, and only if we actually encounter a blank.
        let keep_blanks = std::cell::LazyCell::new(|| {
            !separators.is_delimiter('"')
                && field
                    .repetitions
                    .iter()
                    .flat_map(|rep| &rep.components)
                    .flat_map(|comp| &comp.subcomponents)
                    .any(Subcomponent::is_null)
        });
        for rep in &field.repetitions {
            if rep.is_empty() && !schema_shape {
                if *keep_blanks {
                    node.kids.push(Node::group(&name));
                }
                continue;
            }
            node.kids.push(repeat_node(
                &name,
                data_type,
                rep,
                separators,
                dictionary,
                schema_shape,
                padding,
            )?);
        }
    }
    Ok(node)
}

/// What the sender actually wrote in a field, for deciding whether the
/// position is occupied at all.
///
/// Trailing separators are not content: a `PID-9` of `^^` is three empty
/// components, which is the same as saying nothing, and the schema has no
/// reason to carry an element for it. Two *repetitions* are different — a
/// `PID-13` of `^^^~` says there are two of them, and the schema counts
/// elements — so the repetition separator survives the trim and keeps the
/// field occupied.
fn written_text(field: &Field, separators: &Separators) -> String {
    field
        .repetitions
        .iter()
        .map(|repetition| {
            repetition
                .to_er7(separators)
                .trim_end_matches([separators.component, separators.subcomponent])
                .to_string()
        })
        .collect::<Vec<String>>()
        .join(&separators.repetition.to_string())
}

/// Collapse a field's repetitions into the single repetition a
/// non-repeating field is read as.
///
/// The field's own ER7 text is re-split on the component and subcomponent
/// separators, so a `PID-13` of `A^B~C^D` under a schema that allows one
/// repetition reads as the three components `A`, `B~C`, `D` — the
/// repetition separator having become ordinary text in the second one.
/// Escapes are left encoded here exactly as they arrive; the leaf writers
/// decode them.
fn flatten(field: &Field, separators: &Separators) -> Repetition {
    let text = field.to_er7(separators);
    Repetition {
        components: text
            .split(separators.component)
            .map(|component| Component {
                subcomponents: component
                    .split(separators.subcomponent)
                    .map(Subcomponent::new)
                    .collect(),
            })
            .collect(),
    }
}

/// One field repetition -> one field element.
fn repeat_node(
    name: &str,
    dt: Option<&str>,
    rep: &Repetition,
    separators: &Separators,
    dictionary: &Dictionary,
    schema_shape: bool,
    padding: &mut usize,
) -> Result<Node, Hl7Error> {
    // Explicit null for the whole field: the null keeps its literal text,
    // which is what distinguishes "delete this" from an empty element's
    // "nothing was sent" (§4.4).
    if rep.is_null() && !separators.is_delimiter('"') {
        return Ok(Node::leaf(name, er7::message::NULL));
    }
    if let Some((dt, comps)) =
        dt.and_then(|dt| dictionary.composite_components(dt).map(|comps| (dt, comps)))
    {
        // Known composite type: children named after the type's components.
        let mut node = Node::group(name);
        // In schema mode the type decides how many components there are, so
        // every one it declares is written and anything past the end of the
        // declaration is dropped; otherwise the value decides.
        let count = if schema_shape {
            comps.len()
        } else {
            rep.components.len()
        };
        for (ci, number) in (0..count).zip(1_usize..) {
            let cname = format!("{dt}.{number}");
            let cdt = comps.get(ci).map(String::as_str);
            match rep.components.get(ci) {
                Some(comp) if !comp.is_empty() => node.kids.push(component_node(
                    &cname,
                    cdt,
                    comp,
                    separators,
                    dictionary,
                    schema_shape,
                    padding,
                )?),
                // A declared component the value does not reach is written
                // as the empty tree its own type declares, because the
                // schema requires the elements to be there.
                _ if schema_shape => node
                    .kids
                    .push(declared_empty(&cname, cdt, dictionary, 0, padding)?),
                _ => {}
            }
        }
        return Ok(node);
    }
    if schema_shape {
        // The schema says this element has no children, so whatever the
        // sender put there is its text — separators included. Inventing
        // positional children would put elements in the document that the
        // schema has no declaration for.
        return Ok(schema_leaf(name, &rep.components, separators));
    }
    if let [only] = rep.components.as_slice()
        && let [sub] = only.subcomponents.as_slice()
    {
        // Primitive (or unknown) type with a single value.
        return Ok(Node::from_subcomponent(name, sub, separators));
    }
    // Unknown structure: positional generic names SEG.n.m / SEG.n.m.k.
    let mut node = Node::group(name);
    for (number, comp) in (1_usize..).zip(&rep.components) {
        if comp.is_empty() {
            continue;
        }
        let cname = format!("{name}.{number}");
        node.kids
            .push(generic_component_node(&cname, comp, separators));
    }
    Ok(node)
}

fn component_node(
    cname: &str,
    cdt: Option<&str>,
    comp: &Component,
    separators: &Separators,
    dictionary: &Dictionary,
    schema_shape: bool,
    padding: &mut usize,
) -> Result<Node, Hl7Error> {
    // Keep a null on the component itself, even for a composite type.
    if comp.is_null() && !separators.is_delimiter('"') {
        return Ok(Node::leaf(cname, er7::message::NULL));
    }
    if let Some(cdt) = cdt.filter(|t| dictionary.is_composite(t)) {
        // Composite component: subcomponents named after its own components,
        // e.g. XPN.1 containing FN.1, or CX.4 containing HD.1/HD.2/HD.3.
        let subtypes = dictionary.composite_components(cdt).unwrap_or_default();
        let count = if schema_shape {
            subtypes.len()
        } else {
            comp.subcomponents.len()
        };
        let mut node = Node::group(cname);
        for (si, number) in (0..count).zip(1_usize..) {
            let sname = format!("{cdt}.{number}");
            match comp.subcomponents.get(si) {
                Some(sub) if !sub.is_empty() => {
                    node.kids
                        .push(Node::from_subcomponent(sname, sub, separators));
                }
                _ if schema_shape => node.kids.push(declared_empty(
                    &sname,
                    subtypes.get(si).map(String::as_str),
                    dictionary,
                    0,
                    padding,
                )?),
                _ => {}
            }
        }
        return Ok(node);
    }
    if schema_shape {
        return Ok(schema_leaf(cname, std::slice::from_ref(comp), separators));
    }
    Ok(generic_component_node(cname, comp, separators))
}

/// Write all parts of a schema-declared primitive into a single text node.
fn schema_leaf(name: &str, components: &[Component], separators: &Separators) -> Node {
    let mut text = String::new();
    for (i, component) in components.iter().enumerate() {
        if i > 0 {
            text.push(separators.component);
        }
        for (j, sub) in component.subcomponents.iter().enumerate() {
            if j > 0 {
                text.push(separators.subcomponent);
            }
            // Decode escapes directly. Subcomponent::value would also erase
            // a raw null marker embedded in this larger text value.
            text.push_str(&er7::escape::unescape(&sub.raw, separators));
        }
    }
    // Both callers already handled a raw null before expanding the type.
    // Two quotes after decoding here are data.
    let text = leaf_text(&text, separators);
    Node {
        text: (!text.is_empty()).then_some(text),
        ..Node::group(name)
    }
}

/// The tree a data type declares, with no values in it.
///
/// A schema that says `<xsd:element ref="HD.1"/>` with no `minOccurs`
/// requires the element, so a composite the message never reaches still has
/// to appear in full — `<CX.4><HD.1/><HD.2/><HD.3/></CX.4>` rather than
/// `<CX.4/>`. A primitive is a childless element, which renders self-closing.
///
/// `depth` guards against a dictionary whose types contain one another; a
/// well-formed one nests only a few levels. Depth alone does not bound the
/// size, since every level can be as wide as its type, so each element also
/// comes out of `padding`.
fn declared_empty(
    name: &str,
    dt: Option<&str>,
    dictionary: &Dictionary,
    depth: usize,
    padding: &mut usize,
) -> Result<Node, Hl7Error> {
    const MAX_DEPTH: usize = 8;
    *padding = padding.checked_sub(1).ok_or(Hl7Error::TooMuchPadding)?;
    let mut node = Node::group(name);
    if depth >= MAX_DEPTH {
        return Ok(node);
    }
    let Some(dt) = dt else {
        return Ok(node);
    };
    let Some(components) = dictionary.composite_components(dt) else {
        return Ok(node);
    };
    // RCA-EXC-2: `depth < MAX_DEPTH` was checked above, so `depth + 1` is at
    // most `MAX_DEPTH`.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "RCA-EXC-2: depth is below MAX_DEPTH here, proof above"
    )]
    let inner = depth + 1;
    for (number, component) in (1_usize..).zip(components) {
        node.kids.push(declared_empty(
            &format!("{dt}.{number}"),
            Some(component),
            dictionary,
            inner,
            padding,
        )?);
    }
    Ok(node)
}

fn generic_component_node(cname: &str, comp: &Component, separators: &Separators) -> Node {
    if let [sub] = comp.subcomponents.as_slice() {
        return Node::from_subcomponent(cname, sub, separators);
    }
    let mut node = Node::group(cname);
    for (number, sub) in (1_usize..).zip(&comp.subcomponents) {
        if sub.is_empty() {
            continue;
        }
        node.kids.push(Node::from_subcomponent(
            format!("{cname}.{number}"),
            sub,
            separators,
        ));
    }
    node
}

/// Serialize a document with XML declaration; the root element carries the
/// v2.xml namespace.
#[must_use]
pub fn render_document(root: &Node) -> String {
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    write_node(root, "", true, &mut out);
    out
}

/// `pad` is the indentation of this node's lines; each level of children
/// adds two spaces to it, so no depth is counted.
fn write_node(node: &Node, pad: &str, is_root: bool, out: &mut String) {
    let name = xml_name(&node.name);
    let attrs = if is_root {
        format!(" xmlns=\"{V2XML_NAMESPACE}\"")
    } else {
        String::new()
    };
    if !node.kids.is_empty() {
        let _ = writeln!(out, "{pad}<{name}{attrs}>");
        let inner = format!("{pad}  ");
        for kid in &node.kids {
            write_node(kid, &inner, false, out);
        }
        let _ = writeln!(out, "{pad}</{name}>");
    } else if let Some(text) = &node.text {
        let _ = writeln!(out, "{pad}<{name}{attrs}>{}</{name}>", escape_xml(text));
    } else {
        let _ = writeln!(out, "{pad}<{name}{attrs}/>");
    }
}

fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#13;"),
            // Converted values arrive already spelled with the message's escape
            // character; this keeps a hand-built `Node` well-formed too.
            c if is_forbidden_in_xml(c) => {
                let _ = write!(out, "\\X{}\\", hex(c));
            }
            _ => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_names() {
        assert_eq!(xml_name("PID"), "PID");
        assert_eq!(xml_name("Z<S>1"), "ZS1");
        assert_eq!(xml_name("2DX"), "X2DX");
        // A segment ID keeps no `.`: `<Z.1>` would be read as a group by
        // the reverse sibling crate, which would flatten the segment and
        // every value in it away.
        assert_eq!(xml_segment_name("Z.1"), "Z1");
        assert_eq!(xml_segment_name("PID"), "PID");
        assert_eq!(xml_segment_name(".."), "X");
    }

    #[test]
    fn escapes_text() {
        assert_eq!(escape_xml("a&b<c>d"), "a&amp;b&lt;c&gt;d");
    }

    #[test]
    fn degradation_trees_cover_empty_and_unexpected_shapes() {
        let separators = Separators::default();
        let dictionary = Dictionary::from_json(
            r#"{
                "types": {
                    "PAIR": ["ST", "ST"],
                    "LOOP": ["LOOP"]
                }
            }"#,
            "test",
        )
        .unwrap();

        assert!(Node::leaf("EMPTY", "").text.is_none());
        assert!(
            declared_empty("UNKNOWN", None, &dictionary, 0, &mut 99)
                .unwrap()
                .kids
                .is_empty()
        );
        assert!(
            !declared_empty("LOOP", Some("LOOP"), &dictionary, 0, &mut 99)
                .unwrap()
                .kids
                .is_empty()
        );

        let unexpected = Component {
            subcomponents: vec![
                Subcomponent::new(""),
                Subcomponent::new("middle"),
                Subcomponent::new(""),
            ],
        };
        let generic = component_node(
            "PAIR.1",
            Some("ST"),
            &unexpected,
            &separators,
            &dictionary,
            false,
            &mut 0,
        )
        .unwrap();
        assert_eq!(generic.kids.len(), 1);
        assert_eq!(generic.kids[0].text.as_deref(), Some("middle"));

        let composite = component_node(
            "OUTER.1",
            Some("PAIR"),
            &unexpected,
            &separators,
            &dictionary,
            false,
            &mut 0,
        )
        .unwrap();
        assert_eq!(composite.kids.len(), 1);

        let positional = repeat_node(
            "ZED.1",
            None,
            &Repetition {
                components: vec![Component::default(), unexpected],
            },
            &separators,
            &dictionary,
            false,
            &mut 0,
        )
        .unwrap();
        assert_eq!(positional.kids.len(), 1);
        assert_eq!(positional.kids[0].name, "ZED.1.2");
    }

    #[test]
    fn explicit_null_survives_at_component_and_subcomponent_levels_and_controls_escape() {
        let separators = Separators::default();
        let dictionary = hl7_core::v2::Version::V2_5.dictionary().unwrap();
        let raw = er7::parse("MSH|^~\\&|A\rPID|1||123||\"\"&A^\"\"\rZED|a^\"\"&b").unwrap();
        let pid =
            segment_to_node(&raw.segments[1], &separators, &dictionary, false, &mut 0).unwrap();
        let pid_xml = render_document(&pid);
        assert!(pid_xml.contains("<FN.1>\"\"</FN.1>"), "{pid_xml}");
        assert!(pid_xml.contains("<XPN.2>\"\"</XPN.2>"), "{pid_xml}");

        let zed =
            segment_to_node(&raw.segments[2], &separators, &dictionary, false, &mut 0).unwrap();
        let zed_xml = render_document(&zed);
        assert!(zed_xml.contains("<ZED.1.2.1>\"\"</ZED.1.2.1>"), "{zed_xml}");

        assert_eq!(
            escape_xml("a\0b\x07c\t\n\r\u{fffe}"),
            "a\\X00\\b\\X07\\c\t\n&#13;\\XEFBFBE\\"
        );

        let obx_raw = er7::parse("MSH|^~\\&|A\rOBX|1|ce|X||C1^TEXT").unwrap();
        let obx = segment_to_node(
            &obx_raw.segments[1],
            &separators,
            &dictionary,
            false,
            &mut 0,
        )
        .unwrap();
        let obx_xml = render_document(&obx);
        assert!(obx_xml.contains("<CE.1>C1</CE.1>"), "{obx_xml}");
        assert!(obx_xml.contains("<CE.2>TEXT</CE.2>"), "{obx_xml}");
    }
}
