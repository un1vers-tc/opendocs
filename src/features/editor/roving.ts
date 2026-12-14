/**
 * Roving tabindex for a toolbar (WAI-ARIA toolbar pattern): only one control
 * is in the Tab order, the arrow keys, Home and End move between the controls
 * marked `data-roving`. Disabled controls are skipped.
 */
export function roving(node: HTMLElement): { destroy(): void } {
  let active: HTMLElement | null = null;

  const items = (): HTMLElement[] =>
    [...node.querySelectorAll<HTMLElement>("[data-roving]")].filter(
      (el) => !el.hasAttribute("disabled") && !el.closest("[hidden]"),
    );

  function sync(): void {
    const list = items();
    const current = active && list.includes(active) ? active : list[0];
    for (const el of node.querySelectorAll<HTMLElement>("[data-roving]")) {
      el.tabIndex = el === current ? 0 : -1;
    }
  }

  function onFocusin(event: FocusEvent): void {
    const target = event.target;
    if (target instanceof HTMLElement && target.hasAttribute("data-roving")) {
      active = target;
      sync();
    }
  }

  function onKeydown(event: KeyboardEvent): void {
    const target = event.target;
    if (!(target instanceof HTMLElement) || !target.hasAttribute("data-roving")) return;
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    const list = items();
    const index = list.indexOf(target);
    if (index < 0) return;
    let next: number;
    switch (event.key) {
      case "ArrowRight":
        next = (index + 1) % list.length;
        break;
      case "ArrowLeft":
        next = (index - 1 + list.length) % list.length;
        break;
      case "Home":
        next = 0;
        break;
      case "End":
        next = list.length - 1;
        break;
      default:
        return;
    }
    // On a <select>, Up and Down still change the value; Left and Right move on.
    event.preventDefault();
    active = list[next] ?? target;
    sync();
    active.focus();
  }

  const observer = new MutationObserver(sync);
  observer.observe(node, { subtree: true, childList: true, attributes: true, attributeFilter: ["disabled", "hidden"] });
  node.addEventListener("focusin", onFocusin);
  node.addEventListener("keydown", onKeydown);
  sync();

  return {
    destroy() {
      observer.disconnect();
      node.removeEventListener("focusin", onFocusin);
      node.removeEventListener("keydown", onKeydown);
    },
  };
}
