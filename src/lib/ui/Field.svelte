<!--
  Labelled form field. The hint and the inline error are linked to the
  control with aria-describedby; the error is shown as text with an icon,
  never with colour alone (WCAG 1.4.1, 3.3.1). With `children`, the snippet
  draws its own control and receives the ids it must use.
-->
<script lang="ts" module>
  export interface FieldControl {
    id: string;
    describedby: string | undefined;
    invalid: boolean;
    required: boolean;
  }
</script>

<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLInputAttributes } from "svelte/elements";
  import { es } from "../i18n/es";
  import Icon from "./Icon.svelte";

  interface Props extends Omit<HTMLInputAttributes, "value" | "children"> {
    label: string;
    value?: string;
    hint?: string;
    error?: string | null;
    required?: boolean;
    /** Several lines of text (notes, addresses). */
    multiline?: boolean;
    /** Height of a multiline field, in lines. */
    rows?: number;
    children?: Snippet<[FieldControl]>;
  }

  let {
    label,
    value = $bindable(""),
    hint,
    error = null,
    required = false,
    multiline = false,
    rows = 3,
    children,
    ...rest
  }: Props = $props();

  const uid = $props.id();
  const id = `${uid}-control`;
  const hintId = `${uid}-hint`;
  const errorId = `${uid}-error`;
  const describedby = $derived(
    [error ? errorId : null, hint ? hintId : null].filter(Boolean).join(" ") || undefined,
  );
  const control = $derived({ id, describedby, invalid: !!error, required });
</script>

<div class="field" class:has-error={!!error}>
  <label for={id}>
    {label}
    {#if required}<span class="req">({es.ui.required})</span>{/if}
  </label>
  {#if hint}<p id={hintId} class="hint">{hint}</p>{/if}
  {#if children}
    {@render children(control)}
  {:else if multiline}
    <textarea
      {id}
      name={rest.name}
      bind:value
      {rows}
      maxlength={rest.maxlength}
      aria-describedby={describedby}
      aria-invalid={error ? true : undefined}
      {required}
      class="control"
    ></textarea>
  {:else}
    <input
      {...rest}
      {id}
      bind:value
      aria-describedby={describedby}
      aria-invalid={error ? true : undefined}
      {required}
      class="control"
    />
  {/if}
  {#if error}
    <p id={errorId} class="error">
      <Icon name="warn" />
      <span class="sr-only">{es.ui.errorPrefix}</span>
      {error}
    </p>
  {/if}
</div>

<style>
  .field {
    display: flex;
    flex-direction: column;
    gap: var(--space-1);
    margin-bottom: var(--space-3);
    max-width: 40rem;
  }
  label {
    font-weight: 600;
  }
  .req {
    font-weight: 400;
    color: var(--text-muted);
    margin-left: var(--space-1);
  }
  .hint {
    margin: 0;
    color: var(--text-muted);
    font-size: 0.9375rem;
  }
  .field :global(.control) {
    min-height: var(--target);
    padding: var(--space-2) var(--space-3);
    border: 1px solid var(--border);
    border-radius: var(--radius);
    background: var(--bg);
    width: 100%;
  }
  .has-error :global(.control) {
    border-color: var(--danger);
    box-shadow: inset 0 0 0 2px var(--danger);
  }
  .error {
    display: flex;
    align-items: flex-start;
    gap: 0.375em;
    margin: 0;
    color: var(--danger);
    font-weight: 600;
  }
</style>
