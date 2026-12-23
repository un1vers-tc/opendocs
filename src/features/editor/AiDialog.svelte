<!--
  «Corregir» and «Resumir» with the optional AI help (task 5.6). Only the text
  of this document is sent: the selection or, without one, the paragraph where
  the cursor is («Corregir») or the whole text («Resumir»); never the header,
  the footer, invoices or clients. While waiting it says «Enviando a <host>…»;
  the answer is a preview that changes nothing until it is accepted.
-->
<script lang="ts" module>
  import type { Editor } from "@tiptap/core";
  import type { AiTask } from "../../lib/api/ai";

  /** The part of the document a request is about. */
  export interface AiPick {
    from: number;
    to: number;
    text: string;
  }

  const BLOCK = "\n\n";
  const LEAF = "\n";

  export function pickText(editor: Editor, task: AiTask): AiPick {
    const { doc, selection } = editor.state;
    const range = (from: number, to: number): AiPick => ({ from, to, text: doc.textBetween(from, to, BLOCK, LEAF) });
    if (!selection.empty) return range(selection.from, selection.to);
    if (task === "summarize") return range(0, doc.content.size);
    return range(selection.$from.start(), selection.$from.end());
  }

  function paragraphs(text: string) {
    return text
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean)
      .map((line) => ({ type: "paragraph", content: [{ type: "text", text: line }] }));
  }

  /** Puts the answer in the document; false if that part changed meanwhile. */
  export function applyResult(editor: Editor, task: AiTask, pick: AiPick, result: string): boolean {
    const { doc } = editor.state;
    if (pick.to > doc.content.size || doc.textBetween(pick.from, pick.to, BLOCK, LEAF) !== pick.text) {
      return false;
    }
    const parts = paragraphs(result);
    if (parts.length === 0) return false;
    if (task === "correct") {
      // One paragraph replaces the text in place; several become paragraphs.
      const content = parts.length === 1 ? parts[0]!.content : parts;
      return editor.chain().focus().insertContentAt({ from: pick.from, to: pick.to }, content).run();
    }
    // The summary goes after the block where the summarised text ends.
    const end = doc.resolve(pick.to);
    const at = end.depth > 0 ? end.after(1) : doc.content.size;
    return editor.chain().focus().insertContentAt(at, parts).run();
  }
</script>

<script lang="ts">
  import { tick, untrack } from "svelte";
  import { aiRun } from "../../lib/api/ai";
  import { errorMessage } from "../../lib/api/errors";
  import { es } from "../../lib/i18n/es";
  import Icon from "../../lib/ui/Icon.svelte";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  interface Props {
    open: boolean;
    editor: Editor;
    task: AiTask;
    /** Where the text goes (shown while sending). */
    host: string;
  }

  let { open = $bindable(false), editor, task, host }: Props = $props();

  const t = es.editor.ai;
  const uid = $props.id();
  let phase = $state<"sending" | "preview" | "error">("sending");
  let pick = $state.raw<AiPick | null>(null);
  let result = $state("");
  let failure = $state("");
  let said = $state("");
  let applied = false;
  /** Bumped by every request and when the dialog closes: a late answer is ignored. */
  let request = 0;

  $effect(() => {
    if (open) untrack(() => void send());
  });

  async function send(): Promise<void> {
    const id = ++request;
    applied = false;
    result = "";
    failure = "";
    const chosen = pickText(editor, task);
    pick = chosen;
    if (!chosen.text.trim()) {
      phase = "error";
      said = "";
      failure = es.errors.codes.ai_text_empty;
      return;
    }
    phase = "sending";
    said = t.sending.replace("{host}", host);
    try {
      const answer = await aiRun(task, chosen.text);
      if (id !== request) return;
      result = answer;
      phase = "preview";
      said = t.ready;
      await tick();
      document.getElementById(`${uid}-result-text`)?.focus();
    } catch (error) {
      if (id !== request) return;
      phase = "error";
      said = "";
      failure = errorMessage(error);
    }
  }

  function accept(): void {
    if (!pick) return;
    applied = applyResult(editor, task, pick, result);
    announce(applied ? (task === "correct" ? t.applied : t.added) : t.changed, applied ? "ok" : "error");
    open = false;
  }

  function closed(): void {
    request++;
    if (applied) editor.commands.focus();
    else if (phase === "preview") announce(t.discarded);
    phase = "sending";
    said = "";
  }
</script>

<Dialog
  bind:open
  title={task === "correct" ? t.correctTitle : t.summaryTitle}
  closeLabel={phase === "preview" ? t.discard : t.cancel}
  onclose={closed}
>
  <p role="status" class:waiting={phase === "sending"}>{said}</p>
  <div role="alert">
    {#if phase === "error"}<p class="error"><Icon name="warn" /> {failure}</p>{/if}
  </div>
  {#if phase === "preview" && pick}
    {#if task === "correct"}
      <h3 id="{uid}-original">{t.original}</h3>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div class="text" role="region" aria-labelledby="{uid}-original" tabindex="0">{pick.text}</div>
    {/if}
    <h3 id="{uid}-result">{task === "correct" ? t.corrected : t.summary}</h3>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div id="{uid}-result-text" class="text result" role="region" aria-labelledby="{uid}-result" tabindex="0">{result}</div>
    <p class="muted">{task === "correct" ? t.formatNote : t.summaryNote}</p>
  {/if}
  {#snippet actions()}
    {#if phase === "preview"}
      <Button variant="primary" onclick={accept}>{task === "correct" ? t.acceptCorrect : t.acceptSummary}</Button>
    {:else if phase === "error"}
      <Button onclick={() => void send()}>{t.retry}</Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  h3 {
    font-size: 1rem;
    margin: var(--space-3) 0 var(--space-1);
  }
  .waiting {
    font-weight: 600;
  }
  .error {
    color: var(--danger);
    font-weight: 600;
  }
  .text {
    white-space: pre-wrap;
    max-height: 14rem;
    overflow: auto;
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--surface);
  }
  .result {
    border-width: 2px;
  }
</style>
