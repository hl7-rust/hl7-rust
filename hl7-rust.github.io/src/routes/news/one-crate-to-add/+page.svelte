<script lang="ts">
  import DocPage from '#lib/components/DocPage.svelte';
  import CodeSample from '#lib/components/CodeSample.svelte';
  import { postBySlug, formatDate } from '#lib/data/news.js';
  import { REPO } from '#lib/data/crates.js';

  const post = postBySlug('one-crate-to-add');

  const contents = [
    { id: 'one-crate', label: 'One crate to add' },
    { id: 'core', label: 'hl7-core' },
    { id: 'fake', label: 'hl7 fake' }
  ];

  const add = `cargo add hl7                          # v2 and v3
cargo add hl7 --features fake,mllp,convert
cargo add hl7 --features full`;

  const moving = `// before                 // now
use hl7_2::Message;       use hl7_core::v2::Message;
use hl7_3::rim::Act;      use hl7_core::v3::rim::Act;`;

  const cli = `cargo install hl7-cli
hl7 fake --type ORU^R01 --count 1000 --seed 42 > results.hl7
hl7 fake --count 100 | hl7 v2 --check`;
</script>

<DocPage lede={post.summary} {contents}>
  <p><time datetime={post.date}>{formatDate(post.date)}</time></p>

  <h2 id="one-crate">One crate to add</h2>
  <p>
    <a href="/crates/hl7/"><code>hl7</code></a> now reaches every library in the workspace.
    <code>v2</code> and <code>v3</code> are on by default; fake messages, MLLP, SOAP, conversions,
    dictionaries, and Serde are features.
  </p>
  <CodeSample language="sh" code={add} />

  <h2 id="core">hl7-core</h2>
  <p>
    <a href="/crates/hl7-core/"><code>hl7-core</code></a> replaces <code>hl7-2</code> and
    <code>hl7-3</code>. If you use <code>hl7::v2</code> or <code>hl7::v3</code>, nothing changes. If
    you depended on the old crates directly, change the paths:
  </p>
  <CodeSample language="rust" code={moving} />
  <p>The old crates stay on crates.io and receive no further releases.</p>

  <h2 id="fake">hl7 fake</h2>
  <p>
    The generator is now <a href="/crates/hl7-fake/"><code>hl7-fake</code></a>, and
    <code>hl7 generate</code> is <code>hl7 fake</code>, with no alias. Its messages name
    <code>HL7-FAKE</code> as the sending application.
  </p>
  <CodeSample language="sh" code={cli} />

  <p>The full list is in the <a href="{REPO}/blob/main/CHANGELOG.md">changelog</a>.</p>
</DocPage>
