import { describe, expect, it } from "vitest";
import type { PomodoroState } from "../shared/types";
import { dots, formatClock, label, progress, remainingSecs } from "./view";

const st = (over: Partial<PomodoroState> = {}): PomodoroState => ({
  phase: "focus", status: "idle", round: 1, rounds_before_long: 4, duration_secs: 100, remaining_secs: 100, ends_at_ms: null, ...over,
});

describe("remainingSecs and progress", () => {
  it("counts down from the end time while running, rounding up", () => {
    const s = st({ status: "running", ends_at_ms: 100_000 });
    expect(remainingSecs(s, 40_000)).toBe(60);
    expect(remainingSecs(s, 40_001)).toBe(60);
    expect(remainingSecs(s, 99_999)).toBe(1);
    expect(remainingSecs(s, 130_000)).toBe(0);
    expect(progress(s, 40_000)).toBeCloseTo(0.4);
  });

  it("uses the frozen value when idle or paused", () => {
    expect(remainingSecs(st({ status: "paused", remaining_secs: 70 }), 9e12)).toBe(70);
    expect(progress(st(), 0)).toBe(0);
    expect(progress(st({ duration_secs: 0 }), 0)).toBe(0);
  });
});

describe("formatClock", () => {
  it("pads seconds and lets minutes run past 59", () => {
    expect(formatClock(0)).toBe("0:00");
    expect(formatClock(65)).toBe("1:05");
    expect(formatClock(25 * 60)).toBe("25:00");
    expect(formatClock(75 * 60)).toBe("75:00");
  });
});

describe("label and dots", () => {
  it("labels each status", () => {
    expect(label(st({ status: "running", phase: "short_break" }))).toBe("Short break");
    expect(label(st({ status: "paused" }))).toBe("Paused · Focus");
    expect(label(st({ status: "idle", phase: "long_break" }))).toBe("Ready · Long break");
  });

  it("marks finished rounds, the current one and the rest", () => {
    expect(dots(st({ round: 2 }))).toEqual(["done", "current", "pending", "pending"]);
    expect(dots(st({ round: 2, phase: "short_break" }))).toEqual(["done", "done", "pending", "pending"]);
    expect(dots(st({ round: 4, phase: "long_break" }))).toEqual(["done", "done", "done", "done"]);
    expect(dots(st({ rounds_before_long: 0 }))).toHaveLength(1);
  });
});
