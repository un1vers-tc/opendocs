import { describe, expect, it } from "vitest";
import { newDocument, parseOdoc, serialize } from "./odoc";
import { FONTS } from "./setup";

describe("opening a crafted .odoc", () => {
  it("keeps only the fonts, sizes, links and layouts the editor offers", () => {
    const doc = newDocument("x");
    const text = (marks: unknown[]) => ({ type: "text", text: "t", marks });
    doc.content = {
      type: "doc",
      content: [
        {
          type: "paragraph",
          attrs: { textAlign: "center;background:url(https://example.org/x)", lineHeight: "9; color: red", indent: 99 },
          content: [
            text([{ type: "textStyle", attrs: { fontFamily: "x; background:url(https://example.org/y)", fontSize: "1e9px" } }]),
            text([{ type: "textStyle", attrs: { fontFamily: '"Liberation Serif", serif', fontSize: "16px" } }]),
            text([{ type: "link", attrs: { href: "javascript:alert(1)" } }, { type: "bold" }, { type: "evil" }]),
            text([{ type: "link", attrs: { href: " https://example.org ", target: "_top", class: "x" } }]),
          ] as never,
        },
        { type: "heading", attrs: { level: 7, textAlign: "justify", lineHeight: "1.5", indent: 2 } },
      ],
    };
    const [para, heading] = parseOdoc(serialize(doc)).content.content ?? [];
    expect(para?.attrs).toEqual({ textAlign: null, lineHeight: null, indent: 8 });
    const marks = para?.content?.map((t) => t.marks);
    expect(marks).toEqual([
      undefined,
      [{ type: "textStyle", attrs: { fontFamily: FONTS[1]!.stack, fontSize: "12pt" } }],
      [{ type: "bold" }],
      [{ type: "link", attrs: { href: "https://example.org" } }],
    ]);
    expect(heading?.attrs).toEqual({ level: 3, textAlign: "justify", lineHeight: "1.5", indent: 2 });
  });
});
