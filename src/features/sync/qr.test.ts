import { describe, expect, it } from "vitest";
import { cameraProblem, canScan, frameSize, isPairingCode, MAX_SIDE } from "./qr";

describe("QR de vinculación", () => {
  it("accepts only the text «Vincular móvil» shows", () => {
    expect(isPairingCode(" opendocx://pair?v=1&h=192.168.1.20&p=47615&t=inventado ")).toBe(true);
    expect(isPairingCode("https://ejemplo.invalid/pair?v=1")).toBe(false);
    expect(isPairingCode("")).toBe(false);
  });

  it("explains camera failures in plain reasons", () => {
    expect(cameraProblem(new DOMException("x", "NotAllowedError"))).toBe("permission");
    expect(cameraProblem(new DOMException("x", "NotFoundError"))).toBe("no_camera");
    expect(cameraProblem(new DOMException("x", "NotReadableError"))).toBe("failed");
    expect(cameraProblem("raro")).toBe("failed");
  });

  it("knows whether a camera can be opened and shrinks big frames", () => {
    expect(canScan({} as Navigator)).toBe(false);
    expect(canScan({ mediaDevices: { getUserMedia: () => Promise.reject(new Error("x")) } } as unknown as Navigator)).toBe(true);
    expect(frameSize(1920, 1080)).toEqual({ width: MAX_SIDE, height: 360 });
    expect(frameSize(320, 240)).toEqual({ width: 320, height: 240 });
  });
});
