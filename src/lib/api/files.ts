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
