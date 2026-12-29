<script lang="ts">
  import DocPage from '#lib/components/DocPage.svelte';
  import CodeSample from '#lib/components/CodeSample.svelte';
  import CrateMeta from '#lib/components/CrateMeta.svelte';
  import RelatedCrates from '#lib/components/RelatedCrates.svelte';
  import { crateBySlug, REPO } from '#lib/data/crates.js';

  const crate = crateBySlug('hl7-cli');

  const contents = [
    { id: 'what', label: 'What it is' },
    { id: 'subcommands', label: 'Subcommands' },
    { id: 'exit', label: 'Exit status' },
    { id: 'old', label: 'Where the old commands went' },
    { id: 'related', label: 'Related crates' }
  ];

  const install = `brew install hl7-rust/tap/hl7    # macOS and Linux, with Homebrew
sudo apt install hl7             # Debian and Ubuntu, with APT (see /docs/install/#cli)
winget install hl7               # Windows, with winget
cargo install hl7-cli            # anywhere, with Rust
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/hl7-rust/hl7-rust/releases/latest/download/hl7-cli-installer.sh | sh   # macOS and Linux (cargo-dist)
powershell -ExecutionPolicy ByPass -c "irm https://github.com/hl7-rust/hl7-rust/releases/latest/download/hl7-cli-installer.ps1 | iex"   # Windows (cargo-dist)
./bin/container build && ./bin/container run -- --version   # rootless Podman, from a clone`;

  const tour = `hl7 v2 message.hl7                       # the message as a tree
hl7 v2 -q PID-5.1 message.hl7            # one value
hl7 v2 --check --redact message.hl7      # validation, no message text printed
hl7 v2 --redact message.hl7              # the tree, *** instead of patient data
hl7 fake --type ORU^R01 --count 1000 --seed 42 > test.hl7
hl7 convert er7-to-json message.hl7`;
</script>

<DocPage lede={crate.tagline} {contents}>
  <CrateMeta {crate} />

  <h2 id="what">What it is</h2>
  <p>
    The one crate in the workspace that ships a binary. Every subcommand parses its arguments with
    <code>clap</code>, calls one library, and writes what the library returns.
    Calling <code>hl7_cli::run()</code> or <code>hl7::cli::run()</code> uses the same process
    arguments, files, and streams. Help, version, and usage errors exit the process.
  </p>
  <CodeSample language="sh" code={install} />
  <p>
    The winget package is not available yet: Microsoft has to accept it first. Until then, Windows
    users can download the program from the <a href="https://github.com/hl7-rust/hl7-rust/releases">releases page</a>.
    From a repository clone, you can also run <code>hl7</code> in a static
    <code>FROM scratch</code> OCI container via rootless Podman; see
    <a href="/docs/install/#source">Building from source</a> and
    <a href="{REPO}/blob/main/spec/containerization-with-podman/index.md"><code>spec/containerization-with-podman/index.md</code></a>.
  </p>
  <CodeSample language="sh" code={tour} />

  <h2 id="subcommands">Subcommands</h2>
  <ul>
    <li><code>hl7 v2</code> — tree, query, check, and edit, through <a href="/crates/hl7-core/"><code>hl7-core</code></a>.</li>
    <li><code>hl7 fake</code> — synthetic test messages, through <a href="/crates/hl7-fake/"><code>hl7-fake</code></a>.</li>
    <li>
      <code>hl7 convert er7-to-json</code>, <code>er7-to-xml</code>, <code>json-to-er7</code>,
      <code>xml-to-er7</code>, and <code>xsd-to-dictionary</code> — the five conversion crates.
    </li>
  </ul>
  <p>See <a href="/docs/cli/">Command line</a> for every option.</p>

  <h2 id="exit">Exit status</h2>
  <p>
    Success, including warnings alone, exits 0. Runtime failures and strict rejection exit 1.
    Usage errors and validation errors from a non-strict <code>hl7 v2 --check</code> exit 2.
    After edits, <code>--check</code> reads the edited message again. A missing or unreadable
    <code>MSH-12</code> exits 1.
  </p>

  <h2 id="old">Where the old commands went</h2>
  <p>
    <code>hl7-v2</code> is now <code>hl7 v2</code>, and each converter's binary is an
    <code>hl7 convert</code> subcommand: <code>hl7-2-from-er7-into-json</code> is
    <code>hl7 convert er7-to-json</code>, and so on. The options are the same; usage errors now
    exit 2.
  </p>

  <RelatedCrates slugs={crate.related} />
</DocPage>
