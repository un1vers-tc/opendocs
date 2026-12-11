/**
 * Status messages. Every message is shown on screen and announced by screen
 * readers through the live region in Toaster.svelte (WCAG 4.1.3).
 *
 * - Errors stay until the user closes them; other messages expire.
 * - The timers stop while the pointer or the focus is on the messages, so a
 *   slow reader is never cut off (WCAG 2.2.1).
 * - At most MAX_VISIBLE messages are shown, so they do not pile up over the page.
 */
export type ToastKind = "info" | "ok" | "error";

export interface Toast {
  id: number;
  text: string;
  kind: ToastKind;
}

export const VISIBLE_MS = 8000;
export const MAX_VISIBLE = 3;

let nextId = 1;
let paused = false;
const toasts = $state<Toast[]>([]);
const timers = new Map<number, ReturnType<typeof setTimeout>>();

function schedule(toast: Toast): void {
  if (toast.kind === "error" || paused) return;
  clearTimeout(timers.get(toast.id));
  timers.set(
    toast.id,
    setTimeout(() => dismiss(toast.id), VISIBLE_MS),
  );
}

export function getToasts(): readonly Toast[] {
  return toasts;
}

export function dismiss(id: number): void {
  clearTimeout(timers.get(id));
  timers.delete(id);
  const index = toasts.findIndex((t) => t.id === id);
  if (index >= 0) toasts.splice(index, 1);
}

/** Removes every message, e.g. before the lock screen (they may name clients). */
export function dismissAll(): void {
  for (const toast of [...toasts]) dismiss(toast.id);
}

/** Stops the expiry timers (pointer or focus is on the messages). */
export function pause(): void {
  paused = true;
  for (const timer of timers.values()) clearTimeout(timer);
  timers.clear();
}

/** Restarts the expiry timers with the full time. */
export function resume(): void {
  paused = false;
  for (const toast of toasts) schedule(toast);
}

/** Show and announce a message, e.g. announce("Factura guardada", "ok"). */
export function announce(text: string, kind: ToastKind = "info"): void {
  const toast: Toast = { id: nextId++, text, kind };
  toasts.push(toast);
  while (toasts.length > MAX_VISIBLE) {
    // Drop the oldest message that is not an error; if all are errors, the oldest.
    const oldest = toasts.find((t) => t.kind !== "error" && t.id !== toast.id) ?? toasts[0];
    if (!oldest) break;
    dismiss(oldest.id);
  }
  schedule(toast);
}
