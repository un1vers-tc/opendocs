import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import axe from "axe-core";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { es } from "../../lib/i18n/es";
import { dismiss, getToasts } from "../../lib/ui/toast.svelte";
import QuarterReport, { defaultQuarter } from "./QuarterReport.svelte";

const t = es.facturas.report;
const PATH = "D:\\Mi unidad\\opendocx\\Facturas T1 2025.xlsx";
const messages = () => getToasts().map((toast) => toast.text);

describe("quarterly report", () => {
  beforeEach(() => {
    (globalThis as { isTauri?: boolean }).isTauri = true;
  });
  afterEach(() => {
    clearMocks();
    for (const toast of [...getToasts()]) dismiss(toast.id);
    delete (globalThis as { isTauri?: boolean }).isTauri;
  });

  it("proposes the quarter the gestor asks for", () => {
    expect(defaultQuarter("2026-01-20")).toEqual({ year: 2025, quarter: 4 });
    expect(defaultQuarter("2026-04-02")).toEqual({ year: 2026, quarter: 1 });
    expect(defaultQuarter("2026-05-15")).toEqual({ year: 2026, quarter: 2 });
    expect(defaultQuarter("2026-12-10")).toEqual({ year: 2026, quarter: 4 });
  });

  it("saves the chosen quarter and announces the path", async () => {
    const calls: unknown[] = [];
    mockIPC((command, args) => {
      calls.push([command, args]);
      if (command === "export_quarter") return PATH;
      if (command === "open_output_folder") return null;
      throw { code: "unknown" };
    });
    render(QuarterReport);
    const lastYear = new Date().getFullYear() - 1;

    expect(screen.getByRole("heading", { name: t.title })).toBeTruthy();
    expect(screen.getByRole("group", { name: t.quarter })).toBeTruthy();
    expect(screen.getAllByRole("radio")).toHaveLength(4);
    expect(screen.queryByRole("button", { name: es.saved.folder })).toBeNull();

    await fireEvent.change(screen.getByLabelText(t.year), { target: { value: String(lastYear) } });
    await fireEvent.click(screen.getByLabelText(t.quarters[1]));
    await fireEvent.click(screen.getByRole("button", { name: t.save }));

    await waitFor(() => expect(messages()).toContain(t.saved.replace("{ruta}", PATH)));
    expect(calls).toContainEqual(["export_quarter", { year: lastYear, quarter: 1 }]);

    await fireEvent.click(await screen.findByRole("button", { name: es.saved.folder }));
    await waitFor(() => expect(calls.at(-1)).toEqual(["open_output_folder", {}]));

    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false }, region: { enabled: false } },
    });
    expect(results.violations.map((v) => v.id)).toEqual([]);
  });

  it("explains failures in plain words", async () => {
    mockIPC(() => {
      throw { code: "io" };
    });
    render(QuarterReport);
    await fireEvent.click(screen.getByRole("button", { name: t.save }));
    await waitFor(() => expect(messages()).toContain(es.errors.codes.io));
  });
});
