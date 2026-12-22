<script lang="ts">
  import DocPage from '#lib/components/DocPage.svelte';
  import LinkCards from '#lib/components/LinkCards.svelte';
  import Callout from '#lib/components/Callout.svelte';
  import { SECTIONS } from '#lib/data/navigation.js';

  const docs = SECTIONS.find((section) => section.href === '/docs/')!;
  const guides = SECTIONS.find((section) => section.href === '/guides/')!;
  const tutorials = SECTIONS.find((section) => section.href === '/tutorials/')!;

  const contents = [
    { id: 'in-this-section', label: 'In this section' },
    { id: 'which-crate', label: 'Which crate do I need?' },
    { id: 'elsewhere', label: 'Everywhere else on this site' },
    { id: 'sources', label: 'Where the authority lives' }
  ];
</script>

<DocPage
  lede="Install it, run it, and learn the vocabulary the rest of the site assumes. If you have never touched HL7 before, read Concepts first; if you have, the quick start is five minutes."
  {contents}
>
  <h2 id="in-this-section">In this section</h2>
  <LinkCards links={docs.links} label="Documentation pages" />

  <h2 id="which-crate">Which crate do I need?</h2>
  <p>
    Start with what you have. Choose
    <a href="#v2-text">pipe-delimited text</a>,
    <a href="#structured">XML, JSON, or schemas</a>, or
    <a href="#parsed">a parsed Rust value</a>.
    The <a href="/docs/concepts/">glossary and examples</a> explain the formats.
  </p>

  <h3 id="v2-text">Pipe-delimited v2 text (ER7)</h3>
  <dl>
    <dt>Read, edit, or validate a message</dt>
    <dd>
      Run <code>cargo add hl7</code> and use <code>hl7::v2</code>.
      For v2 alone, depend directly on <a href="/crates/hl7-core/"><code>hl7-core</code></a>.
    </dd>
    <dt>Send or receive messages</dt>
    <dd>
      For MLLP over TCP, use <a href="/crates/hl7-2-mllp/"><code>hl7-2-mllp</code></a>.
      For SOAP, pair <a href="/crates/hl7-2-soap/"><code>hl7-2-soap</code></a>
      with your HTTP client or server.
    </dd>
    <dt>Convert to another format</dt>
    <dd>
      Choose <a href="/crates/hl7-2-from-er7-into-xml/"><code>hl7-2-from-er7-into-xml</code></a>
      for v2.xml or
      <a href="/crates/hl7-2-from-er7-into-json/"><code>hl7-2-from-er7-into-json</code></a>
      for the project's typed JSON. Both include command-line tools.
    </dd>
  </dl>

  <h3 id="structured">XML, JSON, or schemas</h3>
  <dl>
    <dt>Convert v2.xml or typed JSON back to ER7</dt>
    <dd>
      Use <a href="/crates/hl7-2-from-xml-into-er7/"><code>hl7-2-from-xml-into-er7</code></a>
      or <a href="/crates/hl7-2-from-json-into-er7/"><code>hl7-2-from-json-into-er7</code></a>.
      Check the <a href="/guides/converting/">conversion guide</a> for the expected input shape.
    </dd>
    <dt>Read a v3 XML message</dt>
    <dd>
      Check the model and envelope support in <a href="/crates/hl7-core/"><code>hl7-core</code></a>.
      For a SOAP envelope, see <a href="/crates/hl7-3-soap/"><code>hl7-3-soap</code></a>.
    </dd>
    <dt>Build a dictionary from v2 XML schemas</dt>
    <dd>
      Give the XSD directory to
      <a href="/crates/hl7-2-from-xsd-into-json-dictionary/"><code>hl7-2-from-xsd-into-json-dictionary</code></a>.
      Follow the <a href="/guides/dictionaries/">vendor dictionary guide</a> to use the result.
    </dd>
  </dl>

  <h3 id="parsed">A parsed Rust value</h3>
  <p>
    To serialize it with <a href="/guides/serde/">Serde</a>, choose
    <a href="/crates/serde-hl7-v2/"><code>serde-hl7-v2</code></a> for v2,
    <a href="/crates/serde-hl7-v3/"><code>serde-hl7-v3</code></a> for v3, or
    <a href="/crates/serde-hl7/"><code>serde-hl7</code></a> for both.
  </p>
  <p>See <a href="/docs/architecture/">Architecture</a> for the full map and the reasoning.</p>

  <Callout heading="You can take one layer and leave the rest">
    <p>
      Every crate here has a dependency count you can hold in your head — usually one, sometimes
      zero. That is deliberate: in a domain where dependency trees get audited, a small tree is
      worth a few hundred hand-written lines. Nothing forces you to take the whole workspace.
    </p>
  </Callout>

  <h2 id="elsewhere">Everywhere else on this site</h2>
  <h3>{guides.title}</h3>
  <p>{guides.blurb}</p>
  <LinkCards links={guides.links.slice(0, 4)} headingLevel={4} label="Selected guides" />
  <p><a href="/guides/">All {guides.links.length} guides →</a></p>

  <h3>{tutorials.title}</h3>
  <p>{tutorials.blurb}</p>
  <LinkCards links={tutorials.links} headingLevel={4} label="Tutorials" />

  <h2 id="sources">Where the authority lives</h2>
  <p>
    This website is an introduction and a map. It is not normative, and it deliberately does not
    restate conversion rules or parsing rules in its own words. Four places carry actual
    authority, in this order:
  </p>
  <ol>
    <li>
      Each crate's <a href="/spec/"><code>spec/index.md</code></a> — numbered, section by section,
      the single source of truth for that crate's behavior.
    </li>
    <li>The crate's rustdoc on docs.rs, generated from the code that ships.</li>
    <li>The crate's <code>README.md</code>, which is a tour rather than a specification.</li>
    <li>This site, which summarises all three and links back to them.</li>
  </ol>
  <p>
    Where any two disagree, the higher one wins — and the lower one is a bug worth reporting. See
    <a href="/help/support/">Support and contributing</a>.
  </p>
</DocPage>
