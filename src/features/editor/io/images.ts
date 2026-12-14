/**
 * Embedded images of editor documents (`data:image/…;base64,…` only).
 *
 * Photo metadata (EXIF: GPS position, camera, date; XMP; IPTC; comments) is
 * removed from every image that enters a document or leaves it in an export
 * (GDPR data minimisation). Only the JPEG orientation is kept, so photos taken
 * with the phone on its side are not shown rotated. The pixels are not touched.
 */
import type { JSONContent } from "@tiptap/core";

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

// ------------------------------------------------------------ metadata

const u32le = (b: Uint8Array, i: number) => u16le(b, i) + u16le(b, i + 2) * 65536;

function concat(parts: Uint8Array[]): Uint8Array {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const part of parts) {
    out.set(part, at);
    at += part.length;
  }
  return out;
}

/** The orientation (1–8) in a JPEG APP1 Exif segment's data, or null. */
function exifOrientation(data: Uint8Array): number | null {
  if (ascii(data, 0, 6) !== "Exif\0\0") return null;
  const tiff = data.subarray(6);
  const little = ascii(tiff, 0, 2) === "II";
  if (!little && ascii(tiff, 0, 2) !== "MM") return null;
  const u16 = (i: number) => (little ? u16le(tiff, i) : u16be(tiff, i));
  const u32 = (i: number) => (little ? u32le(tiff, i) : u32be(tiff, i));
  const ifd = u32(4);
  if (ifd + 2 > tiff.length) return null;
  const count = u16(ifd);
  for (let n = 0; n < count; n++) {
    const entry = ifd + 2 + n * 12;
    if (entry + 12 > tiff.length) return null;
    if (u16(entry) === 0x0112 && u16(entry + 2) === 3) {
      const value = u16(entry + 8);
      return value >= 1 && value <= 8 ? value : null;
    }
  }
  return null;
}

/** An APP1 Exif segment that only says the orientation. */
function orientationSegment(value: number): Uint8Array {
  // prettier-ignore
  return new Uint8Array([
    0xff, 0xe1, 0, 34, // APP1, length
    0x45, 0x78, 0x69, 0x66, 0, 0, // "Exif\0\0"
    0x4d, 0x4d, 0, 42, 0, 0, 0, 8, // big-endian TIFF header, IFD0 at 8
    0, 1, // one entry
    0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, value, 0, 0, // Orientation, SHORT, 1, value
    0, 0, 0, 0, // no next IFD
  ]);
}

/**
 * JPEG: drops APP1 (Exif, XMP), APP3–APP13 (IPTC…), APP15, comments and APP2
 * other than the colour profile. Keeps APP0 (JFIF), the ICC profile, APP14
 * (Adobe colours) and everything from the image data on.
 */
function stripJpeg(b: Uint8Array): Uint8Array | null {
  const parts: Uint8Array[] = [b.subarray(0, 2)];
  let changed = false;
  let i = 2;
  while (i < b.length) {
    if (b[i] !== 0xff) return null;
    const marker = b[i + 1] ?? 0;
    if (marker === 0xff) {
      i++; // fill byte
      continue;
    }
    if (marker === 0xda || marker === 0xd9) {
      parts.push(b.subarray(i)); // image data (and the end)
      break;
    }
    if (marker === 0x01 || (marker >= 0xd0 && marker <= 0xd7)) {
      parts.push(b.subarray(i, i + 2));
      i += 2;
      continue;
    }
    const length = u16be(b, i + 2);
    const end = i + 2 + length;
    if (length < 2 || end > b.length) return null;
    const data = b.subarray(i + 4, end);
    const app2Icc = marker === 0xe2 && ascii(data, 0, 12) === "ICC_PROFILE\0";
    const drop = marker === 0xfe || (marker >= 0xe1 && marker <= 0xef && marker !== 0xee && !app2Icc);
    const orientation = marker === 0xe1 ? exifOrientation(data) : null;
    const minimal = orientation ? orientationSegment(orientation) : null;
    const segment = b.subarray(i, end);
    if (minimal && segment.length === minimal.length && segment.every((v, k) => v === minimal[k])) {
      parts.push(segment); // already only the orientation
    } else if (drop) {
      changed = true;
      if (minimal && orientation !== 1) parts.push(minimal);
    } else {
      parts.push(segment);
    }
    i = end;
  }
  return changed ? concat(parts) : b;
}

const PNG_TEXT = new Set(["tEXt", "zTXt", "iTXt", "eXIf", "tIME"]);

/** PNG: drops the text, EXIF and time chunks. */
function stripPng(b: Uint8Array): Uint8Array | null {
  const parts: Uint8Array[] = [b.subarray(0, 8)];
  let changed = false;
  let i = 8;
  while (i + 12 <= b.length) {
    const end = i + 12 + u32be(b, i);
    if (end > b.length) return null;
    const type = ascii(b, i + 4, i + 8);
    if (PNG_TEXT.has(type)) changed = true;
    else parts.push(b.subarray(i, end));
    i = end;
    if (type === "IEND") break;
  }
  return changed ? concat(parts) : b;
}

/** WebP: drops the EXIF and XMP chunks and their flags. */
function stripWebp(b: Uint8Array): Uint8Array | null {
  const parts: Uint8Array[] = [];
  let changed = false;
  let i = 12;
  while (i + 8 <= b.length) {
    const size = u32le(b, i + 4);
    const end = i + 8 + size + (size % 2);
    if (i + 8 + size > b.length) return null;
    const type = ascii(b, i, i + 4);
    if (type === "EXIF" || type === "XMP ") changed = true;
    else parts.push(b.subarray(i, Math.min(end, b.length)));
    i = end;
  }
  if (!changed) return b;
  const body = concat(parts);
  for (let at = 0; at + 9 <= body.length; ) {
    const size = u32le(body, at + 4);
    if (ascii(body, at, at + 4) === "VP8X") body[at + 8] = (body[at + 8] ?? 0) & ~0x0c;
    at += 8 + size + (size % 2);
  }
  const header = new Uint8Array(12);
  header.set(b.subarray(0, 12));
  new DataView(header.buffer).setUint32(4, body.length + 4, true);
  return concat([header, body]);
}

/** GIF: drops comments and application blocks other than the loop count. */
function stripGif(b: Uint8Array): Uint8Array | null {
  let i = 13;
  const flags = b[10] ?? 0;
  if (flags & 0x80) i += 3 * 2 ** ((flags & 0x07) + 1);
  const parts: Uint8Array[] = [b.subarray(0, i)];
  let changed = false;
  /** End of the data sub-blocks that start at `at`. */
  const subBlocks = (at: number): number => {
    while (at < b.length && b[at] !== 0) at += (b[at] ?? 0) + 1;
    return at + 1;
  };
  while (i < b.length) {
    const kind = b[i];
    if (kind === 0x3b) {
      parts.push(b.subarray(i, i + 1));
      break;
    }
    let end: number;
    if (kind === 0x2c) {
      const local = b[i + 9] ?? 0;
      let at = i + 10;
      if (local & 0x80) at += 3 * 2 ** ((local & 0x07) + 1);
      end = subBlocks(at + 1); // after the LZW code size
    } else if (kind === 0x21) {
      end = subBlocks(i + 2);
      const label = b[i + 1];
      const app = label === 0xff ? ascii(b, i + 3, i + 14) : "";
      if (label === 0xfe || (label === 0xff && app !== "NETSCAPE2.0" && app !== "ANIMEXTS1.0")) {
        if (end > b.length) return null;
        changed = true;
        i = end;
        continue;
      }
    } else {
      return null;
    }
    if (end > b.length) return null;
    parts.push(b.subarray(i, end));
    i = end;
  }
  return changed ? concat(parts) : b;
}

/**
 * The image without its metadata (the same array if it had none). An image
 * that cannot be walked through is returned as it is.
 */
export function stripImageMetadata(bytes: Uint8Array): Uint8Array {
  const type = imageHeader(bytes)?.type;
  const out =
    type === "jpg"
      ? stripJpeg(bytes)
      : type === "png"
        ? stripPng(bytes)
        : type === "webp"
          ? stripWebp(bytes)
          : type === "gif"
            ? stripGif(bytes)
            : null;
  return out ?? bytes;
}

function encodeBase64(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i += 0x8000) {
    binary += String.fromCharCode(...bytes.subarray(i, i + 0x8000));
  }
  return btoa(binary);
}

const MIME: Record<ImageType, string> = { png: "image/png", jpg: "image/jpeg", gif: "image/gif", webp: "image/webp" };

/** The bytes of an embedded image whose content matches a known type, without metadata. */
export function decodeDataImage(src: unknown): EmbeddedImage | null {
  if (typeof src !== "string") return null;
  const match = DATA_IMAGE.exec(src);
  if (!match?.[2]) return null;
  const bytes = decodeBase64(match[2]);
  const header = bytes ? imageHeader(bytes) : null;
  if (!bytes || !header) return null;
  return { ...header, bytes: stripImageMetadata(bytes) };
}

/**
 * An embedded image's `data:` URL without metadata (the same text if it had
 * none); null if it is not an embedded image of a known type.
 */
export function cleanImageSrc(src: unknown): string | null {
  if (typeof src !== "string") return null;
  const match = DATA_IMAGE.exec(src);
  const bytes = match?.[2] ? decodeBase64(match[2]) : null;
  const header = bytes ? imageHeader(bytes) : null;
  if (!bytes || !header) return null;
  const clean = stripImageMetadata(bytes);
  return clean === bytes ? src.replace(/\s+/g, "") : `data:${MIME[header.type]};base64,${encodeBase64(clean)}`;
}

/** A copy of the document content whose embedded images carry no metadata. */
export function cleanContentImages(node: JSONContent): JSONContent {
  const out: JSONContent = { ...node };
  if (node.type === "image" && node.attrs) {
    const src = cleanImageSrc(node.attrs.src);
    if (src) out.attrs = { ...node.attrs, src };
  }
  if (node.content) out.content = node.content.map(cleanContentImages);
  return out;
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
