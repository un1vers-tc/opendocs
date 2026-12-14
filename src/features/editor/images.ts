/**
 * Pictures inserted into a document: they are embedded as `data:` URLs (the
 * document never loads anything from the network). Big photos are drawn again
 * at most 1600 px wide, so autosave stays quick; WebP becomes PNG, which Word
 * reads. GIFs become a still PNG (their first frame): an animation cannot be
 * paused and ignores reduced motion, and Word and the PDF show only that frame.
 */
import { fitInside } from "../../lib/image";
import { cleanImageSrc } from "./io/images";

export const MAX_IMAGE_BYTES = 15 * 1024 * 1024;
export const IMAGE_TYPES = ["image/png", "image/jpeg", "image/gif", "image/webp"] as const;
export const MAX_SIDE_PX = 1600;

export type ImageProblem = "badType" | "tooBig";

export function imageProblem(file: { type: string; size: number }): ImageProblem | null {
  if (!(IMAGE_TYPES as readonly string[]).includes(file.type)) return "badType";
  if (file.size > MAX_IMAGE_BYTES) return "tooBig";
  return null;
}

/** The file as a `data:` URL, without photo metadata (EXIF, GPS…). */
function readAsDataUrl(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(cleanImageSrc(String(reader.result)) ?? String(reader.result));
    reader.onerror = () => reject(reader.error ?? new Error("read"));
    reader.readAsDataURL(file);
  });
}

/** The picture as a `data:` URL, smaller if it is very big. */
export async function imageDataUrl(file: File): Promise<string> {
  if (typeof createImageBitmap !== "function") return readAsDataUrl(file);
  try {
    const bitmap = await createImageBitmap(file);
    const big = bitmap.width > MAX_SIDE_PX || bitmap.height > MAX_SIDE_PX;
    if (!big && file.type !== "image/webp" && file.type !== "image/gif") {
      bitmap.close();
      return readAsDataUrl(file);
    }
    const size = fitInside(bitmap.width, bitmap.height, MAX_SIDE_PX, MAX_SIDE_PX);
    const canvas = document.createElement("canvas");
    canvas.width = size.width;
    canvas.height = size.height;
    const context = canvas.getContext("2d");
    if (!context) throw new Error("canvas");
    context.drawImage(bitmap, 0, 0, size.width, size.height);
    bitmap.close();
    return file.type === "image/jpeg"
      ? canvas.toDataURL("image/jpeg", 0.9)
      : canvas.toDataURL("image/png");
  } catch {
    return readAsDataUrl(file);
  }
}
