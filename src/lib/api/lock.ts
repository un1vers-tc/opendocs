/** PIN lock commands (src-tauri/src/lock.rs). */
import { call } from "./client";

export interface AppLock {
  enabled: boolean;
  /** Minutes without use before locking; 0 = never. */
  auto_lock_min: number;
  /** Seconds before the next try is allowed. */
  wait_seconds: number;
  locked: boolean;
}

export type Unlock =
  | { result: "ok" }
  | { result: "wrong"; tries_left: number }
  | { result: "wait"; seconds: number };

export const AUTO_LOCK_OPTIONS = [0, 1, 5, 15, 30] as const;

export const lockStatus = () => call<AppLock>("lock_status");
export const unlock = (pin: string) => call<Unlock>("unlock", { pin });
export const recoverPin = (code: string) =>
  call<Unlock>("recover_pin", { code });
export const lockNow = () => call<boolean>("lock_now");
/** Result of setting, changing or removing the PIN. */
export type PinChange =
  | { result: "ok"; recovery_code: string }
  | { result: "wrong"; tries_left: number }
  | { result: "wait"; seconds: number };

/** `current` is required once a PIN exists. On success returns the recovery code, shown once. */
export const setPin = (current: string | null, pin: string) =>
  call<PinChange>("set_pin", { current, pin });
export const removePin = (current: string) =>
  call<PinChange>("remove_pin", { current });
export const setAutoLock = (minutes: number) =>
  call<void>("set_auto_lock", { minutes });
