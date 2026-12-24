<script lang="ts">
  import DocPage from '#lib/components/DocPage.svelte';
  import CodeSample from '#lib/components/CodeSample.svelte';
  import CrateMeta from '#lib/components/CrateMeta.svelte';
  import RelatedCrates from '#lib/components/RelatedCrates.svelte';
  import { crateBySlug } from '#lib/data/crates.js';

  const crate = crateBySlug('hl7-fake');

  const contents = [
    { id: 'what', label: 'What it is' },
    { id: 'repeatable', label: 'Repeatable' },
    { id: 'made-up', label: 'Never mistakable for real data' },
    { id: 'related', label: 'Related crates' }
  ];

  const basic = `use hl7_fake::{Generator, Kind};

let mut generator = Generator::new(42, hl7_core::v2::Version::V2_5);
let message = generator.message(Kind::OruR01)?;
assert_eq!(message.get("MSH-11")?.as_deref(), Some("T"));      // test traffic
println!("{}", message.to_er7());`;

  const cli = `hl7 fake --type ADT^A01 --type ORU^R01 --count 1000 --seed 42 > test.hl7
hl7 fake --count 100 | hl7 v2 --check`;
</script>

<DocPage lede={crate.tagline} {contents}>
  <CrateMeta {crate} />

  <h2 id="what">What it is</h2>
  <p>
    A library that makes <code>ADT^A01</code>, <code>ADT^A04</code>, <code>ADT^A08</code>,
    <code>ORM^O01</code>, and <code>ORU^R01</code> messages for testing an interface without patient
    data. It builds them with <a href="/crates/hl7-core/"><code>hl7-core</code></a>, and every one, for
    every release from 2.1 to 2.9, validates with no error.
  </p>
  <CodeSample language="rust" code={basic} />
  <p>The command line is <a href="/crates/hl7-cli/"><code>hl7 fake</code></a>:</p>
  <CodeSample language="sh" code={cli} />

  <h2 id="repeatable">Repeatable</h2>
  <p>
    The same seed gives the same messages from the same build, so a failing test can be reproduced
    from its seed. Nothing reads the clock, the environment, or the operating system's random
    source: the generator is ChaCha8, whose output for a seed is fixed. The <code>hl7 fake</code>
    command picks a random seed for you, and prints it, unless you give <code>--seed</code>.
  </p>

  <h2 id="made-up">Never mistakable for real data</h2>
  <p>
    MSH-11 is <code>T</code>, the processing ID for test traffic; facilities and the record-number
    assigning authority are <code>SYNTHETIC</code>; control IDs are <code>SYN00000001</code> and on;
    telephone numbers are in 555-0100 to 555-0199, the range reserved for fiction. Names and
    addresses come from <code>fake</code>'s word lists, combined at random, never from a record.
  </p>

  <RelatedCrates slugs={crate.related} />
</DocPage>
