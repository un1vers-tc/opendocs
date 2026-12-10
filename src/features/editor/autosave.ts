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
  /** Saves now if something is pending (leaving the screen, Ctrl+S). */
  flush(): Promise<void>;
  /** Stops the timer without saving. */
  cancel(): void;
}

export function createAutosave(options: {
  save: () => Promise<void>;
  onStatus: (status: SaveStatus) => void;
  delay?: number;
}): Autosave {
  const delay = options.delay ?? AUTOSAVE_DELAY_MS;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let dirty = false;
  let running: Promise<void> | undefined;

  const run = (): Promise<void> => {
    if (running) return running;
    running = (async () => {
      try {
        while (dirty) {
          dirty = false;
          options.onStatus("saving");
          try {
            await options.save();
          } catch {
            dirty = true;
            options.onStatus("error");
            return;
          }
        }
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
    },
    cancel() {
      clearTimeout(timer);
    },
  };
}
