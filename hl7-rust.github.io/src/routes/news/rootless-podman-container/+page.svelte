<script lang="ts">
  import DocPage from '#lib/components/DocPage.svelte';
  import CodeSample from '#lib/components/CodeSample.svelte';
  import { postBySlug, formatDate } from '#lib/data/news.js';
  import { REPO } from '#lib/data/crates.js';

  const post = postBySlug('rootless-podman-container');

  const contents = [
    { id: 'image', label: 'What is in the image' },
    { id: 'build-and-run', label: 'Build and run' },
    { id: 'verification', label: 'Verification and independence' }
  ];

  const commands = `./bin/container build --arch arm64
./bin/container test --arch arm64
./bin/container run --arch arm64 -- v2 --check --redact < message.hl7`;

  const verify = `./bin/check-container
./bin/container scan --offline --arch arm64
./bin/container verify --arch arm64 --allowed-signers /path/to/allowed_signers --identity release@example.org`;
</script>

<DocPage lede={post.summary} {contents}>
  <p><time datetime={post.date}>{formatDate(post.date)}</time></p>

  <h2 id="image">What is in the image</h2>
  <p>
    The <a href="{REPO}/blob/main/Containerfile"><code>Containerfile</code></a> compiles
    <a href="/crates/hl7-cli/"><code>hl7-cli</code></a> statically against musl and copies only
    the executable, CA certificates, IANA time zone data, minimal numeric user files
    (<code>65532:65532</code>), <code>LICENSE.md</code>, an embedded CycloneDX 1.5 SBOM, and an
    empty <code>/tmp</code> into <code>FROM scratch</code>. There is no shell, compiler, or package
    manager in the runtime layers, and the entrypoint is exec-form
    <code>["/usr/bin/hl7"]</code>.
  </p>

  <h2 id="build-and-run">Build and run</h2>
  <p>
    From a clone of the repository, <code>bin/container</code> wraps rootless Podman with
    <code>--user=65532:65532</code>, <code>--read-only</code>, <code>--cap-drop=ALL</code>,
    <code>--security-opt=no-new-privileges</code>, <code>--network=none</code>, and CPU, memory,
    and PID limits by default:
  </p>
  <CodeSample language="sh" code={commands} />

  <h2 id="verification">Verification and independence</h2>
  <p>
    Builds pass <code>SOURCE_DATE_EPOCH</code> to <code>podman build --timestamp</code> and remap
    source paths for deterministic OCI digests. Scanning runs Trivy against non-Google OCI database
    mirrors (<code>ghcr.io/aquasecurity/*</code>) alongside offline <code>cargo-deny</code>, and
    bundles carry SLSA v1.0 provenance and OpenSSH Ed25519 signatures verified without external
    certificate authorities or transparency logs.
  </p>
  <CodeSample language="sh" code={verify} />
  <p>
    See <a href="{REPO}/blob/main/spec/containerization-with-podman/index.md"><code>spec/containerization-with-podman/index.md</code></a>
    and <a href="{REPO}/blob/main/spec/containerization-with-podman/inventory.md"><code>spec/containerization-with-podman/inventory.md</code></a>
    for the full policy, replacement recipes, and measured independence test record.
  </p>
</DocPage>
