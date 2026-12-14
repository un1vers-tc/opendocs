<!--
  «Trabajo de clase» (task 4.11): asks the name for the header (remembered on
  this device), the subject and the title. Creates a new paper or applies the
  format to the open document.
-->
<script lang="ts" module>
  export interface ClassPaperInput {
    author: string;
    subject: string;
    title: string;
  }
</script>

<script lang="ts">
  import { authorName, setAuthorName } from "../../lib/api/odoc";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";

  interface Props {
    open: boolean;
    mode: "create" | "apply";
    /** Title of the open document (mode "apply"). */
    title?: string;
    ondone: (input: ClassPaperInput) => void;
  }

  let { open = $bindable(false), mode, title = "", ondone }: Props = $props();

  const t = es.editor.classDialog;
  let author = $state("");
  let subject = $state("");
  let paperTitle = $state("");

  $effect(() => {
    if (!open) return;
    subject = "";
    paperTitle = title;
    authorName()
      .then((name) => {
        if (author === "") author = name;
      })
      .catch(() => {});
  });

  function submit(): void {
    const input = { author: author.trim(), subject: subject.trim(), title: paperTitle.trim() };
    setAuthorName(input.author).catch(() => {});
    ondone(input);
    open = false;
  }
</script>

<Dialog bind:open title={t.title}>
  <p class="muted">{es.editor.classPaperHint}</p>
  <Field label={t.author} hint={t.authorHint} bind:value={author} autocomplete="name" />
  <Field label={t.subject} hint={t.subjectHint} bind:value={subject} autocomplete="off" />
  {#if mode === "create"}
    <Field label={t.paperTitle} bind:value={paperTitle} autocomplete="off" />
  {/if}
  {#snippet actions()}
    <Button variant="primary" onclick={submit}>{mode === "create" ? t.create : t.apply}</Button>
  {/snippet}
</Dialog>
