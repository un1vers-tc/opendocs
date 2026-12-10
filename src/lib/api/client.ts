import { invoke, isTauri, type InvokeArgs } from "@tauri-apps/api/core";
import { ApiError, toApiError } from "./errors";

/** Calls a Rust command. Every failure becomes an `ApiError` with a stable code. */
export async function call<T>(command: string, args?: InvokeArgs): Promise<T> {
  if (!isTauri()) throw new ApiError({ code: "not_available" });
  try {
    return await invoke<T>(command, args);
  } catch (error) {
    throw toApiError(error);
  }
}
