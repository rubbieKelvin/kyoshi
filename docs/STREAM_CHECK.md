# Real-stream check (end of Phase 2)

Everything below has been tested against mocks, a fake daemon and synthetic input. This checklist is for the parts that only a real YouTube broadcast can prove: chat ingest in the daemon, the bot's replies and deletes, quota counting, and OBS in a live session. Use an **unlisted** test broadcast; 20 to 30 minutes is plenty.

Note what happens, not just pass or fail. The most useful things to send back are the daemon log lines (`ERROR` and `WARN`) and the exact wording of any error.

## 1. One-off setup

Everything below is done in the Kyoshi app (Settings), with no config file or terminal sign-in needed.

1. **Google Cloud project.** Enable **YouTube Data API v3**. On the OAuth consent screen (External, status Testing) add two test users: your streamer account and the bot's separate Google account (with its own YouTube channel). Create an OAuth client of type **Desktop app**.
2. **Start kyoshid and the app:**
   ```
   cd overlay && pnpm install && pnpm build && cd ..
   cargo run -p kyoshi-daemon 2>&1 | tee ~/kyoshid.log
   cargo run -p kyoshi-app            # in another terminal
   ```
3. **In Settings, Google account and YouTube:**
   - Paste the **client ID** and press Save, then paste the **client secret** and press Save (it goes to the Keychain and is never shown again).
   - Press **Sign in** for your account; a browser opens. Then **Sign in** for the bot account, signing in as the bot's Google account. Each shows "Signed in as <channel>" when done. Testing-status refresh tokens expire after about 7 days, so expect to repeat this.
4. **OBS** (optional): in OBS, Tools, WebSocket Server Settings, enable it and set a password. In Settings, OBS: turn **Control OBS** on and enter the password. Import `docs/obs/Kyoshi.json` (see `docs/OBS.md`).
5. **Create the broadcast** in YouTube Studio (Go live, **Unlisted**, chat enabled) and start streaming to it from OBS. Make the bot a moderator: Studio, Settings, Community, Moderators, add the bot's channel.
6. In the app's Settings, press **Connect now** (or set "Look for a live broadcast every" to a few minutes).

## 2. Chat ingest (the 0.3 spike, now inside the daemon)

- [ ] The app's **Live** view shows YouTube as `live, reading chat; bot ready`.
- [ ] A message typed in the live chat shows up in the app's **Chat** view and on `/overlay/chat` within a couple of seconds.
- [ ] Quota used goes up by a few units (1 for the broadcast lookup, 5 per `streamList` connection).
- [ ] **Reconnect:** turn Wi-Fi off for about 20 seconds, then on. The daemon log shows a stream error and a reconnect; afterwards no message is missing or duplicated.
- [ ] **Error codes (unverified guess):** the daemon treats `NotFound`, `PermissionDenied` and `FailedPrecondition` as permanent. Check what actually happens (a) when you end the stream, and (b) when you start the daemon while chat is disabled or no broadcast is live. Send me the exact log line each time.

## 3. Commands and the bot

From a **second account** (a friend, or another Google account) unless noted.

- [ ] `!help` is answered in chat by the bot, under the bot's name, and quota goes up by 20. Typing it again within 5 minutes is ignored.
- [ ] `!task`, `!todo`, `!pomo` react on the overlays (add a task and start the Pomodoro first, from the app).
- [ ] As the **streamer** account: `!todo add Test task`, `!todo done`, `!notice Hello`, `!notice clear`, `!pomo start`, `!pomo pause`. The same commands from the second account do nothing.
- [ ] `!jump`, `!wave`, `!dance`, `!spin`, `!sleep` move the mascot; spamming them from one account is limited to once per 30 seconds; `!mascot off` (streamer or a moderator) stops viewers controlling it.

## 4. Moderation from the app

- [ ] Pin, Feature and Hide on a chat message change `/overlay/chat` at once.
- [ ] **Delete** removes the message from YouTube chat itself (needs the bot to be a moderator; costs 20 units). If it fails, the failure is only in the daemon log for now; send me the line.

## 5. Quota

- [ ] After about 10 minutes of normal chat, note the units used in the Live view. The plan is under 10,000 for four hours, so well under 1,000 for this test.
- [ ] **Reconnect cost.** Earlier logs showed the server closing the chat stream about every 11 seconds on a quiet chat; each reconnect costs 5 units (about 5,700 over four hours). The log now says how long each connection lasted: `youtube stream closed by server open_secs=... responses=... items=...`. Send me a few of these from a quiet stretch and a busy one. If connections stay open much longer while chat is busy, the cost is fine; if not, it is the likeliest thing to eat the 10,000-unit budget.
- [ ] Below twice the quota reserve, reconnects slow to 20 seconds, and below the reserve to 60 (`quota is running low; reading chat less often` in the log). Chat still arrives, in later batches.
- [ ] Optional: in Settings, Quota, set the daily quota to 200 and the reserve to 100, and confirm replies stop once the reserve is reached (`quota reserve reached; reply refused` in the log).

## 6. OBS in a live session

- [ ] The Live view shows OBS `connected, scene <name>`.
- [ ] `kyoshid ctl obs scene "<a scene>"` switches the program scene; the app updates when you switch scenes in OBS by hand.
- [ ] Add a custom command in the app's Commands view, then edit the config file to add `{ type = "switch_scene", scene = "<scene>" }`, and run `!brb` as a moderator.
- [ ] The overlay Browser Sources stay transparent and keep up with the chat on the live stream; note OBS's CPU use.

## 7. The app while streaming

- [ ] The global hotkeys (⌃⌥⌘D tick task, ⌃⌥⌘P start Pomodoro) work with OBS in front.
- [ ] **Bundle (3.10):** run `scripts/bundle.sh`, then `open dist/Kyoshi.app` from Finder. macOS asks for microphone access in Kyoshi's name; the Live view starts with kyoshid already running; quitting from the menu-bar icon offers to stop it too, and choosing to keep it leaves chat commands and overlays working.
- [ ] **Health (3.9):** the Live view's "Before you go live" list is all OK before you start; after about a week the Google sign-in shows Fix with "expired" and Sign in repairs it; pressing Connect runs the checks again. Denying microphone access in System Settings turns Microphone red, and Open System Settings takes you to the right pane.
- [ ] **Voice log (3.2):** when the broadcast goes live the Live view's Voice log row changes to `listening` (macOS asks for microphone access the first time); Pause stops it, Resume restarts it, and ending the stream returns it to `off until you go live`. `pgrep kyoshi-stt` shows the helper only while listening.
- [ ] **Privacy (3.7):** ⌃⌥⌘M pauses and resumes the voice log with OBS in front; while it listens the menu bar shows "● REC"; the Live view's Wipe voice log button (press twice) empties the transcript and summaries.
- [ ] The menu-bar icon shows the active task and the Pomodoro state; closing the window leaves everything running.

## 8. Afterwards

- [ ] End the stream. The Live view shows `chat ended`.
- [ ] Send me: `~/kyoshid.log` (or just its `ERROR` and `WARN` lines), what you saw for the items marked "unverified", total quota used, and anything that felt slow or wrong.
