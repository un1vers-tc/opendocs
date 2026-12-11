/** «Copia de seguridad»: encrypted copy files. The password is never stored. */
import { call } from "./client";

export const MIN_PASSWORD_CHARS = 10;
/** Days after which Ajustes reminds the user to make a copy. */
export const REMIND_AFTER_DAYS = 30;

export interface LastInvoice {
  display_number: string;
  issue_date: string;
}

export interface Manifest {
  created_at: number;
  last_invoice: LastInvoice | null;
  issued_invoices: number;
}

export interface BackupInfo {
  manifest: Manifest;
  /** Issued invoices on this device that the copy does not have. */
  invoices_only_here: number;
}

export interface MergeReport {
  added: number;
  updated: number;
  quarantined: number;
}

export interface RestoreReport {
  manifest: Manifest;
  device_tag: string;
}

export interface SavedBackup {
  path: string;
  google_drive: boolean;
}

/** When the last copy was made (ms), or null if never. */
export const lastBackup = () => call<number | null>("last_backup");
/** Asks where to save, then writes the copy; null if the user closes the dialog. */
export const exportBackup = (password: string) => call<SavedBackup | null>("export_backup", { password });
/** File picker; returns the chosen file name, or null. */
export const chooseBackupFile = () => call<string | null>("choose_backup_file");
export const inspectBackup = (password: string) => call<BackupInfo>("inspect_backup", { password });
export const mergeBackup = (password: string) => call<MergeReport>("merge_backup", { password });
export const restoreBackup = (password: string) => call<RestoreReport>("restore_backup", { password });

/** True when there is no copy or the last one is older than the reminder. */
export function needsReminder(last: number | null, now: number = Date.now()): boolean {
  return last === null || now - last > REMIND_AFTER_DAYS * 24 * 60 * 60 * 1000;
}
