/**
 * Something dragged in from another program must not open in place of the app:
 * files are ignored everywhere, and links or text only go into text fields and
 * the document editor. What is dragged inside the app is left alone.
 *
 * Tauri's own handler is off (`dragDropEnabled` in tauri.conf.json) because on
 * Windows it also stops dragging text and pictures inside the document editor.
 */
export function ignoreForeignDrops(target: EventTarget = window): void {
  // Chromium also calls a picture dragged inside the page «Files».
  let ours = false;
  const stop = (event: Event) => {
    const data = (event as DragEvent).dataTransfer;
    if (ours || !data) return;
    const field = (event.target as Element | null)?.closest?.("input, textarea, [contenteditable]");
    if (field && !data.types.includes("Files")) return;
    event.preventDefault();
    event.stopPropagation();
    data.dropEffect = "none";
  };
  target.addEventListener("dragstart", () => (ours = true), { capture: true });
  target.addEventListener("dragend", () => (ours = false), { capture: true });
  target.addEventListener("dragover", stop, { capture: true });
  target.addEventListener("drop", stop, { capture: true });
}
