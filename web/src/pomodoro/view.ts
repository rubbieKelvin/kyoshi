import type { PomodoroPhase, PomodoroState } from "../shared/types";

/** Seconds left, counted down locally from the daemon's end time while running. */
export function remainingSecs(s: PomodoroState, now: number): number {
  if (s.status === "running" && s.ends_at_ms !== null) return Math.max(0, Math.ceil((s.ends_at_ms - now) / 1000));
  return s.remaining_secs;
}

/** 0 at the start of a phase, 1 at the end. */
export function progress(s: PomodoroState, now: number): number {
  if (s.duration_secs <= 0) return 0;
  return Math.min(1, Math.max(0, 1 - remainingSecs(s, now) / s.duration_secs));
}

export function formatClock(secs: number): string {
  const m = Math.floor(secs / 60);
  const r = secs % 60;
  return `${m}:${String(r).padStart(2, "0")}`;
}

const LABELS: Record<PomodoroPhase, string> = { focus: "Focus", short_break: "Short break", long_break: "Long break" };

export function label(s: PomodoroState): string {
  if (s.status === "paused") return `Paused · ${LABELS[s.phase]}`;
  if (s.status === "idle") return `Ready · ${LABELS[s.phase]}`;
  return LABELS[s.phase];
}

export type Dot = "done" | "current" | "pending";

/** One dot per focus round before the long break. */
export function dots(s: PomodoroState): Dot[] {
  return Array.from({ length: Math.max(1, s.rounds_before_long) }, (_, i) => {
    if (i < s.round - 1) return "done";
    if (i === s.round - 1) return s.phase === "focus" ? "current" : "done";
    return "pending";
  });
}
