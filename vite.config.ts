import { defineConfig } from "vitest/config";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { svelteTesting } from "@testing-library/svelte/vite";
import process from "node:process";
import licensesGuard from "./scripts/vite-licenses.mjs";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  // licensesGuard: `pnpm build` fails if bundled npm code lacks its licence text (5.8b).
  plugins: [svelte(), svelteTesting(), licensesGuard()],
  // Tauri expects a fixed port and must not have its Rust errors hidden.
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || "127.0.0.1",
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**", "**/crates/**", "**/target/**"] },
  },
  build: { target: "es2022", outDir: "dist" },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.ts"],
    // Whole screens with accessibility checks take a few seconds on a busy machine.
    testTimeout: 20_000,
  },
});
