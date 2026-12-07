import { describe, expect, it } from "vitest";
import { ChimeLimiter, DEFAULT_CHIME_COOLDOWN_MS } from "./chime";

describe("ChimeLimiter", () => {
  it("enforces a 20 second per-person cooldown by default", () => {
    const limiter = new ChimeLimiter();
    expect(DEFAULT_CHIME_COOLDOWN_MS).toBe(20_000);

    expect(limiter.shouldChime("user-1", 1_000)).toBe(true);
    expect(limiter.shouldChime("user-1", 10_000)).toBe(false);
    expect(limiter.shouldChime("user-1", 20_999)).toBe(false);
    // Different user can chime immediately
    expect(limiter.shouldChime("user-2", 10_000)).toBe(true);
    // First user can chime again after 20s
    expect(limiter.shouldChime("user-1", 21_000)).toBe(true);
  });
});
