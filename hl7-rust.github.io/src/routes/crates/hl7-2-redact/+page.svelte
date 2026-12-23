<script lang="ts">
  import DocPage from '#lib/components/DocPage.svelte';
  import CodeSample from '#lib/components/CodeSample.svelte';
  import CrateMeta from '#lib/components/CrateMeta.svelte';
  import RelatedCrates from '#lib/components/RelatedCrates.svelte';
  import { crateBySlug } from '#lib/data/crates.js';

  const crate = crateBySlug('hl7-2-redact');

  const contents = [
    { id: 'what', label: 'What it is' },
    { id: 'policy', label: 'Choose what is kept' },
    { id: 'notes', label: 'Free text with line breaks' },
    { id: 'unreadable', label: 'Messages that cannot be read' },
    { id: 'not', label: 'What it is not' },
    { id: 'related', label: 'Related crates' }
  ];

  const basic = `use hl7_2_redact::redact;

let message = "MSH|^~\\\\&|LAB|ACME|EHR|CLINIC|20260814080000||ORU^R01|MSG42|P|2.5\\r\\
               PID|1||241900^^^ACME||SMITH^JOHN||19700101|M";

assert_eq!(
    redact(message),
    "MSH|^~\\\\&|LAB|ACME|EHR|CLINIC|20260814080000||ORU^R01|***|P|2.5\\r\\
     PID|***||***||***||***|***"
);`;

  const policy = `use hl7_2_redact::Policy;

// Start from the default, and keep the event type and the control ID too.
let policy = Policy::routing_metadata()
    .accept("EVN", [1])
    .accept("MSH", [10]);

// Start from nothing.
let strict = Policy::reject_all().accept("MSH", [9]);`;

  const notes = `let policy = Policy::routing_metadata().keep_segment_name("ZPD");`;

  const unreadable = `use hl7_2_redact::{Policy, Refusal, Unrecognised};

let policy = Policy::routing_metadata().on_unrecognised(Unrecognised::Refuse);
let refused = policy.try_redact("MSH |^~\\\\&|LAB").unwrap_err();
assert_eq!(refused.reason(), Refusal::UnusableDelimiters);`;
</script>

<DocPage lede={crate.tagline} {contents}>
  <CrateMeta {crate} />

  <h2 id="what">What it is</h2>
  <p>
    A log is read by more people than the message store, and kept for longer. This crate goes between
    them. The shape of the message and its routing fields stay; everything else becomes
    <code>***</code>.
  </p>
  <CodeSample language="rust" code={basic} />
  <p>
    It has no dependencies. The control ID, <code>MSH-10</code>, is masked by default because some
    senders build it from a patient's number.
  </p>

  <h2 id="policy">Choose what is kept</h2>
  <CodeSample language="rust" code={policy} />
  <p>
    <code>Policy::accept_all()</code> works the other way: it keeps everything except the fields you
    name. Use it only for messages known to be safe, because it publishes any field nobody expected.
  </p>

  <h2 id="notes">Free text with line breaks</h2>
  <p>
    A line break inside a note leaves its next words where a segment's name should be. So a name is
    kept only if HL7 defines it, or the policy names it. Name your own Z-segments:
  </p>
  <CodeSample language="rust" code={notes} />

  <h2 id="unreadable">Messages that cannot be read</h2>
  <p>
    Text that is not HL7 v2, or whose header is damaged, is masked whole. To find out about it
    instead, ask for an error. It holds a reason and a length, and none of the text.
  </p>
  <CodeSample language="rust" code={unreadable} />

  <h2 id="not">What it is not</h2>
  <p>
    <strong>It does not de-identify.</strong> It edits by position, and keeps an accepted field
    whatever is in it. To replace patient identifiers and still have a usable message, see
    <a href="https://crates.io/crates/er7-redact"><code>er7-redact</code></a>.
  </p>

  <RelatedCrates slugs={crate.related} />
</DocPage>
