import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { needsReminder } from "../../lib/api/backup";
import { es } from "../../lib/i18n/es";
import BackupSettings from "./BackupSettings.svelte";

const t = es.ajustes.backup;
type Calls = [string, Record<string, unknown>][];
const DAY = 24 * 60 * 60 * 1000;
const PASSWORD = "furgoneta llana yeso";
const passwordLabel = new RegExp(`^${t.password}`);

function backend(options: { last?: number | null; onlyHere?: number; wrongPassword?: boolean } = {}): Calls {
  const calls: Calls = [];
  mockIPC((command, raw) => {
    const args = (raw ?? {}) as Record<string, unknown>;
    calls.push([command, args]);
    switch (command) {
      case "last_backup":
        return options.last ?? null;
      case "export_backup":
        return { path: "/inventado/Copia de opendocx.opendocx-backup", google_drive: true };
      case "choose_backup_file":
        return "Copia de opendocx 2026-11-02.opendocx-backup";
      case "inspect_backup":
        if (options.wrongPassword) throw { code: "backup_wrong_password_or_damaged" };
        return {
          manifest: {
            created_at: Date.UTC(2026, 10, 2, 12),
            last_invoice: { display_number: "2026-014", issue_date: "2026-10-30" },
            issued_invoices: 14,
          },
          invoices_only_here: options.onlyHere ?? 0,
        };
      case "merge_backup":
        return { added: 3, updated: 1, quarantined: 0 };
      case "restore_backup":
        return { manifest: {}, device_tag: "B" };
      default:
        throw new Error(`unexpected ${command}`);
    }
  });
  return calls;
}

beforeEach(() => {
  (globalThis as { isTauri?: boolean }).isTauri = true;
});
afterEach(() => {
  clearMocks();
  delete (globalThis as { isTauri?: boolean }).isTauri;
});

describe("copia de seguridad", () => {
  it("reminds after 30 days or when there is no copy", () => {
    const now = Date.UTC(2026, 11, 11);
    expect(needsReminder(null, now)).toBe(true);
    expect(needsReminder(now - 31 * DAY, now)).toBe(true);
    expect(needsReminder(now - 2 * DAY, now)).toBe(false);
  });

  it("says when no copy was ever made, and passes axe", async () => {
    backend();
    const { container } = render(BackupSettings);
    expect(await screen.findByText(t.never, { exact: false })).toBeTruthy();
    const result = await axe.run(container);
    expect(result.violations).toEqual([]);
  });

  it("refuses a short or mismatched password, then saves the copy", async () => {
    const calls = backend({ last: Date.now() - DAY });
    render(BackupSettings);
    await fireEvent.click(await screen.findByRole("button", { name: t.make }));
    const [password, repeat] = screen.getAllByLabelText(new RegExp(`${t.password}|${t.repeat}`));
    await fireEvent.input(password!, { target: { value: "corta" } });
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    expect(await screen.findByText(t.tooShort)).toBeTruthy();
    await fireEvent.input(password!, { target: { value: "tejado azul limón" } });
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    expect(await screen.findByText(t.weak)).toBeTruthy();
    await fireEvent.input(password!, { target: { value: PASSWORD } });
    await fireEvent.input(repeat!, { target: { value: "otra cosa distinta" } });
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    expect(await screen.findByText(t.mismatch)).toBeTruthy();
    expect(calls.some(([c]) => c === "export_backup")).toBe(false);

    await fireEvent.input(repeat!, { target: { value: PASSWORD } });
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    await waitFor(() => expect(calls.map(([c]) => c)).toContain("export_backup"));
    expect(await screen.findByText(t.savedDrive)).toBeTruthy();
    expect(calls).toContainEqual(["export_backup", { password: PASSWORD }]);
  });

  it("checks a copy, warns about invoices only here and restores after typing restaurar (any case)", async () => {
    const calls = backend({ onlyHere: 2 });
    render(BackupSettings);
    await fireEvent.click(await screen.findByRole("button", { name: t.choose }));
    await fireEvent.input(await screen.findByLabelText(passwordLabel), { target: { value: PASSWORD } });
    await fireEvent.click(screen.getByRole("button", { name: t.check }));
    expect(await screen.findByText("Última factura: 2026-014 del 30/10/2026.")).toBeTruthy();
    expect(screen.getByRole("alert").textContent).toContain("2 facturas emitidas");

    await fireEvent.click(screen.getByRole("button", { name: t.restore }));
    const dialog = await screen.findByRole("dialog");
    const confirm = dialog.querySelector("button.btn-danger") as HTMLButtonElement;
    await fireEvent.click(confirm);
    expect(await screen.findByText(t.confirmWrong)).toBeTruthy();
    expect(calls.some(([c]) => c === "restore_backup")).toBe(false);

    await fireEvent.input(screen.getByLabelText(t.confirmLabel), { target: { value: "restaurar" } });
    await fireEvent.click(confirm);
    expect(await screen.findByText(t.talonario)).toBeTruthy();
    expect(calls).toContainEqual(["restore_backup", { password: PASSWORD }]);
  });

  it("merges a copy", async () => {
    const calls = backend();
    render(BackupSettings);
    await fireEvent.click(await screen.findByRole("button", { name: t.choose }));
    await fireEvent.input(await screen.findByLabelText(passwordLabel), { target: { value: PASSWORD } });
    await fireEvent.click(screen.getByRole("button", { name: t.check }));
    await fireEvent.click(await screen.findByRole("button", { name: t.merge }));
    await waitFor(() => expect(calls).toContainEqual(["merge_backup", { password: PASSWORD }]));
    expect(screen.queryByRole("button", { name: t.merge })).toBeNull();
  });

  it("shows a wrong password next to the field", async () => {
    backend({ wrongPassword: true });
    render(BackupSettings);
    await fireEvent.click(await screen.findByRole("button", { name: t.choose }));
    await fireEvent.input(await screen.findByLabelText(passwordLabel), { target: { value: PASSWORD } });
    await fireEvent.click(screen.getByRole("button", { name: t.check }));
    expect(await screen.findByText(es.errors.codes.backup_wrong_password_or_damaged)).toBeTruthy();
  });
});
