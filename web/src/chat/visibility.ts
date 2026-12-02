import type { ChatEntry, ChatMessage, StateSnapshot } from "../shared/types";

export const MAX_VISIBLE = 30;

// YouTube's Super Chat colours by tier (1 lowest).
const TIER_COLORS = ["#1e88e5", "#00e5ff", "#1de9b6", "#ffca28", "#f57c00", "#e91e63", "#e62117"];

export function tierColor(tier: number): string {
  return TIER_COLORS[Math.min(Math.max(tier, 1), TIER_COLORS.length) - 1];
}

export function isCommand(m: ChatMessage): boolean {
  return m.kind.kind === "text" && m.text.trimStart().startsWith("!");
}

const escapeRegex = (s: string) => s.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

// Whole-word, case-insensitive, so "class" doesn't trip a filter on "ass".
export function matchesFilter(text: string, words: string[]): boolean {
  return words.some((w) => {
    const word = w.trim();
    if (!word) return false;
    return new RegExp(`(?<![\\p{L}\\p{N}_])${escapeRegex(word)}(?![\\p{L}\\p{N}_])`, "iu").test(text);
  });
}

function shown(e: ChatEntry, words: string[]): boolean {
  return !e.hidden && !isCommand(e.message) && !matchesFilter(e.message.text, words);
}

export function pinnedEntry(snap: StateSnapshot): ChatEntry | undefined {
  const s = snap.session;
  if (!s.pinned) return undefined;
  const e = s.chat.find((c) => c.message.id === s.pinned);
  return e && shown(e, snap.word_filter) ? e : undefined;
}

/** Newest entries for the scrolling list; the pinned message is shown separately. */
export function visibleEntries(snap: StateSnapshot, limit = MAX_VISIBLE): ChatEntry[] {
  const s = snap.session;
  return s.chat.filter((e) => e.message.id !== s.pinned && shown(e, snap.word_filter)).slice(-limit);
}
