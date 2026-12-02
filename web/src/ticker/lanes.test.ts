import { describe, expect, it } from "vitest";
import type { Notice } from "../shared/types";
import { loopSeconds, marqueeText, ROTATE_MS, rotationIndex, SEPARATOR, splitNotices } from "./lanes";

const n = (id: number, mode: Notice["mode"], text = `n${id}`, expires_at_ms: number | null = null): Notice => ({ id, text, mode, expires_at_ms });

describe("splitNotices", () => {
  it("separates lanes and drops expired notices", () => {
    const all = [n(1, "scroll"), n(2, "static"), n(3, "scroll", "old", 999), n(4, "static", "edge", 1000), n(5, "scroll", "soon", 5000)];
    const lanes = splitNotices(all, 1000);
    expect(lanes.scroll.map((x) => x.id)).toEqual([1, 5]);
    expect(lanes.static.map((x) => x.id)).toEqual([2]);
  });
});

describe("marquee", () => {
  it("joins notices with a trailing separator so repeats join cleanly", () => {
    expect(marqueeText([n(1, "scroll", "a"), n(2, "scroll", "b")])).toBe(`a${SEPARATOR}b${SEPARATOR}`);
    expect(marqueeText([])).toBe(SEPARATOR);
  });

  it("scales loop time with length but never goes below the minimum", () => {
    expect(loopSeconds("short")).toBe(14);
    expect(loopSeconds("x".repeat(200))).toBeGreaterThan(loopSeconds("x".repeat(100)));
  });
});

describe("rotationIndex", () => {
  it("takes turns every period and copes with no notices", () => {
    expect(rotationIndex(0, 3)).toBe(0);
    expect(rotationIndex(ROTATE_MS, 3)).toBe(1);
    expect(rotationIndex(ROTATE_MS * 3, 3)).toBe(0);
    expect(rotationIndex(ROTATE_MS * 5, 0)).toBe(0);
  });
});
