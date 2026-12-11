/** Output folder for exported PDF and .docx files (src-tauri/src/files.rs). */
import { call } from "./client";

export interface OutputFolder {
  path: string;
  /** The user chose it; otherwise it is the proposed one. */
  chosen: boolean;
  /** Inside a Google Drive folder: Google keeps a copy. */
  google_drive: boolean;
}

export const outputFolder = () => call<OutputFolder>("output_folder");
/** Null when the user closes the folder picker. */
export const chooseOutputFolder = () => call<OutputFolder | null>("choose_output_folder");
export const resetOutputFolder = () => call<OutputFolder>("reset_output_folder");
export const openOutputFolder = () => call<void>("open_output_folder");

/** Writes every piece of data into a new folder of the output folder; returns its path. */
export interface ExportFolder {
  path: string;
  /** Google Drive keeps a copy of this folder. */
  google_drive: boolean;
}
/** Asks where to put the full data export; null if the user closes the picker. */
export const chooseExportFolder = () => call<ExportFolder | null>("choose_export_folder");
/** Exports everything into the folder chosen last; returns the new folder. */
export const exportAllData = () => call<string>("export_all_data");

/** Stores the logo (PNG bytes) and returns its hash for `Issuer.logo_blob`. */
export const storeLogo = (bytes: Uint8Array) => call<string>("store_logo", { bytes: Array.from(bytes) });
/** Bytes of a stored file (the logo). */
export const readBlob = async (hash: string) =>
  new Uint8Array(await call<ArrayBuffer | number[]>("read_blob", { hash }));

/** Saves the quarterly report of issued invoices (.xlsx) and returns its path. */
export const exportQuarter = (year: number, quarter: number) =>
  call<string>("export_quarter", { year, quarter });
