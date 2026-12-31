//! Convert HL7® v2.xml XML Schema files into the JSON dictionary the
//! `hl7-core` crates read.
//!
//! HL7 publishes the v2.xml encoding as a set of XML Schema documents, and
//! sites that customise HL7 customise those documents: a hospital's `PID`
//! is the standard's `PID` plus or minus whatever the local system actually
//! sends. `hl7-core` reads a dictionary rather than a schema, which is what
//! lets one build serve every release and every dialect — so this crate is
//! the bridge between the two. Point it at a directory of schemas and it
//! writes the dictionary that describes them.
//!
//! ```no_run
//! use hl7_2_from_xsd_into_json_dictionary::{Options, convert_directory};
//!
//! let document = convert_directory("schemas/paris".as_ref(), &Options::default())?;
//! std::fs::write("paris.json", document.to_json())?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The dictionary that comes out states cardinality as well as data types,
//! which is what lets `hl7-2-from-er7-into-xml` in schema mode produce a
//! document that validates against the very schemas it was built from. See
//! `spec/index.md` for the conversion rules (source of truth).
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

pub mod dictionary;
pub mod schema;

/// The XML reader this crate is built on, re-exported so a caller can name
/// [`xml::Element`] without adding its own dependency.
pub use hl7_2_xml_lite_helper as xml;

pub use dictionary::{Document, Field, Item};

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// What to put in the document beyond what the schemas say.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// A name for what this dictionary describes, recorded in the
    /// description. The reading crate takes the dictionary's name as an
    /// argument, so this is documentation, not data.
    pub name: Option<String>,
    /// Override the release the base-file prefix implies.
    pub version: Option<String>,
    /// A bundled release to layer this document over, e.g. `2.5`. Without
    /// it the document stands alone, which is what a full set of schemas
    /// justifies. It is written as given: a name the reading crate does not
    /// know gives a dictionary it cannot load.
    pub inherits: Option<String>,
    /// `CODE_TRIGGER` to the structure that carries it, e.g. `ADT_A28` to
    /// `ADT_A05`. Not derivable from the schemas: a schema directory holds
    /// `ADT_A05.xsd` but never says which trigger events arrive as one.
    pub aliases: BTreeMap<String, String>,
    /// Convert only these structures. Empty means every structure schema in
    /// the directory.
    pub structures: Vec<String>,
}

/// Why a directory of schemas could not be read as a dictionary.
#[derive(Debug)]
pub enum Error {
    /// A file could not be read, or (with [`std::io::ErrorKind::InvalidData`])
    /// a structure in it is larger than this crate reads.
    Io(PathBuf, std::io::Error),
    /// A file is not well-formed XML.
    Xml(PathBuf, xml::Error),
    /// No structure schema names a `<prefix>_segments.xsd` to include, so
    /// the base files cannot be found.
    NoPrefix(PathBuf),
    /// A structure schema does not declare the structure its filename names.
    NoStructure(PathBuf, String),
    /// `--structure` named something the directory has no schema for.
    UnknownStructure(String),
}

/// `text` with its control characters escaped, so that a file name or an
/// option value stays on one line of a message.
fn one_line(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_control() {
            shown.extend(c.escape_default());
        } else {
            shown.push(c);
        }
    }
    shown
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let shown = |path: &Path| one_line(&path.display().to_string());
        match self {
            Error::Io(path, error) => write!(f, "{}: {error}", shown(path)),
            Error::Xml(path, error) => write!(f, "{}: {error}", shown(path)),
            Error::NoPrefix(path) => write!(
                f,
                "{}: no structure schema includes a '<prefix>_segments.xsd', \
                 so the base schemas cannot be found",
                shown(path)
            ),
            Error::NoStructure(path, id) => write!(
                f,
                "{}: declares no '{}{}' complexType, so it does not describe \
                 the structure its filename names",
                shown(path),
                one_line(id),
                schema::CONTENT
            ),
            Error::UnknownStructure(id) => {
                write!(f, "no schema for structure {}", one_line(id))
            }
        }
    }
}

impl std::error::Error for Error {}

/// Convert a directory of HL7 v2.xml schemas into a dictionary document.
///
/// # Errors
///
/// [`Error`] when the directory cannot be listed, a file cannot be read, or a
/// structure passes the depth or size limit ([`Error::Io`]), when a file is not well-formed XML ([`Error::Xml`]),
/// when no structure schema names a base prefix to include
/// ([`Error::NoPrefix`]), when a structure schema does not declare the
/// structure its filename names ([`Error::NoStructure`]), or when
/// `options.structures` names one the directory has no schema for
/// ([`Error::UnknownStructure`]).
pub fn convert_directory(directory: &Path, options: &Options) -> Result<Document, Error> {
    let structure_files = structure_files(directory)?;

    // Cache structure XML roots read while locating the base-file prefix so
    // each file is only read and parsed once.
    let mut parsed_roots: BTreeMap<PathBuf, xml::Element> = BTreeMap::new();
    let mut base_prefix: Option<Option<String>> = None;
    for path in &structure_files {
        let root = read_xml(path)?;
        if let Some(found) = schema::included_prefix(&root) {
            parsed_roots.insert(path.clone(), root);
            base_prefix = Some(Some(found));
            break;
        }
        if includes_bare_segments(&root) {
            parsed_roots.insert(path.clone(), root);
            base_prefix = Some(None);
            break;
        }
        parsed_roots.insert(path.clone(), root);
    }
    let Some(base_prefix) = base_prefix else {
        return Err(Error::NoPrefix(directory.to_path_buf()));
    };

    let base_file = |kind: &str| match &base_prefix {
        Some(prefix) => directory.join(format!("{prefix}_{kind}.xsd")),
        None => directory.join(format!("{kind}.xsd")),
    };

    let fields = read_xml(&base_file("fields"))?;
    // The published schemas call the types file `datatypes.xsd`. Where the
    // conventional file is absent, the fields schema says what holds the types.
    let types_file = base_file("types");
    let included = included_files(directory, &fields);
    let type_files = if types_file.exists() || included.is_empty() {
        vec![types_file]
    } else {
        included
    };

    let mut types = schema::Types::default();
    for path in &type_files {
        types.absorb(&read_xml(path)?);
    }
    types.absorb(&fields);
    let segments = schema::segments(&read_xml(&base_file("segments"))?, &types);

    let mut structures = BTreeMap::new();
    for path in &structure_files {
        let id = structure_id(path);
        if type_files.contains(path)
            || (!options.structures.is_empty() && !options.structures.contains(&id))
        {
            continue;
        }
        let root = match parsed_roots.remove(path) {
            Some(root) => root,
            None => read_xml(path)?,
        };
        let declared = declares(&root, &format!("{id}{}", schema::CONTENT));
        if !declared && describes_no_structure(directory, &root, &structure_files) {
            continue;
        }
        let items = schema::structure(&root, &id).ok_or_else(|| {
            if declared {
                past_the_limits(path)
            } else {
                Error::NoStructure(path.clone(), id.clone())
            }
        })?;
        structures.insert(id, items);
    }
    for wanted in &options.structures {
        if !structures.contains_key(wanted) {
            return Err(Error::UnknownStructure(wanted.clone()));
        }
    }

    let source = source_name(directory);
    let prefix_note = match &base_prefix {
        Some(prefix) => format!(" (base prefix {prefix})"),
        None => String::new(),
    };
    let mut description = format!(
        "Generated by hl7-2-from-xsd-into-json-dictionary from the HL7 v2.xml \
         schemas in {source}/{prefix_note}. \
         Edit the schemas and regenerate; do not hand-edit."
    );
    if let Some(name) = &options.name {
        description = format!("{name}: {description}");
    }

    Ok(Document {
        version: options
            .version
            .clone()
            .or_else(|| base_prefix.as_deref().map(version_from_prefix)),
        description: Some(description),
        inherits: options.inherits.clone(),
        types: types.composites(),
        segments,
        aliases: options.aliases.clone(),
        structures,
    })
}

/// The `.xsd` files `root` includes, looked for by file name in `directory`.
fn included_files(directory: &Path, root: &xml::Element) -> Vec<PathBuf> {
    root.children_named("include")
        .filter_map(|include| include.attribute("schemaLocation"))
        .map(|location| location.rsplit(['/', '\\']).next().unwrap_or(location))
        .filter(|file| {
            Path::new(file)
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("xsd"))
        })
        .map(|file| directory.join(file))
        .collect()
}

/// True when `root` declares a complexType called `name`.
fn declares(root: &xml::Element, name: &str) -> bool {
    root.children_named("complexType")
        .any(|complex_type| complex_type.attribute("name") == Some(name))
}

/// True for the two published schemas that are not about one message
/// structure: the batch envelope (`batch.xsd`), and the file that only gathers
/// the structure files (`messages.xsd`).
fn describes_no_structure(
    directory: &Path,
    root: &xml::Element,
    structure_files: &[PathBuf],
) -> bool {
    declares(root, &format!("BATCH{}", schema::CONTENT))
        || (root.children_named("complexType").next().is_none()
            && included_files(directory, root)
                .iter()
                .any(|file| structure_files.contains(file)))
}

/// The error for a structure that is declared but too large to read.
fn past_the_limits(path: &Path) -> Error {
    let reason = format!(
        "the structure passes the limit of {} levels of groups or {} items",
        schema::MAX_STRUCTURE_DEPTH,
        schema::MAX_STRUCTURE_ITEMS
    );
    Error::Io(
        path.to_path_buf(),
        std::io::Error::new(std::io::ErrorKind::InvalidData, reason),
    )
}

fn includes_bare_segments(root: &xml::Element) -> bool {
    root.children_named("include")
        .filter_map(|include| include.attribute("schemaLocation"))
        .any(|location| {
            let file = location.rsplit(['/', '\\']).next().unwrap_or(location);
            file == "segments.xsd"
        })
}

fn source_name(directory: &Path) -> String {
    directory.file_name().map_or_else(
        || directory.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// `2_5_1` -> `2.5.1`, which is how a dictionary spells a release.
#[must_use]
pub fn version_from_prefix(prefix: &str) -> String {
    prefix.replace('_', ".")
}

/// Every structure schema in a directory, in sorted order.
///
/// A structure file is one that is not a base file, and the base files all
/// end in `_types.xsd`, `_fields.xsd`, or `_segments.xsd`.
fn structure_files(directory: &Path) -> Result<Vec<PathBuf>, Error> {
    let io_err = |error| Error::Io(directory.to_path_buf(), error);
    let entries = std::fs::read_dir(directory).map_err(io_err)?;
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry in entries {
        let path = entry.map_err(io_err)?.path();
        if is_structure_file(&path) {
            paths.push(path);
        }
    }
    paths.sort();
    Ok(paths)
}

fn is_structure_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    // Both comparisons ignore case: schemas arrive as they were exported,
    // and a vendor shipping `ADT_A05.XSD` should not be silently skipped on
    // a filesystem that does not care either.
    let name = name.to_ascii_lowercase();
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("xsd"))
        && !matches!(name.as_str(), "types.xsd" | "fields.xsd" | "segments.xsd")
        && !["_types.xsd", "_fields.xsd", "_segments.xsd"]
            .iter()
            .any(|base| name.ends_with(base))
}

fn structure_id(path: &Path) -> String {
    path.file_stem()
        .map_or_default(|stem| stem.to_string_lossy().into_owned())
}

fn read_xml(path: &Path) -> Result<xml::Element, Error> {
    let text =
        std::fs::read_to_string(path).map_err(|error| Error::Io(path.to_path_buf(), error))?;
    xml::parse(&text).map_err(|error| Error::Xml(path.to_path_buf(), error))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_helpers_cover_root_and_non_unicode_names() {
        assert_eq!(source_name(Path::new("/")), "/");
        assert!(is_structure_file(Path::new("ADT_A01.XSD")));
        assert!(!is_structure_file(Path::new("2_5_types.xsd")));
        assert!(!is_structure_file(Path::new("segments.xsd")));

        let bare =
            xml::parse(r#"<schema><include schemaLocation="segments.xsd"/></schema>"#).unwrap();
        assert!(includes_bare_segments(&bare));

        #[cfg(unix)]
        {
            use std::ffi::OsStr;
            use std::os::unix::ffi::OsStrExt;
            assert!(!is_structure_file(Path::new(OsStr::from_bytes(
                b"ADT_\xff.xsd"
            ))));
        }
    }

    #[test]
    fn converts_directory_with_unprefixed_base_files_and_multiple_structures() {
        let dir = std::env::temp_dir().join(format!(
            "hl7-xsd-bare-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("types.xsd"),
            r#"<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema">
                 <xsd:complexType name="ST"><xsd:simpleContent><xsd:extension base="xsd:string"/></xsd:simpleContent></xsd:complexType>
               </xsd:schema>"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("fields.xsd"),
            r#"<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema">
                 <xsd:complexType name="MSH.1.CONTENT"><xsd:simpleContent><xsd:extension base="ST"/></xsd:simpleContent></xsd:complexType>
                 <xsd:element name="MSH.1" type="MSH.1.CONTENT"/>
               </xsd:schema>"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("segments.xsd"),
            r#"<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema">
                 <xsd:complexType name="MSH.CONTENT"><xsd:sequence><xsd:element ref="MSH.1"/></xsd:sequence></xsd:complexType>
               </xsd:schema>"#,
        )
        .unwrap();
        let structure_xsd = |name: &str| {
            format!(
                r#"<xsd:schema xmlns:xsd="http://www.w3.org/2001/XMLSchema">
                     <xsd:include schemaLocation="segments.xsd"/>
                     <xsd:complexType name="{name}.CONTENT"><xsd:sequence><xsd:element ref="MSH"/></xsd:sequence></xsd:complexType>
                   </xsd:schema>"#
            )
        };
        std::fs::write(dir.join("ACK.xsd"), structure_xsd("ACK")).unwrap();
        std::fs::write(dir.join("ADT_A01.xsd"), structure_xsd("ADT_A01")).unwrap();

        let doc = convert_directory(&dir, &Options::default()).unwrap();
        assert_eq!(doc.version, None);
        assert!(doc.structures.contains_key("ACK"));
        assert!(doc.structures.contains_key("ADT_A01"));

        // Removing base files exercises each base-file IO error path.
        std::fs::remove_file(dir.join("segments.xsd")).unwrap();
        assert!(matches!(
            convert_directory(&dir, &Options::default()),
            Err(Error::Io(_, _))
        ));
        std::fs::remove_file(dir.join("fields.xsd")).unwrap();
        assert!(matches!(
            convert_directory(&dir, &Options::default()),
            Err(Error::Io(_, _))
        ));
        std::fs::remove_file(dir.join("types.xsd")).unwrap();
        assert!(matches!(
            convert_directory(&dir, &Options::default()),
            Err(Error::Io(_, _))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
