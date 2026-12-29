//! Compare v2.5 field types with an independent schema directory (spec §7.1).
#![forbid(unsafe_code)]

use hl7_2_from_xsd_into_json_dictionary::{Options, convert_directory, xml};
use hl7_core::v2::{Dictionary, Version};
use std::collections::BTreeSet;
use std::error::Error;
use std::path::Path;
use std::process::ExitCode;

type Position<'a> = (&'a str, usize);
const PILOT: [Position<'static>; 4] = [("MRG", 6), ("MRG", 7), ("SPM", 22), ("SPM", 25)];

// Conversion uses the first structure's prefix. For independent evidence
// we also need to know that later schemas agree with that choice.
fn base_prefix(name: &str) -> Option<&str> {
    let file = name.rsplit(['/', '\\']).next()?;
    let (prefix, kind) = file.rsplit_once('_').unwrap_or(("", file));
    ["types.xsd", "fields.xsd", "segments.xsd"]
        .iter()
        .any(|base| kind.eq_ignore_ascii_case(base))
        .then_some(prefix)
}

fn check_release(directory: &Path) -> Result<(), Box<dyn Error>> {
    let mut prefixes = BTreeSet::new();
    for entry in std::fs::read_dir(directory)? {
        let path = entry?.path();
        if !path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("xsd"))
        {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("invalid XSD filename")?;
        let root = xml::parse(&std::fs::read_to_string(&path)?)?;
        let includes = root
            .children_named("include")
            .filter_map(|node| node.attribute("schemaLocation"));
        prefixes.extend(
            std::iter::once(name)
                .chain(includes)
                .filter_map(base_prefix)
                .map(str::to_owned),
        );
    }
    if prefixes.len() != 1 || !(prefixes.contains("2_5") || prefixes.contains("2.5")) {
        return Err(
            "expected one consistent v2.5 base prefix across all schemas and includes".into(),
        );
    }
    Ok(())
}

fn positions(dictionary: &Dictionary) -> impl Iterator<Item = Position<'_>> {
    dictionary.segment_names().flat_map(|name| {
        let fields = dictionary.segment_fields(name).into_iter().flatten();
        (1..).zip(fields).filter_map(move |(number, data_type)| {
            (!data_type.is_empty()).then_some((name, number))
        })
    })
}

fn compare(
    bundled: &Dictionary,
    generated: &Dictionary,
    pilot: bool,
) -> Result<(Vec<String>, bool), &'static str> {
    if bundled.version() != Some("2.5") || generated.version() != Some("2.5") {
        return Err("both dictionaries must declare version 2.5");
    }
    let fields: BTreeSet<_> = if pilot {
        PILOT.into_iter().collect()
    } else {
        positions(bundled).chain(positions(generated)).collect()
    };
    let mut rows = Vec::new();
    let mut agree = true;
    for (segment, number) in fields {
        let left = bundled.field_type(segment, number);
        let right = generated.field_type(segment, number);
        agree &= left.is_some() && left == right;
        let status = match (left, right) {
            (None, _) | (_, None) => "missing",
            (Some(a), Some(b)) if a != b => "mismatch",
            _ if pilot => "match",
            _ => continue,
        };
        rows.push(format!(
            "{segment}-{number} {status} bundled={} generated={}",
            left.unwrap_or("-"),
            right.unwrap_or("-")
        ));
    }
    Ok((rows, agree))
}

fn run() -> Result<ExitCode, Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let (path, pilot) = match args.as_slice() {
        [path] if path != "--pilot" => (path, false),
        [flag, path] if flag == "--pilot" => (path, true),
        _ => return Err("usage: compare_fields [--pilot] DIRECTORY".into()),
    };
    let directory = Path::new(path);
    check_release(directory)?;
    let document = convert_directory(directory, &Options::default())?;
    let generated = Dictionary::from_json(&document.to_json(), "generated")?;
    let bundled = Version::V2_5.dictionary()?;
    let (rows, agree) = compare(&bundled, &generated, pilot)?;
    for row in rows {
        println!("{row}");
    }
    Ok(if agree {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn main() -> ExitCode {
    run().unwrap_or_else(|err| {
        eprintln!("compare_fields: {err}");
        ExitCode::from(2)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognizes_only_base_names_in_includes() {
        assert_eq!(base_prefix("2_5_fields.xsd"), Some("2_5"));
        assert_eq!(base_prefix("../base/2.5_types.xsd"), Some("2.5"));
        assert_eq!(base_prefix(r"base\2_5_1_SEGMENTS.XSD"), Some("2_5_1"));
        assert_eq!(base_prefix("segments.xsd"), Some(""));
        assert_eq!(base_prefix("2_5_segments.xsd/ADT_A01.xsd"), None);
        assert_eq!(base_prefix("types.xsd.bak"), None);
    }

    #[test]
    fn compares_stated_types_at_numeric_positions() -> Result<(), Box<dyn Error>> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("samples/example");
        let document = convert_directory(&path, &Options::default())?;
        let original = Dictionary::from_json(&document.to_json(), "original")?;
        assert_eq!(compare(&original, &original, false)?, (vec![], true));

        // Same ten declarations in reverse segment order, with sparse keys
        // and no cardinalities. Gaps must not shift later fields.
        let reordered = r#"{"segments":{
            "PID":{"5":"ST","3":"CX","1":"SI"},
            "MSH":{"10":"ST","7":"TS","3":"HD","2":"ST","1":"ST"},
            "MRG":{"1":"CX"},"EVN":{"2":"TS"}
        },"version":"2.5"}"#;
        let read = |text: &str| Dictionary::from_json(text, "copy");
        assert_eq!(
            compare(&original, &read(reordered)?, false)?,
            (vec![], true)
        );
        let changed = read(
            &reordered
                .replace(r#""10":"ST","#, "")
                .replace(r#""3":"HD""#, r#""3":"IS""#),
        )?;
        let expected = (
            vec![
                "MSH-3 mismatch bundled=HD generated=IS".into(),
                "MSH-10 missing bundled=ST generated=-".into(),
            ],
            false,
        );
        assert_eq!(compare(&original, &changed, false)?, expected);
        assert_eq!(compare(&read(reordered)?, &changed, false)?, expected);
        assert_eq!(
            compare(&changed, &original, false)?.0,
            [
                "MSH-3 mismatch bundled=IS generated=HD",
                "MSH-10 missing bundled=- generated=ST",
            ]
        );
        Ok(())
    }

    fn synthetic_dictionary(source: &str) -> Result<Dictionary, Box<dyn Error>> {
        use hl7_2_from_xsd_into_json_dictionary::{Document, schema};

        let root = xml::parse(source)?;
        let mut types = schema::Types::default();
        types.absorb(&root);
        let document = Document {
            version: Some("2.5".into()),
            segments: schema::segments(&root, &types),
            ..Document::default()
        };
        Ok(Dictionary::from_json(&document.to_json(), "generated")?)
    }

    #[test]
    fn pilot_needs_a_reference_to_the_actual_field() -> Result<(), Box<dyn Error>> {
        // Both declarations have the expected type. Only the ref changes.
        let source = r#"<schema xmlns:h="urn:hl7-org:v2xml">
            <element name="MRG.6" type="CX"/><element name="ZED.6" type="CX"/>
            <element name="MRG.7" type="XPN"/>
            <element name="SPM.22" type="A"/><element name="SPM.25" type="B"/>
            <complexType name="MRG.CONTENT"><sequence>
                <element ref="h:MRG.6"/><element ref="h:MRG.7"/>
            </sequence></complexType>
            <complexType name="SPM.CONTENT"><sequence>
                <element ref="SPM.22"/><element ref="SPM.25"/>
            </sequence></complexType>
        </schema>"#;
        let expected = synthetic_dictionary(source)?;
        assert!(compare(&expected, &expected, true)?.1);
        let changed = synthetic_dictionary(&source.replace("h:MRG.6", "h:ZED.6"))?;
        let (rows, agree) = compare(&expected, &changed, true)?;
        assert!(!agree);
        assert_eq!(
            rows,
            [
                "MRG-6 missing bundled=CX generated=-",
                "MRG-7 match bundled=XPN generated=XPN",
                "SPM-22 match bundled=A generated=A",
                "SPM-25 match bundled=B generated=B",
            ]
        );
        Ok(())
    }

    #[test]
    fn cyclic_types_cannot_confirm_a_pilot_control() -> Result<(), Box<dyn Error>> {
        // The cycle starts with the expected type. Returning the first
        // repeated name would falsely confirm MRG-6.
        let generated = synthetic_dictionary(
            r#"<schema>
                <element name="MRG.6" type="CX"/>
                <element name="MRG.7" type="XPN"/>
                <complexType name="CX"><simpleContent><extension base="LOOP"/></simpleContent></complexType>
                <complexType name="LOOP"><simpleContent><extension base="CX"/></simpleContent></complexType>
                <complexType name="MRG.CONTENT"><sequence>
                    <element ref="MRG.6"/><element ref="MRG.7"/>
                </sequence></complexType>
            </schema>"#,
        )?;
        let bundled = Version::V2_5.dictionary()?;
        let (rows, agree) = compare(&bundled, &generated, true)?;
        assert!(!agree);
        assert!(rows.starts_with(&[
            "MRG-6 missing bundled=CX generated=-".into(),
            "MRG-7 match bundled=XPN generated=XPN".into(),
        ]));
        Ok(())
    }

    #[test]
    fn pilot_requires_evidence_for_each_position_and_release() -> Result<(), Box<dyn Error>> {
        let a = Dictionary::from_json(
            r#"{"version":"2.5","segments":{"MRG":{"6":"A","7":"B"},"SPM":{"22":"C"}}}"#,
            "a",
        )?;
        let b = Dictionary::from_json(
            r#"{"version":"2.5","segments":{"MRG":{"6":"A","7":"B"},"SPM":{"22":"D"}}}"#,
            "b",
        )?;
        let (rows, agree) = compare(&a, &b, true)?;
        assert!(!agree);
        assert_eq!(
            rows,
            [
                "MRG-6 match bundled=A generated=A",
                "MRG-7 match bundled=B generated=B",
                "SPM-22 mismatch bundled=C generated=D",
                "SPM-25 missing bundled=- generated=-",
            ]
        );
        assert!(!compare(&a, &a, true)?.1);
        for other in [r#"{}"#, r#"{"version":"2.5.1"}"#] {
            let other = Dictionary::from_json(other, "wrong release")?;
            assert_eq!(
                compare(&a, &other, true),
                Err("both dictionaries must declare version 2.5")
            );
        }
        Ok(())
    }
}
