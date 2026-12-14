<!--
  Automatic copies of the open document (task 4.5): list them and bring one
  back. Before a copy replaces the text, it asks, and the screen keeps what is
  there now as one more copy (REVIEW-phase4 M1).
-->
<script lang="ts">
  import { tick } from "svelte";
  import { errorMessage } from "../../lib/api/errors";
  import { docBackups, readDocBackup } from "../../lib/api/odoc";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  interface Props {
    open: boolean;
    docId: string;
    /**
     * Receives the JSON text of the copy and its date as text; true once it
     * replaced the document (what was there is kept as a copy first).
     */
    onrestore: (content: string, when: string) => Promise<boolean>;
  }

  let { open = $bindable(false), docId, onrestore }: Props = $props();

  const t = es.editor.backups;
  const uid = $props.id();
  const stamp = new Intl.DateTimeFormat("es-ES", { dateStyle: "short", timeStyle: "short" });
  let times = $state<number[] | null>(null);
  /** The copy the user asked to bring back, waiting for «Sí, recuperar». */
  let confirming = $state<number | null>(null);
  let busy = $state(false);
  let question: HTMLElement | undefined = $state();

  $effect(() => {
    if (!open) return;
    times = null;
    confirming = null;
    docBackups(docId)
      .then((list) => (times = list))
      .catch((e) => {
        times = [];
        announce(errorMessage(e), "error");
      });
  });

  async function ask(at: number): Promise<void> {
    confirming = at;
    await tick();
    question?.focus();
  }

  async function backToList(): Promise<void> {
    const at = confirming;
    confirming = null;
    await tick();
    document.getElementById(`${uid}-${at}`)?.focus();
  }

  async function restore(): Promise<void> {
    const at = confirming;
    if (at === null) return;
    busy = true;
    try {
      const content = await readDocBackup(docId, at);
      if (await onrestore(content, stamp.format(at))) open = false;
    } catch (e) {
      announce(errorMessage(e), "error");
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title={t.title}>
  {#if confirming !== null}
    <p class="question" tabindex="-1" bind:this={question}>
      <strong>{t.confirm.replace("{d}", stamp.format(confirming))}</strong>
    </p>
    <p>{t.confirmKeep}</p>
    <div class="buttons">
      <Button variant="primary" {busy} onclick={restore}>{t.confirmYes}</Button>
      <Button onclick={backToList}>{t.confirmNo}</Button>
    </div>
  {:else}
    <p>{t.intro}</p>
    {#if times && times.length === 0}
      <p class="muted">{t.none}</p>
    {:else if times}
      <ul>
        {#each times as at (at)}
          <li>
            <span>{stamp.format(at)}</span>
            <button
              id="{uid}-{at}"
              type="button"
              class="btn"
              aria-label={t.restoreLabel.replace("{d}", stamp.format(at))}
              onclick={() => ask(at)}>{t.restore}</button
            >
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</Dialog>

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--space-2);
    padding: var(--space-1) 0;
    border-bottom: 1px solid var(--border);
  }
  .question:focus {
    outline: none;
  }
  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-2);
  }
</style>
