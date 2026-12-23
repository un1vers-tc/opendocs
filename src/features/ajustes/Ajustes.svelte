<!--
  Settings as a list, one subject at a time. Computers: the list stays at the left.
  Phones: the subject takes the place of the list, with a button to go back.
  A subject stays in the page once opened, so nothing half written is lost.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Icon, { type IconName } from "../../lib/ui/Icon.svelte";
  import { isNarrow } from "../../lib/ui/narrow.svelte";
  import ThemeToggle from "../../lib/ui/ThemeToggle.svelte";
  import SyncSettings from "../sync/SyncSettings.svelte";
  import AboutSettings from "./AboutSettings.svelte";
  import AiSettings from "./AiSettings.svelte";
  import BackupSettings from "./BackupSettings.svelte";
  import ColorPicker from "./ColorPicker.svelte";
  import IssuerSettings from "./IssuerSettings.svelte";
  import LockSettings from "./LockSettings.svelte";
  import NumberingSettings from "./NumberingSettings.svelte";
  import OutputFolderSettings from "./OutputFolderSettings.svelte";
  import PrivacySettings from "./PrivacySettings.svelte";
  import StyleSettings from "./StyleSettings.svelte";
  import TaxSettingsForm from "./TaxSettingsForm.svelte";
  import TextSizePicker from "./TextSizePicker.svelte";

  const t = es.ajustes;
  type Subject = { id: string; name: string; icon: IconName };
  const groups: Subject[][] = [
    [
      { id: "look", name: t.appearance, icon: "colors" },
      { id: "lock", name: t.lockTitle, icon: "lock" },
      { id: "sync", name: es.sync.title, icon: "devices" },
      { id: "backup", name: t.backup.title, icon: "backup" },
    ],
    [
      { id: "issuer", name: t.yourData, icon: "person" },
      { id: "taxes", name: t.taxes, icon: "taxes" },
      { id: "numbering", name: t.numberingTitle, icon: "numbers" },
      { id: "style", name: t.style, icon: "doc" },
      { id: "folder", name: t.folderTitle, icon: "open" },
    ],
    [
      { id: "ai", name: t.ai.title, icon: "ai" },
      { id: "privacy", name: t.privacy, icon: "privacy" },
      { id: "about", name: t.about, icon: "info" },
    ],
  ];

  let chosen = $state<string | null>(null);
  /** Something is always open next to the list. */
  const open = $derived(chosen ?? (isNarrow() ? null : "look"));
  let visited = $state<string[]>([]);
  const shown = $derived(open && !visited.includes(open) ? [...visited, open] : visited);

  async function choose(id: string): Promise<void> {
    if (open && !visited.includes(open)) visited.push(open);
    if (!visited.includes(id)) visited.push(id);
    chosen = id;
    if (!isNarrow()) return;
    await tick();
    window.scrollTo?.(0, 0);
    document.getElementById("settings-back")?.focus();
  }

  async function back(): Promise<void> {
    const from = chosen;
    chosen = null;
    await tick();
    document.getElementById(`settings-${from}`)?.focus();
  }
</script>

<section class:one={isNarrow()}>
  {#if isNarrow() && open}
    <div class="back"><Button id="settings-back" icon="back" onclick={back}>{t.backToList}</Button></div>
  {:else}
    <h2>{t.title}</h2>
  {/if}

  <div class="panes">
    <nav aria-label={t.title} hidden={isNarrow() && !!open}>
      {#each groups as group, i (i)}
        <ul>
          {#each group as subject (subject.id)}
            <li>
              <button
                type="button"
                id="settings-{subject.id}"
                aria-current={open === subject.id ? "true" : undefined}
                onclick={() => choose(subject.id)}
              >
                <Icon name={subject.icon} size={1.375} />
                <span>{subject.name}</span>
                <Icon name="go" />
              </button>
            </li>
          {/each}
        </ul>
      {/each}
      <div class="legal">
        <p><strong>{t.verifactuNotice}</strong></p>
        <p>{t.legalDetail}</p>
      </div>
    </nav>

    <div class="subject">
      {#each shown as id (id)}
        <div hidden={open !== id}>
          {#if id === "issuer"}
            <IssuerSettings />
          {:else if id === "taxes"}
            <TaxSettingsForm />
          {:else if id === "numbering"}
            <NumberingSettings />
          {:else if id === "style"}
            <StyleSettings />
          {:else if id === "folder"}
            <OutputFolderSettings />
          {:else if id === "lock"}
            <LockSettings />
          {:else if id === "sync"}
            <SyncSettings />
          {:else if id === "backup"}
            <BackupSettings />
          {:else if id === "ai"}
            <AiSettings />
          {:else if id === "privacy"}
            <div class="card">
              <h3>{t.privacy}</h3>
              <ul class="promises">
                {#each t.privacyItems as item (item)}
                  <li>{item}</li>
                {/each}
              </ul>
              <PrivacySettings />
            </div>
          {:else if id === "about"}
            <AboutSettings />
          {:else}
            <div class="card">
              <h3>{t.appearance}</h3>
              <p class="muted">{t.appearanceHelp}</p>
              <ColorPicker />
              <div class="theme"><ThemeToggle /></div>
              <TextSizePicker />
            </div>
          {/if}
        </div>
      {/each}
    </div>
  </div>
</section>

<style>
  .panes {
    display: grid;
    grid-template-columns: minmax(0, 21rem) minmax(0, 1fr);
    align-items: start;
    gap: var(--space-3);
  }
  .one .panes {
    grid-template-columns: minmax(0, 1fr);
  }
  .back {
    margin-bottom: var(--space-3);
  }
  nav ul {
    margin: 0 0 var(--space-3);
    padding: 0.375rem;
    border: 1px solid transparent;
    border-radius: var(--radius-sheet);
    background: var(--bg);
    list-style: none;
  }
  nav button {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem 0.875rem;
    width: 100%;
    min-height: 3.25rem;
    padding: var(--space-2) 0.75rem;
    border: 0;
    border-radius: var(--radius);
    background: none;
    font-weight: 600;
    line-height: 1.3;
    text-align: start;
    cursor: pointer;
  }
  nav button:hover {
    background: var(--surface-2);
  }
  nav button:focus-visible {
    outline-offset: -3px;
  }
  /* The open one: bolder words on the main colour, not only a colour. */
  nav button[aria-current] {
    background: var(--primary);
    color: var(--on-primary);
    font-weight: 700;
  }
  nav button > :global(svg) {
    flex: none;
    color: var(--primary-text);
  }
  nav button > span {
    flex: 1 1 5rem;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  nav button > span ~ :global(svg) {
    color: var(--text-muted);
  }
  nav button[aria-current] > :global(svg) {
    color: inherit;
  }
  .legal {
    padding: 0 0.75rem;
    color: var(--text-muted);
    font-size: 0.9375rem;
  }
  .legal p {
    margin-bottom: var(--space-2);
  }
  .theme {
    margin-block: var(--space-3) var(--space-4);
  }
  .promises {
    padding-inline-start: 1.25rem;
  }
</style>
