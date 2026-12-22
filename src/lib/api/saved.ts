/** Open or send a file opendocx has just saved (src-tauri/src/saved.rs). */
import { call } from "./client";

/** Opens it with the system's program for that kind of file. */
export const openSavedFile = (path: string) => call<void>("open_saved_file", { path });
/** Phones: the system share screen (WhatsApp, e-mail…). */
export const shareSavedFile = (path: string, text = "") => call<void>("share_saved_file", { path, text });
/** Computers: shows it in its folder, to drag it into a message. */
export const showSavedFile = (path: string) => call<void>("show_saved_file", { path });

/** «Factura 2026-001.pdf» from its full path (either kind of slash). */
export function fileNameOf(path: string): string {
  return path.split(/[\\/]/).pop() || path;
}

/**
 * «PDF guardado en {ruta}». On phones the folder belongs to the app and no
 * file manager shows it, so only the file name is said.
 */
export function savedMessage(text: string, path: string, phone: boolean): string {
  return text.replace("{ruta}", phone ? fileNameOf(path) : path);
}
