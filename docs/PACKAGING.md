# Packaging (milestone 3.10)

`scripts/bundle.sh` builds `dist/Kyoshi.app` (about 46 MB). It needs Rust, Swift and pnpm, and takes about four minutes the first time because the daemon and the GPUI app are built in release mode.

```
scripts/bundle.sh                                   # ad-hoc signed: runs on this Mac
SIGN_IDENTITY="Developer ID Application: ..." scripts/bundle.sh   # hardened runtime, ready to notarise
open dist/Kyoshi.app
```

## What is inside

```
Kyoshi.app/Contents/
  Info.plist              identifier dev.kyoshi.app, macOS 26+, microphone and speech usage texts
  MacOS/Kyoshi            the desktop app
  MacOS/kyoshid           the daemon (the overlay pages are compiled into it)
  MacOS/kyoshi-stt        the speech helper
  Resources/Kyoshi.icns   drawn by scripts/make-icon.swift
```

Everything is signed with the `com.apple.security.device.audio-input` entitlement, binaries first and the bundle last.

## How it behaves

- **The app starts kyoshid** if nothing answers on its socket, using the copy beside the app. kyoshid runs in its own process group and writes to `~/Library/Logs/Kyoshi/kyoshid.log`, so closing the app never stops it. Two apps starting together are safe: a second kyoshid refuses to run. If it isn't running, the Live view says so and offers a **Start kyoshid** button. `KYOSHI_NO_AUTOSTART=1` turns this off.
- **Quitting** from the menu-bar icon asks whether to stop kyoshid too (Quit and stop, Quit and keep running, Cancel). Closing the window just hides it.
- **`kyoshid ctl stop`** shuts the daemon down cleanly from a terminal.
- **Helper lookup:** kyoshid finds `kyoshi-stt` beside itself, so the bundle needs no configuration.

## Limits to know about

- **Not notarised.** An ad-hoc signature changes every time the bundle is rebuilt, and macOS forgets the microphone permission when it does. Expect to be asked again after each rebuild until it is signed with a Developer ID identity. Other Macs will refuse to open an unnotarised app without a right-click, Open.
- **Whose permission it is.** macOS attributes a microphone request to the app that started the process. Launched from Finder (`open dist/Kyoshi.app`), that is Kyoshi, as intended. Run from a terminal, it is the terminal. The first launch from Finder is the real check; see `docs/STREAM_CHECK.md`.
- **The quit dialog and the Finder launch haven't been exercised by hand yet**, only the pieces behind them: the choice parsing, the daemon auto-start, the daemon outliving the app, and the stop command.
