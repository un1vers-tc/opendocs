<!-- Automatic copies of the open document (task 4.5): list them and bring one back. -->
<script lang="ts">
  import { errorMessage } from "../../lib/api/errors";
  import { docBackups, readDocBackup } from "../../lib/api/odoc";
  import { es } from "../../lib/i18n/es";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  interface Props {
    open: boolean;
    docId: string;
    /** Receives the JSON text of the copy and its date as text. */
    onrestore: (content: string, when: string) => void;
  }

  let { open = $bindable(false), docId, onrestore }: Props = $props();

  const t = es.editor.backups;
  const stamp = new Intl.DateTimeFormat("es-ES", { dateStyle: "short", timeStyle: "short" });
  let times = $state<number[] | null>(null);

  $effect(() => {
    if (!open) return;
    times = null;
    docBackups(docId)
      .then((list) => (times = list))
      .catch((e) => {
        times = [];
        announce(errorMessage(e), "error");
      });
  });

  async function restore(at: number): Promise<void> {
    try {
      const content = await readDocBackup(docId, at);
      open = false;
      onrestore(content, stamp.format(at));
    } catch (e) {
      announce(errorMessage(e), "error");
    }
  }
</script>

<Dialog bind:open title={t.title}>
  <p>{t.intro}</p>
  {#if times && times.length === 0}
    <p class="muted">{t.none}</p>
  {:else if times}
    <ul>
      {#each times as at (at)}
        <li>
          <span>{stamp.format(at)}</span>
          <button
            type="button"
            class="btn"
            aria-label={t.restoreLabel.replace("{d}", stamp.format(at))}
            onclick={() => restore(at)}>{t.restore}</button
          >
        </li>
      {/each}
    </ul>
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
</style>
