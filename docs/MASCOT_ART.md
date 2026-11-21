# Mascot art: sprite sheet format

The mascot overlay (`/overlay/mascot`) loads `overlay/public/mascot/sheet.png` and `sheet.json`. Without them it draws a placeholder character. Rebuild the overlay (`pnpm build`) after changing either file.

## The character

A chibi version of the streamer: a black guy with braids (cornrows on top, braids with cyan cuffs hanging past the shoulders), dark green headphones with cyan LEDs, a black hoodie with cyan drawstrings, and white sneakers. The style follows the streamer's avatar: thick dark outlines, flat colours, big white eyes with small pupils.

The art is generated in code, not drawn by hand. `overlay/scripts/mascot-sheet.mjs` builds every frame as SVG shapes and rasterises the sheet with `rsvg-convert` (`port install librsvg` or `brew install librsvg`):

```
cd overlay
pnpm mascot                                # writes public/mascot/sheet.png and sheet.json
node scripts/mascot-sheet.mjs --preview    # also writes a 3x preview on a grey background to $TMPDIR
```

Colours are in the `C` table, the character's size in `SCALE`, frame counts and fps in `SPEC`, and the poses in `FRAMES`. Commit the regenerated `sheet.png` and `sheet.json`.

## Layout

One row per animation, frames laid out left to right, every frame the same size. 128 x 128 px frames match the PRD (roughly 96 to 128 px tall on a 1080p canvas); the character stands at the bottom centre of its frame.

| Row | Anim | Frames | fps | Length | Loop |
| --- | --- | --- | --- | --- | --- |
| 0 | `idle` | 12 | 6 | 2.0 s | yes (breathing, glances, one blink) |
| 1 | `jump` | 10 | 12 | 0.8 s | no |
| 2 | `wave` | 12 | 10 | 1.2 s | no |
| 3 | `dance` | 16 | 10 | 1.6 s | no (music notes) |
| 4 | `spin` | 10 | 12 | 0.8 s | no (shows the back of the head) |
| 5 | `sleep` | 6 | 3 | 2.0 s | yes (z's) |

`sheet.json` uses this shape:

```json
{
  "frameWidth": 128,
  "frameHeight": 128,
  "anims": {
    "idle": { "row": 0, "frames": 12, "fps": 6, "loop": true },
    "jump": { "row": 1, "frames": 10, "fps": 12, "loop": false }
  }
}
```

## Rules

- All six animations are required: `idle`, `jump`, `wave`, `dance`, `spin`, `sleep`. A `sheet.json` missing any of them is ignored and the placeholder is used (the browser console says so).
- `loop: true` animations never end on their own. `idle` is what plays between actions. `sleep` holds until the next action arrives.
- `loop: false` animations play once and return to idle. Keep each under about 2.5 seconds (frames / fps): the daemon allows one action every 3 seconds by default (`[mascot] gap_secs`), and the overlay queues anything that overlaps.
- Adding an action later means a new row (a new `FRAMES` entry in the generator), a new entry in `kyoshi-core` (`MascotAction`) and in `overlay/src/mascot/sheet.ts`, and a command entry in the daemon.
- A hand-drawn sheet can replace the generated one at any time, as long as it follows this format.
