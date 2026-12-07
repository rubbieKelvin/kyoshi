import { isCommand, matchesFilter } from "../chat/visibility";
import type { AnswerKind, ChatEntry, StateSnapshot } from "../shared/types";

export function heading(kind: AnswerKind): string {
  return kind === "about" ? "About this stream" : "What's up";
}

// "as of 8 minutes ago", only when the summary behind the answer is noticeably old.
export function asOf(as_of: string | null): string {
  return as_of ? `as of ${as_of}` : "";
}

/** Most recently highlighted visible chat message, if any. */
export function latestHighlighted(snap: StateSnapshot): ChatEntry | null {
  const chat = snap.session.chat;
  for (let i = chat.length - 1; i >= 0; i--) {
    const entry = chat[i];
    if (
      entry.highlighted &&
      !entry.hidden &&
      !isCommand(entry.message) &&
      !matchesFilter(entry.message.text, snap.word_filter)
    ) {
      return entry;
    }
  }
  return null;
}
