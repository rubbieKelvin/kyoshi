import { expect, test } from "vitest";
import { asOf, heading } from "./view";

test("headings name the command's topic", () => {
  expect(heading("whatsup")).toBe("What's up");
  expect(heading("about")).toBe("About this stream");
});

test("the age label only shows for stale answers", () => {
  expect(asOf(null)).toBe("");
  expect(asOf("8 minutes ago")).toBe("as of 8 minutes ago");
});
