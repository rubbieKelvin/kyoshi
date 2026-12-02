import type { Notice } from "../shared/types";

export const SEPARATOR = "   •   ";
export const ROTATE_MS = 6000;
const SECONDS_PER_CHAR = 0.16;
const MIN_LOOP_SECONDS = 14;

export interface Lanes {
  scroll: Notice[];
  static: Notice[];
}

export function splitNotices(notices: Notice[], now: number): Lanes {
  const live = notices.filter((n) => n.expires_at_ms === null || n.expires_at_ms > now);
  return { scroll: live.filter((n) => n.mode === "scroll"), static: live.filter((n) => n.mode === "static") };
}

/** One strip of text for the marquee; it is repeated in the view so the loop has no gap. */
export function marqueeText(scroll: Notice[]): string {
  return scroll.map((n) => n.text).join(SEPARATOR) + SEPARATOR;
}

/** Longer text scrolls for longer, so the speed stays readable. */
export function loopSeconds(text: string): number {
  return Math.max(MIN_LOOP_SECONDS, Math.round(text.length * SECONDS_PER_CHAR));
}

/** Which static notice to show; they take turns every ROTATE_MS. */
export function rotationIndex(now: number, count: number): number {
  return count <= 0 ? 0 : Math.floor(now / ROTATE_MS) % count;
}
