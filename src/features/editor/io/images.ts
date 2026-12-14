/** Embedded images of editor documents (`data:image/…;base64,…` only). */

export type ImageType = "png" | "jpg" | "gif" | "webp";

export interface EmbeddedImage {
  type: ImageType;
  bytes: Uint8Array;
  /** Size in pixels, if the header could be read. */
  width: number;
  height: number;
}

const DATA_IMAGE = /^data:image\/(png|jpe?g|gif|webp);base64,([A-Za-z0-9+/=\s]+)$/;

function decodeBase64(text: string): Uint8Array | null {
  try {
    const binary = atob(text.replace(/\s+/g, ""));
    const out = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) out[i] = binary.charCodeAt(i);
    return out;
  } catch {
    return null;
  }
}

const u16be = (b: Uint8Array, i: number) => ((b[i] ?? 0) << 8) | (b[i + 1] ?? 0);
const u16le = (b: Uint8Array, i: number) => (b[i] ?? 0) | ((b[i + 1] ?? 0) << 8);
const u24le = (b: Uint8Array, i: number) => u16le(b, i) | ((b[i + 2] ?? 0) << 16);
const u32be = (b: Uint8Array, i: number) => u16be(b, i) * 65536 + u16be(b, i + 2);
const ascii = (b: Uint8Array, from: number, to: number) => String.fromCharCode(...b.subarray(from, to));

/** Type and pixel size from the file header; `null` if it is not an image we know. */
export function imageHeader(b: Uint8Array): { type: ImageType; width: number; height: number } | null {
  if (b.length >= 24 && b[0] === 0x89 && ascii(b, 1, 4) === "PNG") {
    return { type: "png", width: u32be(b, 16), height: u32be(b, 20) };
  }
  if (b.length >= 10 && (ascii(b, 0, 6) === "GIF87a" || ascii(b, 0, 6) === "GIF89a")) {
    return { type: "gif", width: u16le(b, 6), height: u16le(b, 8) };
  }
  if (b.length >= 30 && ascii(b, 0, 4) === "RIFF" && ascii(b, 8, 12) === "WEBP") {
    const kind = ascii(b, 12, 16);
    if (kind === "VP8X") return { type: "webp", width: u24le(b, 24) + 1, height: u24le(b, 27) + 1 };
    if (kind === "VP8L") {
      const bits = (b[21] ?? 0) | ((b[22] ?? 0) << 8) | ((b[23] ?? 0) << 16) | ((b[24] ?? 0) << 24);
      return { type: "webp", width: (bits & 0x3fff) + 1, height: ((bits >>> 14) & 0x3fff) + 1 };
    }
    return { type: "webp", width: u16le(b, 26) & 0x3fff, height: u16le(b, 28) & 0x3fff };
  }
  if (b.length >= 4 && b[0] === 0xff && b[1] === 0xd8) {
    // JPEG: walk the segments up to a start-of-frame marker.
    let i = 2;
    while (i + 9 < b.length) {
      if (b[i] !== 0xff) return null;
      const marker = b[i + 1] ?? 0;
      const length = u16be(b, i + 2);
      const sof = marker >= 0xc0 && marker <= 0xcf && marker !== 0xc4 && marker !== 0xc8 && marker !== 0xcc;
      if (sof) return { type: "jpg", width: u16be(b, i + 7), height: u16be(b, i + 5) };
      i += 2 + length;
    }
    return { type: "jpg", width: 0, height: 0 };
  }
  return null;
}

/** The bytes of an embedded image whose content matches a known type. */
export function decodeDataImage(src: unknown): EmbeddedImage | null {
  if (typeof src !== "string") return null;
  const match = DATA_IMAGE.exec(src);
  if (!match?.[2]) return null;
  const bytes = decodeBase64(match[2]);
  const header = bytes ? imageHeader(bytes) : null;
  if (!bytes || !header) return null;
  return { ...header, bytes };
}

/** Width × height scaled down to fit `maxWidth`, keeping the proportions. */
export function displaySize(
  image: { width: number; height: number },
  wantedWidth: number | null,
  maxWidth: number,
): { width: number; height: number } {
  const natural = image.width > 0 && image.height > 0 ? image : { width: 300, height: 200 };
  const width = Math.max(8, Math.min(wantedWidth && wantedWidth > 0 ? wantedWidth : natural.width, maxWidth));
  return { width: Math.round(width), height: Math.max(1, Math.round((width * natural.height) / natural.width)) };
}
