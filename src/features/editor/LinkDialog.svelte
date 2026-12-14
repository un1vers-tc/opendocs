<!-- Insert or change a link: web pages (https://) and e-mail (mailto:) only. -->
<script lang="ts" module>
  import { isSafeHref } from "./setup";

  /** What the user typed as a link address: "www.x.es" → https, "a@b.es" → mailto; null if not valid. */
  export function normalizeHref(input: string): string | null {
    let url = input.trim();
    if (/^www\./i.test(url)) url = `https://${url}`;
    else if (/^[^\s@:/]+@[^\s@:/]+\.[^\s@:/]+$/.test(url)) url = `mailto:${url}`;
    return isSafeHref(url) ? url : null;
  }
</script>

<script lang="ts">
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";

  interface Props {
    open: boolean;
    /** Address of the link under the cursor, if any. */
    href?: string;
    /** No text is selected: ask for the text of the link too. */
    askText: boolean;
    oninsert: (href: string, text: string) => void;
  }

  let { open = $bindable(false), href = "", askText, oninsert }: Props = $props();

  const t = es.editor.link;
  let url = $state("");
  let text = $state("");
  let error = $state<string | null>(null);

  $effect(() => {
    if (!open) return;
    url = href;
    text = "";
    error = null;
  });

  function submit(): void {
    const clean = normalizeHref(url);
    if (!clean) {
      error = t.invalid;
      return;
    }
    oninsert(clean, text.trim());
    open = false;
  }
</script>

<Dialog bind:open title={t.title}>
  <Field label={t.url} hint={t.urlHint} bind:value={url} {error} required type="url" autocomplete="off" />
  {#if askText}
    <Field label={t.text} hint={t.textHint} bind:value={text} autocomplete="off" />
  {/if}
  {#snippet actions()}
    <Button variant="primary" onclick={submit}>{t.insert}</Button>
  {/snippet}
</Dialog>
