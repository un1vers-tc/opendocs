<!--
  Button with the app's sizes. While `busy`, it stays focusable and is marked
  aria-disabled + aria-busy instead of `disabled`, so keyboard users do not
  lose their place.
-->
<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";

  interface Props extends HTMLButtonAttributes {
    variant?: "primary" | "secondary" | "danger";
    big?: boolean;
    busy?: boolean;
    /** Drawing before the words. */
    icon?: IconName;
    children: Snippet;
  }

  let {
    variant = "secondary",
    big = false,
    busy = false,
    icon,
    type = "button",
    onclick,
    children,
    ...rest
  }: Props = $props();

  function click(event: MouseEvent & { currentTarget: EventTarget & HTMLButtonElement }): void {
    if (busy) {
      event.preventDefault();
      return;
    }
    onclick?.(event);
  }
</script>

<button
  {...rest}
  {type}
  class="btn"
  class:btn-primary={variant === "primary"}
  class:btn-danger={variant === "danger"}
  class:btn-big={big}
  aria-disabled={busy ? true : undefined}
  aria-busy={busy ? true : undefined}
  onclick={click}
>
  {#if icon}<Icon name={icon} />{/if}{@render children()}
</button>

<style>
  .btn-danger {
    background: var(--danger-bg);
    color: var(--danger);
  }
  .btn-danger:hover {
    background: var(--danger-bg);
    text-decoration: underline;
    text-underline-offset: 0.2em;
  }
  [aria-disabled="true"] {
    cursor: progress;
    opacity: 0.75;
  }
</style>
