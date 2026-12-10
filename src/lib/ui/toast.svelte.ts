/**
 * Status messages. Every message is shown on screen and announced by screen
 * readers through the live region in Toaster.svelte (WCAG 4.1.3).
 */
export type ToastKind = "info" | "ok" | "error";

export interface Toast {
  id: number;
  text: string;
  kind: ToastKind;
}

const VISIBLE_MS = 8000;

let nextId = 1;
const toasts = $state<Toast[]>([]);

export function getToasts(): readonly Toast[] {
  return toasts;
}

export function dismiss(id: number): void {
  const index = toasts.findIndex((t) => t.id === id);
  if (index >= 0) toasts.splice(index, 1);
}

/** Show and announce a message, e.g. announce("Factura guardada", "ok"). */
export function announce(text: string, kind: ToastKind = "info"): void {
  const id = nextId++;
  toasts.push({ id, text, kind });
  // Errors stay until the user closes them; other messages time out.
  if (kind !== "error") setTimeout(() => dismiss(id), VISIBLE_MS);
}
