/**
 * The news index.
 *
 * One entry per post, newest first. Each entry's `slug` is a directory under
 * `src/routes/news/`, holding the post itself — the prose lives in the Svelte
 * file, not here, so that a post can use the same components as every other
 * page. This file carries only what the index, the navigation, and the sitemap
 * need.
 *
 * `date` is ISO 8601 and is the publication date, not a last-edited date. A
 * post that needs a correction gets the correction stated in the post.
 */

export interface Post {
  /** URL slug under /news/. Also the directory name. */
  slug: string;
  title: string;
  /** ISO 8601, publication date. */
  date: string;
  /** One or two sentences, shown on the index and in the page description. */
  summary: string;
}

export const POSTS: Post[] = [
  {
    slug: 'rootless-podman-container',
    title: 'Rootless Podman FROM scratch container for the hl7 command',
    date: '2026-12-26',
    summary:
      'A static musl hl7 binary in a FROM scratch OCI image: non-root (65532:65532), read-only, no shell, no network, an embedded CycloneDX 1.5 SBOM, SLSA v1.0 provenance, OpenSSH Ed25519 verification, and no Docker or Google dependencies.'
  },
  {
    slug: 'one-crate-to-add',
    title: 'Twentieth release: one crate to add, and hl7 fake',
    date: '2026-12-22',
    summary:
      'hl7 now includes every library by feature. The code of hl7-2 and hl7-3 moves to hl7-core. The test-message generator is hl7-fake, and the command is hl7 fake.'
  },
  {
    slug: 'one-command-and-synthetic-messages',
    title: 'Nineteenth release: one hl7 command, and synthetic test messages',
    date: '2026-12-21',
    summary:
      'Two new crates. hl7-cli ships the one binary, hl7, with hl7 v2, hl7 generate, and hl7 convert; hl7-random makes seeded, synthetic test messages that are marked as test traffic and carry only made-up names. The libraries lose their binaries and gain nothing else.'
  },
  {
    slug: 'serde-support-for-hl7',
    title: 'Sixth release: Serde support for HL7 v2 and v3',
    date: '2026-09-10',
    summary:
      'Three new crates — serde-hl7, serde-hl7-v2, and serde-hl7-v3 — put a parsed HL7 v2 message, its dictionary-named tree, its validation findings, and a decoded HL7 v3 interaction through any Serde format. Two dependencies each, hand-written impls, and the fourteen existing crates unchanged.'
  },
  {
    slug: 'what-this-project-claims',
    title: 'What this project claims, and how to check it',
    date: '2026-08-26',
    summary:
      'A precise conformance statement, published benchmarks with their method, and a plain description of what these crates do with patient data — three documents that answer the questions an evaluation actually asks.'
  }
];

/** Long form, for a post's byline. Deliberately not locale-dependent. */
export function formatDate(iso: string): string {
  const months = [
    'January', 'February', 'March', 'April', 'May', 'June',
    'July', 'August', 'September', 'October', 'November', 'December'
  ];
  const [year, month, day] = iso.split('-').map(Number);
  return `${day} ${months[month - 1]} ${year}`;
}

export function postBySlug(slug: string): Post {
  const post = POSTS.find((candidate) => candidate.slug === slug);
  if (!post) throw new Error(`no post named ${slug}`);
  return post;
}
