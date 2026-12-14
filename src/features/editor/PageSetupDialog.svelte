<!-- Page settings (task 4.4): orientation, margins in cm and the look of the text. -->
<script lang="ts" module>
  /** "2,5" or "2.5" → millimetres; null unless 0–5 cm. */
  export function parseCm(value: string): number | null {
    const text = value.trim().replace(",", ".");
    if (!/^\d+(\.\d+)?$/.test(text)) return null;
    const cm = Number(text);
    return cm >= 0 && cm <= 5 ? Math.round(cm * 1000) / 100 : null;
  }

  /** Millimetres → "2,5" for the fields. */
  export function formatCm(mm: number): string {
    return String(Math.round(mm * 100) / 1000).replace(".", ",");
  }
</script>

<script lang="ts">
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { LINE_SPACINGS } from "./layout";
  import type { DocAlign, DocStyle, FontId, Margins, Orientation, PageSettings } from "./odoc";
  import { FONTS, FONT_SIZES_PT } from "./setup";

  interface Props {
    open: boolean;
    page: PageSettings;
    style: DocStyle;
    onapply: (page: PageSettings, style: DocStyle) => void;
  }

  let { open = $bindable(false), page, style, onapply }: Props = $props();

  const t = es.editor.pageSetup;
  const sides = ["top", "bottom", "left", "right"] as const;

  let orientation = $state<Orientation>("portrait");
  let margins = $state<Record<keyof Margins, string>>({ top: "", bottom: "", left: "", right: "" });
  let errors = $state<Record<keyof Margins, string | null>>({ top: null, bottom: null, left: null, right: null });
  let font = $state<FontId>("sans");
  let size = $state("12");
  let lineHeight = $state("1.15");
  let align = $state<DocAlign>("left");

  $effect(() => {
    if (!open) return;
    orientation = page.orientation;
    for (const side of sides) {
      margins[side] = formatCm(page.margins[side]);
      errors[side] = null;
    }
    font = style.font;
    size = String(style.size_pt);
    lineHeight = style.line_height;
    align = style.align;
  });

  function submit(): void {
    const mm: Partial<Margins> = {};
    for (const side of sides) {
      const value = parseCm(margins[side]);
      errors[side] = value === null ? t.marginError : null;
      if (value !== null) mm[side] = value;
    }
    if (sides.some((side) => errors[side])) return;
    onapply(
      { orientation, margins: mm as Margins },
      { font, size_pt: Number(size), line_height: lineHeight, align },
    );
    open = false;
  }
</script>

<Dialog bind:open title={t.title}>
  <fieldset class="choices">
    <legend>{t.orientation}</legend>
    <label class="choice"><input type="radio" value="portrait" bind:group={orientation} /> {es.editor.tools.portrait}</label>
    <label class="choice"><input type="radio" value="landscape" bind:group={orientation} /> {es.editor.tools.landscape}</label>
  </fieldset>
  <fieldset>
    <legend>{t.margins}</legend>
    <div class="grid">
      {#each sides as side (side)}
        <Field label={t[side]} bind:value={margins[side]} error={errors[side]} inputmode="decimal" autocomplete="off" />
      {/each}
    </div>
  </fieldset>
  <fieldset>
    <legend>{t.style}</legend>
    <div class="grid">
      <Field label={t.font}>
        {#snippet children(c)}
          <select id={c.id} class="control" bind:value={font}>
            {#each FONTS as f (f.id)}<option value={f.id}>{f.label}</option>{/each}
          </select>
        {/snippet}
      </Field>
      <Field label={t.size}>
        {#snippet children(c)}
          <select id={c.id} class="control" bind:value={size}>
            {#each FONT_SIZES_PT as s (s)}<option value={String(s)}>{s}</option>{/each}
          </select>
        {/snippet}
      </Field>
      <Field label={t.lineHeight}>
        {#snippet children(c)}
          <select id={c.id} class="control" bind:value={lineHeight}>
            {#each LINE_SPACINGS as l (l)}<option value={l}>{l.replace(".", ",")}</option>{/each}
          </select>
        {/snippet}
      </Field>
      <Field label={t.align}>
        {#snippet children(c)}
          <select id={c.id} class="control" bind:value={align}>
            <option value="left">{t.alignLeft}</option>
            <option value="justify">{t.alignJustify}</option>
          </select>
        {/snippet}
      </Field>
    </div>
  </fieldset>
  {#snippet actions()}
    <Button variant="primary" onclick={submit}>{t.apply}</Button>
  {/snippet}
</Dialog>

<style>
  fieldset {
    border: 1px solid var(--border);
    border-radius: var(--radius);
    margin: 0 0 var(--space-3);
    padding: var(--space-2) var(--space-3);
  }
  legend {
    font-weight: 700;
    padding: 0 var(--space-1);
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(9rem, 1fr));
    gap: 0 var(--space-3);
  }
</style>
