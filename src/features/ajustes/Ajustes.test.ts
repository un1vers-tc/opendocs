import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import type {
  DocumentStyle,
  InvoiceSettings,
  Issuer,
  SeriesStart,
  TaxSettings,
} from "../../lib/api/types";
import { es } from "../../lib/i18n/es";
import { appLock } from "../../lib/lock.svelte";
import { getTextSize, setTextSize } from "../../lib/ui/textSize.svelte";
import Ajustes from "./Ajustes.svelte";

const t = es.ajustes;
type Calls = [string, Record<string, unknown>][];

/** Invented contractor (never real data). */
const ISSUER: Issuer = {
  legal_name: "Pladur Inventado SL",
  nif: "B12345674",
  address: "Calle Falsa 1",
  postal_code: "28001",
  city: "Madrid",
  province: "Madrid",
  phone: "",
  email: "",
  iban: "",
  logo_blob: null,
};

/** What the folder picker of «Exportar todos mis datos» answers. */
let exportFolder: { path: string; google_drive: boolean } | null = null;

function backend(issuer: Issuer | null = ISSUER): Calls {
  const calls: Calls = [];
  let tax: TaxSettings = {
    iva_general_bp: 2100,
    iva_reducido_bp: 1000,
    irpf_options_bp: [0, 100, 700, 1500],
    irpf_default_bp: 1500,
    isp_legend: "Inversión del sujeto pasivo (art. 84.Uno.2.º f) Ley 37/1992)",
    reducido_note: "",
  };
  let invoice: InvoiceSettings = { payment_terms_days: 30, footer_note: "" };
  let style: DocumentStyle = { accent: "#6d28d9", font: "sans", logo_position: "left" };
  let series: SeriesStart[] = [
    { kind: "factura", year: 2026, next: "2026-001", can_set: true },
    { kind: "rectificativa", year: 2026, next: "R-2026-004", can_set: false },
  ];
  mockIPC((command, raw) => {
    const args = (raw ?? {}) as Record<string, unknown>;
    calls.push([command, args]);
    switch (command) {
      case "app_info":
        return { version: "0.1.0", license: "GPL-3.0-or-later" };
      case "get_issuer":
        return issuer;
      case "save_issuer":
        return args.issuer;
      case "get_tax_settings":
        return tax;
      case "save_tax_settings":
        tax = args.tax as TaxSettings;
        return tax;
      case "get_invoice_settings":
        return invoice;
      case "save_invoice_settings":
        invoice = args.invoice as InvoiceSettings;
        return invoice;
      case "get_style":
        return style;
      case "save_style": {
        const next = args.style as DocumentStyle;
        // Same rule as the core: dark enough for paper.
        if (next.accent === "#ffff00") throw { code: "invalid", field: "accent", reason: "low_contrast" };
        style = next;
        return style;
      }
      case "output_folder":
        return {
          path: "G:\\Mi unidad\\opendocx",
          chosen: false,
          google_drive: true,
        };
      case "choose_output_folder":
        return { path: "D:\\Trabajo", chosen: true, google_drive: false };
      case "open_output_folder":
        return null;
      case "choose_export_folder":
        return exportFolder;
      case "export_all_data":
        return "D:\\Trabajo\\opendocx-datos-2026-03-10";
      case "set_pin":
      case "remove_pin":
        if (args.current && args.current !== "4826")
          return { result: "wrong", tries_left: 4 };
        return {
          result: "ok",
          recovery_code: command === "set_pin" ? "ABCD-2345-EFGH" : "",
        };
      case "set_auto_lock":
        return null;
      case "series_starts":
        return series;
      case "set_series_start": {
        if (Number(args.lastNumber) < 40) {
          throw { code: "invalid", field: "last_number", reason: "below_current" };
        }
        const next = `2026-${String(Number(args.lastNumber) + 1).padStart(3, "0")}`;
        series = series.map((s) => (s.kind === args.kind ? { ...s, next } : s));
        return series.find((s) => s.kind === args.kind);
      }
      default:
        throw { code: "unknown" };
    }
  });
  return calls;
}

const sent = (calls: Calls, command: string) =>
  calls.find(([c]) => c === command)?.[1];

/** Opens a subject of the list. */
const openSubject = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

describe("Ajustes", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    setTextSize("normal");
    Object.assign(appLock, { enabled: false, locked: false, autoLockMin: 5 });
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("shows the mandatory notice and has no accessibility violations", async () => {
    backend();
    render(Ajustes);
    await openSubject(t.yourData);
    await openSubject(t.taxes);
    await screen.findByDisplayValue("Pladur Inventado SL");
    await screen.findByDisplayValue("21");
    expect(screen.getByText(t.verifactuNotice)).toBeTruthy();
    const results = await axe.run(document.body, {
      rules: {
        "color-contrast": { enabled: false },
        region: { enabled: false },
      },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("checks the issuer before saving", async () => {
    const calls = backend();
    render(Ajustes);
    await openSubject(t.yourData);
    const nif = await screen.findByLabelText(/^NIF/);
    await fireEvent.input(nif, { target: { value: "B12345670" } });
    await fireEvent.click(screen.getByRole("button", { name: t.saveData }));
    await waitFor(() => expect(document.activeElement).toBe(nif));
    expect(sent(calls, "save_issuer")).toBeUndefined();

    await fireEvent.input(nif, { target: { value: "B12345674" } });
    await fireEvent.click(screen.getByRole("button", { name: t.saveData }));
    await waitFor(() => expect(sent(calls, "save_issuer")).toBeTruthy());
  });

  it("asks for the wizard when there are no issuer details yet", async () => {
    backend(null);
    render(Ajustes);
    await openSubject(t.yourData);
    expect(await screen.findByText(t.noIssuer)).toBeTruthy();
  });

  it("saves the document style and shows the core's contrast message inline", async () => {
    const calls = backend();
    render(Ajustes);
    await openSubject(t.style);
    const color = await screen.findByLabelText(/^Color de los títulos/);
    expect((color as HTMLInputElement).value).toBe("#6d28d9");

    await fireEvent.input(color, { target: { value: "#ffff00" } });
    await fireEvent.click(screen.getByRole("radio", { name: t.styleFonts.serif }));
    await fireEvent.click(screen.getByRole("radio", { name: t.styleLogos.right }));
    await fireEvent.click(screen.getByRole("button", { name: t.saveStyle }));
    expect(await screen.findByText(/demasiado claro/)).toBeTruthy();
    expect(color.getAttribute("aria-invalid")).toBe("true");

    await fireEvent.input(color, { target: { value: "not a colour" } });
    await fireEvent.click(screen.getByRole("button", { name: t.saveStyle }));
    expect(await screen.findByText(/Escribe el color como #1D4ED8/)).toBeTruthy();
    expect(calls.filter(([c]) => c === "save_style")).toHaveLength(1);

    await fireEvent.input(color, { target: { value: "#1d4ed8" } });
    await fireEvent.click(screen.getByRole("button", { name: t.saveStyle }));
    await waitFor(() => expect(calls.filter(([c]) => c === "save_style")).toHaveLength(2));
    expect(sent(calls, "save_style")).toBeTruthy();
    const last = calls.filter(([c]) => c === "save_style").at(-1)?.[1];
    expect(last?.style).toEqual({ accent: "#1d4ed8", font: "serif", logo_position: "right" });
    expect(screen.getByTestId("style-preview").classList.contains("serif")).toBe(true);
  });

  it("saves tax options in basis points and keeps the default among them", async () => {
    const calls = backend();
    render(Ajustes);
    await openSubject(t.taxes);
    const general = await screen.findByLabelText(/^IVA general/);
    await fireEvent.input(general, { target: { value: "21,5" } });
    // Unchecking the default 15 % moves the default to another offered rate.
    await fireEvent.click(screen.getByRole("checkbox", { name: "15 %" }));
    await fireEvent.input(screen.getByLabelText(/^Días para pagar/), {
      target: { value: "" },
    });
    await fireEvent.click(screen.getByRole("button", { name: t.saveTaxes }));
    await waitFor(() =>
      expect(sent(calls, "save_invoice_settings")).toBeTruthy(),
    );
    expect(sent(calls, "save_tax_settings")?.tax).toMatchObject({
      iva_general_bp: 2150,
      irpf_options_bp: [0, 100, 700],
      irpf_default_bp: 0,
    });
    expect(sent(calls, "save_invoice_settings")?.invoice).toEqual({
      payment_terms_days: null,
      footer_note: "",
    });
  });

  it("refuses wrong rates and days in plain language", async () => {
    const calls = backend();
    render(Ajustes);
    await openSubject(t.taxes);
    const general = await screen.findByLabelText(/^IVA general/);
    await fireEvent.input(general, { target: { value: "121" } });
    await fireEvent.input(screen.getByLabelText(/^Días para pagar/), {
      target: { value: "400" },
    });
    await fireEvent.click(screen.getByRole("button", { name: t.saveTaxes }));
    await waitFor(() => expect(document.activeElement).toBe(general));
    expect(screen.getByText(/debe estar entre 0 % y 100 %/)).toBeTruthy();
    expect(
      screen.getByText(es.errors.specific["payment_terms_days.format"]),
    ).toBeTruthy();
    expect(sent(calls, "save_tax_settings")).toBeUndefined();
  });

  it("changes the text size of the whole app", async () => {
    backend();
    render(Ajustes);
    await fireEvent.click(
      screen.getByRole("radio", { name: t.textSizes.grande }),
    );
    expect(getTextSize()).toBe("grande");
    expect(document.documentElement.dataset.textSize).toBe("grande");
    expect(localStorage.getItem("opendocx.textSize")).toBe("grande");
  });

  it("sets a PIN, shows the recovery code once and sets the auto-lock", async () => {
    const calls = backend();
    render(Ajustes);
    await openSubject(t.lockTitle);
    expect(screen.getByText(t.lockOff)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: t.setPin }));
    await fireEvent.input(screen.getByLabelText(/^PIN nuevo/), {
      target: { value: "4826" },
    });
    await fireEvent.input(screen.getByLabelText(/^Repite el PIN/), {
      target: { value: "4827" },
    });
    await fireEvent.click(screen.getByRole("button", { name: t.setPin }));
    expect(screen.getByText(t.pinMismatch)).toBeTruthy();
    expect(document.activeElement).toBe(
      screen.getByLabelText(/^Repite el PIN/),
    );

    await fireEvent.input(screen.getByLabelText(/^Repite el PIN/), {
      target: { value: "4826" },
    });
    await fireEvent.click(screen.getByRole("button", { name: t.setPin }));
    const dialog = await screen.findByRole("dialog", { name: t.recoveryTitle });
    expect(dialog.textContent).toContain("ABCD-2345-EFGH");
    expect(sent(calls, "set_pin")).toEqual({ current: null, pin: "4826" });
    await fireEvent.click(screen.getByRole("button", { name: t.recoveryDone }));
    expect(screen.queryByText("ABCD-2345-EFGH")).toBeNull();

    expect(screen.getByText(t.lockOn)).toBeTruthy();
    await fireEvent.click(
      screen.getByRole("radio", { name: t.autoLockOptions[15] }),
    );
    await waitFor(() =>
      expect(sent(calls, "set_auto_lock")).toEqual({ minutes: 15 }),
    );
    expect(appLock.autoLockMin).toBe(15);
  });

  it("continues an invoice series started outside opendocx", async () => {
    const calls = backend();
    render(Ajustes);
    await openSubject(t.numberingTitle);
    expect(await screen.findByText(/La próxima factura será la 2026-001/)).toBeTruthy();
    expect(screen.getByText(/La próxima factura rectificativa será la R-2026-004/)).toBeTruthy();
    expect(screen.getByText(t.numberingLocked)).toBeTruthy();

    const number = document.querySelector<HTMLInputElement>('[name="last_number"]')!;
    const form = number.form!;
    const save = [...form.querySelectorAll("button")].find((b) =>
      b.textContent?.includes(t.numberingSave),
    )!;
    await fireEvent.click(save);
    expect(document.activeElement).toBe(number);

    await fireEvent.input(number, { target: { value: "12" } });
    await fireEvent.input(form.querySelector('[name="last_issue_date"]')!, {
      target: { value: "2026-03-01" },
    });
    await fireEvent.click(save);
    expect(await screen.findByText(/no puede ser menor que el que ya guardaste/)).toBeTruthy();

    await fireEvent.input(number, { target: { value: "45" } });
    await fireEvent.click(save);
    expect(await screen.findByText(/La próxima factura será la 2026-046/)).toBeTruthy();
    expect(calls.filter(([c]) => c === "set_series_start").at(-1)?.[1]).toEqual({
      kind: "factura",
      lastNumber: 45,
      lastIssueDate: "2026-03-01",
    });
  });

  it("asks for the current PIN to change or remove it", async () => {
    backend();
    appLock.enabled = true;
    render(Ajustes);
    await openSubject(t.lockTitle);
    await fireEvent.click(screen.getByRole("button", { name: t.changePin }));
    await fireEvent.input(screen.getByLabelText(/^PIN nuevo/), {
      target: { value: "1111" },
    });
    await fireEvent.input(screen.getByLabelText(/^Repite el PIN/), {
      target: { value: "1111" },
    });
    await fireEvent.click(screen.getByRole("button", { name: t.setPin }));
    const current = document.querySelector<HTMLInputElement>(
      '[name="current_pin"]',
    )!;
    expect(document.activeElement).toBe(current);

    await fireEvent.input(current, { target: { value: "0000" } });
    await fireEvent.click(screen.getByRole("button", { name: t.setPin }));
    expect(
      await screen.findByText(/PIN incorrecto\. Intentos que quedan: 4/),
    ).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: es.ui.cancel }));
    await fireEvent.click(screen.getByRole("button", { name: t.removePin }));
    const dialog = await screen.findByRole("dialog", { name: t.removePin });
    await fireEvent.input(
      dialog.querySelector('[name="remove_current_pin"]')!,
      {
        target: { value: "4826" },
      },
    );
    const confirm = [...dialog.querySelectorAll("button")].find(
      (b) => b.textContent?.trim() === t.removePin,
    );
    await fireEvent.click(confirm!);
    await waitFor(() => expect(appLock.enabled).toBe(false));
  });

  it("shows the output folder and warns when it syncs with Google", async () => {
    const calls = backend();
    render(Ajustes);
    await openSubject(t.folderTitle);
    expect(await screen.findByText("G:\\Mi unidad\\opendocx")).toBeTruthy();
    expect(screen.getByText(t.folderDrive)).toBeTruthy();
    expect(screen.getByText(t.folderProposed)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: t.changeFolder }));
    expect(await screen.findByText("D:\\Trabajo")).toBeTruthy();
    expect(screen.queryByText(t.folderDrive)).toBeNull();
    expect(screen.getByRole("button", { name: t.resetFolder })).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: t.openFolder }));
    await waitFor(() => expect(sent(calls, "open_output_folder")).toBeTruthy());
  });

  it("exports all the data after warning that the files are not encrypted", async () => {
    const calls = backend();
    exportFolder = { path: "D:\\Trabajo", google_drive: false };
    render(Ajustes);
    await openSubject(t.privacy);
    expect(await screen.findByText(t.exportWarning)).toBeTruthy();
    await fireEvent.click(screen.getByRole("button", { name: t.exportButton }));
    await screen.findByText(t.exportDone.replace("{ruta}", "D:\\Trabajo\\opendocx-datos-2026-03-10"));
    expect(sent(calls, "export_all_data")).toBeTruthy();
  });

  it("asks before exporting into a Google Drive folder", async () => {
    const calls = backend();
    exportFolder = { path: "C:\\Users\\ana\\Mi unidad", google_drive: true };
    render(Ajustes);
    await openSubject(t.privacy);
    await fireEvent.click(await screen.findByRole("button", { name: t.exportButton }));
    expect((await screen.findByRole("alert")).textContent).toContain(t.exportDrive);
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByRole("button", { name: t.exportDriveNo })),
    );
    expect(sent(calls, "export_all_data")).toBeFalsy();
    await fireEvent.click(screen.getByRole("button", { name: t.exportDriveNo }));
    expect(sent(calls, "export_all_data")).toBeFalsy();

    await fireEvent.click(screen.getByRole("button", { name: t.exportButton }));
    await fireEvent.click(await screen.findByRole("button", { name: t.exportDriveYes }));
    await waitFor(() => expect(sent(calls, "export_all_data")).toBeTruthy());
  });
});
