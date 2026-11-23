# Kyoshi — Product Document

Nov 21, 2026 · @Rubbie Kelvin

## Summary

Kyoshi is a local app for a streamer's Mac. It turns a YouTube live stream into an interactive workspace: live chat on screen, chat commands, a task list, a notice ticker, a Pomodoro timer, a small mascot that viewers control, and a voice log that answers "what's this stream about?"

The first user is a solo developer who streams coding sessions to YouTube from OBS. Everything runs on that one machine: an Apple Silicon Mac (M4), macOS only in v1. There are no servers to host. The only running cost is DeepSeek API calls for summaries, a few US cents per stream.

Kyoshi has two parts. **kyoshid** is a background daemon that does all the work. **Kyoshi** is a desktop app, built with gpui-kit, for controls, settings and logs.

## Goals and non-goals

v1 succeeds if one 4-hour coding stream runs end to end on Kyoshi, inside YouTube's free daily quota, with AI costs of a few cents.

**Goals**

- Start everything from the Kyoshi app (or its menu-bar icon) before going live.
- Show new YouTube chat messages on stream within a couple of seconds.
- Let viewers trigger commands from chat, with per-user and global cooldowns.
- Let the streamer drive the to-do list, notice ticker and Pomodoro timer from the Kyoshi app and global hotkeys.
- Let viewers command a small mascot that lives in a corner of the stream.
- Transcribe the streamer's mic locally and answer "what's going on?" from that log.
- Store the chat log, transcript and summaries on the Mac. Only transcript excerpts leave it, sent to DeepSeek for summaries while live.

**Non-goals for v1**

- Twitch, X or other platforms. The chat layer should be pluggable, but only YouTube ships.
- A native OBS plugin. See the architecture section for why.
- Windows or Linux builds, hosted use, or multiple users. One streamer, one Mac.
- Text-to-speech, voice cloning, or a mascot that talks.
- Automatic moderation beyond a word filter and cooldowns. YouTube's own moderation tools stay in charge.

## Feature requirements

Seven stream features ship in v1, plus the Kyoshi desktop app that controls them. Each feature is an overlay widget on stream, a panel in the app, or both.

Everything the features record belongs to a **session**, Kyoshi's record of one stream: its chat, to-dos, notices, voice log, summaries and command log. One session is always open, either planned (the next stream) or live. It starts and ends with the YouTube broadcast, or by hand if automatic sessions are turned off. Ended sessions are kept as history. See `docs/SESSIONS.md`.

| Feature | What viewers see | What the streamer controls | Priority |
| --- | --- | --- | --- |
| Chat overlay | Recent chat messages in a side panel | Pin, hide or highlight a message; filter words | P0 |
| Chat commands | Results of `!commands` (mascot moves, replies, scene effects) | Which commands exist, who can use them, cooldowns | P0 |
| To-do list | The current task list with the active item highlighted | Add, reorder, tick off tasks | P0 |
| Notice ticker | A scrolling or static banner | Text, speed, show/hide, expiry | P1 |
| Pomodoro timer | Countdown, phase (focus / break) and round count | Start, pause, skip, lengths; link a timer to a task | P1 |
| Mascot | A small animated character in a corner | Enable/disable, which actions chat can trigger | P1 |
| Voice log + "what's happening" | Answers to `!whatsup` / `!about` in chat and on screen | Pause transcription, wipe the log, edit the stream topic | P1 |

### Chat overlay

- Shows author name, avatar, message, and badges (owner, moderator, member).
- Super Chats and new members get a distinct style. YouTube delivers these as separate message types, so no guessing is needed.
- Messages that start with `!` are commands. They are hidden from the overlay by default so the panel isn't spammed.
- The streamer can click a message in the Kyoshi app to feature it full-width for a few seconds.

### Chat commands

- Every command has: a name and aliases, a permission level (everyone, member, moderator, owner), a per-user cooldown, a global cooldown, and one or more actions.
- Action types: send an overlay event (e.g. mascot jump), send a bot reply in chat, call OBS (switch scene, toggle a source, enable a filter), or change companion state (owner-only, e.g. `!todo add`).
- Built-ins for v1: `!help`, `!task` (current task), `!todo` (list), `!pomo` (time left), `!whatsup`, `!about`, and the mascot commands.
- Bot replies cost quota, so most commands answer on screen only. A reply in chat is opt-in per command (see YouTube integration).

#### v1 command list

Only `!help` replies in chat by default; everything else answers on the overlay. With its 5-minute global cooldown, `!help` costs at most 48 replies (960 quota units) in a 4-hour stream. Cooldowns are starting values, editable in the config.

| Command | Who can use it | What it does | Answers in | Per-user cooldown | Global cooldown |
| --- | --- | --- | --- | --- | --- |
| `!help` (alias `!commands`) | Everyone | Lists viewer commands | Chat | 5 min | 5 min |
| `!task` | Everyone | Highlights the active task on the to-do overlay | Screen | 30 s | 10 s |
| `!todo` | Everyone | Expands the full to-do list on the overlay for 10 s | Screen | 30 s | 15 s |
| `!pomo` | Everyone | Shows Pomodoro phase and time left | Screen | 30 s | 10 s |
| `!whatsup` | Everyone | Summary of the last few minutes (DeepSeek, cached) | Screen | 60 s | 30 s |
| `!about` | Everyone | Summary of the whole stream so far | Screen | 60 s | 30 s |
| `!jump` | Everyone | Mascot jumps | Screen (mascot) | 30 s | 3 s, queue of 5 |
| `!wave` | Everyone | Mascot waves | Screen (mascot) | 30 s | 3 s, queue of 5 |
| `!dance` | Everyone | Mascot dances | Screen (mascot) | 30 s | 3 s, queue of 5 |
| `!spin` | Everyone | Mascot spins | Screen (mascot) | 30 s | 3 s, queue of 5 |
| `!sleep` | Everyone | Mascot naps until the next action | Screen (mascot) | 30 s | 3 s, queue of 5 |
| `!todo add <text>` | Owner | Adds a task to the end of the list | Screen | none | none |
| `!todo done` | Owner | Ticks off the active task and promotes the next | Screen | none | none |
| `!notice <text>` | Owner, moderator | Shows a notice on the ticker | Screen | none | none |
| `!pomo start` / `pause` / `skip` | Owner | Controls the Pomodoro timer | Screen | none | none |
| `!mascot off` / `on` | Owner, moderator | Kill switch for chat-triggered mascot actions | Screen | none | none |

The owner and moderator commands mirror controls in the Kyoshi app, for when the app isn't in front. `!ask <question>` is planned for after v1, once the prompt-injection design exists.

### To-do list

- Ordered list with one active item. Ticking an item animates it off and promotes the next.
- Survives restarts (stored in SQLite). Each stream has its own list; a new stream offers to carry over the last one's unfinished tasks.
- Optional: the active task title is fed to the voice-log summariser as context.

### Notice ticker

- One or more notices, each with text, mode (scroll or static), and an optional expiry time.
- Typical uses: "Back in 5", "Repo link in description", "Taking questions at the next break".

### Pomodoro timer

- Configurable focus, short-break and long-break lengths, and rounds before a long break.
- Phase changes fire events: the overlay restyles, the mascot reacts (e.g. sleeps on breaks), and an optional chat message announces the break.
- The timer runs in the service, not the overlay, so reloading a browser source never resets it.

### Mascot

- A small sprite (roughly 96 to 128 px tall on a 1080p canvas) in a fixed corner, with an idle loop.
- Chat-triggered actions, each a short animation: `!jump`, `!wave`, `!dance`, `!sleep`, `!spin`. More can be added as sprite-sheet rows plus a command entry.
- Actions queue and play in order. A global cooldown (e.g. one action every 3 seconds) and a queue cap stop chat from flooding it.
- The mascot also reacts to companion events: a new member, a Super Chat, a ticked-off task, a Pomodoro break.
- The art is original, made for this project.

### Voice log and "what's happening"

- Transcribes the streamer's mic continuously, with timestamps, while the stream is live.
- Every few minutes, DeepSeek writes a rolling summary of the latest chunk. A stream-level summary is updated from those.
- `!whatsup` answers from the newest rolling summary plus the last few minutes of transcript. `!about` answers from the stream-level summary and the stream title.
- Answers are capped to one or two sentences and shown on the overlay. Posting the answer to chat is optional.
- A hotkey pauses transcription (for calls, private moments). Pausing is shown in the Kyoshi app so it isn't left off by accident.

### Kyoshi desktop app

The app is where the stream is run from. It is built with [gpui-kit](https://raw.githubusercontent.com/longbridge/gpui-kit/main/README.md) and holds no state of its own: every view reads from kyoshid and every action is a call to it.

The sidebar always shows the open session and whether it is live. Its pages are grouped into the ones that act on that session and the ones that don't.

- **Overview:** the open session (title, topic, Start or End stream, carry-over from the last stream), readiness checks, connection status for YouTube, OBS and the mic, quota left today, and a clear recording indicator for the voice log.
- **Chat:** the open session's feed, with feature, hide and delete actions on each message.
- **Stream tools:** to-do editor, notices, Pomodoro controls, mascot on/off, and a test button per mascot action, all for the open session.
- **Sessions:** every stream with its recap, chat, tasks, searchable transcript, summaries and command history; wipe a stream's voice log or delete the stream.
- **Commands:** every command with its permission level, cooldowns and actions, edited in a form that writes the TOML config.
- **Settings:** streamer and bot sign-in, OBS connection, audio input, model choice, automatic sessions, and overlay URLs to copy into OBS.
- **Diagnostics:** kyoshid's own log.
- **Menu-bar icon:** pause voice log, next task, start Pomodoro, without bringing the window to the front.

Closing the window doesn't stop kyoshid. Overlays and commands keep running until the daemon is stopped.

## Architecture decision

Don't build a native OBS plugin for v1. Build a Rust daemon, `kyoshid`, plus a desktop app, Kyoshi. The daemon connects to OBS through two things OBS already ships: Browser Sources for drawing overlays and obs-websocket for control. The app is a client of the daemon.

&#91;embedded content: kyoshid architecture · 7 internal parts, 2 OBS channels, app, DeepSeek\]

Chat flows down the middle of the service and out to OBS as events. The command router also calls the OBS bridge and the bot sender; the voice pipeline writes answers into the state store.

### Options considered

| Option | How it works | For | Against |
| --- | --- | --- | --- |
| **A. Rust service + Browser Sources + obs-websocket** (chosen) | Service serves overlay pages on localhost; OBS loads them as Browser Sources; service controls OBS over obs-websocket | Nothing installed into OBS. A crash in the companion doesn't take the stream down. Overlays reload in place. Controls live in a native gpui-kit app. Works with any OBS 28+ | Each Browser Source is a Chromium instance with some CPU cost. Needs a local port |
| B. Native OBS plugin (C/C++, or Rust via `obs-wrapper`) | A `.dll`/`.so` loaded into the OBS process | Direct access to frames, audio and custom sources | A panic or model crash kills OBS mid-stream. Built per OBS version and per OS. `obs-wrapper` describes itself as incomplete. AI models would share OBS's process |
| C. OBS Lua/Python script | Script runs inside OBS's scripting host | Quick for small automations | Can't reasonably host gRPC, speech-to-text and an LLM |

### Why A works

- [obs-websocket 5](https://github.com/obsproject/obs-websocket/releases/tag/5.0.0) is [bundled with OBS from version 28](https://obsproject.com/da/blog/obs-studio-and-obs-websocket-join-forces), listens on port 4455, and has password auth on by default. It can switch scenes, toggle sources and filters, read stats, and broadcast custom events.
- [Browser Sources](https://github.com/obsproject/obs-browser) are Chromium-based with modern web APIs, and expose a `window.obsstudio` JavaScript object for OBS events such as the source becoming visible.
- On macOS, the Browser Source comes with OBS's official build, so there is nothing extra to install.
- Keeping the companion outside OBS means it isn't tied to OBS at all. The same overlays and command engine could later drive your own Rust streaming client, as long as it can render a web view or consume the event WebSocket.

### When a native plugin would make sense

Only if a later version needs something the two channels can't give: drawing the mascot without a Chromium instance, reading OBS's mixed audio rather than the raw mic, or a custom video filter. Even then, keep it a thin plugin that talks to `kyoshid` over a local socket, with no logic inside OBS.

### Daemon and desktop app

Split the product into a headless daemon and a thin app, so the stream never depends on a window being open.

- **kyoshid** owns everything that must keep running: the YouTube connection, commands, state, the overlay server, OBS control and the voice log. It has no UI.
- **Kyoshi** (the app) reads and changes state through kyoshid's local API: request/response calls for edits plus the same event stream the overlays get.
- **kyoshi-stt** is a small Swift helper that kyoshid starts and stops. It owns the mic and Apple's speech API, and talks to kyoshid through JSON lines on stdin/stdout.
- The local API runs over a Unix domain socket, so it isn't reachable from the network. Only the overlay server listens on `127.0.0.1`, because OBS needs a URL.
- Events, commands and state types live in a shared `kyoshi-core` crate used by both Rust binaries, so the app and daemon can't drift apart.
- All three binaries ship inside one `Kyoshi.app` bundle. The app starts kyoshid if it isn't running; quitting from the menu bar asks whether to stop the daemon too. One bundle also keeps macOS permission prompts (microphone, speech recognition) tied to one app.
- For development, kyoshid also runs on its own from the terminal, and the app can attach to it.

## YouTube integration

Read chat with `liveChatMessages.streamList` over gRPC, not by polling. Quota is the real constraint, and streaming is the only way a 4-hour stream fits comfortably.

### Reading chat

1. At startup, call `liveBroadcasts.list` for the channel's active broadcast and read its `snippet.liveChatId` ([1 unit](https://developers.google.com/youtube/data/determine_quota_cost)).
2. Open [`streamList`](https://developers.google.com/youtube/data/live/reference/rest/v3/liveChatMessages/streamList). It sends recent history first, then pushes new messages over the open connection. Each call costs 5 units.
3. Store every response's `nextPageToken`. On disconnect, reconnect with it as `pageToken` and the API resumes where it left off, so no messages are lost or duplicated.
4. YouTube ships a [Python demo and a `.proto` file](https://developers.google.com/youtube/data/live/streaming-live-chat). In Rust, generate the client from that proto with `tonic` and `prost`. The demo accepts either an API key or an OAuth token.

The fallback is `liveChatMessages.list` polling, also 5 units per call. At one call every 5 seconds, the 10,000-unit daily quota is gone after 2,000 calls, about 2.8 hours, before any bot replies. Polling is for emergencies only.

One gRPC quirk: a disabled chat and an ended chat return the same error code. On that error, re-check the broadcast's status before deciding to reconnect or shut down.

### Sending messages (the bot)

- The bot posts with `liveChatMessages.insert` (20 units) and deletes with `liveChatMessages.delete` (20 units). Deleting requires the channel owner or a chat moderator.
- Create a separate Google account with its own YouTube channel for the bot, so replies don't appear under the streamer's name. Sign it in through OAuth with the `youtube` scope.
- Make the bot a moderator of the main channel's chat. This is a one-off step the owner does in YouTube Studio or via `liveChatModerators.insert`.
- Quota is per Google Cloud project, not per account. Both the streamer's and the bot's calls draw from the same 10,000 units.
- The quota resets at midnight Pacific Time, which is 09:00 in Lagos during US winter time (08:00 in summer). A stream that crosses that hour gets a fresh budget mid-stream.

### Quota budget for a 4-hour stream

The counts below are planning assumptions, not measurements. They show that bot replies dominate the bill.

| Call | Units each | Assumed count | Units |
| --- | --- | --- | --- |
| `liveChatMessages.insert` (bot replies) | 20 | 100 | 2,000 |
| `liveChatMessages.delete` (moderation) | 20 | 20 | 400 |
| `streamList` (initial + reconnects) | 5 | 50 | 250 |
| `liveBroadcasts.list` | 1 | 10 | 10 |
| **Total** |  |  | **2,660 of 10,000** |

The service needs a quota governor: it counts units spent today, refuses bot replies below a reserve (e.g. 1,000 units), and shows the remaining budget in the Kyoshi app.

### Not chosen

- **Scraping the pop-out chat page** (how most free chat overlays work) costs no quota, but it breaks when YouTube changes the page and can't post as a bot. Keep it as a possible read-only fallback, not the main path.
- **Third-party chat aggregators** such as [Social Stream Ninja](https://github.com/steveseguin/social_stream) already cover overlays across 100+ sites. They are worth studying for UX, but they don't give a Rust-native command and AI pipeline.

## AI: Apple on-device transcription, DeepSeek summaries

Use macOS's own speech-to-text (SpeechAnalyzer) for transcription and DeepSeek for summaries, so Kyoshi ships no speech or language model and keeps the Mac's load as low as it can be. Transcription only needs to be good enough to summarise, not caption-quality. Answers to chat come from precomputed summaries, so a viewer's question never waits on a network call.

### Pipeline

1. **Capture:** a small Swift helper, `kyoshi-stt`, reads the mic with AVAudioEngine at 16 kHz mono.
2. **Silence gate:** a plain loudness threshold skips silent stretches. No VAD model is needed.
3. **Transcription:** the helper feeds audio to SpeechAnalyzer with a SpeechTranscriber module and asks for final results only (no live partial results, which are extra work Kyoshi doesn't need). It writes one JSON line per segment (start, end, text) to stdout.
4. **Storage:** kyoshid reads those lines and stores them as timestamped transcript rows in SQLite, with full-text search (FTS5).
5. **Rolling summary:** every 5 minutes, kyoshid sends the new transcript plus the active to-do item to DeepSeek for a 2 to 3 sentence summary.
6. **Stream summary:** after each rolling summary, the stream-level summary is refreshed from all rolling summaries plus the stream title.
7. **Answering:** `!whatsup` and `!about` use the right summary and the last few minutes of transcript. The answer is capped at about 40 words, cached until the next summary, and shown on the overlay.

When the stream isn't live or the voice log is paused, kyoshid stops the helper process entirely, so transcription costs nothing.

### Speech-to-text: lightest option first

| Option | How Rust reaches it | Model shipped by Kyoshi | Notes |
| --- | --- | --- | --- |
| **Apple SpeechAnalyzer + SpeechTranscriber** (default) | Swift helper process, JSON lines over stdout | None: the system downloads and manages it | macOS 26 or later. [Fully on-device](https://blog.addpipe.com/apple-speechanalyzer-api/), built for long-form audio, and used by Notes and Voice Memos. A Swift-only API, so there are no `objc2` bindings for it |
| Apple SFSpeechRecognizer, on-device mode | [`objc2-speech`](https://docs.rs/crate/objc2-speech/0.3.2) bindings, directly in kyoshid | None | Older API. Developers report [earlier text being discarded between sentences](https://developer.apple.com/forums/thread/731761) and [memory limits in long sessions](https://developer.apple.com/forums/thread/715516?page=2). Only worth it if the Mac is on macOS 15 |
| Whisper `tiny.en` via whisper.cpp | `whisper-cpp-plus` with Metal | The smallest Whisper model | About 44x real time on a base M4 per [published benchmarks](https://www.promptquorum.com/zh/local-llms/apple-silicon-whisper-metal-benchmark). Fallback only if Apple's model handles your voice badly |

**Why Apple's API is the default:** the model belongs to macOS, not to Kyoshi. There's no download, no model held in Kyoshi's memory and nothing to tune. Apple built it for long recordings, and [early tests found it faster than Whisper](https://macrumors.com/2025/06/18/apple-transcription-api-faster-than-whisper). For a voice log that only feeds summaries, that is the best ratio of load to usefulness available on a Mac.

**Why a helper process, not a Rust binding:** SpeechAnalyzer is a Swift async API with no Objective-C surface. A \~200-line Swift command-line helper is simpler than an FFI bridge. It also keeps a crash in speech code from taking kyoshid down, and stopping the process frees its resources completely. The open-source [`yap` CLI](https://blog.addpipe.com/apple-speechanalyzer-api/) does much the same thing and is a useful reference.

**Before committing:** record 10 minutes of your own stream talk (with keyboard noise) and run it through the helper. Check which English locales `SpeechTranscriber.supportedLocales` offers and pick the one that handles your accent best. The bar is "the summary is right", not "every word is right". Only if that fails, try Whisper `tiny.en`.

### Summariser: DeepSeek API

- **Model:** `deepseek-flash`, called at `https://api.deepseek.com` in OpenAI format ([pricing and models](https://api-docs.deepseek.com/quick_start/pricing)). Any OpenAI-compatible Rust client works, e.g. `async-openai` pointed at that base URL, or plain `reqwest`.
- **Turn thinking mode off.** It is on by default, and reasoning tokens are billed as output. Summaries don't need it.
- **Use JSON output** so every summary comes back in a fixed shape (`summary`, `topics`, `current_task`).
- **Keep the system prompt identical on every call.** DeepSeek charges far less for cached input, and a stable prefix is what gets cached.
- **Behind a trait.** Put the summariser behind a `Summariser` trait with DeepSeek as the only v1 implementation. A local `llama-cpp-2` implementation can be added later without touching the rest of kyoshid.
- **Failure mode:** if a call fails, keep the last good summary and label answers with its age ("as of 8 minutes ago"). Retry on the next cycle; never block chat on the API.

### Cost for a 4-hour stream

Token counts are planning estimates. Prices are DeepSeek's published per-million-token rates for `deepseek-flash`.

| Call | Calls | Input tokens each | Output tokens each |
| --- | --- | --- | --- |
| Rolling summary (every 5 min) | 48 | \~1,500 | \~150 |
| Stream summary refresh | 48 | \~4,000 (grows over the stream) | \~200 |
| `!whatsup` / `!about` answer (cached between summaries) | up to 48 | \~1,000 | \~60 |
| **Total** |  | **\~310K** | **\~20K** |

At peak rates ($0.30 per million input on a cache miss, $1.20 per million output) that is about **$0.12 per stream**; off-peak rates are half, about **$0.06**. Peak hours are 01:00 to 04:00 and 06:00 to 10:00 UTC on weekdays, which is 02:00 to 05:00 and 07:00 to 11:00 in Lagos. Evening and weekend streams are off-peak.

### Guardrails

- In v1, `!whatsup` and `!about` take no free-text argument. Viewer text never reaches the model, which removes prompt injection from chat.
- Every answer passes the same word filter as chat before it appears anywhere.
- **What leaves the Mac:** only transcript excerpts, the active task title and the stream title, and only while the broadcast is live and the voice log isn't paused. Audio never leaves.
- **Where it goes:** DeepSeek's [privacy policy](https://cdn.deepseek.com/policies/en-US/deepseek-privacy-policy-2025-02-14.html) says it stores collected data on servers in the People's Republic of China. Stream speech is already public, so the real exposure is anything said while you forgot to pause. The pause hotkey and the recording indicator matter more now.
- The API key lives in the macOS Keychain, not in the config file.
- The local transcript and summaries stay in SQLite. A "wipe log" button deletes them for a session (it can't delete what DeepSeek already received).

## Tech stack and components

Two Rust binaries ship in one macOS app bundle: `kyoshid` (the daemon) and `Kyoshi` (the gpui-kit desktop app). The overlays are small web pages that kyoshid serves to OBS from localhost.

| Layer | Choice | Why |
| --- | --- | --- |
| Platform | macOS 26 or later on Apple Silicon (M4) | Needed for Apple's SpeechAnalyzer; one target to test |
| Desktop app | [`gpui-kit`](https://raw.githubusercontent.com/longbridge/gpui-kit/main/README.md) (GPUI + gpui-component) | One dependency that pins a matching GPUI release; 60+ components, dockable resizable panels, Markdown rendering and built-in charts |
| App to daemon | Unix domain socket: request/response calls plus an event stream | Not reachable from the network |
| Shared types | `kyoshi-core` crate | Events, commands and state defined once for both Rust binaries |
| Daemon runtime | `tokio` | Needed by Axum, `tonic` and `obws` |
| Overlay server | Axum (HTTP + WebSocket) on `127.0.0.1` | Serves overlay pages to OBS and pushes events to them |
| Overlays | Vue 3 + Vite, embedded in kyoshid with `rust-embed` | Browser Sources need web pages; one build artefact |
| Storage | SQLite (SeaORM or `sqlx`), FTS5 for transcript search | Single file, no server |
| YouTube chat (read) | `tonic` + `prost` from YouTube's `stream_list.proto` | Push-based, low quota |
| YouTube REST (write, lookup) | `reqwest` | `insert`, `delete`, `liveBroadcasts.list` |
| OAuth and secrets | `oauth2` with a loopback redirect; YouTube tokens and the DeepSeek key in the macOS Keychain via `keyring` | No secrets in config files |
| OBS control | [`obws`](https://docs.rs/crate/obws/latest) over obs-websocket 5 | Scenes, sources, filters, stats |
| Mic capture + speech-to-text | `kyoshi-stt` Swift helper: AVAudioEngine + SpeechAnalyzer/SpeechTranscriber | System-managed model; no model shipped or loaded by Kyoshi |
| Helper protocol | Child process; JSON lines on stdout (segments), commands on stdin (start, pause, stop) | No FFI; a crash can't take kyoshid down |
| Speech-to-text fallback | Whisper `tiny.en` via `whisper-cpp-plus` (Metal), behind a feature flag | Only if Apple's model handles your voice badly |
| Summaries | DeepSeek API (`deepseek-flash`) via an OpenAI-compatible client | See the AI section |
| Hotkeys | `global-hotkey` | Pause voice log, tick task, start Pomodoro without switching windows |
| Config | TOML file for commands, cooldowns, overlay themes | Editable in the app or by hand; versionable in git |

GPUI has its own async executor, separate from tokio. Keep tokio inside kyoshid, and give the app a small socket client that runs on GPUI's background executor (or on a dedicated tokio thread) rather than mixing runtimes in the UI.

### Internal components

- **Chat ingest:** owns the `streamList` connection, reconnects with the page token, normalises messages into one internal type.
- **Command router:** parses `!commands`, checks permission and cooldowns, runs actions.
- **State store:** to-do list, notices, Pomodoro and mascot queue. The single source of truth; overlays only render it.
- **Event bus:** a `tokio::sync::broadcast` channel. Every change is an event (`ChatMessage`, `TaskDone`, `PomodoroPhase`, `MascotAction`, ...).
- **Overlay gateway:** a WebSocket at `/ws` that forwards events to every connected overlay and sends a full state snapshot on connect, so a reloaded browser source catches up instantly.
- **OBS bridge:** an `obws` client that turns command actions into OBS requests.
- **Bot sender:** queues outgoing chat messages, enforces a send rate and the quota governor.
- **Voice pipeline and summariser:** as described in the AI section.

### Overlay pages

Each widget is its own URL, so each can be placed, sized and cropped separately in OBS: `/overlay/chat`, `/overlay/todo`, `/overlay/ticker`, `/overlay/pomodoro`, `/overlay/mascot`, `/overlay/answer`. All use a transparent background. The mascot is a sprite sheet drawn on a `<canvas>`, driven by a small state machine (idle, then the queued action, then back to idle).

## Risks and open questions

The two biggest risks are running out of YouTube quota mid-stream and Apple's transcription handling your voice poorly. Both are handled by budgets in the service, not by hoping.

| Risk | Impact | Mitigation |
| --- | --- | --- |
| Quota runs out mid-stream | Bot goes silent; chat may stop if reconnects fail | Quota governor with a reserve; answers on screen by default; ask Google for a quota increase once stable |
| Apple's model handles your accent or coding vocabulary poorly | Vague or wrong summaries | Test in phase 0 on your own recordings; try each supported English locale; fall back to Whisper `tiny.en` |
| Mac is below macOS 26 | SpeechAnalyzer isn't available | Check in phase 0; fall back to Whisper `tiny.en` (or SFSpeechRecognizer on-device mode) |
| `kyoshi-stt` crashes or hangs | Voice log stops | kyoshid restarts it with backoff and shows its status in the app |
| DeepSeek API slow, down or unreachable | Summaries go stale | Keep the last good summary and show its age; retry next cycle; chat and overlays never wait on the API |
| Something private said on stream reaches DeepSeek | Stored on servers in China under DeepSeek's policy | Send only while live and unpaused; pause hotkey; visible recording indicator in the Kyoshi app |
| DeepSeek changes prices or models | Higher cost or broken calls | Model name and rates in config; the app shows spend per stream; `Summariser` trait allows swapping providers |
| Chat floods the mascot | Noisy stream, griefing | Per-user and global cooldowns, queue cap, owner kill switch |
| OAuth tokens expire | Bot or chat reader fails at stream start | Check token health when the app opens and before going live; confirm refresh-token lifetime for a Google Cloud app left in Testing status |
| macOS permissions (mic, speech recognition, hotkeys) not granted | Voice log or hotkeys fail silently | Ship one app bundle; check each permission at startup and show its state in the app with a fix-it button |
| GPUI and gpui-kit change quickly | Upgrades break the app | Pin the gpui-kit version (it pins its GPUI release); keep the app thin so most logic sits in kyoshid |
| App and daemon versions drift | App shows wrong data or crashes | Shared `kyoshi-core` types; version handshake on socket connect |

### Open questions

- [x] Is the Mac on macOS 26 (Tahoe) or later? Apple's SpeechAnalyzer needs it. YES.
- [x] Which English locales does SpeechTranscriber offer on your Mac, and which one handles your voice best? we only need english
- [x] Should kyoshid start at login (a launchd agent) or only when the app opens? only when the app opens.
- [x] Which commands should reply in chat, not just on screen? This sets the quota budget.
- [x] Who draws the mascot, in what style, and how many actions does v1 need? (Generated in code, chibi cartoon style, five actions; see `docs/MASCOT_ART.md`.)
- [x] Should viewers later ask free-text questions (`!ask ...`)? That needs a prompt-injection design before it ships. yes.
- [x] Will X or Twitch chat be added later? If yes, keep the chat-ingest interface platform-neutral from day one. yes.

## Roadmap

Build in four phases, riskiest first. Each phase ends with a real stream, so problems show up under real streaming load, not in a test harness.

&#91;embedded content: roadmap · 4 phases, 4 gates\]

Phase 0 exists to kill the two unknowns early: whether `tonic` talks to YouTube's chat stream cleanly, and whether local speech-to-text is accurate enough on your voice. Tray icon, hotkeys, overlay themes and packaging land alongside phases 2 and 3 as they're needed. No dates are set yet.

## Sources

- [YouTube: liveChatMessages.streamList](https://developers.google.com/youtube/data/live/reference/rest/v3/liveChatMessages/streamList)
- [YouTube: Streaming Live Chat guide (gRPC demo)](https://developers.google.com/youtube/data/live/streaming-live-chat)
- [YouTube: Quota costs](https://developers.google.com/youtube/data/determine_quota_cost)
- [YouTube: liveChatMessages resource](https://developers.google.com/youtube/data/live/reference/rest/v3/liveChatMessages)
- [YouTube: liveChatMessages.insert](https://developers.google.com/youtube/data/live/reference/rest/v3/liveChatMessages/insert)
- [YouTube: liveChatModerators.insert](https://developers.google.com/youtube/data/live/reference/rest/v3/liveChatModerators/insert)
- [obs-websocket 5.0.0 release notes](https://github.com/obsproject/obs-websocket/releases/tag/5.0.0)
- [OBS and obs-websocket join forces (bundled from OBS 28)](https://obsproject.com/da/blog/obs-studio-and-obs-websocket-join-forces)
- [obs-browser (Browser Source, JS API, docks)](https://github.com/obsproject/obs-browser)
- [obws crate](https://docs.rs/crate/obws/latest)
- [obs-wrapper crate](https://docs.rs/crate/obs-wrapper/latest) and [rust-obs-plugins](https://github.com/bennetthardwick/rust-obs-plugins)
- [transcribe-rs](https://docs.rs/crate/transcribe-rs/0.3.0)
- [whisper-cpp-plus](https://docs.rs/crate/whisper-cpp-plus/0.1.3/source/README.md)
- [llama-cpp-2](https://docs.rs/crate/llama-cpp-2/latest)
- [mistral.rs](https://github.com/EricLBuehler/mistral.rs)
- [Best models under 3B (InsiderLLM)](https://insiderllm.com/pdfs/best-models-under-3b-parameters.pdf) and [small model landscape](https://kshirol-dev.github.io/learnAI/SmallModelsLocalAI/02-small-model-landscape.html) for model sizes
- [Social Stream Ninja](https://github.com/steveseguin/social_stream)

Added for the Mac and desktop-app decisions:

- [gpui-kit README](https://raw.githubusercontent.com/longbridge/gpui-kit/main/README.md) and [gpui-component](https://github.com/longbridge/gpui-component)
- [Whisper on Apple Silicon benchmarks (PromptQuorum)](https://www.promptquorum.com/zh/local-llms/apple-silicon-whisper-metal-benchmark)
- [Best speech-to-text on Mac (LocalAIMaster)](https://localaimaster.com/blog/best-speech-to-text-mac)
- [whisper.cpp README (Core ML section)](https://huggingface.co/datasets/echodict/whisper.cpp/blob/main/README.md)

Added for the DeepSeek decision:

- [DeepSeek API: Models and Pricing](https://api-docs.deepseek.com/quick_start/pricing)
- [DeepSeek Privacy Policy](https://cdn.deepseek.com/policies/en-US/deepseek-privacy-policy-2025-02-14.html)
- [DeepSeek API pricing explainer (Activepieces)](https://www.activepieces.com/blog/deepseek-api-pricing-2026-cost-per-1m-tokens.md)

Added for the transcription decision:

- [Apple: SpeechAnalyzer documentation](https://developer.apple.com/documentation/speech/speechanalyzer.md) and [SpeechTranscriber](https://developer.apple.com/documentation/speech/speechtranscriber.md)
- [WWDC25: Bring advanced speech-to-text to your app with SpeechAnalyzer](https://developer.apple.com/videos/play/wwdc2025/277/)
- [A Quick Look at Apple's SpeechAnalyzer API (addpipe)](https://blog.addpipe.com/apple-speechanalyzer-api/)
- [MacRumors: Apple's transcription APIs vs Whisper](https://macrumors.com/2025/06/18/apple-transcription-api-faster-than-whisper)
- [objc2-speech crate](https://docs.rs/crate/objc2-speech/0.3.2)
- Apple developer forum threads on SFSpeechRecognizer: [discarded transcripts](https://developer.apple.com/forums/thread/731761), [memory limits](https://developer.apple.com/forums/thread/715516?page=2)
