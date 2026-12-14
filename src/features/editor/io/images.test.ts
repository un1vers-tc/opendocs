import PizZip from "pizzip";
import { describe, expect, it } from "vitest";
import { buildDocx } from "./docx";
import { buildHtml } from "./html";
import { cleanContentImages, cleanImageSrc, imageHeader, stripImageMetadata } from "./images";
import { newDocument } from "../odoc";

const enc = (text: string) => [...new TextEncoder().encode(text)];
const SECRET = "Calle Inventada 1"; // invented place in the photo's EXIF
const contains = (bytes: Uint8Array, text: string) => new TextDecoder("latin1").decode(bytes).includes(text);
const base64 = (bytes: Uint8Array) => btoa(String.fromCharCode(...bytes));

/** A tiny JPEG with JFIF, EXIF (orientation 6 + a description), a comment, and the image data. */
function photo(): Uint8Array {
  const description = [...enc(SECRET), 0]; // 18 bytes
  const tiff = [
    ...enc("II"), 42, 0, 8, 0, 0, 0,
    2, 0,
    0x12, 0x01, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, // Orientation = 6
    0x0e, 0x01, 2, 0, description.length, 0, 0, 0, 38, 0, 0, 0, // ImageDescription
    0, 0, 0, 0,
    ...description,
  ];
  const exif = [...enc("Exif"), 0, 0, ...tiff];
  const comment = enc("Hecho en casa");
  return new Uint8Array([
    0xff, 0xd8,
    0xff, 0xe0, 0, 16, ...enc("JFIF"), 0, 1, 1, 0, 0, 1, 0, 1, 0, 0,
    0xff, 0xe1, 0, exif.length + 2, ...exif,
    0xff, 0xfe, 0, comment.length + 2, ...comment,
    0xff, 0xc0, 0, 17, 8, 0, 16, 0, 32, 3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1,
    0xff, 0xda, 0, 12, 3, 1, 0, 2, 0x11, 3, 0x11, 0, 0x3f, 0, 0x12, 0x34,
    0xff, 0xd9,
  ]);
}

function chunk(type: string, data: number[]): number[] {
  const n = data.length;
  return [(n >>> 24) & 255, (n >>> 16) & 255, (n >>> 8) & 255, n & 255, ...enc(type), ...data, 0, 0, 0, 0];
}

describe("photo metadata", () => {
  it("drops EXIF, comments and GPS from a JPEG but keeps its orientation and pixels", () => {
    const original = photo();
    const clean = stripImageMetadata(original);
    expect(contains(clean, SECRET)).toBe(false);
    expect(contains(clean, "Hecho en casa")).toBe(false);
    expect(contains(clean, "JFIF")).toBe(true);
    expect(imageHeader(clean)).toEqual({ type: "jpg", width: 32, height: 16 });
    // Only the orientation is left, so the photo is not shown on its side.
    expect(contains(clean, "Exif")).toBe(true);
    expect([...clean].join(",")).toContain([0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6].join(","));
    expect([...clean.slice(-16)]).toEqual([...original.slice(-16)]);
    // Clean images are left alone.
    expect(stripImageMetadata(clean)).toBe(clean);
  });

  it("drops text and EXIF chunks from PNG, EXIF and XMP from WebP, comments from GIF", () => {
    const ihdr = [0, 0, 0, 2, 0, 0, 0, 3, 8, 6, 0, 0, 0];
    const png = new Uint8Array([
      0x89, ...enc("PNG"), 13, 10, 26, 10,
      ...chunk("IHDR", ihdr),
      ...chunk("tEXt", [...enc("Location"), 0, ...enc(SECRET)]),
      ...chunk("eXIf", enc(SECRET)),
      ...chunk("IDAT", [1, 2, 3]),
      ...chunk("IEND", []),
    ]);
    const cleanPng = stripImageMetadata(png);
    expect(contains(cleanPng, SECRET)).toBe(false);
    expect(contains(cleanPng, "IDAT")).toBe(true);
    expect(imageHeader(cleanPng)).toEqual({ type: "png", width: 2, height: 3 });

    const le = (n: number) => [n & 255, (n >>> 8) & 255, (n >>> 16) & 255, (n >>> 24) & 255];
    const body = [
      ...enc("WEBP"),
      ...enc("VP8X"), ...le(10), 0x1c, 0, 0, 0, 1, 0, 0, 2, 0, 0,
      ...enc("VP8L"), ...le(5), 0x2f, 1, 0x40, 0, 0, 0,
      ...enc("EXIF"), ...le(17), ...enc(SECRET.slice(0, 17)), 0,
      ...enc("XMP "), ...le(4), ...enc("<x/>"),
    ];
    const webp = new Uint8Array([...enc("RIFF"), ...le(body.length), ...body]);
    const cleanWebp = stripImageMetadata(webp);
    expect(contains(cleanWebp, "Calle")).toBe(false);
    expect(contains(cleanWebp, "XMP")).toBe(false);
    expect(cleanWebp[20]).toBe(0x10); // only the alpha flag is left
    expect(new DataView(cleanWebp.buffer).getUint32(4, true)).toBe(cleanWebp.length - 8);

    const gif = new Uint8Array([
      ...enc("GIF89a"), 1, 0, 1, 0, 0, 0, 0,
      0x21, 0xfe, 13, ...enc("Hecho en casa"), 0,
      0x21, 0xff, 11, ...enc("XMP DataXMP"), 3, ...enc("abc"), 0,
      0x21, 0xff, 11, ...enc("NETSCAPE2.0"), 3, 1, 0, 0, 0,
      0x2c, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 0x4c, 1, 0,
      0x3b,
    ]);
    const cleanGif = stripImageMetadata(gif);
    expect(contains(cleanGif, "Hecho en casa")).toBe(false);
    expect(contains(cleanGif, "XMP")).toBe(false);
    expect(contains(cleanGif, "NETSCAPE2.0")).toBe(true); // the loop count stays
    expect(cleanGif.at(-1)).toBe(0x3b);
  });

  it("leaves no metadata in imported content, .docx and HTML exports", async () => {
    const src = `data:image/jpeg;base64,${base64(photo())}`;
    const cleanSrc = cleanImageSrc(src)!;
    expect(atob(cleanSrc.split(",")[1]!)).not.toContain(SECRET);
    expect(cleanImageSrc(cleanSrc)).toBe(cleanSrc);

    const doc = newDocument("Fotos");
    doc.content = { type: "doc", content: [{ type: "image", attrs: { src, alt: "Patio" } }] };
    expect(JSON.stringify(cleanContentImages(doc.content))).toContain(cleanSrc);

    const zip = new PizZip(await buildDocx(doc));
    const media = Object.keys(zip.files).filter((name) => name.startsWith("word/media/"));
    expect(media).toHaveLength(1);
    expect(contains(zip.file(media[0]!)!.asUint8Array(), SECRET)).toBe(false);
    expect(buildHtml(doc)).toContain(cleanSrc);
  });

  it("marks an image without alternative text as decorative in Word", async () => {
    const doc = newDocument("Fotos");
    const src = `data:image/jpeg;base64,${base64(photo())}`;
    doc.content = { type: "doc", content: [{ type: "image", attrs: { src, alt: "" } }] };
    const body = new PizZip(await buildDocx(doc)).file("word/document.xml")!.asText();
    expect(body).toContain("adec:decorative");
    expect(body).not.toContain('name="Imagen"');
  });
});
