export type Anim = "idle" | "jump" | "wave" | "dance" | "spin" | "sleep";

export interface AnimSpec {
  /** Row in the sprite sheet, counted from the top. */
  row: number;
  frames: number;
  fps: number;
  /** Looping animations never end on their own (idle, sleep). */
  loop: boolean;
}

/** Describes a sprite sheet: one row per animation, frames left to right. This is the `sheet.json` format. */
export interface SheetSpec {
  frameWidth: number;
  frameHeight: number;
  anims: Record<Anim, AnimSpec>;
}

export const ANIMS: Anim[] = ["idle", "jump", "wave", "dance", "spin", "sleep"];

export const DEFAULT_SPEC: SheetSpec = {
  frameWidth: 128,
  frameHeight: 128,
  anims: {
    idle: { row: 0, frames: 4, fps: 4, loop: true },
    jump: { row: 1, frames: 8, fps: 12, loop: false },
    wave: { row: 2, frames: 8, fps: 10, loop: false },
    dance: { row: 3, frames: 12, fps: 8, loop: false },
    spin: { row: 4, frames: 8, fps: 12, loop: false },
    sleep: { row: 5, frames: 4, fps: 2, loop: true },
  },
};

export function isSheetSpec(v: unknown): v is SheetSpec {
  const s = v as SheetSpec;
  return (
    !!s &&
    s.frameWidth > 0 &&
    s.frameHeight > 0 &&
    ANIMS.every((a) => {
      const x = s.anims?.[a];
      return !!x && x.frames > 0 && x.fps > 0 && x.row >= 0 && typeof x.loop === "boolean";
    })
  );
}
