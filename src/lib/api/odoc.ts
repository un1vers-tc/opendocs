/**
 * Files of «Word y Excel»: `.odoc` documents of the editor and `.ohoja`
 * spreadsheets share these commands (open, save, recent list, backups;
 * src-tauri/src/odoc.rs). The JSON's `format` tells them apart.
 */
import { call } from "./client";

/** True for a spreadsheet file (`.ohoja`), false for a document (`.odoc`). */
export const isSheetPath = (path: string): boolean => /\.ohoja$/i.test(path);

export interface RecentDoc {
  path: string;
  title: string;
  opened_ms: number;
}

/** A document read from disk: its path and its JSON text. */
export interface OdocFile {
  path: string;
  content: string;
}

/** How «Abrir documento…» works on this device. */
export interface DocFolder {
  /** Computers: the system file dialog opens documents from anywhere. */
  picker: boolean;
  /** Phones: every document of the output folder, last changed first (`opened_ms` = last change). */
  docs: RecentDoc[];
}

export const recentDocs = () => call<RecentDoc[]>("odoc_recent");
/** «Todos mis documentos» on phones; on computers `picker` is true and the list empty. */
export const docFolder = () => call<DocFolder>("odoc_folder");
export const forgetDoc = (path: string) => call<void>("odoc_forget", { path });
/** Creates the file in the output folder (so autosave works at once). */
export const createDoc = (content: string) => call<RecentDoc>("odoc_create", { content });
/** Null when the user closes the file picker. */
export const openDocDialog = () => call<OdocFile | null>("odoc_open");
/** Opens a document of the recent list or of «Todos mis documentos». */
export const openRecentDoc = (path: string) => call<OdocFile>("odoc_open_recent", { path });
export const saveDoc = (path: string, content: string) => call<void>("odoc_save", { path, content });
/** Null when the user cancels the dialog. Phones save a copy in the output folder. */
export const saveDocAs = (content: string) => call<RecentDoc | null>("odoc_save_as", { content });
/**
 * Keeps an automatic copy (at most one every 5 minutes, the last 10); true if
 * written. `force` writes one now (before a copy is brought back, or when a
 * save failed).
 */
export const backupDoc = (content: string, force = false) => call<boolean>("odoc_backup", { content, force });
/** Times (ms) of the automatic copies of a document, newest first. */
export const docBackups = (id: string) => call<number[]>("odoc_backups", { id });
/** The JSON text of one automatic copy. */
export const readDocBackup = (id: string, atMs: number) =>
  call<string>("odoc_read_backup", { id, atMs });
/** Name written in the header of a class paper ("" if never set). */
export const authorName = () => call<string>("odoc_author");
export const setAuthorName = (name: string) => call<void>("odoc_set_author", { name });
