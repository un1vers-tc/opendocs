<!--
  Insert a picture, always asking for its text alternative (WCAG 1.1.1), or
  change the text alternative of the selected picture. A decorative picture
  gets an empty alternative, so screen readers skip it.
-->
<script lang="ts">
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { IMAGE_TYPES, imageDataUrl, imageProblem } from "./images";

  interface Props {
    open: boolean;
    /** "insert" asks for a file too; "alt" only changes the text alternative. */
    mode: "insert" | "alt";
    /** Current text alternative (mode "alt"). */
    alt?: string;
    oninsert?: (src: string, alt: string) => void;
    onsavealt?: (alt: string) => void;
  }

  let { open = $bindable(false), mode, alt = "", oninsert, onsavealt }: Props = $props();

  const t = es.editor.image;
  let file = $state<File | null>(null);
  let text = $state("");
  let decorative = $state(false);
  let fileError = $state<string | null>(null);
  let altError = $state<string | null>(null);
  let busy = $state(false);

  $effect(() => {
    if (!open) return;
    file = null;
    text = mode === "alt" ? alt : "";
    decorative = mode === "alt" && alt === "";
    fileError = null;
    altError = null;
  });

  function pick(event: Event): void {
    const input = event.currentTarget as HTMLInputElement;
    file = input.files?.[0] ?? null;
    const problem = file ? imageProblem(file) : null;
    fileError = problem ? t[problem] : null;
  }

  async function submit(): Promise<void> {
    const description = decorative ? "" : text.trim();
    altError = !decorative && description === "" ? t.altRequired : null;
    if (mode === "insert") {
      if (!file) fileError = t.fileRequired;
      else if (imageProblem(file)) fileError = t[imageProblem(file)!];
    }
    if (altError || fileError) return;
    if (mode === "alt") {
      onsavealt?.(description);
      open = false;
      return;
    }
    busy = true;
    try {
      const src = await imageDataUrl(file!);
      oninsert?.(src, description);
      open = false;
    } catch {
      fileError = t.badType;
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title={mode === "insert" ? t.title : t.editTitle}>
  {#if mode === "insert"}
    <Field label={t.file} hint={t.fileHint} error={fileError} required>
      {#snippet children(c)}
        <input
          id={c.id}
          type="file"
          class="control"
          accept={IMAGE_TYPES.join(",")}
          aria-describedby={c.describedby}
          aria-invalid={c.invalid ? true : undefined}
          aria-required="true"
          onchange={pick}
        />
      {/snippet}
    </Field>
  {/if}
  <Field
    label={t.alt}
    hint={t.altHint}
    bind:value={text}
    error={altError}
    disabled={decorative}
    autocomplete="off"
  />
  <label class="check">
    <input type="checkbox" bind:checked={decorative} />
    {t.decorative}
  </label>
  {#snippet actions()}
    <Button variant="primary" {busy} onclick={submit}>{mode === "insert" ? t.insert : t.save}</Button>
  {/snippet}
</Dialog>

<style>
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
</style>
