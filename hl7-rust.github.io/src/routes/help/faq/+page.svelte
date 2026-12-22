<script lang="ts">
  import DocPage from '#lib/components/DocPage.svelte';
  import CodeSample from '#lib/components/CodeSample.svelte';
  import { jsonLdScript } from '#lib/data/json-ld.js';

  const contents = [
    { id: 'choosing', label: 'Choosing' },
    { id: 'v2', label: 'HL7 v2' },
    { id: 'formats', label: 'Formats and conversion' },
    { id: 'v3', label: 'HL7® v3 and the HL7® FHIR® standard' },
    { id: 'transports', label: 'Transports' },
    { id: 'project', label: 'The project itself' }
  ];

  const faqSchema = {
    '@context': 'https://schema.org',
    '@type': 'FAQPage',
    mainEntity: [
      {
        '@type': 'Question',
        name: 'Which crate should I depend on?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'Depend on hl7 and use hl7::v2 (a thin re-export of hl7-core), or depend on hl7-core directly if you want one standard with no umbrella indirection.'
        }
      },
      {
        '@type': 'Question',
        name: 'Do I have to take all eighteen crates?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'No. Each crate is a layer you can stop at. Most integrations use one or two crates, or a single conversion binary.'
        }
      },
      {
        '@type': 'Question',
        name: 'Is there an async API?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'No. The parsing crates are synchronous and CPU-bound, and hl7-2-mllp IoTransport wraps any Read + Write stream so you can compose your own async runtime.'
        }
      },
      {
        '@type': 'Question',
        name: 'Which HL7 releases are supported?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'All fourteen published HL7 v2 releases from 2.1 through 2.9, using v2.5 as the complete base dictionary and modeling the other releases as deltas.'
        }
      },
      {
        '@type': 'Question',
        name: 'My message has a Z-segment. Will it parse?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'Yes, without warnings. Z-segments parse and read positionally until you supply a JSON dictionary that names their fields.'
        }
      },
      {
        '@type': 'Question',
        name: 'How do I tell an explicit HL7 null from an empty field?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'Read the node from message.tree() rather than get(). Explicit null ("") is tracked distinctly from an absent field in the tree and value layer.'
        }
      },
      {
        '@type': 'Question',
        name: 'Why is every JSON value a string in hl7-2-from-er7-into-json?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'HL7 numeric text carries leading zeros, explicit signs, and trailing precision that a JSON number would destroy.'
        }
      },
      {
        '@type': 'Question',
        name: 'I want the message as JSON for Serde. Is that hl7-2-from-er7-into-json?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'Use serde-hl7-v2 (or serde-hl7) for Rust values flowing through Serde. hl7-2-from-er7-into-json defines a fixed typed JSON document shape for cross-language conversion.'
        }
      },
      {
        '@type': 'Question',
        name: 'Is the HL7® FHIR® standard supported?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'Not yet. The umbrella crate leaves hl7::fhir free for future support. HL7 v3 is currently a foundation covering the RIM backbone classes, core data types, and the three-level message envelope.'
        }
      },
      {
        '@type': 'Question',
        name: 'Does the MLLP crate do TLS?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'No. IoTransport wraps any caller-supplied Read + Write stream, so you compose TLS outside the crate with your approved TLS stack.'
        }
      },
      {
        '@type': 'Question',
        name: 'What is the minimum Rust version?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'Current stable minus two releases (currently Rust 1.98), pinned once in the root Cargo.toml and inherited by every workspace member.'
        }
      },
      {
        '@type': 'Question',
        name: 'Why seven licenses?',
        acceptedAnswer: {
          '@type': 'Answer',
          text: 'Every crate is multi-licensed under MIT OR Apache-2.0 OR BSD-3-Clause OR GPL-2.0-only OR GPL-3.0-only OR OGL-UK-3.0 OR CC-BY-SA-4.0 so adopters can choose the one already cleared by their organization.'
        }
      }
    ]
  };

  const nullCheck = `// get returns the text at a path, and an explicit null and an empty
// field both come back as an empty string. When the difference matters,
// read the node from the tree instead of the value from the path.
let node = message.tree().find("PID.2");`;

  const forceVersion = `let options = hl7_core::v2::Options::new().with_version(hl7_core::v2::Version::V2_5);
let message = hl7_core::v2::parse_with_options(text, &options)?;`;
</script>

<svelte:head>
  {@html jsonLdScript(faqSchema)}
</svelte:head>

<DocPage
  lede="The questions that come up before the first line of code, and a few that come up on the second day."
  {contents}
>
  <h2 id="choosing">Choosing</h2>

  <h3>Which crate should I depend on?</h3>
  <p>
    <code>hl7</code>, and use <code>hl7::v2</code>. It is a thin re-export of
    <a href="/crates/hl7-core/"><code>hl7-core</code></a>, where essentially all the v2 capability lives.
    Depend on <code>hl7-core</code> directly if you want one standard with no umbrella indirection —
    there is no functional difference.
  </p>

  <h3>Do I have to take all eighteen crates?</h3>
  <p>
    No. Each is a layer you can stop at. Most integrations use one or two:
    <code>hl7</code> plus a transport, or just one conversion binary and no Rust at all. See
    <a href="/docs/architecture/">Architecture</a>.
  </p>

  <h3>Which parsing mode should I start in?</h3>
  <p>
    Generic, always — even when you know the feed. It rejects nothing, so it is the mode you explore
    in. Schema mode and struct mode are what you graduate to. See
    <a href="/guides/parsing/">Parsing</a>.
  </p>

  <h3>Is there an async API?</h3>
  <p>
    No. The parsing crates are synchronous and CPU-bound, and
    <a href="/crates/hl7-2-mllp/"><code>hl7-2-mllp</code></a>'s
    <code>IoTransport</code> works over any <code>Read</code> + <code>Write</code>. Wrapping the
    transport for an async runtime is left to you rather than being baked in, so the crate does not
    pick a runtime on your behalf.
  </p>

  <h2 id="v2">HL7 v2</h2>

  <h3>Which HL7 releases are supported?</h3>
  <p>
    The fourteen published releases from 2.1 to 2.9. v2.5 is the complete base; every other release
    is a delta of it. See <a href="/docs/versions/">Versions and compatibility</a>.
  </p>

  <h3>The sender's <code>MSH-12</code> says 2.3 but they send 2.5 fields. What do I do?</h3>
  <p>Believe the content, not the declaration, and force the release:</p>
  <CodeSample language="rust" code={forceVersion} />

  <h3>My message has a Z-segment. Will it parse?</h3>
  <p>
    Yes, and it will not even produce a warning — the standard says nothing about Z-segments, so
    neither does this crate. The fields read positionally
    (<code>ZDS.1</code>, <code>ZDS.1.1</code>) until you write a
    <a href="/guides/dictionaries/">dictionary</a> that names them.
  </p>

  <h3>Why did my message render flat instead of grouped?</h3>
  <p>
    Because its segments did not fit the structure <code>MSH-9</code> declared — usually a
    Z-segment, or a structure with no built-in grammar. Flat is well-formed and lossless; only the
    nesting is missing. Paths are unaffected either way.
  </p>

  <h3>How do I tell an explicit HL7 null from an empty field?</h3>
  <CodeSample language="rust" code={nullCheck} />
  <p>
    In an update message that difference is the difference between leaving a value alone and erasing
    it. See <a href="/docs/concepts/#null">the HL7 null</a>.
  </p>

  <h3>Why does <code>PID-3.1</code> give me the wrong identifier?</h3>
  <p>
    Because <code>PID-3</code> repeats, and an unindexed path reads the first repetition. Read all of
    them and select by assigning authority — <code>PID-3[n].4</code>. See
    <a href="/guides/navigating/#repetition">Navigating</a>.
  </p>

  <h3>Is it a validator?</h3>
  <p>
    <code>hl7-core</code> checks a message against its dictionary and reports diagnostics, split into
    errors (the message contradicts the dictionary) and warnings (the dictionary does not cover the
    message). It does not check HL7 table membership, field lengths, or clinical sense.
    Successful format conversion alone does not establish that a message passes validation.
  </p>

  <h2 id="formats">Formats and conversion</h2>

  <h3>Is the conversion lossless?</h3>
  <p>
    Keep the original ER7 if exact replay matters. Forward conversion can drop an entirely
    blank repetition. JSON also collects repeated sibling keys into arrays, which can
    change segment order. See
    <a href="/guides/converting/#fallbacks">Converting formats</a>.
  </p>

  <h3>How do I prevent JSON conversion from moving a note to another observation?</h3>
  <p>
    Pass <code>--require-order</code> to
    <a href="/crates/hl7-2-from-er7-into-json/"><code>hl7-2-from-er7-into-json</code></a>.
    Grouping can keep each note with its observation. In a flat object,
    <code>OBX NTE OBX NTE</code> becomes <code>OBX OBX NTE NTE</code>.
    The flag rejects that conversion before writing the affected message.
    It also works with <code>--dictionary</code>.
  </p>

  <h3>Why is there no official “v2.json”?</h3>
  <p>
    Because HL7 never defined one. The mapping here is this project's own, designed to preserve
    everything the official v2.xml encoding preserves while using idiomatic JSON.
  </p>

  <h3>Why is every JSON value a string?</h3>
  <p>
    HL7 numeric text carries leading zeros, explicit signs, and trailing precision. A JSON number
    would silently destroy all three, and a lost leading zero in an identifier is a wrong patient.
  </p>

  <h3>The round trip does not match my input file byte for byte.</h3>
  <p>
    It is not supposed to. The output is the original message
    <em>canonicalized</em>. Compare against <code>hl7 v2 --er7 input.hl7</code> rather than against
    the raw file. See <a href="/tutorials/round-trip/">A lossless round trip</a>.
  </p>

  <h3>I want the message as JSON for Serde. Is that <code>hl7-2-from-er7-into-json</code>?</h3>
  <p>
    Probably not. That crate defines a fixed, typed JSON document — one key per field, named by
    data type — for consumers that are not Rust, and it comes with a reverse crate.
    <a href="/crates/serde-hl7-v2/"><code>serde-hl7-v2</code></a> is for Rust code that already
    holds an <code>hl7_core::v2::Message</code> and needs it to pass through Serde: the message travels as
    its ER7 text plus the release it was read as, and the tree, when you ask for one, is one object
    per node with <code>name</code>, <code>path</code>, <code>kind</code>, <code>text</code>,
    <code>null</code>, and <code>children</code>. Same message, two different shapes for two
    different consumers. See <a href="/guides/serde/">Serde</a>.
  </p>

  <h3>Can I convert against my vendor's XSDs rather than the bundled v2.5 tables?</h3>
  <p>
    Yes — generate a dictionary with
    <a href="/crates/hl7-2-from-xsd-into-json-dictionary/"
      ><code>hl7-2-from-xsd-into-json-dictionary</code></a
    >, then pass the JSON file with <code>--dictionary</code> to either forward converter.
    Only the XML converter accepts <code>--schema-shape</code>.
    See <a href="/guides/dictionaries/">Vendor dictionaries</a>.
  </p>

  <h2 id="v3">HL7 v3 and the HL7® FHIR® standard</h2>

  <h3>How complete is the v3 support?</h3>
  <p>
    It is a foundation: the RIM backbone classes, the data types, and the three-level envelope. No
    specific interaction, no vocabulary validation, no CDA® document model, and no writing. Read
    <a href="/crates/hl7-core/"><code>hl7-core</code></a>'s <code>spec/index.md</code> §1 before depending
    on it.
  </p>

  <h3>Can I write HL7 v3 XML?</h3>
  <p>
    Not yet. <code>hl7-core</code> reads; there is no XML-writing capability, which is also why there
    is no <code>#[derive(ToElement)]</code>. A decoded value does have a way out in other formats:
    <a href="/crates/serde-hl7-v3/"><code>serde-hl7-v3</code></a> serializes the envelope, the RIM
    classes, and the element tree through any Serde format, and promises a value round trip — not
    the original XML.
  </p>

  <h3>Does <code>hl7</code>'s <code>derive</code> feature give me the v3 macro?</h3>
  <p>
    No — it forwards to <code>hl7-core</code>'s only. Enable <code>derive</code> on
    <code>hl7-core</code> for <code>#[derive(FromElement)]</code>.
  </p>

  <h3>Is the HL7® FHIR® standard supported?</h3>
  <p>
    Not yet. The umbrella crate deliberately leaves <code>hl7::fhir</code> free so it can land there
    when it is implemented, alongside <code>hl7::v2</code> and <code>hl7::v3</code>.
  </p>

  <h2 id="transports">Transports</h2>

  <h3>Does the MLLP crate do TLS?</h3>
  <p>
    No, and it should not — compose it. <code>IoTransport</code> takes any stream, so a TLS stream
    from whichever TLS crate you already audit drops straight in.
  </p>

  <h3>My sender omits the trailing <code>&lt;CR&gt;</code>. Can I accept that?</h3>
  <p>
    Yes: <code>Framer::new().with_tolerance(Tolerance::Lenient)</code>, per connection. Prefer that
    over the crate-wide <code>noncompliance</code> feature, which loosens every connection at once.
  </p>

  <h3>When should I send <code>AA</code>?</h3>
  <p>
    After the message is persisted, not after it parses. <code>AA</code> tells the sender they may
    forget it. <code>AE</code> means there is an error in their message; <code>AR</code> means you
    are rejecting for reasons unrelated to its content — say the true one, because their retry logic
    depends on it.
  </p>

  <h3>Do the SOAP crates include an HTTP server?</h3>
  <p>
    No. They turn bytes into meaning and back, and leave the socket to whatever you already use.
  </p>

  <h2 id="project">The project itself</h2>

  <h3>What is the minimum Rust version?</h3>
  <p>
    Current stable minus two releases, pinned once in the workspace and inherited by every crate. Raising it is routine and
    expected, not a breaking change to be avoided. See <a href="/docs/versions/#msrv">Versions and compatibility</a>.
  </p>

  <h3>Why seven licenses?</h3>
  <p>
    So you can pick the one your organization has already cleared. <code>OR</code> means exactly
    that: comply with one, and you do not have to say which.
  </p>

  <h3>Why are the dependency counts so small?</h3>
  <p>
    Healthcare software gets audited, and a dependency tree is part of what gets audited. The JSON
    reader in <code>hl7-core</code>, the JSON writer in the dictionary builder, and the shared XML reader
    are all hand-written for that reason. It is also why Serde support lives in three separate
    crates rather than behind a feature: <code>serde</code> reaches only the callers who add
    <a href="/crates/serde-hl7/"><code>serde-hl7</code></a>.
  </p>

  <h3>Where does <code>er7</code> live?</h3>
  <p>
    In <a href="https://github.com/er7-rust/er7-rust">er7-rust/er7-rust</a> — its own repository in its own
    organization, outside this workspace, because plenty of people want the ER7 encoding without
    the HL7 dictionary.
  </p>

  <h3>Something on this site is wrong. Where do I say so?</h3>
  <p><a href="/help/support/">Support and contributing</a>.</p>
</DocPage>
