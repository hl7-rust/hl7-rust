<script lang="ts">
  import DocPage from '#lib/components/DocPage.svelte';
  import CodeSample from '#lib/components/CodeSample.svelte';
  import { postBySlug, formatDate } from '#lib/data/news.js';
  import { REPO } from '#lib/data/crates.js';

  const post = postBySlug('one-command-and-synthetic-messages');

  const contents = [
    { id: 'what', label: 'What was released' },
    { id: 'one-binary', label: 'One binary, and libraries without one' },
    { id: 'generate', label: 'Synthetic test messages' },
    { id: 'moving', label: 'If you used the old commands' }
  ];

  const install = `cargo install hl7-cli`;

  const tour = `hl7 v2 message.hl7                         # the message as a tree
hl7 v2 -q PID-5.1 message.hl7              # one value
hl7 v2 --check --redact batch.hl7          # validation, no message text printed
hl7 generate --type ORU^R01 --count 1000 --seed 42 > results.hl7
hl7 generate --count 100 | hl7 v2 --check
hl7 convert er7-to-json message.hl7`;

  const library = `use hl7_random::{Generator, Kind};

let mut generator = Generator::new(42, hl7_2::Version::V2_5);
for message in generator.messages(&[Kind::AdtA01, Kind::OruR01]).take(1000) {
    let er7 = message?.to_er7();
    // hand er7 to the interface under test
}`;
</script>

<DocPage eyebrow={formatDate(post.date)} lede={post.summary} {contents}>
  <p>
    <strong>Since this release:</strong> <code>hl7-random</code> has been renamed
    <a href="/crates/hl7-fake/"><code>hl7-fake</code></a>, and <code>hl7 generate</code> is now
    <code>hl7 fake</code>. This post keeps the names as released.
  </p>

  <h2 id="what">What was released</h2>
  <ul>
    <li>
      <a href="/crates/hl7-cli/"><code>hl7-cli</code></a> 0.1.0 — the <code>hl7</code> command.
    </li>
    <li>
      <code>hl7-random</code> 0.1.0 — synthetic
      <code>ADT^A01</code>, <code>ADT^A04</code>, <code>ADT^A08</code>, <code>ORM^O01</code>, and
      <code>ORU^R01</code> messages.
    </li>
    <li>
      Patch releases of <code>hl7-2</code> and the five conversion crates, which no longer ship a
      binary. Their library APIs are unchanged.
    </li>
  </ul>
  <CodeSample language="sh" code={install} />
  <CodeSample language="sh" code={tour} />
  <p>
    The versions are in
    <a href={`${REPO}/blob/main/CHANGELOG.md`}><code>CHANGELOG.md</code></a>; every option is on
    <a href="/docs/cli/">Command line</a>.
  </p>

  <h2 id="one-binary">One binary, and libraries without one</h2>
  <p>
    Until now, <code>hl7-2</code> shipped <code>hl7-v2</code> and each conversion crate shipped a
    binary under its own name, each with a hand-written argument parser. They are now subcommands of
    one binary, parsed with <code>clap</code>, with one exit-status convention and an Examples section
    in every <code>--help</code>. Moving the command line out also means a project that depends on
    <code>hl7-2</code> compiles no argument parser and links nothing it does not use.
  </p>

  <h2 id="generate">Synthetic test messages</h2>
  <p>
    Testing an interface usually starts with a request for sample messages, and the samples that
    arrive are too often real ones. <code>hl7-random</code> makes them instead, from a seed: the same
    seed gives the same messages, so a failure can be reproduced from the command line that found it.
    Every message is marked as test traffic (MSH-11 <code>T</code>), comes from a facility named
    <code>SYNTHETIC</code>, and carries names and addresses combined at random from word lists and
    telephone numbers in the range reserved for fiction. Each one, for every release from 2.1 to 2.9,
    validates with no error.
  </p>
  <CodeSample language="rust" code={library} />

  <h2 id="moving">If you used the old commands</h2>
  <p>
    <code>hl7-v2</code> is <code>hl7 v2</code>, and <code>hl7-2-from-er7-into-json</code> is
    <code>hl7 convert er7-to-json</code>, and so on for the other four; the options are the same.
    Two things differ. A usage error now exits 2, where the old commands exited 1, and its message
    is clap's. And <code>cargo install hl7-2</code> now reports that there is nothing to install:
    install <code>hl7-cli</code> instead.
  </p>
</DocPage>
