import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  MAX_VISIBLE,
  VISIBLE_MS,
  announce,
  dismiss,
  dismissAll,
  getToasts,
  pause,
  resume,
} from "./toast.svelte";

describe("toasts", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => {
    for (const toast of [...getToasts()]) dismiss(toast.id);
    resume();
    vi.useRealTimers();
  });

  it("removes every message at once, errors included", () => {
    announce("Factura guardada.", "ok");
    announce("No se ha podido guardar.", "error");
    dismissAll();
    expect(getToasts()).toHaveLength(0);
  });

  it("info messages expire, errors stay until dismissed", () => {
    announce("Factura guardada", "ok");
    announce("No se pudo guardar", "error");
    vi.advanceTimersByTime(VISIBLE_MS + 1);
    expect(getToasts().map((t) => t.text)).toEqual(["No se pudo guardar"]);
    dismiss(getToasts()[0]!.id);
    expect(getToasts()).toHaveLength(0);
  });

  it("does not expire while paused and restarts the full time on resume", () => {
    announce("Sincronizado");
    vi.advanceTimersByTime(VISIBLE_MS - 100);
    pause();
    vi.advanceTimersByTime(VISIBLE_MS * 3);
    expect(getToasts()).toHaveLength(1);
    resume();
    vi.advanceTimersByTime(VISIBLE_MS - 100);
    expect(getToasts()).toHaveLength(1);
    vi.advanceTimersByTime(200);
    expect(getToasts()).toHaveLength(0);
  });

  it("shows at most MAX_VISIBLE messages and keeps errors first", () => {
    announce("Error grave", "error");
    for (let i = 1; i <= MAX_VISIBLE + 1; i++) announce(`Aviso ${i}`);
    const texts = getToasts().map((t) => t.text);
    expect(texts).toHaveLength(MAX_VISIBLE);
    expect(texts).toContain("Error grave");
    expect(texts.at(-1)).toBe(`Aviso ${MAX_VISIBLE + 1}`);
  });
});
