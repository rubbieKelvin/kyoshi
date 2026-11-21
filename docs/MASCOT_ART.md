# Mascot art: sprite sheet format

The mascot overlay (`/overlay/mascot`) draws a placeholder character until real art is supplied. To supply it, put two files in `overlay/public/mascot/` and rebuild the overlay (`pnpm build`):

- `sheet.png`: the sprite sheet, with a transparent background.
- `sheet.json`: describes the layout.

## Layout

One row per animation, frames laid out left to right, every frame the same size. 128 x 128 px frames match the PRD (roughly 96 to 128 px tall on a 1080p canvas); the character should stand at the bottom centre of its frame.

```json
{
  "frameWidth": 128,
  "frameHeight": 128,
  "anims": {
    "idle":  { "row": 0, "frames": 4,  "fps": 4,  "loop": true  },
    "jump":  { "row": 1, "frames": 8,  "fps": 12, "loop": false },
    "wave":  { "row": 2, "frames": 8,  "fps": 10, "loop": false },
    "dance": { "row": 3, "frames": 12, "fps": 8,  "loop": false },
    "spin":  { "row": 4, "frames": 8,  "fps": 12, "loop": false },
    "sleep": { "row": 5, "frames": 4,  "fps": 2,  "loop": true  }
  }
}
```

These are the placeholder's values, and they are all valid starting points. Frame counts, fps and sizes can differ per animation.

## Rules

- All six animations are required: `idle`, `jump`, `wave`, `dance`, `spin`, `sleep`. A `sheet.json` missing any of them is ignored and the placeholder is used (the browser console says so).
- `loop: true` animations never end on their own. `idle` is what plays between actions. `sleep` holds until the next action arrives.
- `loop: false` animations play once and return to idle. Keep each under about 2.5 seconds (frames / fps): the daemon allows one action every 3 seconds by default (`[mascot] gap_secs`), and the overlay queues anything that overlaps.
- Adding an action later means a new row, a new entry in `kyoshi-core` (`MascotAction`) and in `overlay/src/mascot/sheet.ts`, and a command entry in the daemon.

## Open decisions (from the PRD)

Who draws it, the style, and how many actions beyond these five.
