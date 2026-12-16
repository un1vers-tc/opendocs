import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { AiStatus } from "../../lib/api/ai";
import { es } from "../../lib/i18n/es";
import AiSettings from "./AiSettings.svelte";

const t = es.ajustes.ai;
type Calls = [string, Record<string, unknown>][];

/** Fake backend with the same rules as `opendocx_core::ai` (invented service). */
function backend(): Calls {
  const calls: Calls = [];
  let state: AiStatus = {
    endpoint: "",
    model: "",
    host: "",
    local: false,
    secure: false,
    has_key: false,
    consent_at: null,
    enabled: false,
  };
  mockIPC((command, raw) => {
    const args = (raw ?? {}) as Record<string, unknown>;
    calls.push([command, args]);
    switch (command) {
      case "ai_status":
        return state;
      case "ai_save": {
        const endpoint = String(args.endpoint).trim();
        const url = new URL(endpoint);
        const loopback = /^(localhost|127\.)/.test(url.hostname);
        const local = loopback || /^(192\.168|10)\./.test(url.hostname);
        if (url.protocol === "http:" && !local) throw { code: "invalid", field: "ai_endpoint", reason: "insecure" };
        const host = url.host;
        const same = host === state.host && state.enabled;
        state = {
          ...state,
          endpoint: `${endpoint}/chat/completions`,
          model: String(args.model),
          host,
          local,
          secure: url.protocol === "https:" || loopback,
          has_key: state.has_key || !!args.apiKey,
          consent_at: same ? state.consent_at : null,
          enabled: same,
        };
        return state;
      }
      case "ai_consent":
        if (args.host !== state.host) throw { code: "ai_host_changed" };
        state = { ...state, consent_at: "2026-12-14", enabled: true };
        return state;
      case "ai_revoke":
        state = { ...state, has_key: false, consent_at: null, enabled: false };
        return state;
      default:
        throw { code: "unknown" };
    }
  });
  return calls;
}

const sent = (calls: Calls, command: string) => calls.filter(([c]) => c === command).map(([, a]) => a);

async function fill(endpoint: string): Promise<void> {
  await fireEvent.input(screen.getByLabelText(new RegExp(`^${t.endpoint}`)), { target: { value: endpoint } });
  await fireEvent.input(screen.getByLabelText(new RegExp(`^${t.model}`)), { target: { value: "modelo-inventado" } });
  await fireEvent.input(screen.getByLabelText(/^Clave de la API/), { target: { value: "sk-inventada" } });
}

describe("AI settings", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("is off by default and explains the request format", async () => {
    const calls = backend();
    render(AiSettings);
    expect(await screen.findByText(t.off)).toBeTruthy();
    expect(screen.getByText(t.format)).toBeTruthy();
    expect(screen.queryByRole("button", { name: t.revoke })).toBeNull();
    expect(calls.map(([c]) => c)).toEqual(["ai_status"]);
  });

  it("shows a plain error next to an address without https", async () => {
    const calls = backend();
    render(AiSettings);
    await screen.findByText(t.off);
    await fill("http://api.ejemplo.com/v1");
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    const message = await screen.findByText(es.errors.specific["ai_endpoint.insecure"]);
    const field = screen.getByLabelText(new RegExp(`^${t.endpoint}`));
    expect(field.getAttribute("aria-describedby")).toContain(message.closest("p")!.id);
    expect(document.activeElement).toBe(field);
    expect(sent(calls, "ai_consent")).toEqual([]);
  });

  it("asks for consent naming the host, stores it with its date, and revoking deletes the key", async () => {
    const calls = backend();
    render(AiSettings);
    await screen.findByText(t.off);
    await fill("https://api.ejemplo.com/v1");

    await fireEvent.click(screen.getByRole("button", { name: t.activate }));
    const dialog = await screen.findByRole("alertdialog", {
      name: t.consentTitle.replace("{host}", "api.ejemplo.com"),
    });
    expect(sent(calls, "ai_save")).toEqual([
      { endpoint: "https://api.ejemplo.com/v1", model: "modelo-inventado", apiKey: "sk-inventada" },
    ]);
    expect(within(dialog).getByText(t.consentNever)).toBeTruthy();
    expect(screen.queryByText(/no va cifrada/)).toBeNull();
    expect(sent(calls, "ai_consent")).toEqual([]);
    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);

    await fireEvent.click(within(dialog).getByRole("button", { name: t.consentYes }));
    expect(
      await screen.findByText(t.on.replace("{host}", "api.ejemplo.com").replace("{fecha}", "14/12/2026")),
    ).toBeTruthy();
    expect(sent(calls, "ai_consent")).toEqual([{ host: "api.ejemplo.com" }]);
    // The key is never shown again; the field stays empty.
    expect((screen.getByLabelText(/^Clave de la API/) as HTMLInputElement).value).toBe("");

    await fireEvent.click(screen.getByRole("button", { name: t.revoke }));
    await waitFor(() => expect(screen.getByText(t.pending)).toBeTruthy());
    expect(sent(calls, "ai_revoke")).toHaveLength(1);
    expect(screen.getByLabelText(/^Clave de la API/).getAttribute("aria-describedby")).toBeTruthy();
    expect(screen.getByText(new RegExp(t.noKey))).toBeTruthy();
    expect(screen.queryByRole("button", { name: t.revoke })).toBeNull();
  });

  it("says that plain http on the local network is not encrypted, but not for this computer", async () => {
    backend();
    render(AiSettings);
    await screen.findByText(t.off);
    await fill("http://192.168.1.20:8080/v1");
    await fireEvent.click(screen.getByRole("button", { name: t.activate }));
    const dialog = await screen.findByRole("alertdialog");
    const warning = t.insecure.replace("{host}", "192.168.1.20:8080");
    // Part of what the dialog says when it opens, before «Doy mi permiso».
    const said = document.getElementById(dialog.getAttribute("aria-describedby")!)!;
    expect(said.textContent).toContain(warning);
    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);
    await fireEvent.click(within(dialog).getByRole("button", { name: t.consentYes }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
    // The status keeps saying it while the help is on.
    const on = await screen.findByText(t.on.replace("{host}", "192.168.1.20:8080").replace("{fecha}", "14/12/2026"));
    expect(on.closest(".card")!.textContent).toContain(warning);

    await fill("http://localhost:11434/v1");
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    await screen.findByText(t.pending);
    expect(screen.queryByText(/no va cifrada/)).toBeNull();
  });

  it("cancelling the consent sends nothing", async () => {
    const calls = backend();
    render(AiSettings);
    await screen.findByText(t.off);
    await fill("https://api.ejemplo.com/v1");
    await fireEvent.click(screen.getByRole("button", { name: t.activate }));
    const dialog = await screen.findByRole("alertdialog");
    await fireEvent.click(within(dialog).getByRole("button", { name: es.ui.cancel }));
    await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
    expect(sent(calls, "ai_consent")).toEqual([]);
    expect(screen.getByText(t.pending)).toBeTruthy();
  });
});
