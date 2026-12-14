<!--
  Find and replace (task 4.6). Not modal: the text stays visible. Intro finds
  the next match, Mayús+Intro the previous one, Esc closes the bar and gives
  the focus back to the text. The count is announced politely.
-->
<script lang="ts">
  import type { Editor } from "@tiptap/core";
  import { onDestroy, tick } from "svelte";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { searchKey, searchSummary } from "./findReplace";

  interface Props {
    editor: Editor;
    version: number;
    /** Put the focus on «Reemplazar por» first (Ctrl+H). */
    replaceFirst?: boolean;
    onclose: () => void;
  }

  let { editor, version, replaceFirst = false, onclose }: Props = $props();

  const t = es.editor.find;
  const uid = $props.id();
  let term = $state("");
  let replacement = $state("");
  let caseSensitive = $state(false);
  let replacedAll = $state<number | null>(null);

  const summary = $derived.by(() => {
    void version;
    return searchSummary(searchKey.getState(editor.state));
  });

  const message = $derived.by(() => {
    if (replacedAll !== null) return t.replacedAll.replace("{n}", String(replacedAll));
    if (term === "") return "";
    if (summary.total === 0) return t.none;
    return t.summary.replace("{i}", String(summary.current)).replace("{n}", String(summary.total));
  });

  $effect(() => {
    editor.commands.setSearch(term, caseSensitive);
  });

  onDestroy(() => {
    if (!editor.isDestroyed) editor.commands.setSearch("");
  });

  async function reveal(): Promise<void> {
    await tick();
    const current = document.querySelector(".find-current");
    if (current && typeof current.scrollIntoView === "function") {
      current.scrollIntoView({ block: "center" });
    }
  }

  function next(): void {
    replacedAll = null;
    editor.commands.findNext();
    void reveal();
  }

  function previous(): void {
    replacedAll = null;
    editor.commands.findPrevious();
    void reveal();
  }

  function replaceOne(): void {
    replacedAll = null;
    editor.commands.replaceCurrent(replacement);
    void reveal();
  }

  function replaceEvery(): void {
    const count = summary.total;
    if (editor.commands.replaceAll(replacement)) replacedAll = count;
  }

  function onSearchKey(event: KeyboardEvent): void {
    if (event.key !== "Enter") return;
    event.preventDefault();
    if (event.shiftKey) previous();
    else next();
  }

  function onKeydown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      onclose();
    }
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section class="panel" id={uid} aria-labelledby="{uid}-title" onkeydown={onKeydown}>
  <h3 id="{uid}-title">{t.title}</h3>
  <p class="muted hint">{t.hint}</p>
  <div class="fields">
    <Field
      label={t.find}
      bind:value={term}
      type="search"
      autocomplete="off"
      autofocus={!replaceFirst}
      onkeydown={onSearchKey}
    />
    <Field label={t.replace} bind:value={replacement} autocomplete="off" autofocus={replaceFirst} />
  </div>
  <label class="check">
    <input type="checkbox" bind:checked={caseSensitive} />
    {t.caseSensitive}
  </label>
  <p class="count" role="status">{message}</p>
  <div class="buttons">
    <Button onclick={previous} disabled={summary.total === 0}>{t.prev}</Button>
    <Button onclick={next} disabled={summary.total === 0}>{t.next}</Button>
    <Button onclick={replaceOne} disabled={summary.total === 0}>{t.replaceOne}</Button>
    <Button onclick={replaceEvery} disabled={summary.total === 0}>{t.replaceAll}</Button>
    <Button onclick={onclose}>{t.close}</Button>
  </div>
</section>

<style>
  .panel {
    border: 2px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    padding: var(--space-2) var(--space-3);
    margin-block: var(--space-2);
  }
  h3 {
    margin: 0 0 var(--space-1);
    font-size: 1.0625rem;
  }
  .hint {
    margin-bottom: var(--space-2);
    font-size: 0.9375rem;
  }
  .fields {
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-3);
  }
  .fields > :global(.field) {
    flex: 1 1 14rem;
    margin-bottom: var(--space-2);
  }
  .check {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
    min-height: var(--target);
  }
  .check input {
    width: 1.25rem;
    height: 1.25rem;
  }
  .count {
    min-height: 1.5em;
    margin: var(--space-1) 0;
    font-weight: 600;
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
