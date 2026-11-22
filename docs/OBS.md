# Checking the overlays in OBS (milestone 1.11)

Needs OBS 28 or later (Browser Sources are built in). Tested setup: OBS 33.

## Prepare

1. Build the overlays once: `cd overlay && pnpm install && pnpm build`.
2. Start the daemon: `cargo run -p kyoshi-daemon`. It listens on `127.0.0.1:7878` (change with `[overlay] port` in the config; then edit the Browser Source URLs to match).
3. In OBS: **Scene Collection > Import**, choose `docs/obs/Kyoshi.json`, then pick the **Kyoshi** collection. It has one scene, **Kyoshi Overlays**, with:

| Source | URL | Size | Placement |
| --- | --- | --- | --- |
| Kyoshi Chat | `http://127.0.0.1:7878/overlay/chat` | 480 x 700 | bottom left |
| Kyoshi To-do | `http://127.0.0.1:7878/overlay/todo` | 480 x 320 | top right |
| Kyoshi Answer (add by hand) | `http://127.0.0.1:7878/overlay/answer` | 600 x 200 | bottom centre; shows `!whatsup` and `!about` answers for 12 s |
| Test Backdrop | (grey colour source) | full canvas | behind both; hide it for a real stream |

To add an overlay to an existing scene instead: add a **Browser** source, paste the URL, set the size, and leave "Custom CSS" as it is.

## Run the demo

In another terminal: `scripts/obs-demo.sh` (pass a number to change the seconds between steps; default 2). It uses `kyoshid ctl` to inject fake chat, Super Chats, member events and to-do activity.

## What to check

Tick each, and note anything that looks wrong or slow.

- [ ] Both sources load with no browser error page, and the backdrop shows through the overlays' transparent areas (no black or white box around the text).
- [ ] Chat: messages appear within a second or two. `!help` and other `!` messages never show. Member, moderator and owner names are coloured.
- [ ] Super Chat shows as a coloured card with the amount (tier 5 orange, tier 1 blue). New member, milestone and gift show as green banners.
- [ ] After `ctl filter scam`, the next "scam" message does not appear.
- [ ] To-do: starts as the active task plus the next two, with "+N more". `!task` pulses the active row. `!todo` expands the whole list, then collapses after 10 seconds. `!todo done` shows a green tick, the row slides off, and the next task is highlighted.
- [ ] Right-click Kyoshi Chat > **Refresh**: the chat and to-do list come back at once (state lives in the daemon, not the page).
- [ ] Stop the daemon (Ctrl-C), wait, start it again: both sources reconnect on their own within about 10 seconds, without touching OBS.
- [ ] Text is legible at 1080p and the fonts look right. Say if sizes or positions need changing.
- [ ] CPU: with both sources active, OBS and "OBS Helper (Renderer)" in Activity Monitor stay low. Note the rough percentages.

## Other useful commands

```
kyoshid ctl status                  # current state as JSON
kyoshid ctl watch                   # live event stream
kyoshid ctl say Ada member "hi"     # roles: everyone, member, moderator, owner
kyoshid ctl superchat Rich 20 5 "great stream"
kyoshid ctl chat pin <message-id>   # also: hide, unhide, highlight, unhighlight, unpin
```

## Themes (milestone 3.11)

The overlays take their look from the `[theme]` section of the config file, or from Settings, Overlay theme in the app. Changes show on the overlays at once, with no refresh of the Browser Sources.

```toml
[theme]
preset = "dark"                 # dark, light or contrast: the starting point
font_family = "Inter, sans-serif"
font_scale_percent = 110        # 50 to 200; scales everything on the overlays
text_color = "#ffffff"
accent = "#ff6b4a"              # highlights, the Pomodoro focus ring, the answer card
panel_background = "rgb(10 12 18 / 0.82)"   # behind cards and banners
corner_radius = 12              # pixels, 0 to 40
text_shadow = true
```

Only the keys you set override the preset. Colours and fonts may use letters, digits and `# % . , / ( ) - _`, quotes and spaces; anything else is ignored and the preset's value is used instead, so a typo can't break the overlays. Super Chat tiers and the green banners keep their own colours.

