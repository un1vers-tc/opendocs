/**
 * Optional AI help (src-tauri/src/ai.rs). Off until the user saves a service
 * and agrees to send text to its host. The request is sent from Rust: the web
 * view never talks to the service. The API key is never sent back to the UI.
 */
import { call } from "./client";

export interface AiStatus {
  endpoint: string;
  model: string;
  /** Host the text goes to ("" until an address is saved). */
  host: string;
  /** This computer or the local network: the key is optional. */
  local: boolean;
  /** `https://` or this computer; false for plain `http://` on the local network. */
  secure: boolean;
  has_key: boolean;
  /** Day the user agreed to send text to `host` (`YYYY-MM-DD`). */
  consent_at: string | null;
  enabled: boolean;
}

export type AiTask = "correct" | "summarize";

export const aiStatus = () => call<AiStatus>("ai_status");
/** `apiKey` null keeps the saved key. */
export const aiSave = (endpoint: string, model: string, apiKey: string | null) =>
  call<AiStatus>("ai_save", { endpoint, model, apiKey });
/** `host` is the one the consent screen named. */
export const aiConsent = (host: string) => call<AiStatus>("ai_consent", { host });
/** Withdraws the consent and deletes the key. */
export const aiRevoke = () => call<AiStatus>("ai_revoke");
/** The corrected text or the summary, for the user to accept or discard. */
export const aiRun = (task: AiTask, text: string) => call<string>("ai_run", { task, text });
