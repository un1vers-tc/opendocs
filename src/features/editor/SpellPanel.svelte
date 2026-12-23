<!--
  Spelling panel (task 4.7): goes through the underlined words in order, with
  their suggestions as buttons, «Omitir» and «Añadir a mi diccionario». Every
  step is announced, so it works with the keyboard and a screen reader alone:
  one live region, always in the page, says each word and its position, and
  after a change the focus goes to the next word's first suggestion (or to
  «Cerrar ortografía» when none is left). Esc closes it and gives the focus
  back to the text.
-->
<script lang="ts">
  import type { Editor } from "@tiptap/core";
  import { onDestroy, onMount, tick } from "svelte";
  import { errorMessage } from "../../lib/api/errors";
  import { addPersonalWord, personalWords, removePersonalWord, spellSuggest } from "../../lib/api/spell";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Icon from "../../lib/ui/Icon.svelte";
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
  /** Text of the live region: the word shown, after what was just done. */
  let said = $state("");
  let personal = $state<string[] | null>(null);
  let panel: HTMLElement | undefined = $state();
  /** The first word was shown: its first suggestion got the focus. */
  let focusedOnce = false;
  /** «Cambiar», «Omitir» or «Añadir» was used: focus the next word once it shows. */
  let wantFocus = false;
  /** What was just done («Cambiado por…»), said together with the next word. */
  let done = "";
  /** «No hay faltas…» is on screen (and was said once). */
  let noneShown = false;

  const view = $derived.by(() => {
    void version;
    const s = storage();
    return { errors: spellState(editor.state).errors, pending: s.pending, unavailable: s.unavailable };
  });

  const index = $derived(current ? view.errors.findIndex((e) => e.from === current!.from) : -1);

  /** Sets the live region, so the same text is read again. */
  async function say(text: string): Promise<void> {
    said = "";
    await tick();
    said = text;
  }

  /** «kasa» no está en el diccionario. Palabra 1 de 3. */
  function wordText(error: SpellError): string {
    const i = view.errors.findIndex((e) => e.from === error.from);
    const where = i >= 0 ? ` ${t.position.replace("{i}", String(i + 1)).replace("{n}", String(view.errors.length))}.` : "";
    return `${t.word.replace("{w}", error.word)}${where}`;
  }

  /** Shows the error at or after `pos` (round to the first one). */
  async function show(pos: number): Promise<void> {
    const error = nextError(view.errors, pos);
    current = error;
    suggestions = null;
    if (storage().current !== (error?.from ?? null)) editor.commands.setSpellCurrent(error?.from ?? null);
    void say([done, error ? wordText(error) : t.none].filter(Boolean).join(" "));
    done = "";
    noneShown = !error;
    if (!error) {
      if (wantFocus) {
        wantFocus = false;
        await tick();
        panel?.querySelector<HTMLElement>("[data-close]")?.focus();
      }
      return;
    }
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
    if ((wantFocus || !focusedOnce) && current === error) {
      focusedOnce = true;
      wantFocus = false;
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
    if (!shown && noneShown && view.errors.length === 0) return;
    void show(shown?.from ?? editor.state.selection.from);
  });

  onDestroy(() => {
    if (!editor.isDestroyed) editor.commands.setSpellCurrent(null);
  });

  async function focusFirst(): Promise<void> {
    await tick();
    (panel?.querySelector<HTMLElement>("[data-first]") ?? panel)?.focus();
  }

  /**
   * The button just used is about to go away (the panel shows «Revisando…»
   * while the text is checked again): keep the focus in the panel until the
   * next word shows.
   */
  function next(message: string): void {
    done = message;
    wantFocus = true;
    panel?.focus();
    current = null; // the effect shows the next one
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
    next(t.changed.replace("{s}", word));
  }

  function ignore(): void {
    if (!current) return;
    editor.commands.ignoreWord(current.word);
    next("");
  }

  async function add(): Promise<void> {
    const error = current;
    if (!error) return;
    try {
      await addPersonalWord(error.word);
      editor.commands.markCorrect(error.word);
      if (personal) personal = [...personal, error.word];
      next(t.added.replace("{w}", error.word));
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
    <p class="ok"><Icon name="ok" /> {t.none}</p>
  {:else}
    <p class="word" id="{uid}-word">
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
              aria-describedby="{uid}-word"
              onclick={() => use(suggestion)}
            >
              {suggestion}
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    <div class="buttons">
      <Button onclick={ignore} data-first={suggestions?.length ? undefined : ""} aria-describedby="{uid}-word">
        {t.ignore}
      </Button>
      <Button onclick={add} aria-describedby="{uid}-word">{t.add}</Button>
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
    <Button onclick={onclose} data-close="">{t.close}</Button>
  </div>
</section>

<style>
  .panel:focus {
    outline: 3px solid var(--focus);
  }
  .panel {
    border: 1px solid var(--border);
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
