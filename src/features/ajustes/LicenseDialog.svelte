<!--
  Licence texts of «Acerca de» (task 5.8b): the GPL text of opendocx, or the
  third-party notices as a list of blocks that open one by one (the whole file
  is over a megabyte, so a block's text is only drawn when it is opened). The
  texts are in English and marked lang="en" (WCAG 3.1.2). They are part of the
  app, so they open without a network.
-->
<script lang="ts">
  import { es } from "../../lib/i18n/es";
  import Dialog from "../../lib/ui/Dialog.svelte";
  import { licenseSections, loadOwnLicense, loadThirdPartyNotices, shortTitle } from "./licenseTexts";

  interface Props {
    open: boolean;
    kind: "own" | "thirdParty";
  }

  let { open = $bindable(false), kind }: Props = $props();

  const t = es.ajustes;
  const uid = $props.id();
  /** Blocks the user has opened (only those draw their text). */
  let shown = $state<Record<number, boolean>>({});
  /** Loaded the first time the dialog opens. */
  let text = $state<Promise<string> | null>(null);

  $effect(() => {
    if (open && !text) text = kind === "own" ? loadOwnLicense() : loadThirdPartyNotices();
  });
</script>

<Dialog bind:open title={kind === "own" ? t.licenseTitle : t.thirdPartyTitle} describedby="{uid}-intro">
  <p id="{uid}-intro">{kind === "own" ? t.licenseIntro : t.thirdPartyIntro}</p>
  {#if text}
    {#await text}
      <p role="status">{t.licenseLoading}</p>
    {:then value}
      {#if kind === "own"}
        <!-- Focusable so the text scrolls with the keyboard (WCAG 2.1.1). -->
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div class="scroll" role="region" aria-label={t.licenseTextLabel} tabindex="0">
          <pre lang="en">{value}</pre>
        </div>
      {:else}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div class="scroll" role="region" aria-label={t.thirdPartyListLabel} tabindex="0">
          {#each licenseSections(value) as section, i (i)}
            {@const short = shortTitle(section.title)}
            <details ontoggle={(event) => (shown[i] = event.currentTarget.open)}>
              <summary
                ><span lang="en">{short.shown}</span
                >{#if short.more > 0}{" "}{t.thirdPartyMore.replace("{n}", String(short.more))}{/if}</summary
              >
              {#if shown[i]}
                {#if short.more > 0}<p class="names" lang="en">{section.title}</p>{/if}
                <pre lang="en">{section.text}</pre>
              {/if}
            </details>
          {/each}
        </div>
      {/if}
    {:catch}
      <p role="alert">{t.licenseLoadError}</p>
    {/await}
  {/if}
</Dialog>

<style>
  .scroll {
    max-height: 60vh;
    overflow: auto;
    border: 1px solid var(--border);
    border-radius: var(--radius);
    padding: var(--space-2);
  }

  pre {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    font-size: 0.875rem;
  }

  /* Blocks off screen are not laid out until scrolled to (long list on phones). */
  details {
    border-bottom: 1px solid var(--border);
    content-visibility: auto;
    contain-intrinsic-size: auto 44px;
  }

  details[open] {
    padding-bottom: var(--space-2);
  }

  /* The browser's own open/closed marker stays (state not shown by colour). */
  summary {
    box-sizing: border-box;
    min-height: 44px;
    padding: 0.625rem 0;
    cursor: pointer;
    overflow-wrap: anywhere;
  }

  .names {
    margin: 0 0 var(--space-2);
    font-size: 0.875rem;
  }
</style>
