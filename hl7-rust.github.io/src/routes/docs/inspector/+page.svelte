<script lang="ts">
  import { onMount } from 'svelte';
  import DocPage from '#lib/components/DocPage.svelte';
  import { message } from '#lib/data/oru.js';
  import { inspect, type TreeNode } from '#lib/inspector.js';
  import parserUrl from '#lib/inspector.wasm?url';

  let parser = $state.raw<WebAssembly.Module>();
  let unavailable = $state(false);
  let text = $state(message);
  let error = $state('');
  let tree = $state.raw<TreeNode>();
  let dictionary = $state('');
  let selected = $state(0);
  const segment = $derived(tree?.children[selected]);

  function edit(value: string) {
    text = value;
    tree = undefined;
    error = '';
  }

  function parse() {
    if (!parser) return;
    tree = undefined;
    error = '';
    try {
      const result = inspect(parser, text);
      if (typeof result === 'string') {
        error = result;
        return;
      }
      [dictionary, tree] = result;
      selected = text === message ? tree.children.length - 1 : 0;
    } catch {
      error = 'Could not read this message. Check the header and segment breaks.';
    }
  }

  onMount(() => {
    const controller = new AbortController();
    fetch(parserUrl, { signal: controller.signal })
      .then(response => {
        if (!response.ok) throw new Error();
        return response.arrayBuffer();
      })
      .then(bytes => WebAssembly.compile(bytes))
      .then(module => {
        parser = module;
        if (text === message) parse();
      })
      .catch(() => { unavailable = true; });
    return () => controller.abort();
  });
</script>

<DocPage lede="Explore the quick start’s lab result or paste one synthetic v2 message. The Rust parser runs locally in your browser.">
  <div class="editor">
    <div class="bar">
      <label for="er7">ER7 message</label>
      <span>One segment per line · 16 KiB maximum</span>
    </div>
    <textarea
      id="er7"
      rows="8"
      wrap="off"
      aria-describedby="privacy"
      spellcheck="false"
      autocomplete="off"
      autocorrect="off"
      autocapitalize="off"
      value={text}
      oninput={event => edit(event.currentTarget.value)}
    ></textarea>
    <div id="privacy"><strong>Use synthetic data only.</strong> Never paste real patient information.
      This page neither uploads nor saves your message.</div>
    <div class="actions">
      <button class="primary" disabled={!parser || !text.trim()} onclick={parse}>Inspect message</button>
      <button onclick={() => { edit(message); parse(); }}>Load example</button>
      <button disabled={!text} onclick={() => edit('')}>Clear</button>
    </div>
  </div>
  <noscript>Enable JavaScript and WebAssembly to use the inspector.</noscript>
  <div role="status" class="status">
    {#if unavailable}
      The parser could not load. Reload this page or try the <a href="/docs/quickstart/#look-at-it">command line</a>.
    {:else if !parser}
      Loading the parser…
    {:else if error}
      <strong>{error}</strong>
    {:else if tree}
      <strong>{tree.name}</strong> · v{dictionary} dictionary · {tree.children.length}
      {tree.children.length === 1 ? 'segment' : 'segments'}
    {/if}
  </div>

  {#if tree && segment}
    <div class="segments" role="group" aria-label="Segments in message order">
      {#each tree.children as item, index}
        <button aria-pressed={index === selected} onclick={() => selected = index}>{item.path}</button>
      {/each}
    </div>
    <table aria-label={'Decoded fields in ' + segment.path}>
      <thead><tr><th scope="col">Path</th><th scope="col">Name</th><th scope="col">Value</th></tr></thead>
      <tbody>
        {#each segment.children as field}
          {@render row(field, 0)}
        {:else}
          <tr><td colspan="3">This segment has no populated fields.</td></tr>
        {/each}
      </tbody>
    </table>
    <p>Paths count from 1. Empty fields are skipped. An explicit null appears as
      <strong>Null</strong>. Parsing alone does not establish conformance.</p>
  {/if}
  <p>
    Try the second <code>OBX</code> in the example. Its fifth field holds the result,
    and the sixth gives the units. The <a href="/docs/quickstart/#read">quick start</a>
    shows how to read a path with <code>hl7_core::v2</code>.
  </p>
</DocPage>

{#snippet row(node: TreeNode, depth: number)}
  <tr class={{ child: depth > 0 }}>
    <th scope="row" style:padding-left={0.625 + depth * 0.75 + 'rem'}>{node.path}</th>
    <td>{node.name}</td>
    <td>{#if node.null}<strong>Null</strong>{:else}<span>{node.text}</span>{/if}</td>
  </tr>
  {#each node.children as child}
    {@render row(child, depth + 1)}
  {/each}
{/snippet}

<style>
  .editor {
    border: 1px solid var(--color-base-300);
    border-radius: var(--radius-box);
    background: var(--color-base-200);
    padding: 1rem;
  }
  .bar, .actions, .segments { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; }
  .bar { justify-content: space-between; }
  label { font-weight: 650; }
  .bar span, #privacy { font-size: 0.875rem; }
  textarea, .segments button, table { font: 0.875rem/1.55 ui-monospace, SFMono-Regular, Menlo, monospace; }
  textarea {
    display: block;
    box-sizing: border-box;
    width: 100%;
    min-height: 7rem;
    resize: vertical;
    margin: 0.75rem 0;
    padding: 0.75rem;
    border: 1px solid color-mix(in srgb, currentColor 45%, transparent);
    border-radius: var(--radius-field);
    color: inherit;
    background: var(--color-base-100);
    white-space: pre;
  }
  .actions { margin-top: 0.75rem; }
  button {
    padding: 0.45rem 0.75rem;
    border-radius: var(--radius-field);
    border: 1px solid color-mix(in srgb, currentColor 35%, transparent);
    background: var(--color-base-100);
    color: inherit;
    font: inherit;
    font-size: 0.9375rem;
    cursor: pointer;
    overflow-wrap: anywhere;
  }
  button.primary, button[aria-pressed="true"] {
    color: var(--color-primary-content);
    background: var(--color-primary);
    border-color: var(--color-primary);
  }
  button:hover:enabled { text-decoration: underline; }
  button:disabled { opacity: 0.6; cursor: default; }
  .status { margin: 1.25rem 0 0.75rem; overflow-wrap: anywhere; }
  .segments { max-height: 10rem; overflow: auto; padding: 0.25rem; }
  table { table-layout: fixed; overflow-wrap: anywhere; }
  thead { font-family: var(--lily-font-body); background: var(--color-base-200); }
  thead th:first-child { width: 37%; }
  thead th:nth-child(2) { width: 20%; }
  tr.child th { font-weight: normal; }
  td span { white-space: pre-wrap; }
  @media (max-width: 38rem) {
    .editor { padding: 0.625rem; }
    .bar { gap: 0; }
    table { font-size: 0.8rem; }
    table tr :is(th, td) { padding: 0.5rem 0.3rem; }
  }
</style>
