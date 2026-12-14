/**
 * Debounced autosave: `touch()` after every edit; the save runs once the user
 * has stopped typing for `delay` ms. Edits made while a save is running are
 * saved right after it. The status feeds the visible "Guardado" label.
 */
export type SaveStatus = "saved" | "dirty" | "saving" | "error";

export const AUTOSAVE_DELAY_MS = 1500;

export interface Autosave {
  /** The document changed. */
  touch(): void;
  /** Saves now if something is pending (leaving the screen, Ctrl+S); true when nothing is left unsaved. */
  flush(): Promise<boolean>;
  /** Stops the timer without saving. */
  cancel(): void;
  /** Forgets the pending changes (the user chose to leave without saving). */
  discard(): void;
  /** Why the last save failed, or null after a good save. */
  readonly error: unknown;
}

export function createAutosave(options: {
  save: () => Promise<void>;
  /** `error` comes with the "error" status. */
  onStatus: (status: SaveStatus, error?: unknown) => void;
  delay?: number;
}): Autosave {
  const delay = options.delay ?? AUTOSAVE_DELAY_MS;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let dirty = false;
  let running: Promise<void> | undefined;
  let lastError: unknown = null;

  const run = (): Promise<void> => {
    if (running) return running;
    running = (async () => {
      try {
        while (dirty) {
          dirty = false;
          options.onStatus("saving");
          try {
            await options.save();
          } catch (error) {
            dirty = true;
            lastError = error;
            options.onStatus("error", error);
            return;
          }
        }
        lastError = null;
        options.onStatus("saved");
      } finally {
        running = undefined;
      }
    })();
    return running;
  };

  return {
    touch() {
      dirty = true;
      options.onStatus("dirty");
      clearTimeout(timer);
      timer = setTimeout(() => void run(), delay);
    },
    async flush() {
      clearTimeout(timer);
      if (running) await running;
      if (dirty) await run();
      return !dirty;
    },
    cancel() {
      clearTimeout(timer);
    },
    discard() {
      clearTimeout(timer);
      dirty = false;
    },
    get error() {
      return lastError;
    },
  };
}
