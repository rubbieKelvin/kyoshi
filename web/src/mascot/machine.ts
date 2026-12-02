import type { Anim, SheetSpec } from "./sheet";

export const MAX_LOCAL_QUEUE = 8;

/**
 * Idle loop, then each requested action once, back to idle. `sleep` holds until the next action.
 * The daemon already spaces actions out, so the local queue is only a safety net.
 */
export class Machine {
  anim: Anim = "idle";
  frame = 0;
  private elapsedMs = 0;
  private queue: Anim[] = [];

  constructor(
    private spec: SheetSpec,
    private maxQueue = MAX_LOCAL_QUEUE,
  ) {}

  /** A one-shot action is still playing. */
  get busy(): boolean {
    return !this.spec.anims[this.anim].loop;
  }

  play(action: Anim): void {
    if (this.busy) {
      if (this.queue.length < this.maxQueue) this.queue.push(action);
      return;
    }
    this.start(action);
  }

  update(dtMs: number): void {
    this.elapsedMs += dtMs;
    const a = this.spec.anims[this.anim];
    const index = Math.floor((this.elapsedMs / 1000) * a.fps);
    if (a.loop) {
      this.frame = index % a.frames;
    } else if (index >= a.frames) {
      this.start(this.queue.shift() ?? "idle");
    } else {
      this.frame = index;
    }
  }

  private start(anim: Anim): void {
    this.anim = anim;
    this.frame = 0;
    this.elapsedMs = 0;
  }
}
