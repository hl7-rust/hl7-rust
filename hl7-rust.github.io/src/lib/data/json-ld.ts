/**
 * Machine-readable Schema.org JSON-LD helpers for SEO entity and FAQ markup.
 *
 * All dynamic facts (crate names, versions, taglines, links, and licenses) are
 * read from `crates.ts` so structured metadata cannot drift from the catalog.
 */

export const SITE_URL = 'https://hl7-rust.github.io';

export const LICENSE_URLS = [
  'https://spdx.org/licenses/MIT.html',
  'https://spdx.org/licenses/Apache-2.0.html',
  'https://spdx.org/licenses/BSD-3-Clause.html',
  'https://spdx.org/licenses/GPL-2.0-only.html',
  'https://spdx.org/licenses/GPL-3.0-only.html',
  'https://spdx.org/licenses/OGL-UK-3.0.html',
  'https://spdx.org/licenses/CC-BY-SA-4.0.html'
] as const;

export const AUTHOR_ENTITY = {
  '@type': 'Person',
  '@id': 'https://orcid.org/0009-0000-4681-282X',
  name: 'Joel Parker Henderson',
  url: 'https://github.com/joelparkerhenderson',
  sameAs: [
    'https://orcid.org/0009-0000-4681-282X',
    'https://github.com/joelparkerhenderson'
  ]
} as const;

/**
 * Serialize a Schema.org payload into an inline JSON-LD `<script>` element.
 *
 * Escaping `<` prevents `</script>` sequences inside data from breaking out
 * of the script element and keeps Svelte from parsing a literal `<script>` tag
 * inside `<svelte:head>`.
 */
export function jsonLdScript(schema: unknown): string {
  const json = JSON.stringify(schema).replace(/</g, '\\u003c');
  return `<script type="application/ld+json">${json}</script>`;
}
