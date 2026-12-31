<script lang="ts">
  import DocPage from '#lib/components/DocPage.svelte';
  import CodeSample from '#lib/components/CodeSample.svelte';
  import Callout from '#lib/components/Callout.svelte';
  import { CRATES } from '#lib/data/crates.js';

  const contents = [
    { id: 'requirements', label: 'Requirements' },
    { id: 'library', label: 'As a library' },
    { id: 'features', label: 'Cargo features' },
    { id: 'cli', label: 'As a command-line tool' },
    { id: 'every-crate', label: 'Every crate, and its install line' },
    { id: 'source', label: 'Building from source' },
    { id: 'verify', label: 'Verifying the install' }
  ];

  const umbrella = `# The umbrella crate: hl7::v2 and hl7::v3
cargo add hl7

# With the v2 derive macros
cargo add hl7 --features derive`;

  const direct = `# HL7 v2 only, no umbrella indirection
cargo add hl7-core
cargo add hl7-core --features derive

# HL7 v3 only
cargo add hl7-core
cargo add hl7-core --features derive`;

  const serde = `# Serde support for both standards: serde_hl7::v2 and serde_hl7::v3
cargo add serde-hl7

# One standard only
cargo add serde-hl7 --no-default-features --features v2
cargo add serde-hl7-v2`;

  const manifest = `[dependencies]
hl7 = { version = "0.12", features = ["derive"] }

# Or, taking v2 directly:
hl7-core = { version = "0.3", features = ["derive"] }`;

  const mllp = `# Everything: framing, streaming, transport, acknowledgement
cargo add hl7-2-mllp

# Framing, streaming, and transport with no dependencies at all
cargo add hl7-2-mllp --no-default-features

# Add acknowledge_now, which needs a clock
cargo add hl7-2-mllp --features clock`;

  const installCli = `# macOS and Linux, with Homebrew
brew install hl7-rust/tap/hl7

# Debian and Ubuntu, with APT (GPG key 82BF111F447042D14B08AF68D2724C1A0E3153FD)
sudo install -d -m 0755 /etc/apt/keyrings
curl -fsSL https://hl7-rust.github.io/apt/hl7.asc \\
  | sudo tee /etc/apt/keyrings/hl7.asc >/dev/null
sudo chmod 644 /etc/apt/keyrings/hl7.asc
cat <<SOURCES | sudo tee /etc/apt/sources.list.d/hl7.sources >/dev/null
Types: deb
URIs: https://hl7-rust.github.io/apt
Suites: ./
Signed-By: /etc/apt/keyrings/hl7.asc
SOURCES
sudo apt update && sudo apt install hl7

# Windows, with Scoop
scoop bucket add hl7-rust https://github.com/hl7-rust/scoop-bucket
scoop install hl7-rust/hl7

# Windows, with Chocolatey
choco install hl7

# Windows, with winget
winget install hl7

# Standalone installers (cargo-dist)
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/hl7-rust/hl7-rust/releases/latest/download/hl7-cli-installer.sh | sh
powershell -ExecutionPolicy ByPass -c "irm https://github.com/hl7-rust/hl7-rust/releases/latest/download/hl7-cli-installer.ps1 | iex"

# Anywhere, with Rust
cargo install hl7-cli --locked

# From a clone, in a static FROM scratch OCI container via rootless Podman
./bin/container build && ./bin/container run -- --version`;

  const cli = `hl7 v2 message.hl7                     # read, query, check, edit
hl7 fake --count 100 --seed 42     # synthetic test messages
hl7 convert er7-to-json message.hl7    # and the other four conversions`;

  const source = `git clone https://github.com/hl7-rust/hl7-rust
cd hl7-rust

cargo build            # every workspace member
cargo test             # every workspace member's tests
cargo build -p hl7-core   # just one

# Check against the minimum supported Rust version
cargo +1.99 check --workspace --all-targets

# Build and run the static FROM scratch OCI image via rootless Podman
./bin/container build
./bin/container run -- --version`;

  const verify = `use hl7::v2;

fn main() -> Result<(), v2::Error> {
    let text = "MSH|^~\\\\&|LAB||EPIC||20260814080000||ORU^R01|MSG00042|P|2.5\\r\\
                PID|1||241900||EVERYWOMAN^EVE";

    let message = v2::parse(text)?;
    assert_eq!(message.structure_id(), "ORU_R01");
    assert_eq!(message.get("PID-5.1")?.as_deref(), Some("EVERYWOMAN"));
    println!("ok");
    Ok(())
}`;

  const verifyCli = `$ printf 'MSH|^~\\\\&|LAB||EPIC||20260814080000||ORU^R01|1|P|2.5\\rPID|1||241900\\r' \\
    | hl7 v2 --query PID-3
241900`;
</script>

<DocPage
  lede="Every crate, every feature flag, and the command-line tools. Most people need exactly one line of this page."
  {contents}
>
  <h2 id="requirements">Requirements</h2>
  <p>
    For the libraries, a Rust toolchain and nothing else. Homebrew, APT, and winget install the
    <a href="#cli">command-line tool</a> with no Rust at all. There is no C dependency, no build script that shells out,
    and no vendored binary anywhere in the workspace.
  </p>
  <p>
    The minimum supported Rust version is <strong>current stable minus two releases</strong>,
    pinned once in the workspace root and inherited by every member. At the time of
    writing that is <code>1.99</code>. Raising the floor is treated as a breaking change and takes
    a minor version bump (never a patch). See <a href="/docs/versions/">Versions and compatibility</a>
    for the policy in full.
  </p>

  <h2 id="library">As a library</h2>
  <p>
    Most users want the umbrella crate. It is a thin re-export — <code>hl7::v2</code> is the
    <a href="/crates/hl7-core/"><code>hl7-core</code></a> crate and <code>hl7::v3</code> is
    <a href="/crates/hl7-core/"><code>hl7-core</code></a> — with room left for
    <code>hl7::fhir</code>. Nothing lives at its root, because a “message”, a “segment”, and a
    “code” mean different things in each standard.
  </p>
  <CodeSample language="sh" code={umbrella} />
  <p>Take a standard directly if you specifically want it without the indirection:</p>
  <CodeSample language="sh" code={direct} />
  <p>Or write the manifest yourself:</p>
  <CodeSample language="toml" caption="Cargo.toml" code={manifest} />
  <p>
    None of those crates depends on <code>serde</code>. If a parsed message, its tree, or a decoded
    v3 interaction has to reach something that speaks Serde, add the bridge beside them — it is the
    same one-module-per-standard shape as <code>hl7</code>:
  </p>
  <CodeSample language="sh" code={serde} />

  <h2 id="features">Cargo features</h2>
  <p>
    Nothing in this workspace is on by default that costs you a dependency, with two exceptions —
    <code>hl7-2-mllp</code>'s <code>ack</code> feature, which is on because an MLLP receiver that
    cannot acknowledge is not much use, and <code>serde-hl7</code>'s <code>v2</code> and
    <code>v3</code>, which are on because the umbrella with neither module is an empty crate.
  </p>
  <div class="table-wrap">
    <table>
      <thead>
        <tr><th>Crate</th><th>Feature</th><th>Default</th><th>Effect</th></tr>
      </thead>
      <tbody>
        {#each CRATES.filter((crate) => crate.features?.length) as crate (crate.name)}
          {#each crate.features ?? [] as feature (feature.name)}
            <tr>
              <td><a href={`/crates/${crate.slug}/`}><code>{crate.name}</code></a></td>
              <td><code>{feature.name}</code></td>
              <td>{feature.default ? 'on' : 'off'}</td>
              <td>{feature.effect}</td>
            </tr>
          {/each}
        {/each}
      </tbody>
    </table>
  </div>
  <p>
    The derive macros live in their own crates precisely so that the default build of
    <code>hl7-core</code> stays at two small dependencies: <code>proc-macro2</code>, <code>quote</code>,
    and <code>syn</code> are compiled only for callers who ask for the macros.
  </p>
  <CodeSample language="sh" caption="MLLP, whose feature set is the most interesting" code={mllp} />
  <Callout type="warning" heading="noncompliance is off for a reason">
    <p>
      <code>hl7-2-mllp</code>'s <code>noncompliance</code> feature forgives two common framing sins
      — a missing <code>&lt;CR&gt;</code> after <code>&lt;FS&gt;</code>, and stray bytes between
      frames. It is off by default because a receiver that quietly accepts malformed framing is how
      a truncated message becomes a clinical record. Prefer per-connection
      <code>Tolerance::Lenient</code> for the one sender that needs it, rather than a crate-wide
      feature flag that loosens every connection at once.
    </p>
  </Callout>

  <h2 id="cli">As a command-line tool</h2>
  <p>
    One crate, <code>hl7-cli</code>, ships the binary: <code>hl7</code>. It is useful on its own — the first thing to do with a message
    from a vendor you have never seen is look at it, and that does not need a Rust project.
  </p>
  <CodeSample language="sh" caption="Install it one of these ways" code={installCli} />
  <p>
    Homebrew, APT, <code>cargo-dist</code>, and winget install a prebuilt program. The flat APT repository in
    <code>hl7-rust/apt</code> serves <code>amd64</code> and <code>arm64</code> packages (<code>Depends: libc6</code>)
    built with <code>bin/cargo-dist-apt</code> and signed with OpenPGP key
    <code>82BF111F447042D14B08AF68D2724C1A0E3153FD</code> (see
    <a href="https://github.com/hl7-rust/hl7-rust/blob/main/spec/debian-apt-package/index.md"><code>spec/debian-apt-package/index.md</code></a>).
    The winget package is not
    available yet: Microsoft has to accept it first. Until then, Windows users can use the
    PowerShell installer above or download it from
    the <a href="https://github.com/hl7-rust/hl7-rust/releases">releases page</a>.
  </p>
  <CodeSample language="sh" caption="Then use it" code={cli} />
  <p>
    The libraries have no command line of their own, so adding one to a project never compiles an
    argument parser. The former <code>hl7-2</code> package installed <code>hl7-v2</code>.
    Use <code>hl7 v2</code> in its place and <code>hl7 convert</code> for the five converters.
    See the <a href="/docs/cli/">command reference</a> for the flags.
  </p>

  <h2 id="every-crate">Every crate, and its install line</h2>
  <div class="table-wrap">
    <table>
      <thead>
        <tr><th>Crate</th><th>Latest</th><th>Install</th><th>What for</th></tr>
      </thead>
      <tbody>
        {#each CRATES as crate (crate.name)}
          <tr>
            <td><a href={`/crates/${crate.slug}/`}><code>{crate.name}</code></a></td>
            <td>{crate.version}</td>
            <td><code>cargo add {crate.name}</code></td>
            <td>{crate.tagline}</td>
          </tr>
        {/each}
      </tbody>
    </table>
  </div>
  <p>
    Versions are the latest published at the time of writing, shown so you can tell roughly how
    settled a crate is — not as a constraint to copy. Let <code>cargo add</code> pick.
  </p>
  <p>
    One crate in the dependency map is not in this workspace:
    <a href="https://crates.io/crates/er7"><code>er7</code></a>, the ER7 encoding layer, which is
    its own repository and its own crate. You rarely add it directly — <code>hl7-core</code> and the
    conversion crates re-export what you need.
  </p>

  <h2 id="source">Building from source</h2>
  <CodeSample language="sh" code={source} />
  <p>
    One <code>Cargo.lock</code> at the workspace root covers every member; a crate does not carry
    its own. Member crates depend on each other by relative path, exactly as they did when they
    were sibling repositories — the flat one-directory-per-crate layout was kept specifically so
    those paths did not have to change. To run <code>hl7</code> in a minimal
    <code>FROM scratch</code> OCI container with rootless Podman (no Docker or Google services),
    use <code>./bin/container build</code> and <code>./bin/container run</code>; see
    <a href="https://github.com/hl7-rust/hl7-rust/blob/main/spec/containerization-with-podman/index.md"><code>spec/containerization-with-podman/index.md</code></a>
    and
    <a href="https://github.com/hl7-rust/hl7-rust/blob/main/spec/containerization-with-podman/inventory.md"><code>spec/containerization-with-podman/inventory.md</code></a>.
  </p>

  <h2 id="verify">Verifying the install</h2>
  <p>The smallest thing that proves the library is wired up:</p>
  <CodeSample language="rust" code={verify} />
  <p>And the same for the command-line tool:</p>
  <CodeSample language="sh" code={verifyCli} />
  <p>
    If either works, go to the <a href="/docs/quickstart/">quick start</a>. If neither does, the
    <a href="/help/troubleshooting/">troubleshooting page</a> covers the failures people actually
    hit.
  </p>
</DocPage>
