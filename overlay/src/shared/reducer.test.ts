import { describe, expect, it } from "vitest";
import { applyEvent, emptySnapshot, MAX_CHAT } from "./reducer";
import type { ChatMessage } from "./types";

const msg = (id: string): ChatMessage => ({
  id,
  platform: "you_tube",
  author: { id: "a", name: "n", avatar_url: null, badges: { owner: false, moderator: false, member: false, verified: false } },
  text: "hi",
  kind: { kind: "text" },
  published_at_ms: 1,
});

describe("applyEvent", () => {
  it("ignores duplicate chat messages and caps history", () => {
    const s = emptySnapshot();
    applyEvent(s, { type: "chat_message", message: msg("a") });
    applyEvent(s, { type: "chat_message", message: msg("a") });
    expect(s.chat).toHaveLength(1);
    for (let i = 0; i < MAX_CHAT + 5; i++) applyEvent(s, { type: "chat_message", message: msg(`m${i}`) });
    expect(s.chat).toHaveLength(MAX_CHAT);
  });

  it("moderation flags and pin", () => {
    const s = emptySnapshot();
    applyEvent(s, { type: "chat_message", message: msg("a") });
    applyEvent(s, { type: "message_hidden", id: "a", hidden: true });
    applyEvent(s, { type: "message_highlighted", id: "a", highlighted: true });
    applyEvent(s, { type: "message_pinned", id: "a" });
    expect(s.chat[0]).toMatchObject({ hidden: true, highlighted: true });
    expect(s.pinned).toBe("a");
  });

  it("task lifecycle is idempotent and clears the active task on removal", () => {
    const s = emptySnapshot();
    const t = { id: 1, title: "x", done: false };
    applyEvent(s, { type: "task_added", task: t });
    applyEvent(s, { type: "task_added", task: t });
    applyEvent(s, { type: "task_added", task: { id: 2, title: "y", done: false } });
    applyEvent(s, { type: "task_activated", id: 1 });
    applyEvent(s, { type: "task_done", id: 1 });
    expect(s.todo.tasks).toHaveLength(2);
    expect(s.todo.tasks[0].done).toBe(true);
    applyEvent(s, { type: "task_removed", id: 1 });
    expect(s.todo.active).toBeNull();
    expect(s.todo.tasks.map((x) => x.id)).toEqual([2]);
  });

  it("reorders, keeping unlisted tasks after the listed ones", () => {
    const s = emptySnapshot();
    for (const id of [1, 2, 3]) applyEvent(s, { type: "task_added", task: { id, title: String(id), done: false } });
    applyEvent(s, { type: "tasks_reordered", order: [3, 1] });
    expect(s.todo.tasks.map((x) => x.id)).toEqual([3, 1, 2]);
  });

  it("notices are added idempotently and removed by id", () => {
    const s = emptySnapshot();
    const n = { id: 1, text: "Back in 5", mode: "static" as const, expires_at_ms: null };
    applyEvent(s, { type: "notice_added", notice: n });
    applyEvent(s, { type: "notice_added", notice: n });
    applyEvent(s, { type: "notice_added", notice: { ...n, id: 2 } });
    expect(s.notices.map((x) => x.id)).toEqual([1, 2]);
    applyEvent(s, { type: "notice_removed", id: 1 });
    expect(s.notices.map((x) => x.id)).toEqual([2]);
  });

  it("pomodoro changes replace the timer state", () => {
    const s = emptySnapshot();
    const state = { ...s.pomodoro, status: "running" as const, ends_at_ms: 5000 };
    applyEvent(s, { type: "pomodoro_changed", state });
    expect(s.pomodoro).toEqual(state);
    applyEvent(s, { type: "pomodoro_phase_changed", phase: "short_break" });
    expect(s.pomodoro).toEqual(state);
  });

  it("tracks the mascot kill switch and ignores play events", () => {
    const s = emptySnapshot();
    applyEvent(s, { type: "mascot_enabled_changed", enabled: false });
    expect(s.mascot.enabled).toBe(false);
    applyEvent(s, { type: "mascot_play", action: "jump" });
    expect(s.mascot.enabled).toBe(false);
  });

  it("follows the theme and starts with the dark one", () => {
    const s = emptySnapshot();
    expect(s.theme.text_color).toBe("#ffffff");
    applyEvent(s, { type: "theme_changed", theme: { ...s.theme, accent: "#00aa88", corner_radius: 4 } });
    expect(s.theme.accent).toBe("#00aa88");
    applyEvent(s, { type: "theme_changed", theme: { ...s.theme, accent: "#00aa88", corner_radius: 4 } });
    expect(s.theme.corner_radius).toBe(4);
  });
});
