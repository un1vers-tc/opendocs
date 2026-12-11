import { describe, expect, it } from "vitest";
import type { Document } from "../api/types";
import { invoice } from "./testInvoice";
import { missingFor } from "./templateNeeds";

const all = [
  "tipo", "numero", "fecha", "fecha_operacion", "emisor_nombre", "emisor_nif", "emisor_direccion",
  "emisor_poblacion", "cliente_nombre", "cliente_nif", "cliente_direccion", "cliente_poblacion",
  "lineas", "lineas.descripcion", "lineas.cantidad", "lineas.precio", "lineas.importe", "base",
  "iva_porcentaje", "iva", "irpf", "total", "texto_legal",
];

describe("missingFor", () => {
  it("accepts a template with every tag", () => {
    expect(missingFor(invoice, all)).toEqual([]);
  });

  it("names the mandatory data an invoice would lack", () => {
    const tags = all.filter((tag) => tag !== "cliente_nif" && tag !== "lineas.precio");
    expect(missingFor(invoice, tags)).toEqual(["cliente_nif", "precio"]);
  });

  it("asks only for what applies: no IRPF, no legal text, no operation date", () => {
    const plain: Document = { ...invoice, irpf_bp: 0, legal_text: "", operation_date: null };
    const tags = all.filter((tag) => !["irpf", "texto_legal", "fecha_operacion", "tipo"].includes(tag));
    expect(missingFor(plain, tags)).toEqual([]);
  });

  it("needs {tipo} for anything but an invoice, so a quote is not titled «Factura»", () => {
    const quote: Document = { ...invoice, kind: "presupuesto" };
    expect(missingFor(quote, ["numero"])).toEqual(["tipo"]);
    expect(missingFor({ ...invoice, kind: "rectificativa" }, all.filter((t) => t !== "tipo"))).toEqual([
      "tipo",
    ]);
  });
});
