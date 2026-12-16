/** Types for scripts/appimage-licenses.mjs (used by src/app/appimageLicenses.test.ts). */
export const PRODUCT: string;
export const INSIDE: string;
export const PIN_FILE: string;
export const RUNTIME: string;
export interface PinnedSource {
  name: string;
  version: string;
  licence: string;
  licenseFile: string;
  url: string;
  sha256: string;
}
export interface Pin {
  runtime: { url: string; sha256: string };
  sources: PinnedSource[];
}
export function sha256(bytes: Uint8Array): string;
export function pinProblems(pin: unknown): string[];
export function sourceFileName(source: PinnedSource): string;
export function runtimeSize(bytes: Buffer): number;
export function withRuntime(appimage: Buffer, runtime: Buffer): Buffer;
export interface System {
  infoDir: string;
  docDir: string;
  licensesDir: string;
  arch: string;
  osRelease: string;
  query: (packages: string[]) => string;
}
export const SYSTEM: System;
export interface Owners {
  byPath: Map<string, string[]>;
  byName: Map<string, string[]>;
}
export function ownOrigin(rel: string): "opendocx" | "tool" | "generated" | null;
export function listFiles(dir: string): string[];
export function readOwners(infoDir: string): Owners;
export function findOwner(
  rel: string,
  elf: boolean,
  owners: Owners,
  arch?: string,
): { pkg: string; path: string; candidates?: undefined } | { pkg?: undefined; candidates: string[] };
export function parseSource(pkg: string, version: string, source: string | undefined): { name: string; version: string };
export interface Notices {
  text: string;
  problems: string[];
  sources: string;
  files: string;
}
export function buildNotices(options: {
  appdir: string;
  version: string;
  sys?: System;
  runtime?: { pin: Pin; licences: Record<string, string> };
}): Notices;
export function checkRebuilt(options: { appdir: string; outdir: string; sys?: System }): string[];
export function missingSources(dir: string, sourcesTsv: string): string[];
