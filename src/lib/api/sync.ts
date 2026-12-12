/** Phone ↔ computer sync and the talonario (commands in src-tauri/src/sync.rs). */
import { call } from "./client";

export interface PairingInfo {
  /** The text the phone pastes (also inside the QR). */
  code: string;
  /** QR code as an SVG drawn by the Rust side. */
  qr_svg: string;
  addresses: string[];
  port: number;
  expires_at: number;
}

export interface PairingDevice {
  device_id: string;
  name: string;
  platform: string;
}

export type PairingPhase = "closed" | "waiting" | "confirm" | "paired" | "expired" | "failed";

export interface PairingStatus {
  phase: PairingPhase;
  device: PairingDevice | null;
  error: string | null;
  expires_at: number | null;
}

export interface DeviceView {
  device_id: string;
  name: string;
  platform: string;
  tag: string;
  paired_at: number;
  last_seen_at: number | null;
  last_sync_at: number | null;
  last_error: string | null;
  holds_talonario: boolean;
  listens: boolean;
  /** Name of the device that restored a copy in its place; no longer synced on its own. */
  replaced_by: string | null;
}

export interface PeerOutcome {
  device_id: string;
  name: string;
  result: "synced" | "unreachable" | "failed" | "peer_initiates";
  code: string | null;
}

export interface SyncSummary {
  at: number;
  trigger: string;
  devices: PeerOutcome[];
}

export interface SyncStatus {
  listening: boolean;
  port: number | null;
  discovery_port: number | null;
  listen_error: string | null;
  running: boolean;
  devices: number;
  last_sync_at: number | null;
  last_round: SyncSummary | null;
  unread_alerts: number;
  /** Unread alerts that stop invoices from being issued. */
  blocking_alerts: number;
  talonario_request_pending: boolean;
}

export interface Talonario {
  holder_device_id: string | null;
  holder_name: string | null;
  is_this_device: boolean;
  holder_linked: boolean;
  holder_listens: boolean;
  series_suffix: string;
  epoch: number;
  request_pending: boolean;
}

export interface TalonarioMove {
  result: "received" | "already_holder" | "refused" | "waiting";
  talonario: Talonario;
}

/** The new invoice series «Recuperar el talonario» would open. */
export interface RecoveryPreview {
  series_suffix: string;
  first: string;
  second: string;
}

export interface SyncAlert {
  id: number;
  at: number;
  device_id: string;
  device_name: string | null;
  table: string;
  reason: string;
  /** Issuing invoices waits until it is read. */
  blocking: boolean;
  /** Number of the document it is about («2026-001»), if any. */
  display_number: string | null;
}

/** The word typed to confirm «Recuperar el talonario». */
export const RECOVERY_WORD = "RECUPERAR";
/** Event sent by the Rust side whenever something on these screens changed. */
export const SYNC_CHANGED = "sync-changed";

export const startPairing = () => call<PairingInfo>("sync_start_pairing");
export const pairingStatus = () => call<PairingStatus>("sync_pairing_status");
export const answerPairing = (accept: boolean) => call<PairingStatus>("sync_answer_pairing", { accept });
export const stopPairing = () => call<null>("sync_stop_pairing");
export const pairWithCode = (code: string, deviceName: string) =>
  call<DeviceView>("sync_pair_with_code", { code, deviceName });
export const listDevices = () => call<DeviceView[]>("sync_devices");
export const unlinkDevice = (deviceId: string) => call<{ held_talonario: boolean }>("sync_unlink_device", { deviceId });
export const syncNow = () => call<SyncSummary>("sync_now");
export const syncStatus = () => call<SyncStatus>("sync_status");
export const talonario = () => call<Talonario>("sync_talonario");
export const bringTalonario = () => call<TalonarioMove>("sync_bring_talonario");
export const cancelTalonarioRequest = () => call<Talonario>("sync_cancel_talonario_request");
export const recoverTalonario = (confirmation: string) => call<Talonario>("sync_recover_talonario", { confirmation });
export const recoveryPreview = () => call<RecoveryPreview>("sync_recovery_preview");
export const syncAlerts = () => call<SyncAlert[]>("sync_alerts");
export const markAlertRead = (id: number) => call<null>("sync_mark_alert_read", { id });

/** Phones never wait for connections: they pair with a code and sync by themselves. */
export function isPhone(userAgent: string = navigator.userAgent): boolean {
  return /Android|iPhone|iPad/i.test(userAgent);
}
