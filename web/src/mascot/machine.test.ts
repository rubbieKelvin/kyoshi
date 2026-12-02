import { describe, expect, it } from "vitest";
import { Machine } from "./machine";
import { DEFAULT_SPEC } from "./sheet";

const run = (m: Machine, ms: number, step = 10) => {
  for (let t = 0; t < ms; t += step) m.update(step);
};

describe("Machine", () => {
  it("loops idle until an action arrives", () => {
    const m = new Machine(DEFAULT_SPEC);
    run(m, 2000);
    expect(m.anim).toBe("idle");
    expect(m.frame).toBeLessThan(4);
  });

  it("plays an action once, frame by frame, then returns to idle", () => {
    const m = new Machine(DEFAULT_SPEC);
    m.play("jump");
    expect(m.anim).toBe("jump");
    run(m, 250);
    expect(m.frame).toBe(3);
    run(m, 300);
    expect(m.anim).toBe("jump");
    run(m, 200);
    expect(m.anim).toBe("idle");
  });

  it("queues actions that arrive mid-animation and plays them in order", () => {
    const m = new Machine(DEFAULT_SPEC);
    m.play("jump");
    m.play("wave");
    m.play("spin");
    run(m, 600);
    expect(m.anim).toBe("jump");
    run(m, 120);
    expect(m.anim).toBe("wave");
    run(m, 820);
    expect(m.anim).toBe("spin");
    run(m, 700);
    expect(m.anim).toBe("idle");
  });

  it("caps its local queue", () => {
    const m = new Machine(DEFAULT_SPEC, 1);
    m.play("jump");
    m.play("wave");
    m.play("spin");
    run(m, 700);
    expect(m.anim).toBe("wave");
    run(m, 900);
    expect(m.anim).toBe("idle");
  });

  it("sleeps until the next action, which wakes it at once", () => {
    const m = new Machine(DEFAULT_SPEC);
    m.play("sleep");
    expect(m.busy).toBe(false);
    run(m, 20_000);
    expect(m.anim).toBe("sleep");
    expect(m.frame).toBeLessThan(4);
    m.play("wave");
    expect(m.anim).toBe("wave");
    run(m, 1000);
    expect(m.anim).toBe("idle");
  });
});
