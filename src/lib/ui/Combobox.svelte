<!--
  Text box with a list of suggestions (WAI-ARIA combobox + listbox pattern).
  Arrow keys move through the list, Enter picks, Escape closes. Matching
  ignores case and accents ("garcia" finds "García").
-->
<script lang="ts" module>
  export interface ComboOption {
    value: string;
    label: string;
    /** Second line, e.g. the NIF of a client. */
    detail?: string;
  }
</script>

<script lang="ts">
  import { es } from "../i18n/es";
  import Icon from "./Icon.svelte";
  import { matchesQuery } from "../text";

  interface Props {
    label: string;
    options: ComboOption[];
    /** Text in the box. */
    query?: string;
    hint?: string;
    error?: string | null;
    required?: boolean;
    onselect?: (option: ComboOption) => void;
  }

  let {
    label,
    options,
    query = $bindable(""),
    hint,
    error = null,
    required = false,
    onselect,
  }: Props = $props();

  const uid = $props.id();
  const inputId = `${uid}-input`;
  const listId = `${uid}-list`;
  let expanded = $state(false);
  let active = $state(-1);

  const matches = $derived.by(() => {
    if (!query.trim()) return options;
    return options.filter((o) => matchesQuery(`${o.label} ${o.detail ?? ""}`, query));
  });
  const status = $derived(
    matches.length === 0
      ? es.ui.noResults
      : matches.length === 1
        ? es.ui.oneResult
        : es.ui.results.replace("{n}", String(matches.length)),
  );
  const describedby = $derived(
    [error ? `${uid}-error` : null, hint ? `${uid}-hint` : null].filter(Boolean).join(" ") ||
      undefined,
  );

  function open(): void {
    expanded = true;
  }

  // Keep the active option in view while moving with the arrows (WCAG 2.4.11).
  $effect(() => {
    if (!expanded || active < 0) return;
    document.getElementById(`${uid}-opt-${active}`)?.scrollIntoView?.({ block: "nearest" });
  });

  function pick(option: ComboOption): void {
    query = option.label;
    expanded = false;
    active = -1;
    onselect?.(option);
  }

  function keydown(event: KeyboardEvent): void {
    const count = matches.length;
    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        expanded = true;
        if (count) active = (active + 1) % count;
        break;
      case "ArrowUp":
        event.preventDefault();
        expanded = true;
        if (count) active = active <= 0 ? count - 1 : active - 1;
        break;
      case "Enter": {
        const option = expanded ? matches[active] : undefined;
        if (option) {
          event.preventDefault();
          pick(option);
        }
        break;
      }
      case "Escape":
        if (expanded) {
          event.preventDefault();
          expanded = false;
          active = -1;
        }
        break;
    }
  }

  function input(): void {
    expanded = true;
    active = -1;
  }
</script>

<div class="combo" class:has-error={!!error}>
  <label for={inputId}>
    {label}
    {#if required}<span class="req">({es.ui.required})</span>{/if}
  </label>
  {#if hint}<p id="{uid}-hint" class="hint">{hint}</p>{/if}
  <input
    id={inputId}
    class="control"
    type="text"
    role="combobox"
    autocomplete="off"
    aria-autocomplete="list"
    aria-controls={listId}
    aria-expanded={expanded}
    aria-activedescendant={expanded && active >= 0 ? `${uid}-opt-${active}` : undefined}
    aria-describedby={describedby}
    aria-invalid={error ? true : undefined}
    {required}
    bind:value={query}
    oninput={input}
    onkeydown={keydown}
    onfocus={open}
    onblur={() => (expanded = false)}
  />
  <ul id={listId} role="listbox" aria-label={label} hidden={!expanded || matches.length === 0}>
    {#each matches as option, i (option.value)}
      <!-- Keyboard use goes through the combobox input (arrows + Enter), as in the ARIA pattern. -->
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li
        id="{uid}-opt-{i}"
        role="option"
        aria-selected={i === active}
        class:active={i === active}
        onmousedown={(e) => e.preventDefault()}
        onclick={() => pick(option)}
      >
        <span>{option.label}</span>
        {#if option.detail}<span class="detail">{option.detail}</span>{/if}
      </li>
    {/each}
  </ul>
  <p class="sr-only" role="status">{expanded && query ? status : ""}</p>
  {#if error}
    <p id="{uid}-error" class="error">
      <Icon name="warn" />
      <span class="sr-only">{es.ui.errorPrefix}</span>
      {error}
    </p>
  {/if}
</div>

<style>
  .combo {
    position: relative;
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin-bottom: var(--space-3);
    max-width: 40rem;
  }
  label {
    font-weight: 600;
  }
  .req,
  .hint,
  .detail {
    color: var(--text-muted);
    font-weight: 400;
  }
  .hint {
    margin: 0;
  }
  .control {
    min-height: var(--target);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    width: 100%;
  }
  .has-error .control {
    border-color: var(--danger);
    border-width: 3px;
  }
  ul {
    position: absolute;
    top: 100%;
    left: 0;
    right: 0;
    z-index: 10;
    margin: 0;
    padding: var(--space-1);
    list-style: none;
    max-height: 16rem;
    overflow-y: auto;
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: var(--radius);
  }
  li {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    gap: var(--space-2);
    min-height: var(--target);
    align-items: center;
    padding: var(--space-2) var(--space-3);
    border-radius: var(--radius);
    cursor: pointer;
  }
  li:hover,
  li.active {
    background: var(--surface-2);
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }
  .error {
    margin: 0;
    color: var(--danger);
    font-weight: 600;
  }
</style>
