import { beforeEach, expect, it } from "vitest";
import config from "../../../src-tauri/tauri.conf.json";
import { ignoreForeignDrops } from "./drops";

let page: HTMLElement;
let editor: HTMLElement;

beforeEach(() => {
  page = document.createElement("div");
  page.innerHTML = '<p>Texto</p><div contenteditable="true"><b>Documento</b></div>';
  editor = page.querySelector("b")!;
  ignoreForeignDrops(page);
});

/** True when the app stopped it. */
function drag(type: string, on: Element, types: string[]): boolean {
  const event = new Event(type, { bubbles: true, cancelable: true });
  Object.defineProperty(event, "dataTransfer", { value: { types, dropEffect: "copy" } });
  on.dispatchEvent(event);
  return event.defaultPrevented;
}

it("ignores files from other programs, also over the editor", () => {
  for (const type of ["dragover", "drop"]) {
    expect(drag(type, page, ["Files"])).toBe(true);
    expect(drag(type, editor, ["Files"])).toBe(true);
  }
});

it("takes links and text from other programs only in text fields", () => {
  expect(drag("drop", page.querySelector("p")!, ["text/uri-list", "text/plain"])).toBe(true);
  expect(drag("drop", editor, ["text/uri-list", "text/plain"])).toBe(false);
});

it("leaves alone what is dragged inside the app", () => {
  drag("dragstart", editor, []);
  // What Chromium says for a picture of the page.
  expect(drag("drop", editor, ["text/html", "Files"])).toBe(false);
  drag("dragend", editor, []);
  expect(drag("drop", editor, ["Files"])).toBe(true);
});

it("keeps Tauri's own drop handler off (it blocks dragging inside the page on Windows)", () => {
  expect(config.app.windows.every((window) => window.dragDropEnabled === false)).toBe(true);
});
