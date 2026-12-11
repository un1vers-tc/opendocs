/**
 * Reading the pairing QR code with the phone's camera, inside the web view
 * (getUserMedia + jsQR). No image leaves the device and no Google service is
 * involved; pasting the text stays as the alternative (WCAG 3.3.8).
 */

/** Why the camera could not be used (keys of `es.sync.scan.problems`). */
export type CameraProblem = "permission" | "no_camera" | "failed";

/** Longest side of the frame given to the decoder (smaller is faster). */
export const MAX_SIDE = 640;
/** Pause between two reads: about five a second is enough for a still screen. */
export const SCAN_EVERY_MS = 200;

/** True when this web view can open a camera at all. */
export function canScan(nav: Navigator | undefined = globalThis.navigator): boolean {
  return typeof nav?.mediaDevices?.getUserMedia === "function";
}

/** True for the text the computer shows in «Vincular móvil». */
export function isPairingCode(text: string): boolean {
  return /^opendocx:\/\/pair\?/i.test(text.trim());
}

/** Turns a getUserMedia failure into a plain reason. */
export function cameraProblem(error: unknown): CameraProblem {
  const name = error instanceof Error || error instanceof DOMException ? error.name : "";
  if (name === "NotAllowedError" || name === "SecurityError") return "permission";
  if (name === "NotFoundError" || name === "OverconstrainedError") return "no_camera";
  return "failed";
}

/** Frame size for the decoder, keeping the aspect ratio. */
export function frameSize(width: number, height: number): { width: number; height: number } {
  const scale = Math.min(1, MAX_SIDE / Math.max(width, height, 1));
  return { width: Math.round(width * scale), height: Math.round(height * scale) };
}
