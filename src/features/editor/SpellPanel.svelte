<!--
  Spelling panel (task 4.7): goes through the underlined words in order, with
  their suggestions as buttons, «Omitir» and «Añadir a mi diccionario». Every
  step is announced, so it works with the keyboard and a screen reader alone.
  Esc closes it and gives the focus back to the text.
-->
<script lang="ts">
  import type { Editor } from "@tiptap/core";
  import { onDestroy, onMount, tick } from "svelte";
  import { errorMessage } from "../../lib/api/errors";
  import { addPersonalWord, personalWords, removePersonalWord, spellSuggest } from "../../lib/api/spell";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import { announce } from "../../lib/ui/toast.svelte";
  import { nextError, spellState, type SpellError, type SpellStorage } from "./spell";

  interface Props {
    editor: Editor;
    version: number;
    onclose: () => void;
  }

  let { editor, version, onclose }: Props = $props();

  const t = es.editor.spell;
  const uid = $props.id();
  const storage = (): SpellStorage => editor.storage.spellCheck;

  let current = $state.raw<SpellError | null>(null);
  let suggestions = $state<string[] | null>(null);
  let said = $state("");
  let personal = $state<string[] | null>(null);
  let panel: HTMLElement | undefined = $state();
  /** The first word was shown: its first suggestion got the focus. */
  let focusedOnce = false;

  const view = $derived.by(() => {
    void version;
    const s = storage();
    return { errors: spellState(editor.state).errors, pending: s.pending, unavailable: s.unavailable };
  });

  const index = $derived(current ? view.errors.findIndex((e) => e.from === current!.from) : -1);

  /** Shows the error at or after `pos` (round to the first one). */
  async function show(pos: number): Promise<void> {
    const error = nextError(view.errors, pos);
    current = error;
    suggestions = null;
    if (storage().current !== (error?.from ?? null)) editor.commands.setSpellCurrent(error?.from ?? null);
    if (!error) return;
    editor.commands.setTextSelection({ from: error.from, to: error.to });
    await tick();
    const marked = document.querySelector(".spell-current");
    if (marked && typeof marked.scrollIntoView === "function") marked.scrollIntoView({ block: "center" });
    try {
      const list = await spellSuggest(error.word);
      if (current === error) suggestions = list;
    } catch {
      if (current === error) suggestions = [];
    }
    if (!focusedOnce && current === error) {
      focusedOnce = true;
      void focusFirst();
    }
  }

  onMount(() => {
    // F7 or «Ortografía»: the focus moves into the panel, which is read out.
    panel?.focus();
  });

  // The first error from the cursor once the dictionary has answered; again
  // when the shown word disappears (corrected by hand).
  $effect(() => {
    if (view.pending || view.unavailable) return;
    const shown = current;
    if (shown && view.errors.some((e) => e.from === shown.from && e.word === shown.word)) return;
    void show(shown?.from ?? editor.state.selection.from);
  });

  onDestroy(() => {
    if (!editor.isDestroyed) editor.commands.setSpellCurrent(null);
  });

  async function focusFirst(): Promise<void> {
    await tick();
    panel?.querySelector<HTMLElement>("[data-first]")?.focus();
  }

  function use(word: string): void {
    const error = current;
    if (!error) return;
    editor
      .chain()
      .command(({ tr }) => {
        tr.insertText(word, error.from, error.to);
        return true;
      })
      .run();
    said = t.changed.replace("{s}", word);
    current = null; // the effect shows the next one
    void focusFirst();
  }

  function ignore(): void {
    if (!current) return;
    editor.commands.ignoreWord(current.word);
    current = null;
    void focusFirst();
  }

  async function add(): Promise<void> {
    const error = current;
    if (!error) return;
    try {
      await addPersonalWord(error.word);
      editor.commands.markCorrect(error.word);
      said = t.added.replace("{w}", error.word);
      if (personal) personal = [...personal, error.word];
      current = null;
      void focusFirst();
    } catch (e) {
      announce(errorMessage(e), "error");
    }
  }

  function skip(): void {
    if (!current) return;
    void show(current.to);
  }

  async function loadPersonal(event: Event): Promise<void> {
    if (!(event.currentTarget as HTMLDetailsElement).open || personal) return;
    try {
      personal = await personalWords();
    } catch (e) {
      personal = [];
      announce(errorMessage(e), "error");
    }
  }

  async function forget(word: string): Promise<void> {
    try {
      await removePersonalWord(word);
      personal = (personal ?? []).filter((w) => w !== word);
      editor.commands.forgetWord(word);
    } catch (e) {
      announce(errorMessage(e), "error");
    }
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
<section class="panel" aria-labelledby="{uid}-title" tabindex="-1" onkeydown={onKeydown} bind:this={panel}>
  <h3 id="{uid}-title">{t.title}</h3>
  <p class="sr-only" role="status">{said}</p>

  {#if view.unavailable}
    <p>{t.unavailable}</p>
  {:else if view.pending && !current}
    <p>{t.checking}</p>
  {:else if !current}
    <p class="ok"><span aria-hidden="true">✓</span> {t.none}</p>
  {:else}
    <p class="word" role="status">
      <strong>{t.word.replace("{w}", current.word)}</strong>
      {#if index >= 0}
        <span class="muted">({t.position.replace("{i}", String(index + 1)).replace("{n}", String(view.errors.length))})</span>
      {/if}
    </p>
    <h4>{t.suggestions}</h4>
    {#if suggestions === null}
      <p class="muted">{t.checking}</p>
    {:else if suggestions.length === 0}
      <p class="muted">{t.noSuggestions}</p>
    {:else}
      <ul class="suggestions">
        {#each suggestions as suggestion, i (suggestion)}
          <li>
            <button
              type="button"
              class="btn"
              data-first={i === 0 ? "" : undefined}
              aria-label={t.useSuggestion.replace("{s}", suggestion)}
              onclick={() => use(suggestion)}
            >
              {suggestion}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    <div class="buttons">
      <Button onclick={ignore} data-first={suggestions?.length ? undefined : ""}>{t.ignore}</Button>
      <Button onclick={add}>{t.add}</Button>
      <Button onclick={skip}>{t.next}</Button>
    </div>
  {/if}

  <details ontoggle={loadPersonal}>
    <summary>{t.personal.replace("{n}", String(personal?.length ?? "…"))}</summary>
    {#if personal && personal.length === 0}
      <p class="muted">{t.personalEmpty}</p>
    {:else if personal}
      <ul class="personal">
        {#each personal as word (word)}
          <li>
            <span>{word}</span>
            <button
              type="button"
              class="btn"
              aria-label={t.removeLabel.replace("{w}", word)}
              onclick={() => forget(word)}>{t.remove}</button
            >
          </li>
        {/each}
      </ul>
    {/if}
  </details>

  <div class="buttons close">
    <Button onclick={onclose}>{t.close}</Button>
  </div>
</section>

<style>
  .panel:focus {
    outline: 3px solid var(--focus);
  }
  .panel {
    border: 2px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
    padding: var(--space-2) var(--space-3);
    margin-block: var(--space-2);
  }
  h3 {
    margin: 0 0 var(--space-2);
    font-size: 1.0625rem;
  }
  h4 {
    margin: var(--space-2) 0 var(--space-1);
    font-size: 1rem;
  }
  .word {
    margin-bottom: var(--space-1);
  }
  .ok {
    color: var(--ok);
    font-weight: 600;
  }
  .suggestions,
  .personal {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
    list-style: none;
    margin: 0 0 var(--space-2);
    padding: 0;
  }
  .personal li {
    display: inline-flex;
    align-items: center;
    gap: var(--space-2);
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
  .close {
    margin-top: var(--space-2);
  }
  summary {
    min-height: var(--target);
    display: flex;
    align-items: center;
    cursor: pointer;
    font-weight: 600;
  }
</style>
