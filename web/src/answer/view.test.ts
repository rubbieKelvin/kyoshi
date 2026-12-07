import { expect, test } from "vitest";
import { emptySnapshot } from "../shared/reducer";
import { asOf, heading, latestHighlighted } from "./view";

test("headings name the command's topic", () => {
  expect(heading("whatsup")).toBe("What's up");
  expect(heading("about")).toBe("About this stream");
});

test("the age label only shows for stale answers", () => {
  expect(asOf(null)).toBe("");
  expect(asOf("8 minutes ago")).toBe("as of 8 minutes ago");
});

test("latestHighlighted returns the newest visible highlighted message", () => {
  const snap = emptySnapshot();
  const baseAuthor = { id: "u1", name: "Ada", avatar_url: null, badges: { owner: false, moderator: false, member: false, verified: false } };
  snap.session.chat = [
    { message: { id: "1", platform: "youtube", author: baseAuthor, text: "first", kind: { kind: "text" }, published_at_ms: 1 }, hidden: false, highlighted: true },
    { message: { id: "2", platform: "youtube", author: baseAuthor, text: "second", kind: { kind: "text" }, published_at_ms: 2 }, hidden: false, highlighted: true },
    { message: { id: "3", platform: "youtube", author: baseAuthor, text: "hidden", kind: { kind: "text" }, published_at_ms: 3 }, hidden: true, highlighted: true },
  ];

  expect(latestHighlighted(snap)?.message.id).toBe("2");
  snap.session.chat[1].highlighted = false;
  expect(latestHighlighted(snap)?.message.id).toBe("1");
});
