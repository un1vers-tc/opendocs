import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { es } from "../lib/i18n/es";
import { appLock } from "../lib/lock.svelte";
import App from "./App.svelte";

const t = es.lock;
type Calls = [string, Record<string, unknown>][];

/** Fake backend locked with the invented PIN 4826. */
function backend(): Calls {
  const calls: Calls = [];
  let locked = true;
  let tries = 5;
  mockIPC((command, raw) => {
    const args = (raw ?? {}) as Record<string, unknown>;
    calls.push([command, args]);
    if (locked && !["lock_status", "unlock", "recover_pin"].includes(command)) {
      throw { code: "locked" };
    }
    switch (command) {
      case "lock_status":
        return { enabled: true, locked, auto_lock_min: 5, wait_seconds: 0 };
      case "unlock":
        if (args.pin === "4826") {
          locked = false;
          return { result: "ok" };
        }
        tries -= 1;
        return tries > 0 ? { result: "wrong", tries_left: tries } : { result: "wait", seconds: 30 };
      case "recover_pin":
        if (args.code === "mal") throw { code: "invalid", field: "recovery_code", reason: "format" };
        locked = false;
        return { result: "ok" };
      case "setup_status":
        return { installed: false, has_issuer: false, holds_numbering: false, device_id: "d1" };
      default:
        throw { code: "unknown" };
    }
  });
  return calls;
}

describe("lock screen", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    Object.assign(appLock, { ready: false, enabled: false, locked: false, waitSeconds: 0 });
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("hides the app until the right PIN is typed", async () => {
    const calls = backend();
    render(App);
    await screen.findByRole("heading", { name: t.title });
    expect(screen.queryByRole("tab")).toBeNull();
    const field = screen.getByLabelText(/^PIN/);
    await waitFor(() => expect(document.activeElement).toBe(field));
    expect(
      (await axe.run(document.body, { rules: { "color-contrast": { enabled: false } } })).violations,
    ).toEqual([]);

    await fireEvent.input(field, { target: { value: "1111" } });
    await fireEvent.click(screen.getByRole("button", { name: t.unlock }));
    expect(await screen.findByText(/Intentos que quedan: 4/)).toBeTruthy();
    expect((field as HTMLInputElement).value).toBe("");

    await fireEvent.input(field, { target: { value: "4826" } });
    await fireEvent.click(screen.getByRole("button", { name: t.unlock }));
    await screen.findByRole("tab", { name: es.tabs.facturas });
    expect(calls.filter(([c]) => c === "unlock")).toHaveLength(2);
  });

  it("uses the recovery code when the PIN is forgotten", async () => {
    backend();
    render(App);
    await fireEvent.click(await screen.findByRole("button", { name: t.forgot }));
    const field = screen.getByLabelText(/^Código de recuperación/);
    await fireEvent.input(field, { target: { value: "mal" } });
    await fireEvent.click(screen.getByRole("button", { name: t.recover }));
    expect(await screen.findByText(es.errors.specific["recovery_code.format"])).toBeTruthy();

    await fireEvent.input(field, { target: { value: "abcd 2345 efgh" } });
    await fireEvent.click(screen.getByRole("button", { name: t.recover }));
    await screen.findByRole("tab", { name: es.tabs.facturas });
    expect(appLock.enabled).toBe(false);
  });
});
