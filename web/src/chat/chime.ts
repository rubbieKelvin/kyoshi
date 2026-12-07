export const DEFAULT_CHIME_COOLDOWN_MS = 20_000;

export class ChimeLimiter {
  private lastChime = new Map<string, number>();

  constructor(private readonly cooldownMs: number = DEFAULT_CHIME_COOLDOWN_MS) {}

  shouldChime(authorId: string, nowMs: number = Date.now()): boolean {
    if (!authorId) return false;
    const prev = this.lastChime.get(authorId);
    if (prev !== undefined && nowMs - prev < this.cooldownMs) {
      return false;
    }
    this.lastChime.set(authorId, nowMs);
    return true;
  }
}

let audioCtx: AudioContext | null = null;

export function playChime(): void {
  try {
    const Ctor = window.AudioContext || (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!Ctor) return;
    if (!audioCtx) audioCtx = new Ctor();
    if (audioCtx.state === "suspended") {
      void audioCtx.resume();
    }

    const now = audioCtx.currentTime;
    const notes = [1046.5, 1318.51]; // C6 -> E6 soft two-note chime
    notes.forEach((freq, i) => {
      const osc = audioCtx!.createOscillator();
      const gain = audioCtx!.createGain();
      osc.type = "sine";
      osc.frequency.setValueAtTime(freq, now + i * 0.09);

      gain.gain.setValueAtTime(0.0001, now + i * 0.09);
      gain.gain.exponentialRampToValueAtTime(0.11, now + i * 0.09 + 0.015);
      gain.gain.exponentialRampToValueAtTime(0.0001, now + i * 0.09 + 0.32);

      osc.connect(gain);
      gain.connect(audioCtx!.destination);
      osc.start(now + i * 0.09);
      osc.stop(now + i * 0.09 + 0.34);
    });
  } catch {
    // Ignore audio errors in environments without audio output.
  }
}
