//! Reading HL7® v2.xml XML Schema documents into dictionary tables.
//!
//! The v2.xml encoding is published as a set of schemas, and a site that
//! customises HL7 customises these files. Three of them describe everything
//! every message shares, and one more describes each message structure:
//!
//! ```text
//! <prefix>_types.xsd       composite data types and their components
//! <prefix>_fields.xsd      every SEG.n element and the data type it carries
//! <prefix>_segments.xsd    each segment's field list, with cardinality
//! ADT_A05.xsd, ...         one abstract message structure each
//! ```
//!
//! What each contributes, and the indirection that has to be followed, is
//! in `spec/index.md` §3.

use crate::dictionary::{Field, Item};
use crate::xml::Element;
use std::collections::{BTreeMap, BTreeSet};

/// The suffix HL7's schemas give the complexType carrying an element's
/// content: `PID.CONTENT` for the `PID` element.
pub const CONTENT: &str = ".CONTENT";

/// What the dictionary writes for a position the schema leaves unstated.
const UNSTATED: &str = "";

/// A reference from a sequence, with the cardinality the schema gave it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    /// The `ref` attribute's value.
    pub name: String,
    /// `minOccurs >= 1`. An absent `minOccurs` is 1, per XML Schema, which
    /// is what makes `<xsd:element ref="MSH"/>` required.
    pub required: bool,
    /// `maxOccurs` is `unbounded` or greater than one. An absent
    /// `maxOccurs` is 1.
    pub repeats: bool,
}

/// The local name of an XML `QName` (`tns:MSH` -> `MSH`, `MSH` -> `MSH`).
fn qname_local(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, local)| local)
}

/// The `ref`s of a complexType's sequence or choice, with their cardinality,
/// in document order.
///
/// The dictionary format has no way to say "one of these", so each
/// alternative of a choice is optional, and repeats when the choice does. The
/// same holds for a sequence or choice nested inside another.
#[must_use]
pub fn sequence_references(complex_type: &Element) -> Vec<Reference> {
    let mut references = Vec::new();
    for child in &complex_type.children {
        collect_references(child, true, false, &mut references);
    }
    references
}

/// Add what one part of a content model refers to. `required` and `repeats`
/// are what the parts around it allow. The XML reader's nesting limit bounds
/// the recursion.
fn collect_references(
    particle: &Element,
    required: bool,
    repeated: bool,
    references: &mut Vec<Reference>,
) {
    let required = required && is_required(particle);
    let repeated = repeated || repeats(particle);
    let alternatives = match particle.local_name() {
        "element" => {
            references.extend(particle.attribute("ref").map(|name| Reference {
                name: qname_local(name).to_string(),
                required,
                repeats: repeated,
            }));
            return;
        }
        "sequence" => false,
        "choice" => true,
        _ => return,
    };
    for child in &particle.children {
        collect_references(child, required && !alternatives, repeated, references);
    }
}

fn is_required(element: &Element) -> bool {
    match element.attribute("minOccurs") {
        None => true,
        Some(raw) => raw.parse::<u64>().map_or(true, |n| n >= 1),
    }
}

fn repeats(element: &Element) -> bool {
    match element.attribute("maxOccurs") {
        None => false,
        Some("unbounded") => true,
        Some(raw) => raw.parse::<u64>().is_ok_and(|n| n > 1),
    }
}

/// The three lookups that turn an element name into a data type name.
///
/// `element_type` maps `XPN.1` to the complexType carrying its content
/// (`XPN.1.CONTENT`); `children` maps a composite type to the elements it is
/// made of; `base` maps a content type to the type it extends. Resolving a
/// data type means following `base` until a type with children — a composite
/// — or one with neither — a primitive — is reached.
#[derive(Debug, Default)]
pub struct Types {
    element_type: BTreeMap<String, String>,
    children: BTreeMap<String, Vec<String>>,
    base: BTreeMap<String, String>,
}

impl Types {
    /// Add one schema's element, composite, and extension declarations.
    ///
    /// Both `complexContent` and `simpleContent` extensions are read: the
    /// first is how a composite component names its own composite type
    /// (`XPN.1.CONTENT` extends `FN`), the second is how a leaf names its
    /// primitive (`HD.1.CONTENT` extends `IS`).
    pub fn absorb(&mut self, root: &Element) {
        for element in root.children_named("element") {
            if let (Some(name), Some(type_name)) =
                (element.attribute("name"), element.attribute("type"))
            {
                self.element_type
                    .insert(name.to_string(), qname_local(type_name).to_string());
            }
        }
        for complex_type in root.children_named("complexType") {
            let Some(name) = complex_type.attribute("name") else {
                continue;
            };
            let references = sequence_references(complex_type);
            if !references.is_empty() {
                self.children.insert(
                    name.to_string(),
                    references.into_iter().map(|r| r.name).collect(),
                );
            }
            for wrapper in ["complexContent", "simpleContent"] {
                if let Some(base) = complex_type
                    .child(wrapper)
                    .and_then(|content| content.child("extension"))
                    .and_then(|extension| extension.attribute("base"))
                {
                    self.base
                        .insert(name.to_string(), qname_local(base).to_string());
                }
            }
        }
    }

    /// The data type of an element, following `.CONTENT` wrappers through.
    ///
    /// `MSH.3` is declared `type="HD"` and resolves straight to `HD`.
    /// `XPN.1` is declared `type="XPN.1.CONTENT"`, whose `complexContent`
    /// extends `FN`, so it resolves to `FN`. The walk stops at a type with
    /// children of its own. Cycles and unresolved dotted names leave
    /// the type unstated.
    #[must_use]
    pub fn data_type(&self, element_name: &str) -> &str {
        let Some(mut current) = self.element_type.get(element_name) else {
            return UNSTATED;
        };
        let mut seen = BTreeSet::new();
        while !self.children.contains_key(current) {
            let Some(next) = self.base.get(current) else {
                break;
            };
            if !seen.insert(current) {
                return UNSTATED;
            }
            current = next;
        }
        match current.as_str() {
            "varies" | "anyType" => "VAR",
            other if other.contains('.') => UNSTATED,
            other => other,
        }
    }

    /// Composite data types mapped to their component data types.
    ///
    /// Only real data type names are emitted. An HL7 data type is a short
    /// alphanumeric name such as `XPN` or `CX`, never a dotted one, so the
    /// `PID.CONTENT` and `XPN.1.CONTENT` entries that share this table are
    /// filtered out here.
    #[must_use]
    pub fn composites(&self) -> BTreeMap<String, Vec<String>> {
        self.children
            .iter()
            .filter(|(name, _)| !name.contains('.'))
            .filter_map(|(name, refs)| {
                let mut components = Vec::new();
                for reference in refs {
                    if let Some(slot) = numbered_slot(name, reference) {
                        set_slot(&mut components, slot, self.data_type(reference).to_string());
                    }
                }
                (!components.is_empty()).then(|| (name.clone(), components))
            })
            .collect()
    }
}

/// Every segment's field list, read from a `<prefix>_segments.xsd` root.
///
/// A segment whose sequence is empty contributes nothing: `Hxx.CONTENT` is
/// HL7's placeholder for an arbitrary Z-segment, and a dictionary that does
/// not mention a segment already means "unknown", which is what a wildcard
/// is.
#[must_use]
pub fn segments(root: &Element, types: &Types) -> BTreeMap<String, Vec<Field>> {
    let mut out = BTreeMap::new();
    for complex_type in root.children_named("complexType") {
        let Some(name) = complex_type.attribute("name").and_then(strip_content) else {
            continue;
        };
        if name.contains('.') {
            continue;
        }
        let mut fields: Vec<Field> = Vec::new();
        for reference in sequence_references(complex_type) {
            let Some(slot) = numbered_slot(name, &reference.name) else {
                continue;
            };
            let field = Field {
                data_type: types.data_type(&reference.name).to_string(),
                required: reference.required,
                repeats: reference.repeats,
            };
            set_slot(&mut fields, slot, field);
        }
        if !fields.is_empty() {
            out.insert(name.to_string(), fields);
        }
    }
    out
}

/// Write a field or component at its wire position, leaving gaps unstated.
fn set_slot<T: Default>(entries: &mut Vec<T>, slot: usize, value: T) {
    if let Some(existing) = entries.get_mut(slot) {
        *existing = value;
    } else {
        entries.resize_with(slot, T::default);
        entries.push(value);
    }
}

/// The zero-based slot of a ref belonging to this segment or composite.
/// The XML namespace prefix was already stripped by `sequence_references`.
fn numbered_slot(owner: &str, reference: &str) -> Option<usize> {
    let (name, digits) = reference.split_once('.')?;
    if name != owner || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits
        .parse::<usize>()
        .ok()
        .filter(|position| *position <= MAX_POSITION)
        .and_then(|position| position.checked_sub(1))
}

/// Fields and components share this limit because both lists grow to the
/// highest numbered reference.
const MAX_POSITION: usize = 10_000;

fn strip_content(name: &str) -> Option<&str> {
    name.strip_suffix(CONTENT)
}

/// Maximum group nesting depth and total items allowed while expanding a
/// message structure schema, preventing stack overflow and exponential DAG
/// blowup from adversarial or malformed schemas.
pub(crate) const MAX_STRUCTURE_DEPTH: usize = 64;
pub(crate) const MAX_STRUCTURE_ITEMS: usize = 50_000;

/// One message structure, read from its own schema.
///
/// The root complexType is `<ID>.CONTENT`; a group is a reference to
/// another element in the same file that has a `.CONTENT` type of its own,
/// such as `ADT_A05.PROCEDURE`. Groups are named in the dictionary without
/// the structure prefix, matching how the reading crates name group nodes:
/// the structure ID, a dot, then the group name.
#[must_use]
pub fn structure(root: &Element, structure_id: &str) -> Option<Vec<Item>> {
    let contents: BTreeMap<&str, &Element> = root
        .children_named("complexType")
        .filter_map(|complex_type| {
            let name = complex_type.attribute("name").and_then(strip_content)?;
            Some((name, complex_type))
        })
        .collect();
    contents.get(structure_id)?;
    let mut remaining = MAX_STRUCTURE_ITEMS;
    items_of(
        structure_id,
        &contents,
        structure_id,
        &mut Vec::new(),
        &mut remaining,
    )
}

fn items_of(
    owner: &str,
    contents: &BTreeMap<&str, &Element>,
    structure_id: &str,
    open: &mut Vec<String>,
    remaining: &mut usize,
) -> Option<Vec<Item>> {
    if open.len() >= MAX_STRUCTURE_DEPTH {
        return None;
    }
    let Some(complex_type) = contents.get(owner) else {
        return Some(Vec::new());
    };
    open.push(owner.to_string());
    let mut items = Vec::new();
    for reference in sequence_references(complex_type) {
        *remaining = remaining.checked_sub(1)?;
        let is_group =
            contents.contains_key(reference.name.as_str()) && !open.contains(&reference.name);
        if is_group {
            let group = reference
                .name
                .strip_prefix(&format!("{structure_id}."))
                .unwrap_or(&reference.name)
                .to_string();
            let children = items_of(&reference.name, contents, structure_id, open, remaining)?;
            items.push(Item::Group {
                name: group,
                required: reference.required,
                repeats: reference.repeats,
                items: children,
            });
        } else {
            items.push(Item::Segment {
                name: reference.name,
                required: reference.required,
                repeats: reference.repeats,
            });
        }
    }
    open.pop();
    Some(items)
}

/// The base-file prefix a structure schema includes, e.g. `2_5_1`.
///
/// Every structure schema includes `<prefix>_segments.xsd`, so any one of
/// them names the prefix. Reading it from the schemas rather than from the
/// directory name lets a directory be named for the sending system rather
/// than for the HL7 release.
#[must_use]
pub fn included_prefix(root: &Element) -> Option<String> {
    root.children_named("include")
        .filter_map(|include| include.attribute("schemaLocation"))
        .find_map(|location| {
            let file = location.rsplit(['/', '\\']).next().unwrap_or(location);
            file.strip_suffix("_segments.xsd")
                .filter(|prefix| !prefix.is_empty())
                .map(str::to_string)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::xml::parse;

    #[test]
    fn a_field_number_outside_one_to_the_maximum_has_no_slot() {
        assert_eq!(numbered_slot("PID", "PID.1"), Some(0));
        assert_eq!(numbered_slot("PID", "PID.5"), Some(4));
        assert_eq!(numbered_slot("PID", "PID.10000"), Some(9_999));
        for reference in [
            "PID.10001",
            "PID.99999999999999999999",
            "PID.0",
            "PID",
            "PID.",
            "PID.+1",
            "PID.2.1",
            "PIDX.1",
            "pid.1",
            "ZED.1",
        ] {
            assert_eq!(numbered_slot("PID", reference), None, "{reference}");
        }
    }

    #[test]
    fn a_field_lands_at_its_number_whatever_order_it_is_declared_in() {
        let root = parse(
            r#"<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema">
                 <xsd:complexType name="PID.CONTENT"><xsd:sequence>
                   <xsd:element ref="PID.3"/>
                   <xsd:element minOccurs="0" ref="PID.1"/>
                 </xsd:sequence></xsd:complexType>
               </xsd:schema>"#,
        )
        .unwrap();
        let fields = &segments(&root, &types())["PID"];
        assert_eq!(fields.len(), 3);
        assert!(!fields[0].required, "PID.1 replaced its placeholder");
        assert!(fields[2].required);
    }

    const TYPES: &str = r#"
      <xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema">
        <xsd:simpleType name="ST"><xsd:restriction base="xsd:string"/></xsd:simpleType>
        <xsd:complexType name="HD">
          <xsd:sequence>
            <xsd:element ref="HD.1"/><xsd:element ref="HD.2"/>
          </xsd:sequence>
        </xsd:complexType>
        <xsd:complexType name="HD.1.CONTENT">
          <xsd:simpleContent><xsd:extension base="IS"/></xsd:simpleContent>
        </xsd:complexType>
        <xsd:element name="HD.1" type="HD.1.CONTENT"/>
        <xsd:complexType name="HD.2.CONTENT">
          <xsd:simpleContent><xsd:extension base="ST"/></xsd:simpleContent>
        </xsd:complexType>
        <xsd:element name="HD.2" type="HD.2.CONTENT"/>
        <xsd:complexType name="XPN">
          <xsd:sequence><xsd:element ref="XPN.1"/></xsd:sequence>
        </xsd:complexType>
        <xsd:complexType name="XPN.1.CONTENT">
          <xsd:complexContent><xsd:extension base="HD"/></xsd:complexContent>
        </xsd:complexType>
        <xsd:element name="XPN.1" type="XPN.1.CONTENT"/>
      </xsd:schema>"#;

    fn types() -> Types {
        let mut types = Types::default();
        types.absorb(&parse(TYPES).unwrap());
        types
    }

    #[test]
    fn resolves_a_primitive_through_its_content_wrapper() {
        assert_eq!(types().data_type("HD.1"), "IS");
        assert_eq!(types().data_type("HD.2"), "ST");
    }

    #[test]
    fn resolves_a_composite_component_to_its_own_type() {
        assert_eq!(types().data_type("XPN.1"), "HD");
    }

    #[test]
    fn an_unknown_element_has_no_data_type() {
        assert_eq!(types().data_type("ZZZ.9"), "");
    }

    #[test]
    fn reordered_components_keep_their_numbers_and_invalid_refs_are_skipped() {
        let root = parse(
            r#"<schema>
                <complexType name="LOCAL"><sequence>
                    <element ref="LOCAL.3"/><element ref="LOCAL.other"/>
                    <element ref="LOCAL.1"/><element ref="LOCAL.10001"/>
                </sequence></complexType>
                <element name="LOCAL.1" type="ST"/><element name="LOCAL.3" type="HD"/>
                <complexType name="EMPTY"><sequence><element ref="EMPTY.0"/></sequence></complexType>
            </schema>"#,
        )
        .unwrap();
        let mut types = Types::default();
        types.absorb(&root);
        let composites = types.composites();
        assert_eq!(composites["LOCAL"], ["ST", "", "HD"]);
        assert!(!composites.contains_key("EMPTY"));
    }

    #[test]
    fn foreign_refs_cannot_replace_or_extend_fields_and_components() {
        let root = parse(
            r#"<schema xmlns:h="urn:hl7-org:v2xml">
                <element name="LOCAL.1" type="ST"/>
                <element name="ZED.1" type="LOCAL"/>
                <element name="OTHER.1" type="ID"/>
                <element name="OTHER.2" type="IS"/>
                <complexType name="LOCAL"><sequence>
                    <element ref="h:LOCAL.1"/>
                    <element ref="OTHER.1"/><element ref="h:OTHER.2"/>
                </sequence></complexType>
                <complexType name="ZED.CONTENT"><sequence>
                    <element ref="h:ZED.1" minOccurs="0" maxOccurs="unbounded"/>
                    <element ref="OTHER.1"/><element ref="h:OTHER.2"/>
                </sequence></complexType>
            </schema>"#,
        )
        .unwrap();
        let mut types = Types::default();
        types.absorb(&root);
        assert_eq!(types.composites()["LOCAL"], ["ST"]);
        let fields = segments(&root, &types);
        assert_eq!(fields["ZED"].len(), 1);
        let field = &fields["ZED"][0];
        assert_eq!(field.data_type, "LOCAL");
        assert!(!field.required && field.repeats);
    }

    #[test]
    fn composites_leave_out_the_dotted_helper_types() {
        let composites = types().composites();
        assert_eq!(
            composites.get("HD"),
            Some(&vec!["IS".to_string(), "ST".to_string()])
        );
        assert_eq!(composites.get("XPN"), Some(&vec!["HD".to_string()]));
        assert!(!composites.contains_key("HD.1.CONTENT"));
    }

    #[test]
    fn reads_cardinality_the_way_xml_schema_defines_it() {
        let root = parse(
            r#"<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema">
                 <xsd:complexType name="PID.CONTENT"><xsd:sequence>
                   <xsd:element ref="PID.1"/>
                   <xsd:element minOccurs="0" ref="PID.2"/>
                   <xsd:element minOccurs="0" maxOccurs="unbounded" ref="PID.3"/>
                   <xsd:element minOccurs="0" maxOccurs="10" ref="PID.4"/>
                   <xsd:element minOccurs="0" maxOccurs="1" ref="PID.5"/>
                 </xsd:sequence></xsd:complexType>
               </xsd:schema>"#,
        )
        .unwrap();
        let fields = segments(&root, &types());
        let pid = &fields["PID"];
        assert!(pid[0].required && !pid[0].repeats); // absent minOccurs is 1
        assert!(!pid[1].required && !pid[1].repeats);
        assert!(pid[2].repeats); // unbounded
        assert!(pid[3].repeats); // a bound above one still repeats
        assert!(!pid[4].repeats); // a bound of one does not
    }

    #[test]
    fn a_gap_in_the_field_numbers_is_left_unstated() {
        let root = parse(
            r#"<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema">
                 <xsd:complexType name="PID.CONTENT"><xsd:sequence>
                   <xsd:element ref="PID.3"/>
                 </xsd:sequence></xsd:complexType>
               </xsd:schema>"#,
        )
        .unwrap();
        let fields = segments(&root, &types());
        assert_eq!(fields["PID"].len(), 3);
        assert_eq!(fields["PID"][0], Field::default());
        assert_eq!(fields["PID"][2].data_type, "");
    }

    #[test]
    fn a_segment_with_no_fields_is_left_out_entirely() {
        let root = parse(
            r#"<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema">
                 <xsd:complexType name="Hxx.CONTENT"><xsd:sequence/></xsd:complexType>
               </xsd:schema>"#,
        )
        .unwrap();
        assert!(segments(&root, &types()).is_empty());
    }

    #[test]
    fn reads_a_structure_and_names_groups_without_the_prefix() {
        let root = parse(
            r#"<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema">
                 <xsd:include schemaLocation="2_5_1_segments.xsd"/>
                 <xsd:complexType name="ADT_A05.CONTENT"><xsd:sequence>
                   <xsd:element ref="MSH"/>
                   <xsd:element minOccurs="0" maxOccurs="unbounded" ref="ADT_A05.PROCEDURE"/>
                 </xsd:sequence></xsd:complexType>
                 <xsd:element name="ADT_A05" type="ADT_A05.CONTENT"/>
                 <xsd:complexType name="ADT_A05.PROCEDURE.CONTENT"><xsd:sequence>
                   <xsd:element ref="PR1"/>
                   <xsd:element minOccurs="0" maxOccurs="unbounded" ref="ROL"/>
                 </xsd:sequence></xsd:complexType>
               </xsd:schema>"#,
        )
        .unwrap();
        assert_eq!(included_prefix(&root).as_deref(), Some("2_5_1"));
        let items = structure(&root, "ADT_A05").unwrap();
        assert_eq!(
            items[0],
            Item::Segment {
                name: "MSH".into(),
                required: true,
                repeats: false
            }
        );
        assert!(matches!(&items[1], Item::Group { .. }));
        assert!(matches!(
            &items[1],
            Item::Group { name, required: false, repeats: true, items }
                if name == "PROCEDURE"
                    && items.len() == 2
                    && matches!(&items[0], Item::Segment { name, .. } if name == "PR1")
        ));
    }

    #[test]
    fn a_choice_and_a_nested_sequence_keep_every_segment() {
        let root = parse(
            r#"<schema>
                <complexType name="ORM_O01.CONTENT"><sequence>
                    <element ref="MSH"/>
                    <choice maxOccurs="unbounded"><element ref="OBR"/><element ref="RXO"/></choice>
                    <sequence minOccurs="0"><element ref="NTE"/><element ref="ORM_O01.DETAIL"/></sequence>
                    <sequence><element ref="BLG"/></sequence>
                    <any/>
                </sequence></complexType>
                <complexType name="ORM_O01.DETAIL.CONTENT">
                    <choice><element ref="RQD"/><sequence><element ref="ODS"/></sequence></choice>
                </complexType>
            </schema>"#,
        )
        .unwrap();
        let segment = |name: &str, required, repeats| Item::Segment {
            name: name.to_string(),
            required,
            repeats,
        };
        assert_eq!(
            structure(&root, "ORM_O01").unwrap(),
            vec![
                segment("MSH", true, false),
                segment("OBR", false, true),
                segment("RXO", false, true),
                segment("NTE", false, false),
                Item::Group {
                    name: "DETAIL".to_string(),
                    required: false,
                    repeats: false,
                    items: vec![segment("RQD", false, false), segment("ODS", false, false)],
                },
                segment("BLG", true, false),
            ]
        );
    }

    #[test]
    fn a_structure_the_file_does_not_declare_is_none() {
        let root = parse(r#"<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema"/>"#).unwrap();
        assert!(structure(&root, "ADT_A05").is_none());
    }

    #[test]
    fn malformed_or_recursive_schema_declarations_degrade_without_looping() {
        let root = parse(
            r#"<schema>
                <element name="A" type="A.CONTENT"/>
                <element name="missing-type"/>
                <complexType/>
                <complexType name="A.CONTENT"><simpleContent><extension base="B"/></simpleContent></complexType>
                <complexType name="B"><simpleContent><extension base="A.CONTENT"/></simpleContent></complexType>
            </schema>"#,
        )
        .unwrap();
        let mut types = Types::default();
        types.absorb(&root);
        assert_eq!(types.data_type("A"), "");

        let segments_root = parse(
            r#"<schema>
                <complexType/>
                <complexType name="X.1.CONTENT"><sequence><element ref="X.1"/></sequence></complexType>
                <complexType name="ZED.CONTENT"><sequence>
                    <element ref="not-a-position"/>
                    <element ref="ZED.3"/>
                </sequence></complexType>
            </schema>"#,
        )
        .unwrap();
        let segments = segments(&segments_root, &types);
        assert_eq!(segments["ZED"].len(), 3);

        let contents = BTreeMap::new();
        let mut remaining = MAX_STRUCTURE_ITEMS;
        assert_eq!(
            items_of("missing", &contents, "X", &mut Vec::new(), &mut remaining)
                .unwrap()
                .len(),
            0
        );
    }

    #[test]
    fn deep_or_diamond_structures_and_empty_prefixes_are_bounded() {
        use std::fmt::Write as _;

        let mut chain = String::from("<schema>");
        for i in 0_usize..=MAX_STRUCTURE_DEPTH {
            let next = i + 1;
            let _ = write!(
                chain,
                r#"<complexType name="G{i}.CONTENT"><sequence><element ref="G{next}"/></sequence></complexType>"#
            );
        }
        chain.push_str("</schema>");
        assert!(structure(&parse(&chain).unwrap(), "G0").is_none());

        let mut dag = String::from("<schema>");
        for i in 0_usize..20_usize {
            let next = i + 1;
            let _ = write!(
                dag,
                r#"<complexType name="D{i}.CONTENT"><sequence><element ref="D{next}"/><element ref="D{next}"/></sequence></complexType>"#
            );
        }
        dag.push_str("</schema>");
        assert!(structure(&parse(&dag).unwrap(), "D0").is_none());

        let empty_prefix =
            parse(r#"<schema><include schemaLocation="_segments.xsd"/></schema>"#).unwrap();
        assert_eq!(included_prefix(&empty_prefix), None);
    }

    #[test]
    fn prefixed_qnames_strip_prefixes_and_variable_types_map_to_var() {
        let root = parse(
            r#"<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema" xmlns:hl7="urn:hl7-org:v2xml">
                <xsd:element name="OBX.5" type="hl7:OBX.5.CONTENT"/>
                <xsd:complexType name="OBX.5.CONTENT">
                    <xsd:simpleContent><xsd:extension base="xsd:anyType"/></xsd:simpleContent>
                </xsd:complexType>
                <xsd:element name="VAR.1" type="hl7:varies"/>
                <xsd:complexType name="OBX.CONTENT">
                    <xsd:sequence><xsd:element ref="hl7:OBX.5"/></xsd:sequence>
                </xsd:complexType>
            </xsd:schema>"#,
        )
        .unwrap();
        let mut types = Types::default();
        types.absorb(&root);
        assert_eq!(types.data_type("OBX.5"), "VAR");
        assert_eq!(types.data_type("VAR.1"), "VAR");
        let segs = segments(&root, &types);
        assert_eq!(segs["OBX"][4].data_type, "VAR");
    }
}
