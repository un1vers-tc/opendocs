import { fireEvent, render, screen, waitFor, within } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type { DeviceView, PairingStatus, SyncAlert, Talonario } from "../../lib/api/sync";
import { es } from "../../lib/i18n/es";
import PairDialog from "./PairDialog.svelte";
import SyncSettings from "./SyncSettings.svelte";

const t = es.sync;
const tt = es.sync.talonario;
type Calls = [string, Record<string, unknown>][];

/** Invented devices (never real data). */
const PHONE: DeviceView = {
  device_id: "phone-1",
  name: "Móvil de prueba",
  platform: "android",
  tag: "B",
  paired_at: Date.UTC(2026, 10, 1),
  last_seen_at: null,
  last_sync_at: Date.UTC(2026, 11, 10, 9, 30),
  last_error: null,
  holds_talonario: true,
  listens: false,
  replaced_by: null,
};

const AWAY: Talonario = {
  holder_device_id: "phone-1",
  holder_name: "Móvil de prueba",
  is_this_device: false,
  holder_linked: true,
  holder_listens: false,
  series_suffix: "",
  epoch: 1,
  request_pending: false,
};

interface Options {
  devices?: DeviceView[];
  talonario?: Talonario;
  alerts?: SyncAlert[];
  pairing?: PairingStatus[];
}

function backend(options: Options = {}): Calls {
  const calls: Calls = [];
  let talon = options.talonario ?? AWAY;
  const pairing = [...(options.pairing ?? [])];
  mockIPC((command, raw) => {
    const args = (raw ?? {}) as Record<string, unknown>;
    calls.push([command, args]);
    switch (command) {
      case "sync_status":
        return {
          listening: true,
          port: 47615,
          discovery_port: 47615,
          listen_error: null,
          running: false,
          devices: (options.devices ?? [PHONE]).length,
          last_sync_at: Date.UTC(2026, 11, 10, 9, 30),
          last_round: null,
          unread_alerts: (options.alerts ?? []).length,
          blocking_alerts: (options.alerts ?? []).filter((alert) => alert.blocking).length,
          talonario_request_pending: false,
        };
      case "sync_devices":
        return options.devices ?? [PHONE];
      case "sync_alerts":
        return options.alerts ?? [];
      case "sync_talonario":
        return talon;
      case "sync_now":
        return {
          at: Date.now(),
          trigger: "manual",
          devices: [{ device_id: "phone-1", name: "Móvil de prueba", result: "peer_initiates", code: null, report: null }],
        };
      case "sync_unlink_device":
        return { held_talonario: true };
      case "sync_bring_talonario":
        talon = { ...talon, request_pending: true };
        return { result: "waiting", talonario: talon };
      case "sync_recovery_preview":
        return { series_suffix: "B", first: "B-2026-001", second: "B-2026-002" };
      case "sync_recover_talonario":
        talon = { ...talon, holder_device_id: "me", holder_name: "Ordenador", is_this_device: true };
        return talon;
      case "sync_mark_alert_read":
      case "sync_stop_pairing":
        return null;
      case "sync_pair_with_code":
        return { ...PHONE, device_id: "pc-1", name: "Ordenador de casa", listens: true };
      case "sync_start_pairing":
        return {
          code: "opendocx://pair?v=1&h=192.168.1.20&p=47615&t=inventado",
          qr_svg: '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"><rect width="1" height="1"/></svg>',
          addresses: ["192.168.1.20"],
          port: 47615,
          expires_at: Date.now() + 5 * 60_000,
        };
      case "sync_pairing_status":
        return pairing.length > 1 ? pairing.shift() : pairing[0] ?? { phase: "waiting", device: null, error: null, expires_at: null };
      case "sync_answer_pairing":
        return { phase: "paired", device: { device_id: "phone-2", name: "Móvil nuevo", platform: "android" }, error: null, expires_at: null };
      default:
        throw { code: "unknown" };
    }
  });
  return calls;
}

/** An invented alert: an invoice number that already exists here. */
function alert(over: Partial<SyncAlert> = {}): SyncAlert {
  return {
    id: 1,
    at: Date.UTC(2026, 11, 10),
    device_id: "phone-1",
    device_name: "Móvil de prueba",
    table: "documents",
    reason: "number_collision",
    blocking: true,
    display_number: "2026-001",
    ...over,
  };
}

beforeEach(() => {
  (globalThis as { isTauri?: boolean }).isTauri = true;
});
afterEach(() => {
  clearMocks();
  delete (globalThis as { isTauri?: boolean }).isTauri;
});

describe("sincronizar (ordenador)", () => {
  it("lists the linked phone, syncs on demand and passes axe", async () => {
    const calls = backend();
    const { container } = render(SyncSettings, { phone: false });
    const phone = await screen.findByText("Móvil de prueba");
    expect(phone.closest("li")?.textContent).toContain(t.holdsTalonario);
    expect(screen.getByText(t.firewall)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: t.syncNow }));
    expect(await screen.findByText(/se sincroniza solo cuando abres opendocx en él/)).toBeTruthy();
    expect(calls.map(([c]) => c)).toContain("sync_now");
    const result = await axe.run(container);
    expect(result.violations).toEqual([]);
  });

  it("unlinks a device after asking, and says it held the talonario", async () => {
    const calls = backend();
    render(SyncSettings, { phone: false });
    await screen.findByText("Móvil de prueba");
    await fireEvent.click(await screen.findByRole("button", { name: `${t.unlink} «Móvil de prueba»` }));
    const dialog = await screen.findByRole("dialog");
    await fireEvent.click(within(dialog).getByRole("button", { name: t.unlinkYes }));
    await waitFor(() => expect(calls).toContainEqual(["sync_unlink_device", { deviceId: "phone-1" }]));
  });

  it("brings the talonario or, typing RECUPERAR, recovers it", async () => {
    const calls = backend();
    render(SyncSettings, { phone: false });
    expect(await screen.findByText("El talonario lo tiene «Móvil de prueba».")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: tt.bring }));
    expect(await screen.findByRole("button", { name: tt.cancel })).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: tt.recover }));
    const dialog = await screen.findByRole("dialog");
    expect(await within(dialog).findByText(/^Las facturas nuevas serán B-2026-001, B-2026-002…; las ya emitidas no cambian\./)).toBeTruthy();
    const confirm = within(dialog).getByRole("button", { name: tt.recover });
    await fireEvent.click(confirm);
    expect(await within(dialog).findByText(tt.recoverWrong)).toBeTruthy();
    expect(calls.map(([c]) => c)).not.toContain("sync_recover_talonario");
    await fireEvent.input(within(dialog).getByLabelText(tt.recoverLabel), { target: { value: "recuperar" } });
    await fireEvent.click(confirm);
    expect(await screen.findByText(tt.here)).toBeTruthy();
    expect(calls).toContainEqual(["sync_recover_talonario", { confirmation: "recuperar" }]);
  });

  it("shows sync alerts in words, with the number, until they are read", async () => {
    const calls = backend({ alerts: [alert({ id: 7 })] });
    render(SyncSettings, { phone: false });
    const reason = await screen.findByText(new RegExp(t.alertReasons.number_collision!));
    expect(reason.textContent).toContain("Número: 2026-001.");
    expect(screen.getByText(t.alertsBlocking)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: t.alertRead }));
    await waitFor(() => expect(screen.queryByText(new RegExp(t.alertReasons.number_collision!))).toBeNull());
    expect(calls).toContainEqual(["sync_mark_alert_read", { id: 7 }]);
  });

  it("only says issuing waits for the alerts that block it", async () => {
    backend({
      alerts: [alert({ reason: "duplicate_number", blocking: false, display_number: "PB-2026-003" })],
    });
    render(SyncSettings, { phone: false });
    const reason = await screen.findByText(new RegExp(t.alertReasons.duplicate_number!));
    expect(reason.textContent).toContain("Número: PB-2026-003.");
    expect(screen.getByText(t.alertsHelp)).toBeTruthy();
    expect(screen.queryByText(t.alertsBlocking)).toBeNull();
  });

  it("marks a device replaced by a restored copy and still offers to unlink it", async () => {
    backend({ devices: [{ ...PHONE, replaced_by: "PC de casa (restaurado)" }] });
    render(SyncSettings, { phone: false });
    expect(await screen.findByText(/Sustituido por «PC de casa \(restaurado\)»/)).toBeTruthy();
    expect(screen.getByRole("button", { name: `${t.unlink} «Móvil de prueba»` })).toBeTruthy();
  });

  it("does not offer to bring the talonario from a device that is no longer linked", async () => {
    backend({ talonario: { ...AWAY, holder_linked: false } });
    render(SyncSettings, { phone: false });
    expect(await screen.findByText(tt.notLinked)).toBeTruthy();
    expect(screen.queryByRole("button", { name: tt.bring })).toBeNull();
    expect(screen.getByRole("button", { name: tt.recover })).toBeTruthy();
  });
});

describe("vincular", () => {
  it("on the phone, pairs with the pasted code", async () => {
    const calls = backend({ devices: [] });
    render(SyncSettings, { phone: true });
    await fireEvent.click(await screen.findByRole("button", { name: t.pairPhone }));
    const dialog = await screen.findByRole("dialog");
    await fireEvent.click(within(dialog).getByRole("button", { name: t.pairPhoneButton }));
    expect(await within(dialog).findByText(es.errors.codes.pairing_code_invalid)).toBeTruthy();
    await fireEvent.input(within(dialog).getByLabelText(new RegExp(`^${t.codeField}`)), {
      target: { value: " opendocx://pair?v=1&t=inventado " },
    });
    await fireEvent.click(within(dialog).getByRole("button", { name: t.pairPhoneButton }));
    await waitFor(() =>
      expect(calls).toContainEqual(["sync_pair_with_code", { code: "opendocx://pair?v=1&t=inventado", deviceName: t.deviceNameDefault }]),
    );
  });

  it("offers the camera only where there is one, and falls back to pasting when it is refused", async () => {
    backend({ devices: [] });
    const { unmount } = render(SyncSettings, { phone: true, camera: false });
    await fireEvent.click(await screen.findByRole("button", { name: t.pairPhone }));
    expect(within(await screen.findByRole("dialog")).queryByRole("button", { name: t.scan.start })).toBeNull();
    unmount();

    const calls = backend({ devices: [] });
    const getUserMedia = () => Promise.reject(new DOMException("Permiso denegado (prueba)", "NotAllowedError"));
    Object.defineProperty(navigator, "mediaDevices", { value: { getUserMedia }, configurable: true });
    try {
      render(SyncSettings, { phone: true, camera: true });
      await fireEvent.click(await screen.findByRole("button", { name: t.pairPhone }));
      const dialog = await screen.findByRole("dialog");
      await fireEvent.click(within(dialog).getByRole("button", { name: t.scan.start }));
      expect(await within(dialog).findByText(t.scan.problems.permission!)).toBeTruthy();
      expect(within(dialog).getByRole("button", { name: t.scan.start })).toBeTruthy();
      await fireEvent.input(within(dialog).getByLabelText(new RegExp(`^${t.codeField}`)), {
        target: { value: "opendocx://pair?v=1&t=inventado" },
      });
      await fireEvent.click(within(dialog).getByRole("button", { name: t.pairPhoneButton }));
      await waitFor(() => expect(calls.map(([c]) => c)).toContain("sync_pair_with_code"));
    } finally {
      delete (navigator as { mediaDevices?: unknown }).mediaDevices;
    }
  });

  it("on the computer, shows the QR and the code, then asks before linking", async () => {
    const calls = backend({
      pairing: [
        { phase: "waiting", device: null, error: null, expires_at: null },
        { phase: "confirm", device: { device_id: "phone-2", name: "Móvil nuevo", platform: "android" }, error: null, expires_at: null },
      ],
    });
    render(PairDialog, { open: true, pollEvery: 20 });
    expect(await screen.findByRole("img", { name: t.qrAlt })).toBeTruthy();
    expect((screen.getByLabelText(t.codeLabel) as HTMLTextAreaElement).value).toContain("opendocx://pair");
    expect(await screen.findByText("¿Vincular «Móvil nuevo»?", { selector: "strong" })).toBeTruthy();
    // One polite status line says it once (the dialog body is not a live region).
    expect(screen.getByText("¿Vincular «Móvil nuevo»?", { selector: "[role=status]" })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: t.yes }));
    await waitFor(() => expect(calls).toContainEqual(["sync_answer_pairing", { accept: true }]));
    expect(await screen.findByText(/«Móvil nuevo» vinculado/, { selector: "strong" })).toBeTruthy();
  });
});

describe("talonario en el inicio", () => {
  it("says who has it and offers to bring it here", async () => {
    const { default: TalonarioLine } = await import("./TalonarioLine.svelte");
    const calls = backend();
    render(TalonarioLine);
    expect(await screen.findByText("El talonario lo tiene «Móvil de prueba».")).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: tt.bring }));
    await waitFor(() => expect(calls.map(([c]) => c)).toContain("sync_bring_talonario"));
    expect(await screen.findByText(tt.waiting.replace("{nombre}", "Móvil de prueba"))).toBeTruthy();
  });

  it("warns only about alerts that block issuing", async () => {
    const { default: TalonarioLine } = await import("./TalonarioLine.svelte");
    backend({ alerts: [alert({ reason: "duplicate_number", blocking: false })] });
    const { unmount } = render(TalonarioLine);
    await screen.findByText("El talonario lo tiene «Móvil de prueba».");
    expect(screen.queryByText(new RegExp(t.alertsBlocking))).toBeNull();
    unmount();

    backend({ alerts: [alert()] });
    render(TalonarioLine);
    expect(await screen.findByText(new RegExp(t.alertsBlocking))).toBeTruthy();
  });

  it("does not offer «Traer» when the holder is no longer linked", async () => {
    const { default: TalonarioLine } = await import("./TalonarioLine.svelte");
    backend({ talonario: { ...AWAY, holder_linked: false } });
    render(TalonarioLine);
    expect(await screen.findByText(tt.notLinked)).toBeTruthy();
    expect(screen.queryByRole("button", { name: tt.bring })).toBeNull();
  });

  it("stays out of the way on a single device that has it", async () => {
    const { default: TalonarioLine } = await import("./TalonarioLine.svelte");
    backend({ devices: [], talonario: { ...AWAY, holder_device_id: "me", holder_name: "Ordenador", is_this_device: true } });
    const { container } = render(TalonarioLine);
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(container.textContent?.trim()).toBe("");
  });
});
