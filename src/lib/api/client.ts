import { invoke, isTauri, type InvokeArgs } from "@tauri-apps/api/core";
import { ApiError, toApiError } from "./errors";

/** Calls that have not answered yet (see `settled`). */
let pending: Promise<unknown>[] = [];

/** Calls a Rust command. Every failure becomes an `ApiError` with a stable code. */
export async function call<T>(command: string, args?: InvokeArgs): Promise<T> {
  if (!isTauri()) throw new ApiError({ code: "not_available" });
  const request = invoke<T>(command, args);
  pending.push(request);
  try {
    return await request;
  } catch (error) {
    throw toApiError(error);
  } finally {
    pending = pending.filter((p) => p !== request);
  }
}

/** Waits until every call made so far has answered (used before locking the app). */
export async function settled(): Promise<void> {
  while (pending.length > 0) await Promise.allSettled(pending);
}
