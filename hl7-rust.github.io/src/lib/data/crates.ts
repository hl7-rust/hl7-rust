/**
 * The crate catalog.
 *
 * One entry per Cargo workspace member of https://github.com/hl7-rust/hl7-rust.
 * Everything on this site that lists, links to, or describes a crate reads it
 * from here, so a new crate is one entry rather than a search-and-replace.
 *
 * `version` is the version published on crates.io at the time of writing; it is
 * shown as "latest known", never as a version constraint to copy.
 */

export type CrateCategory = 'core' | 'transport' | 'conversion' | 'serde' | 'tooling';

export interface Crate {
  /** Cargo package name, which is also the directory name in the workspace. */
  name: string;
  /** Rust module path (`hl7_core::v2`), for prose that names the `use` line. */
  ident: string;
  /** URL slug under /crates/. Same as `name`. */
  slug: string;
  /** One line, sentence case, no trailing period. */
  tagline: string;
  /** A paragraph: what it is and when you would reach for it. */
  summary: string;
  category: CrateCategory;
  version: string;
  /** Has a normative spec/index.md. */
  spec: boolean;
  /** Installed binary name, if the crate ships one. */
  binary?: string;
  /** Cargo features, in declaration order. */
  features?: { name: string; default: boolean; effect: string }[];
  /** Direct dependencies, as the crate's own README states them. */
  dependencies: string[];
  /** Crates in this catalog that are worth reading next. */
  related: string[];
}

export const CATEGORIES: Record<CrateCategory, { label: string; blurb: string }> = {
  core: {
    label: 'Core',
    blurb: 'The crate you add, and the one that holds the logic.'
  },
  transport: {
    label: 'Transports',
    blurb: 'Getting messages across a network, and answering them.'
  },
  conversion: {
    label: 'Format conversions',
    blurb: 'ER7 in both directions against both target formats.'
  },
  serde: {
    label: 'Serde support',
    blurb: 'Serialize and deserialize the v2 and v3 values with Serde — JSON, YAML, or any other format the caller picks.'
  },
  tooling: {
    label: 'Tooling and helpers',
    blurb: 'The macros, the dictionary builder, the shared XML reader, the test-message generator, the redactor, and the hl7 command.'
  }
};

export const CRATES: Crate[] = [
  {
    name: 'hl7',
    ident: 'hl7',
    slug: 'hl7',
    tagline: 'The one crate to add: everything else is a feature',
    summary:
      'A thin wrapper and nothing else. `hl7::v2` and `hl7::v3` are on by default; fake messages, MLLP, SOAP, conversions, dictionaries, and Serde are opt-in features, and `full` takes them all. The `cli` and `full` features expose `hl7::cli::run()`. Install the command with `cargo install hl7-cli`.',
    category: 'core',
    version: '0.14.0',
    spec: false,
    features: [
      { name: 'v2', default: true, effect: '`hl7::v2`, from `hl7-core`.' },
      { name: 'v3', default: true, effect: '`hl7::v3`, from `hl7-core`.' },
      { name: 'derive', default: false, effect: 'The v2 derive macros.' },
      { name: 'derive-v3', default: false, effect: 'The v3 derive macro, `#[derive(FromElement)]`.' },
      { name: 'cli', default: false, effect: '`hl7::cli::run()` runs the command with the current process arguments.' },
      { name: 'fake', default: false, effect: '`hl7::fake`: synthetic test messages.' },
      { name: 'mllp', default: false, effect: '`hl7::mllp`; also `mllp-clock` and `mllp-noncompliance`.' },
      { name: 'redact', default: false, effect: '`hl7::redact`: mask a message before logging it.' },
      { name: 'soap-v2', default: false, effect: '`hl7::soap_v2`.' },
      { name: 'soap-v3', default: false, effect: '`hl7::soap_v3`.' },
      { name: 'convert', default: false, effect: '`hl7::convert`: ER7 to and from JSON and XML.' },
      { name: 'dictionary', default: false, effect: '`hl7::dictionary`: XSD to JSON dictionary.' },
      { name: 'serde', default: false, effect: '`hl7::serde`, for the standards turned on.' },
      { name: 'full', default: false, effect: 'All of the above, except `mllp-noncompliance`.' }
    ],
    dependencies: ['hl7-core'],
    related: ['hl7-core', 'hl7-cli', 'hl7-fake', 'serde-hl7']
  },
  {
    name: 'hl7-core',
    ident: 'hl7_core',
    slug: 'hl7-core',
    tagline: 'The logic: HL7 v2 and v3',
    summary:
      'The code behind `hl7`. `v2` covers releases 2.1 through 2.9 in three modes — generic, schema-based, and struct-based — with validation and editing. `v3` is a foundation: the Reference Information Model classes, their data types, and the three-level message envelope. It replaces the earlier `hl7-2` and `hl7-3` crates.',
    category: 'core',
    version: '0.4.0',
    spec: true,
    features: [
      { name: 'v2', default: true, effect: '`hl7_core::v2`; pulls in `er7-core`.' },
      { name: 'v3', default: true, effect: '`hl7_core::v3`; pulls in `hl7-2-xml-lite-helper`.' },
      { name: 'derive', default: false, effect: 'Both of `derive-v2` and `derive-v3`.' },
      { name: 'derive-v2', default: false, effect: '`#[derive(FromHl7)]` and `#[derive(ToHl7)]`.' },
      { name: 'derive-v3', default: false, effect: '`#[derive(FromElement)]`.' }
    ],
    dependencies: ['er7-core', 'hl7-2-xml-lite-helper'],
    related: ['hl7', 'hl7-2-derive', 'hl7-3-derive', 'hl7-2-mllp', 'serde-hl7-v2', 'serde-hl7-v3']
  },
  {
    name: 'hl7-2-mllp',
    ident: 'hl7_2_mllp',
    slug: 'hl7-2-mllp',
    tagline: 'MLLP: HL7 v2 framed on a TCP stream',
    summary:
      'The Minimal Lower Layer Protocol is three bytes of framing and nothing more. This crate is what people actually need on top of it: whole messages out of a chopped-up stream, an acknowledgement that names the message it answers, and a bound on what a broken peer can allocate.',
    category: 'transport',
    version: '0.10.0',
    spec: true,
    features: [
      { name: 'ack', default: true, effect: 'Acknowledgement generation; pulls in `hl7-core`.' },
      { name: 'clock', default: false, effect: '`acknowledge_now`; pulls in `jiff`. Implies `ack`.' },
      { name: 'noncompliance', default: false, effect: 'The default framing tolerance becomes lenient.' }
    ],
    dependencies: ['hl7-core (feature `ack`)', 'jiff (feature `clock`)'],
    related: ['hl7-core', 'hl7-2-soap']
  },
  {
    name: 'hl7-2-soap',
    ident: 'hl7_2_soap',
    slug: 'hl7-2-soap',
    tagline: 'HL7 v2 carried in a SOAP envelope over HTTP',
    summary:
      'The other v2 transport — what an estate ends up with when messages have to cross a boundary that speaks HTTP, or when the far end was built by a team who had a WSDL and no socket. The envelope, faults that carry their HTTP status, payload carriage, WSDL, and response evaluation. No HTTP client and no HTTP server.',
    category: 'transport',
    version: '0.6.0',
    spec: true,
    dependencies: ['hl7-2-xml-lite-helper'],
    related: ['hl7-core', 'hl7-2-mllp', 'hl7-3-soap']
  },
  {
    name: 'hl7-3-soap',
    ident: 'hl7_3_soap',
    slug: 'hl7-3-soap',
    tagline: 'HL7 v3 carried in a SOAP envelope over HTTP',
    summary:
      'For v3, SOAP is not the alternative transport — it is the transport. v3 was designed alongside SOAP/WS-*, and real deployments carry it that way. Same shape as its `hl7-2-soap` cousin, plus the real HL7 v3 acknowledgement (`MCCI_IN000002UV01`).',
    category: 'transport',
    version: '0.7.0',
    spec: true,
    dependencies: ['hl7-2-xml-lite-helper'],
    related: ['hl7-core', 'hl7-2-soap']
  },
  {
    name: 'hl7-2-from-er7-into-xml',
    ident: 'hl7_2_from_er7_into_xml',
    slug: 'hl7-2-from-er7-into-xml',
    tagline: 'ER7 → the official v2.xml XML representation',
    summary:
      'Pipe-delimited ER7 into `urn:hl7-org:v2xml`, with components named after their HL7 v2.5 data types. Since 0.5.0 the tables and grammars come from the `hl7-core` dictionary, which is what lets `--dictionary` convert against a vendor’s own XML Schema instead of the bundled v2.5 release.',
    category: 'conversion',
    version: '0.15.0',
    spec: true,
    dependencies: ['er7-core', 'hl7-core'],
    related: ['hl7-2-from-xml-into-er7', 'hl7-2-from-er7-into-json', 'hl7-2-from-xsd-into-json-dictionary']
  },
  {
    name: 'hl7-2-from-xml-into-er7',
    ident: 'hl7_2_from_xml_into_er7',
    slug: 'hl7-2-from-xml-into-er7',
    tagline: 'v2.xml XML → ER7',
    summary:
      'The inverse of the crate above, and it needs no HL7 v2.5 dictionary at all: every element name the forward crate writes already carries its own position as the number after the last dot, so reversal is a purely structural rebuild.',
    category: 'conversion',
    version: '0.13.0',
    spec: true,
    dependencies: ['er7-core', 'hl7-2-xml-lite-helper'],
    related: ['hl7-2-from-er7-into-xml', 'hl7-2-from-json-into-er7', 'hl7-2-xml-lite-helper']
  },
  {
    name: 'hl7-2-from-er7-into-json',
    ident: 'hl7_2_from_er7_into_json',
    slug: 'hl7-2-from-er7-into-json',
    tagline: 'ER7 → typed JSON',
    summary:
      'There is no official "v2.json" to target, so this crate defines its own mapping — designed to preserve everything v2.xml preserves while using idiomatic JSON (real arrays, real `null`) instead of XML’s constructs. Same ER7 parser, same data-type tables, and same grammars as the XML sibling.',
    category: 'conversion',
    version: '0.13.0',
    spec: true,
    dependencies: ['er7-core', 'hl7-core'],
    related: ['hl7-2-from-json-into-er7', 'hl7-2-from-er7-into-xml', 'hl7-2-from-xsd-into-json-dictionary', 'serde-hl7-v2']
  },
  {
    name: 'hl7-2-from-json-into-er7',
    ident: 'hl7_2_from_json_into_er7',
    slug: 'hl7-2-from-json-into-er7',
    tagline: 'Typed JSON → ER7',
    summary:
      'The inverse of the JSON forward crate, on the same position-carries-the-name principle as the XML reverse crate, plus a minimal dependency-free JSON reader covering the full RFC 8259 grammar.',
    category: 'conversion',
    version: '0.12.0',
    spec: true,
    dependencies: ['er7-core'],
    related: ['hl7-2-from-er7-into-json', 'hl7-2-from-xml-into-er7']
  },
  {
    name: 'hl7-2-derive',
    ident: 'hl7_2_derive',
    slug: 'hl7-2-derive',
    tagline: '#[derive(FromHl7)] and #[derive(ToHl7)] for struct mode',
    summary:
      'Map a struct’s fields to HL7 v2 message paths once, in the type definition, instead of writing the same accessor calls at every call site. You do not depend on this crate directly — it arrives through `hl7-core`’s `derive` feature, which keeps `syn` and `quote` out of the default build.',
    category: 'tooling',
    version: '0.5.1',
    spec: false,
    dependencies: ['proc-macro2', 'quote', 'syn'],
    related: ['hl7-core', 'hl7-3-derive']
  },
  {
    name: 'hl7-3-derive',
    ident: 'hl7_3_derive',
    slug: 'hl7-3-derive',
    tagline: '#[derive(FromElement)] for HL7 v3 struct mode',
    summary:
      'Maps struct fields to XML element attributes and children. Like its v2 cousin it arrives through a feature rather than a direct dependency; an absent attribute reads as that field’s `Default`, while a present but malformed value returns `Error::InvalidValue`.',
    category: 'tooling',
    version: '0.6.0',
    spec: false,
    dependencies: ['proc-macro2', 'quote', 'syn'],
    related: ['hl7-core', 'hl7-2-derive']
  },
  {
    name: 'hl7-2-from-xsd-into-json-dictionary',
    ident: 'hl7_2_from_xsd_into_json_dictionary',
    slug: 'hl7-2-from-xsd-into-json-dictionary',
    tagline: 'HL7 v2.xml XSDs → the JSON dictionary hl7-core reads',
    summary:
      'HL7 publishes v2.xml as schemas; `hl7-core` reads a dictionary, because one dictionary format serves every release and every local dialect from one build. This crate is the bridge, and the dictionary it writes carries cardinality as well as data types — which is what lets schema mode emit a document that validates against the schemas it came from.',
    category: 'tooling',
    version: '0.3.1',
    spec: true,
    dependencies: ['hl7-2-xml-lite-helper'],
    related: ['hl7-core', 'hl7-2-from-er7-into-xml', 'hl7-2-xml-lite-helper']
  },
  {
    name: 'hl7-2-xml-lite-helper',
    ident: 'hl7_2_xml_lite_helper',
    slug: 'hl7-2-xml-lite-helper',
    tagline: 'The small, dependency-free XML reader this family shares',
    summary:
      'Elements, attributes, text, and nesting, for documents whose shape you already know. It exists because three crates in this family had each written their own version of exactly this, and three copies of a parser is three places for a bug. Namespace prefixes are ignored rather than resolved — deliberately.',
    category: 'tooling',
    version: '0.3.1',
    spec: true,
    dependencies: [],
    related: ['hl7-2-soap', 'hl7-3-soap', 'hl7-2-from-xml-into-er7', 'hl7-2-from-xsd-into-json-dictionary']
  },
  {
    name: 'serde-hl7',
    ident: 'serde_hl7',
    slug: 'serde-hl7',
    tagline: 'Serde support for HL7, one module per standard',
    summary:
      'The shape of the `hl7` umbrella, one layer up: `serde_hl7::v2` is the `serde-hl7-v2` crate and `serde_hl7::v3` is `serde-hl7-v3`, each behind a Cargo feature of the same name, both on by default. Nothing lives at the root, for the same reason nothing lives at the root of `hl7`.',
    category: 'serde',
    version: '0.9.0',
    spec: false,
    features: [
      { name: 'v2', default: true, effect: 'Exposes `serde_hl7::v2`; pulls in `serde-hl7-v2`.' },
      { name: 'v3', default: true, effect: 'Exposes `serde_hl7::v3`; pulls in `serde-hl7-v3`.' }
    ],
    dependencies: ['serde-hl7-v2 (feature `v2`)', 'serde-hl7-v3 (feature `v3`)'],
    related: ['serde-hl7-v2', 'serde-hl7-v3', 'hl7']
  },
  {
    name: 'serde-hl7-v2',
    ident: 'serde_hl7_v2',
    slug: 'serde-hl7-v2',
    tagline: 'Serde for hl7-core: the message, its tree, and its findings',
    summary:
      'A hand-written Serde wrapper per `hl7-core` type. The message travels as its ER7 text plus the release it was read as, and is parsed again on the way back so the dictionary is resolved, never shipped; the dictionary-named tree serializes as one object per node; validation findings round-trip. Two dependencies, `serde` and `hl7-core`, and an opt-in `Strict<T>` that turns a typo in a fixture into an error.',
    category: 'serde',
    version: '0.9.0',
    spec: true,
    dependencies: ['serde', 'hl7-core'],
    related: ['serde-hl7', 'hl7-core', 'hl7-2-from-er7-into-json']
  },
  {
    name: 'serde-hl7-v3',
    ident: 'serde_hl7_v3',
    slug: 'serde-hl7-v3',
    tagline: 'Serde for hl7-core: the envelope, the RIM, the data types, the elements',
    summary:
      'A Serde wrapper for every public `hl7-core` type — the three-level envelope, the six RIM backbone classes, the data types, and the raw XML element tree beneath them — with keys that are HL7 v3\'s own attribute and element names. Every value round-trips to an equal value; `Strict<T>` catches an unknown key at any depth. Two dependencies, `serde` and `hl7-core`.',
    category: 'serde',
    version: '0.7.0',
    spec: true,
    dependencies: ['serde', 'hl7-core'],
    related: ['serde-hl7', 'hl7-core', 'hl7-2-xml-lite-helper']
  },
  {
    name: 'hl7-cli',
    ident: 'hl7_cli',
    slug: 'hl7-cli',
    tagline: 'The hl7 command: v2, convert, and fake',
    summary:
      'The one binary in the workspace. `hl7 v2` reads, queries, checks, and edits messages; `hl7 convert` runs the five conversions; `hl7 fake` writes synthetic test messages. The binary calls `hl7_cli::run()`. The underlying message libraries remain independent of clap.',
    category: 'tooling',
    version: '0.9.0',
    spec: true,
    binary: 'hl7',
    dependencies: [
      'clap',
      'er7-core',
      'hl7-core',
      'hl7-fake',
      'hl7-2-redact',
      'hl7-2-from-er7-into-json',
      'hl7-2-from-er7-into-xml',
      'hl7-2-from-json-into-er7',
      'hl7-2-from-xml-into-er7',
      'hl7-2-from-xsd-into-json-dictionary'
    ],
    related: ['hl7-core', 'hl7-fake', 'hl7-2-from-er7-into-json', 'hl7-2-from-er7-into-xml']
  },
  {
    name: 'hl7-fake',
    ident: 'hl7_fake',
    slug: 'hl7-fake',
    tagline: 'Synthetic, seeded HL7 v2 test messages',
    summary:
      'ADT, ORM, and ORU messages for testing an interface without patient data: the same seed gives the same messages, every message is marked as test traffic (MSH-11 `T`), and every name and identifier is made up. A library; `hl7 fake` is its command line.',
    category: 'tooling',
    version: '0.4.0',
    spec: true,
    dependencies: ['hl7-core', 'fake', 'rand'],
    related: ['hl7-core', 'hl7-cli']
  },
  {
    name: 'hl7-2-redact',
    ident: 'hl7_2_redact',
    slug: 'hl7-2-redact',
    tagline: 'Mask an HL7 v2 message before logging it',
    summary:
      'Keeps the shape of a message and its routing fields, and replaces everything else. It masks by default, treats a line that is not a segment as text, and masks a message whole if its header is damaged. It is for logs, and does not make a message anonymous.',
    category: 'tooling',
    version: '0.4.0',
    spec: true,
    dependencies: [],
    related: ['hl7-core', 'hl7-2-mllp', 'hl7-fake']
  }
];

export const ORG = 'https://github.com/hl7-rust';
export const REPO = 'https://github.com/hl7-rust/hl7-rust';

export function crateBySlug(slug: string): Crate {
  const crate = CRATES.find((candidate) => candidate.slug === slug);
  if (!crate) throw new Error(`no crate named ${slug}`);
  return crate;
}

export function cratesIn(category: CrateCategory): Crate[] {
  return CRATES.filter((crate) => crate.category === category);
}

/** The crate's directory in the monorepo. */
export function repoUrl(crate: Crate): string {
  return `${REPO}/tree/main/${crate.name}`;
}

/** The crate's normative specification, when it has one. */
export function specUrl(crate: Crate): string | undefined {
  return crate.spec ? `${REPO}/blob/main/${crate.name}/spec/index.md` : undefined;
}

export function cratesIoUrl(crate: Crate): string {
  return `https://crates.io/crates/${crate.name}`;
}

export function docsRsUrl(crate: Crate): string {
  return `https://docs.rs/${crate.name}`;
}
