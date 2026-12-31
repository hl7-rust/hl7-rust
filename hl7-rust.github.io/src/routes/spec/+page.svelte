<script lang="ts">
  import DocPage from '#lib/components/DocPage.svelte';
  import Callout from '#lib/components/Callout.svelte';
  import { CATEGORIES, CRATES, REPO, specUrl, type CrateCategory } from '#lib/data/crates.js';

  const contents = [
    { id: 'what-a-spec-is', label: 'What a spec is here' },
    { id: 'by-crate', label: 'The specifications, by crate' },
    { id: 'no-spec', label: 'The crates with no spec, and why' },
    { id: 'reading-them', label: 'How to read them together' },
    { id: 'workspace', label: 'The workspace’s own specs' }
  ];

  const order: CrateCategory[] = ['core', 'transport', 'conversion', 'serde', 'tooling'];
  const specced = CRATES.filter((crate) => crate.spec);
  const unspecced = CRATES.filter((crate) => !crate.spec);

  /** The section headings each spec is organized into, for orientation. */
  const outlines: Record<string, string[]> = {
    'hl7-core': [
      '§2 the ER7 layer',
      '§3 the dictionary',
      '§4 generic mode',
      '§5 schema mode',
      '§6 struct mode',
      '§7 mutation and building',
      '§8 validation',
      '§12 command line',
      'v3 §1 scope — read before filing a bug',
      'v3 §2 the XML layer',
      'v3 §3 data types',
      'v3 §4 the RIM backbone',
      'v3 §5 the three-level envelope',
      'v3 §6 vocabulary validation as future work'
    ],
    'hl7-2-mllp': [
      '§2 the protocol',
      '§3 framing',
      '§4 streaming',
      '§5 acknowledgement',
      '§6 transport',
      '§7 features'
    ],
    'hl7-2-soap': [
      '§3 the envelope',
      '§4 what the body carries',
      '§5 faults',
      '§6 responses',
      '§7 WSDL'
    ],
    'hl7-3-soap': [
      '§3 the envelope',
      '§4 what the body carries',
      '§5 faults',
      '§6 responses',
      '§7 WSDL'
    ],
    'hl7-2-from-er7-into-xml': [
      '§2 ER7 parsing',
      '§3 message-structure grouping',
      '§4 XML naming and rendering',
      '§4a schema mode',
      '§5 batch input',
      '§8 command line'
    ],
    'hl7-2-from-er7-into-json': [
      '§0 relationship to the XML sibling',
      '§2 ER7 parsing',
      '§3 grouping',
      '§4 JSON key naming',
      '§5 batch input',
      '§8 command line'
    ],
    'hl7-2-from-xml-into-er7': [
      '§2 XML parsing',
      '§3 reconstructing the value tree',
      '§4 segment- and field-level special cases',
      '§5 fallbacks and limitations'
    ],
    'hl7-2-from-json-into-er7': [
      '§2 JSON parsing',
      '§3 reconstructing the value tree',
      '§4 segment- and field-level special cases',
      '§5 fallbacks and limitations'
    ],
    'hl7-2-from-xsd-into-json-dictionary': [
      '§2 input',
      '§3 what is read, and what it becomes',
      '§4 what the schemas cannot say',
      '§5 output',
      '§8 command line'
    ],
    'hl7-2-redact': [
      '§3 the header',
      '§4 segment names',
      '§5 fields',
      '§6 policies',
      '§8 known limits'
    ],
    'hl7-2-xml-lite-helper': [
      '§2 why it exists, and why the name',
      '§3 reading',
      '§4 writing',
      '§6 what this is not'
    ],
    'serde-hl7-v2': [
      '§1 purpose and scope',
      '§2 wire shapes',
      '§3 dependencies and format-agnosticism',
      '§4 the round-trip guarantee',
      '§5 error handling',
      '§7 testing strategy',
      '§8 versioning and compatibility',
      '§11 strict mode'
    ],
    'serde-hl7-v3': [
      '§1 purpose and scope',
      '§2 wire shapes',
      '§3 dependencies and format-agnosticism',
      '§4 the round-trip guarantee',
      '§5 error handling',
      '§7 testing strategy',
      '§8 versioning and compatibility',
      '§11 strict mode'
    ]
  };
</script>

<DocPage
  lede="Fifteen of the nineteen crates carry a normative spec/index.md — the single source of truth for that crate's behavior. This site does not restate them; it points at them and says what each one covers."
  {contents}
>
  <h2 id="what-a-spec-is">What a spec is here</h2>
  <p>
    Each crate's <code>spec/index.md</code> is a numbered, section-by-section statement of every
    rule the crate implements: how a delimiter is resolved, what a name falls back to, which
    inputs are errors and which are warnings, what the command line does with each flag. It is
    written to be cited — “<code>spec/index.md</code> §4.2” is a real address you can quote in a
    bug report.
  </p>
  <Callout heading="The spec wins">
    <p>
      Where a crate's README, its rustdoc, or this website disagrees with its
      <code>spec/index.md</code>, the spec is right and the other three are the bug. That ordering
      is stated in the crates' own READMEs, and it is why nothing on this site is written as
      normative text.
    </p>
  </Callout>

  <h2 id="by-crate">The specifications, by crate</h2>
  {#each order as category (category)}
    {@const inCategory = specced.filter((crate) => crate.category === category)}
    {#if inCategory.length > 0}
      <h3>{CATEGORIES[category].label}</h3>
      <dl>
        {#each inCategory as crate (crate.name)}
          <dt>
            <a href={specUrl(crate)}>{crate.name}</a> —
            <a href={`/crates/${crate.slug}/`}>crate page</a>
          </dt>
          <dd>
            {crate.tagline}.
            {#if outlines[crate.name]}
              <br /><span class="outline">{outlines[crate.name].join(' · ')}</span>
            {/if}
          </dd>
        {/each}
      </dl>
    {/if}
  {/each}

  <h2 id="no-spec">The crates with no spec, and why</h2>
  <ul>
    {#each unspecced as crate (crate.name)}
      <li>
        <a href={`/crates/${crate.slug}/`}><code>{crate.name}</code></a> —
        {#if crate.name === 'hl7'}
          a thin re-export (<code>pub use hl7_core::v2 as v2;</code>) with nothing normative of its own to
          state. Read <a href={specUrl(CRATES.find((c) => c.name === 'hl7-core')!)}>hl7-core's spec</a>
          and <a href={specUrl(CRATES.find((c) => c.name === 'hl7-core')!)}>hl7-core's</a> instead.
        {:else if crate.name === 'hl7-2-derive'}
          macro behavior is documented in the crate's own README and, normatively, in
          <a href={specUrl(CRATES.find((c) => c.name === 'hl7-core')!)}>hl7-core's spec §6 (struct mode)</a>.
        {:else if crate.name === 'serde-hl7'}
          a thin re-export, like <code>hl7</code>: <code>serde_hl7::v2</code> and
          <code>serde_hl7::v3</code> behind two features, with nothing normative of its own to
          state. Read
          <a href={specUrl(CRATES.find((c) => c.name === 'serde-hl7-v2')!)}>serde-hl7-v2's spec</a>
          and <a href={specUrl(CRATES.find((c) => c.name === 'serde-hl7-v3')!)}>serde-hl7-v3's</a>
          instead.
        {:else}
          macro behavior is documented in the crate's own README and in <code>hl7-core</code>'s
          <code>typed</code> module, rather than as a spec of its own.
        {/if}
      </li>
    {/each}
  </ul>

  <h2 id="reading-them">How to read them together</h2>
  <p>
    The two <em>forward</em> conversion specs (ER7 → XML and ER7 → JSON) are deliberately kept
    consistent with each other, and each one's §0 says exactly where they are meant to diverge:
    JSON uses real arrays and real <code>null</code>; XML follows v2.xml's element and attribute
    constructs. Reading one tells you most of the other.
  </p>
  <p>
    Each <em>reverse</em> spec documents in its own §1.1 why it needs no HL7 v2.5 data-type
    dictionary at all: every element or key name its forward counterpart writes already carries
    its own position, so reversing the conversion is a purely structural, position-based rebuild.
    That is also why the reverse crates are so much smaller than the forward ones.
  </p>
  <p>
    The two <em>Serde</em> specs are laid out section for section the same way — an index with a
    rule index with stable S-numbered IDs, then eleven numbered sections from purpose and scope
    through strict mode — following the <code>serde-er7</code> spec they were modelled on. §2 in
    each is the wire-shape table, which is the crate's compatibility surface; §7.1 is a coverage
    table that <code>cargo test</code> checks against the rule index, so a rule cannot be stated
    without a test that names it. Where the two differ is in what the rules say, not where they
    say it: v2's message travels as its ER7 text plus release and its tree supports both
    <code>Serialize</code> and <code>Deserialize</code>; v3 promises a value round trip and not an XML one.
  </p>
  <h2 id="workspace">The workspace's own specs</h2>
  <p>
    Several specs sit outside any crate, because what they state is true of the whole workspace
    rather than of one member. 32 today. The spec is the normative version in every case; the
    entries below summarise them and link back.
  </p>
  <dl>
    <dt>
      <a href={`${REPO}/blob/main/spec/conformance/index.md`}><code>spec/conformance/index.md</code></a>
    </dt>
    <dd>
      What “supports HL7 v2 releases 2.1 through 2.9” means, exactly — the segments, types, and
      structures by name, and what happens outside them. Summarised at
      <a href="/docs/conformance/">Conformance</a>.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/phi/index.md`}><code>spec/phi/index.md</code></a>
    </dt>
    <dd>
      What these crates do with protected health information, what they never do, and where a value
      can escape into a log. Summarised at <a href="/docs/patient-data/">Patient data</a>.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/threat-model/index.md`}
        ><code>spec/threat-model/index.md</code></a
      >
    </dt>
    <dd>
      The assets, trust boundaries, credible attackers, controls, and residual risks across
      parsers, converters, transports, command-line tools, and the release process.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/benchmark/index.md`}><code>spec/benchmark/index.md</code></a>
    </dt>
    <dd>
      How performance is measured, what the published figures mean, and what they are not evidence
      of. Summarised at <a href="/docs/benchmarks/">Benchmarks</a>.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/rust-msrv-n-minus-2/index.md`}
        ><code>spec/rust-msrv-n-minus-2/index.md</code></a
      >
    </dt>
    <dd>
      The minimum supported Rust version policy every member pins to. See
      <a href="/docs/versions/">Versions and compatibility</a> for what it means in practice.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/schema-data-provenance/index.md`}
        ><code>spec/schema-data-provenance/index.md</code></a
      >
    </dt>
    <dd>
      Where the bundled dictionary data in <code>hl7-core/schemas/*.json</code> came from, traced as far
      back through git history as the trail goes — no HL7® file is vendored anywhere in this
      workspace.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/rust-fuzz/index.md`}><code>spec/rust-fuzz/index.md</code></a>
    </dt>
    <dd>
      Why the ten crates with fuzz targets keep them outside the main Cargo workspace — each
      declares its own empty <code>[workspace]</code> — so fuzzing never pulls the MSRV floor onto a
      nightly-only toolchain.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/rust-checked-arithmetic/index.md`}
        ><code>spec/rust-checked-arithmetic/index.md</code></a
      >
    </dt>
    <dd>
      Checked arithmetic, bounded indexing, and input-rejection rules enforced across every member
      crate via workspace Clippy lints and release overflow checks.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/post-quantum-cryptography/index.md`}
        ><code>spec/post-quantum-cryptography/index.md</code></a
      >
    </dt>
    <dd>
      Post-quantum cryptography guidance and this workspace's cryptographic
      <a href={`${REPO}/blob/main/spec/post-quantum-cryptography/inventory.md`}>inventory</a>,
      checked against every lockfile by <code>bin/check-crypto</code>.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/architecture-decisions/index.md`}
        ><code>spec/architecture-decisions/index.md</code></a
      >
    </dt>
    <dd>
      Architecture Decision Records (ADRs) for the workspace's major cross-cutting design choices,
      naming the context, decision, and consequences behind crate layering, degradation, converters,
      Serde separation, transports, PHI diagnostics, standalone fuzzing, and verification gates.
    </dd>
  </dl>
  <p>
    The ten above are about what the crates do (plus their architecture and the cryptography around
    them). The 22 below are about how this repository runs itself — its own practice, not the
    code's behavior — but the same rule applies: the spec is the source of truth, and a root
    document that disagrees with one is the bug.
  </p>
  <dl>
    <dt>
      <a href={`${REPO}/blob/main/spec/hl7-trademarks-fair-use/index.md`}
        ><code>spec/hl7-trademarks-fair-use/index.md</code></a
      >
    </dt>
    <dd>
      HL7®'s own fair-use rules for its word marks, quoted verbatim rather than paraphrased, and what
      this project does to follow them — the disclaimer, ® on first use per page, and the “HL7® FHIR®
      standard” naming. Summarised at <a href={`${REPO}/blob/main/TRADEMARKS.md`}
        ><code>TRADEMARKS.md</code></a
      >.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/professionalization/index.md`}
        ><code>spec/professionalization/index.md</code></a
      >
    </dt>
    <dd>
      What “professional” means for this repository, binding the maintainer as much as any
      contributor — a checked box in <code>tasks.md</code> means verified, a self-declared gap in
      SECURITY.md or MAINTAINERS.md is a promise, and a countable claim is measured before it is
      written.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/docs-budget-and-links/index.md`}
        ><code>spec/docs-budget-and-links/index.md</code></a
      >
    </dt>
    <dd>
      A size budget and a link-integrity rule binding every markdown document this repository
      tracks, checked by <code>bin/check-docs</code> in CI. Its first run found nine broken links in
      a stray draft the same day it was adopted.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/licenses/index.md`}><code>spec/licenses/index.md</code></a>
    </dt>
    <dd>
      The seven-way license choice, its SPDX expression, and how manifests and documentation stay in
      sync.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/test-coverage/index.md`}
        ><code>spec/test-coverage/index.md</code></a
      >
    </dt>
    <dd>
      The reproducible workspace line-coverage measurement and the 100% minimum enforced in CI.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/mutation-testing/index.md`}
        ><code>spec/mutation-testing/index.md</code></a
      >
    </dt>
    <dd>
      The weekly <code>cargo-mutants</code> gate, score tracking, and accepted equivalent mutants.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/tests/optimizations/index.md`}
        ><code>spec/tests/optimizations/index.md</code></a
      >
    </dt>
    <dd>
      Tiered local CI (<code>bin/ci-local</code>), dependency-aware crate selection
      (<code>bin/ci-changes</code>), three-mirror <code>.githooks/pre-push</code> deduplication, and
      <code>[profile.smoke]</code> in <code>.config/nextest.toml</code>.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/serial-comma/index.md`}
        ><code>spec/serial-comma/index.md</code></a
      >
    </dt>
    <dd>English-language prose in this workspace uses the serial comma. That is the whole rule.</dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/special-files-for-public-repos/index.md`}
        ><code>spec/special-files-for-public-repos/index.md</code></a
      >
    </dt>
    <dd>
      The canonical list of root-level files a public repository in this family carries —
      <code>README.md</code> through <code>AI_STATEMENT.md</code> — and its status in this
      repository, where all listed files exist as of 2026-08-26.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/dependabot/index.md`}><code>spec/dependabot/index.md</code></a>
    </dt>
    <dd>
      Turns on GitHub's Dependabot security updates and a scheduled
      <code>.github/dependabot.yml</code> for update pull requests.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/free-open-source-funding/index.md`}
        ><code>spec/free-open-source-funding/index.md</code></a
      >
    </dt>
    <dd>
      This project's funding posture — GitHub Sponsors and <code>FUNDING.yml</code> are live,
      Open Collective is deliberately deferred — and the root documents that agree with it.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/trusted-publishing/index.md`}
        ><code>spec/trusted-publishing/index.md</code></a
      >
    </dt>
    <dd>
      Why crates still publish with a long-lived API token today, and the OIDC-based Trusted
      Publishing this project intends to adopt once it is production-ready across every forge and
      destination it uses.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/release-process/index.md`}
        ><code>spec/release-process/index.md</code></a
      >
    </dt>
    <dd>
      The release runbook every crates.io release follows, and — since 2026-09-02 — the bounds
      under which an agentic AI tool may decide, on its own judgment, that a change warrants a
      release and execute it.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/agent-skills/index.md`}
        ><code>spec/agent-skills/index.md</code></a
      >
    </dt>
    <dd>
      The repository top-level Agent Skills folders — <code>hl7-skill</code> for end users working
      with HL7® concepts and messages, <code>hl7-rust-maintainer-skill</code> for contributors
      changing this repository itself. Summarised at
      <a href="/docs/agent-skill/">Agent skill</a> and
      <a href="/docs/maintainer-skill/">Maintainer skill</a>.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/llms-json-and-llms-txt/index.md`}
        ><code>spec/llms-json-and-llms-txt/index.md</code></a
      >
    </dt>
    <dd>
      The root <code>llms.json</code>/<code>llms.txt</code> AI-guidance files — a curated map of
      this workspace's most important content for language models — and why the site's own copies
      under <code>static/</code> rewrite the links rather than repeating the root files verbatim.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/node-current-version/index.md`}
        ><code>spec/node-current-version/index.md</code></a
      >
    </dt>
    <dd>
      The Node.js version this site's tooling targets — currently 26 — and where that figure has to
      be kept in sync: <code>deploy.yml</code>'s <code>node-version</code>, and this directory's own
      <code>package.json</code> <code>engines.node</code>.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/monorepo-github-pages/index.md`}
        ><code>spec/monorepo-github-pages/index.md</code></a
      >
    </dt>
    <dd>
      Why this site lives inside the workspace monorepo yet publishes from a separate sibling
      repository — <code>git subtree</code>, not a copy — and the rule that follows from it: edit
      here, never in the published repository. See "Publishing" in this directory's own
      <a href={`${REPO}/blob/main/hl7-rust.github.io/README.md`}><code>README.md</code></a> for the
      how-to.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/lessons/ferrohealth/index.md`}
        ><code>spec/lessons/ferrohealth/index.md</code></a
      >
    </dt>
    <dd>
      Lessons from reviewing FerroTERM: independent v2.5 field-type checks (the B10 pilot),
      linking reproducible evidence beside release claims, and checking all benchmark publications
      against one measured record.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/containerization-with-podman/index.md`}
        ><code>spec/containerization-with-podman/index.md</code></a
      >
    </dt>
    <dd>
      Rootless Podman, <code>FROM scratch</code> OCI image packaging for <code>hl7</code>,
      non-Docker/non-Google supply-chain independence, SBOM and SLSA v1.0 provenance, OpenSSH
      signing, and the repository
      <a href={`${REPO}/blob/main/spec/containerization-with-podman/inventory.md`}>inventory</a>.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/debian-apt-package/index.md`}
        ><code>spec/debian-apt-package/index.md</code></a
      >
    </dt>
    <dd>
      Debian <code>.deb</code> packages (<code>amd64</code>, <code>arm64</code>) and the
      GPG-signed flat APT repository in <code>hl7-rust/apt</code> served at
      <code>https://hl7-rust.github.io/apt</code> via <code>bin/cargo-dist-apt</code> (OpenPGP key
      <code>82BF111F447042D14B08AF68D2724C1A0E3153FD</code>).
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/windows-chocolatey-package/index.md`}
        ><code>spec/windows-chocolatey-package/index.md</code></a
      >
    </dt>
    <dd>
      Windows Chocolatey (<code>choco</code>) package generation (<code>bin/choco-package</code>),
      Windows CI packing and install smoke test (<code>release-windows-packages.yml</code>), and
      publishing to the Chocolatey Community Repository.
    </dd>
    <dt>
      <a href={`${REPO}/blob/main/spec/windows-scoop-package/index.md`}
        ><code>spec/windows-scoop-package/index.md</code></a
      >
    </dt>
    <dd>
      Windows Scoop (<code>scoop</code>) manifest generation (<code>bin/scoop-manifest</code>) and
      signed publishing (<code>bin/publish-scoop</code>) to the
      <code>hl7-rust/scoop-bucket</code> bucket repository.
    </dd>
  </dl>
</DocPage>

<style>
  .outline {
    font-size: 0.875rem;
    opacity: 0.75;
  }
</style>
