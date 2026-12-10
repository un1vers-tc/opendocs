import { describe, expect, it } from "vitest";
import { formatMilli, formatPercent, parseCents, parseMilli } from "./numbers";

describe("parseCents", () => {
  it.each([
    ["15,50", 1550],
    ["15,5", 1550],
    ["15", 1500],
    ["15.50", 1550],
    ["1.500", 150000],
    ["1.234,56", 123456],
    ["1,234.56", 123456],
    ["12.345.678", 1234567800],
    [" 47,50 € ", 4750],
    ["0,05", 5],
    [",5", 50],
    ["-10", -1000],
    ["−3,20", -320],
    ["0", 0],
  ])("%s → %i", (input, cents) => {
    expect(parseCents(input)).toEqual({ ok: true, value: cents });
  });

  it.each([
    ["", "empty"],
    ["  ", "empty"],
    ["abc", "number_format"],
    ["1,2,3", "number_format"],
    ["1.2.3", "number_format"],
    ["12.34,5", "number_format"],
    ["15,505", "too_many_decimals"],
    ["99999999999999999", "amount_out_of_range"],
    ["-", "number_format"],
  ])("%s is refused (%s)", (input, error) => {
    expect(parseCents(input)).toEqual({ ok: false, error });
  });
});

describe("quantities", () => {
  it("keeps three decimals", () => {
    expect(parseMilli("12,5")).toEqual({ ok: true, value: 12500 });
    expect(parseMilli("0,125")).toEqual({ ok: true, value: 125 });
    expect(parseMilli("0,1255")).toEqual({ ok: false, error: "too_many_decimals" });
  });

  it.each([
    [12500, "12,5"],
    [1000, "1"],
    [125, "0,125"],
    [1234567, "1.234,567"],
    [-2000, "-2"],
  ])("%i → %s", (milli, text) => {
    expect(formatMilli(milli)).toBe(text);
    expect(parseMilli(text)).toEqual({ ok: true, value: milli });
  });
});

it("formats rates as percentages", () => {
  expect([2100, 1000, 1050, 0, 1500, 100].map(formatPercent)).toEqual([
    "21",
    "10",
    "10,5",
    "0",
    "15",
    "1",
  ]);
});
