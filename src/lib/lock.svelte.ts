/**
 * Lock state of the whole app (PIN lock, src-tauri/src/lock.rs). App.svelte
 * shows the lock screen instead of the app while `appLock.locked` is true.
 */
import { dismissAll } from "./ui/toast.svelte";
import { tick } from "svelte";
import { settled } from "./api/client";
import { lockNow, lockStatus, type AppLock } from "./api/lock";

export const appLock = $state({
  /** The status has been read once. */
  ready: false,
  enabled: false,
  locked: false,
  autoLockMin: 5,
  /** Seconds to wait before the next try, as last reported. */
  waitSeconds: 0,
});

export function applyLock(status: AppLock): void {
  appLock.enabled = status.enabled;
  appLock.locked = status.locked;
  appLock.autoLockMin = status.auto_lock_min;
  appLock.waitSeconds = status.wait_seconds;
}

export async function loadLock(): Promise<void> {
  try {
    applyLock(await lockStatus());
  } catch {
    // No backend (browser preview): nothing to lock.
    appLock.enabled = false;
    appLock.locked = false;
  } finally {
    appLock.ready = true;
  }
}

/**
 * Hides the app, lets the screens being closed finish saving, then locks the
 * backend so no data can be read until the PIN is typed.
 */
export async function lockApp(): Promise<void> {
  if (!appLock.enabled || appLock.locked) return;
  appLock.locked = true;
  dismissAll();
  await tick();
  await settled();
  try {
    await lockNow();
  } catch {
    // The lock screen is shown anyway; the next unlock re-checks the PIN.
  }
}
