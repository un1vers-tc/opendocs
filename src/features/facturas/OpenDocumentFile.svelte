<!--
  «Abrir un documento de opendocx» (task 5.12): imports an `.opendocx.json`
  file. The core never overwrites or renumbers anything: an issued document
  comes in as a new draft, and the message says so in plain words.
-->
<script lang="ts">
  import { tick } from "svelte";
  import { errorMessage } from "../../lib/api/errors";
  import { importDocumentFile, type DocumentImport } from "../../lib/api/portable";
  import { es } from "../../lib/i18n/es";
  import Icon from "../../lib/ui/Icon.svelte";
  import Button from "../../lib/ui/Button.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { announce } from "../../lib/ui/toast.svelte";

  interface Props {
    /** A document was added (the list reloads) or found. */
    onimported: () => void;
    onopen: (id: string) => void;
  }
  let { onimported, onopen }: Props = $props();

  const t = es.facturas.openFile;
  const kinds = es.facturas.kinds;
  const uid = $props.id();
  let fileInput: HTMLInputElement | undefined = $state();
  let error = $state<string | null>(null);
  let busy = $state(false);
  let done = $state<{ result: DocumentImport; text: string } | null>(null);
  let resultText: HTMLElement | undefined = $state();

  function describe(result: DocumentImport): string {
    const doc = `${kinds[result.kind]} ${result.number ?? ""}`.trim();
    const main =
      result.outcome === "already_present" ? t.already : result.outcome === "copied_as_draft" ? t.copied.replace("{doc}", doc) : t.added;
    const client =
      result.outcome === "already_present"
        ? ""
        : { none: "", linked: "", added: t.clientAdded, not_added: t.clientNotAdded, erased: t.clientErased }[result.client];
    const irpf = result.outcome !== "already_present" && result.irpf_changed ? t.irpfChanged : "";
    return [main, client, irpf].filter(Boolean).join(" ");
  }

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (busy) return;
    const file = fileInput?.files?.[0];
    error = file ? null : t.required;
    if (!file) {
      fileInput?.focus();
      return;
    }
    busy = true;
    try {
      const { OpendocxFileError, fileKind } = await import("../../lib/export/opendocxFile");
      const bytes = new Uint8Array(await file.arrayBuffer());
      try {
        if (fileKind(bytes) === "template") error = t.isTemplate;
      } catch (problem) {
        if (!(problem instanceof OpendocxFileError)) throw problem;
        error = t.problems[problem.code];
      }
      if (error) {
        fileInput?.focus();
        return;
      }
      const result = await importDocumentFile(bytes);
      done = { result, text: describe(result) };
      if (fileInput) fileInput.value = "";
      if (result.outcome !== "already_present") onimported();
      announce(done.text, "ok");
      await tick();
      resultText?.focus();
    } catch (failure) {
      error = errorMessage(failure);
      fileInput?.focus();
    } finally {
      busy = false;
    }
  }
</script>

<section aria-labelledby="{uid}-title" class="sheet open-file">
  <h3 id="{uid}-title">{t.title}</h3>
  <form onsubmit={submit} novalidate>
    <Field label={t.file} hint={t.hint} required {error}>
      {#snippet children(control)}
        <input
          bind:this={fileInput}
          id={control.id}
          type="file"
          class="control"
          accept=".json,application/json"
          aria-describedby={control.describedby}
          aria-invalid={control.invalid || undefined}
          required
        />
      {/snippet}
    </Field>
    <Button type="submit" variant="primary" big {busy}>{t.button}</Button>
  </form>
  {#if done}
    {@const result = done.result}
    <p bind:this={resultText} tabindex="-1" class:warn={result.outcome === "copied_as_draft"}>
      {#if result.outcome === "copied_as_draft"}<Icon name="warn" />{/if}
      {done.text}
    </p>
    <Button big onclick={() => onopen(result.id)}>
      {result.outcome === "already_present" ? t.openExisting : t.open}
    </Button>
  {/if}
</section>

<style>
  .open-file {
    margin-top: var(--space-4);
  }
  .control {
    min-height: var(--target);
  }
  .warn {
    font-weight: 600;
    color: var(--warn);
  }
</style>
