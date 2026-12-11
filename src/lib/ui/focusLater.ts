import { tick } from "svelte";

/**
 * Moves focus after the next render, for a button that replaced the focused
 * one (WCAG 2.4.3): e.g. «No, conservar» when a delete asks for confirmation.
 */
export async function focusLater(selector: string): Promise<void> {
  await tick();
  document.querySelector<HTMLElement>(selector)?.focus();
}
