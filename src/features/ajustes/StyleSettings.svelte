<!--
  Ajustes → "Estilo de los documentos": accent colour, font family and logo
  position used by the PDF and the built-in .docx. The colour is validated by
  the core (hex format, 4.5:1 contrast on white paper); its message is shown
  inline. The preview is decoration and hidden from assistive technology: the
  controls carry the same information.
-->
<script lang="ts">
  import { errorMessage, fieldMessage, toApiError } from "../../lib/api/errors";
  import { getStyle, saveStyle } from "../../lib/api/facturas";
  import { DEFAULT_STYLE, type DocFont, type LogoPosition } from "../../lib/api/types";
  import { es } from "../../lib/i18n/es";
  import Button from "../../lib/ui/Button.svelte";
  import Field from "../../lib/ui/Field.svelte";
  import { focusLater } from "../../lib/ui/focusLater";
  import { announce } from "../../lib/ui/toast.svelte";

  const t = es.ajustes;
  const HEX = /^#[0-9a-fA-F]{6}$/;

  let loaded = $state(false);
  let accent = $state(DEFAULT_STYLE.accent);
  let font = $state<DocFont>(DEFAULT_STYLE.font);
  let logoPosition = $state<LogoPosition>(DEFAULT_STYLE.logo_position);
  let error = $state<string | null>(null);
  let busy = $state(false);

  const valid = $derived(HEX.test(accent.trim()));
  const shown = $derived(valid ? accent.trim() : DEFAULT_STYLE.accent);

  $effect(() => {
    getStyle()
      .then((style) => {
        accent = style.accent;
        font = style.font;
        logoPosition = style.logo_position;
        loaded = true;
      })
      .catch((e: unknown) => announce(errorMessage(e), "error"));
  });

  async function submit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (busy) return;
    if (!valid) {
      error = fieldMessage("accent", "format");
      announce(error, "error");
      void focusLater('input[name="accent"]');
      return;
    }
    busy = true;
    try {
      const saved = await saveStyle({ accent: accent.trim(), font, logo_position: logoPosition });
      accent = saved.accent;
      error = null;
      announce(t.styleSaved, "ok");
    } catch (e) {
      const failure = toApiError(e);
      if (failure.code === "invalid" && failure.field && failure.reason) {
        error = fieldMessage(failure.field, failure.reason);
        announce(error, "error");
        void focusLater('input[name="accent"]');
      } else {
        announce(errorMessage(failure), "error");
      }
    } finally {
      busy = false;
    }
  }
</script>

<div class="card">
  <h3>{t.style}</h3>
  {#if loaded}
    <p class="muted">{t.styleHelp}</p>
    <form onsubmit={submit} novalidate>
      <div class="color-row">
        <Field label={t.styleColor} name="accent" hint={t.styleColorHint} bind:value={accent} {error} />
        <label class="picker">
          <input
            type="color"
            aria-label={t.stylePicker}
            value={shown}
            oninput={(event) => (accent = event.currentTarget.value)}
          />
        </label>
      </div>

      <fieldset class="choices">
        <legend>{t.styleFont}</legend>
        {#each ["sans", "serif"] as const as value (value)}
          <label class="choice">
            <input type="radio" name="font" {value} bind:group={font} />
            {t.styleFonts[value]}
          </label>
        {/each}
      </fieldset>

      <fieldset class="choices">
        <legend>{t.styleLogo}</legend>
        {#each ["left", "center", "right"] as const as value (value)}
          <label class="choice">
            <input type="radio" name="logo_position" {value} bind:group={logoPosition} />
            {t.styleLogos[value]}
          </label>
        {/each}
      </fieldset>

      <p class="preview-label">{t.stylePreview}</p>
      <div
        class="preview"
        class:serif={font === "serif"}
        style:--accent={shown}
        aria-hidden="true"
        data-testid="style-preview"
      >
        <div class="logo-line" style:justify-content={logoPosition === "left" ? "flex-start" : logoPosition === "right" ? "flex-end" : "center"}>
          <span class="logo">{t.stylePreviewLogo}</span>
        </div>
        <p class="title">{t.stylePreviewTitle}</p>
        <p class="line">{t.stylePreviewText}</p>
        <hr />
      </div>

      <Button type="submit" variant="primary" {busy}>{t.saveStyle}</Button>
    </form>
  {:else}
    <p>{es.facturas.loading}</p>
  {/if}
</div>

<style>
  h3 {
    font-size: 1.125rem;
    margin-bottom: var(--space-2);
  }
  fieldset {
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--space-3) var(--space-4);
    margin: 0 0 var(--space-3);
  }
  legend {
    font-weight: 700;
    padding: 0 var(--space-2);
  }
  .color-row {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 0 var(--space-3);
  }
  .color-row > :global(.field) {
    flex: 1 1 12rem;
    min-width: 0;
  }
  .picker {
    flex: none;
    margin-top: 2.25rem;
  }
  .picker input {
    width: var(--target);
    height: var(--target);
    padding: 0;
    cursor: pointer;
  }
  .preview-label {
    margin: 0 0 var(--space-1);
    font-weight: 700;
  }
  /* Paper-like sample: always dark text on white, whatever the app theme. */
  .preview {
    background: #ffffff;
    color: #1a1a1a;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--space-3) var(--space-4);
    margin-bottom: var(--space-3);
    font-family: "Liberation Sans", Arial, Helvetica, sans-serif;
  }
  .preview.serif {
    font-family: "Liberation Serif", "Times New Roman", Times, serif;
  }
  .logo-line {
    display: flex;
    margin-bottom: var(--space-2);
  }
  .logo {
    border: 1px dashed #595959;
    padding: 0 var(--space-3);
    color: #595959;
  }
  .title {
    margin: 0;
    font-size: 1.25rem;
    font-weight: 700;
    color: var(--accent);
  }
  .line {
    margin: var(--space-1) 0;
  }
  hr {
    border: none;
    border-top: 2px solid var(--accent);
    margin: var(--space-2) 0 0;
  }
</style>
