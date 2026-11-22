import type { AnswerKind } from "../shared/types";

export function heading(kind: AnswerKind): string {
  return kind === "about" ? "About this stream" : "What's up";
}

// "as of 8 minutes ago", only when the summary behind the answer is noticeably old.
export function asOf(as_of: string | null): string {
  return as_of ? `as of ${as_of}` : "";
}
