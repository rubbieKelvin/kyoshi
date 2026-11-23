import { describe, expect, it } from "vitest";
import { emptySnapshot } from "../shared/reducer";
import type { ChatEntry, MessageKind } from "../shared/types";
import { isCommand, matchesFilter, MAX_VISIBLE, pinnedEntry, tierColor, visibleEntries } from "./visibility";

const entry = (id: string, text: string, over: Partial<ChatEntry> = {}, kind: MessageKind = { kind: "text" }): ChatEntry => ({
  message: {
    id,
    platform: "you_tube",
    author: { id: "a", name: "n", avatar_url: null, badges: { owner: false, moderator: false, member: false, verified: false } },
    text,
    kind,
    published_at_ms: 1,
  },
  hidden: false,
  highlighted: false,
  ...over,
});

describe("visibility", () => {
  it("hides ! commands but not Super Chats that start with !", () => {
    expect(isCommand(entry("a", "  !help").message)).toBe(true);
    const sc: MessageKind = { kind: "super_chat", amount_micros: 1, currency: "USD", amount_display: "$1", tier: 1 };
    expect(isCommand(entry("b", "!wow", {}, sc).message)).toBe(false);
  });

  it("word filter matches whole words, case-insensitively, and ignores blanks/regex chars", () => {
    expect(matchesFilter("You are a SCAM!", ["scam"])).toBe(true);
    expect(matchesFilter("scampi", ["scam"])).toBe(false);
    expect(matchesFilter("anything", ["", "  "])).toBe(false);
    expect(matchesFilter("a.b", ["a.b"])).toBe(true);
    expect(matchesFilter("axb", ["a.b"])).toBe(false);
  });

  it("filters hidden, commands and filtered words; keeps order", () => {
    const s = emptySnapshot();
    s.word_filter = ["spam"];
    s.session.chat = [entry("1", "hello"), entry("2", "!cmd"), entry("3", "buy spam", {}), entry("4", "x", { hidden: true }), entry("5", "bye")];
    expect(visibleEntries(s).map((e) => e.message.id)).toEqual(["1", "5"]);
  });

  it("limits to the newest entries", () => {
    const s = emptySnapshot();
    s.session.chat = Array.from({ length: MAX_VISIBLE + 5 }, (_, i) => entry(String(i), "m"));
    const v = visibleEntries(s);
    expect(v).toHaveLength(MAX_VISIBLE);
    expect(v[v.length - 1].message.id).toBe(String(MAX_VISIBLE + 4));
  });

  it("pinned message is excluded from the list and hidden when hidden or filtered", () => {
    const s = emptySnapshot();
    s.session.chat = [entry("1", "hello"), entry("2", "pin me")];
    s.session.pinned = "2";
    expect(visibleEntries(s).map((e) => e.message.id)).toEqual(["1"]);
    expect(pinnedEntry(s)?.message.id).toBe("2");
    s.session.chat[1].hidden = true;
    expect(pinnedEntry(s)).toBeUndefined();
    s.session.chat[1].hidden = false;
    s.word_filter = ["pin"];
    expect(pinnedEntry(s)).toBeUndefined();
    s.session.pinned = "gone";
    expect(pinnedEntry(s)).toBeUndefined();
  });

  it("clamps tier colours", () => {
    expect(tierColor(0)).toBe(tierColor(1));
    expect(tierColor(99)).toBe(tierColor(7));
  });
});
