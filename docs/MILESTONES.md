# Kyoshi v1 — Milestones

Derived from `docs/PRD.md`. The PRD roadmap names four phases, riskiest first, each ending in a real stream. Its diagram isn't in text form, so the phase contents below are inferred from the PRD's feature priorities, risks and the note that tray, hotkeys, themes and packaging land alongside phases 2 and 3. No dates are set; milestones are ordered, not scheduled.

**v1 done when:** one 4-hour coding stream runs end to end on Kyoshi, inside the 10,000-unit YouTube daily quota, with AI cost of a few cents.

## Phase 0 — Kill the unknowns

Goal: prove the two risky integrations before building on them. Throwaway spikes are fine; keep the findings.

### for me to do manually in 0.2
1. In Google Cloud Console, create a project and enable YouTube Data API v3.
2. Open OAuth consent screen. Pick External, leave the status as Testing, and add your streamer Google account as a test user. Add the youtube scope.
3. Create an OAuth client ID of type Desktop app, and copy its client ID and secret.
4. Run:
KYOSHI_CLIENT_ID=... KYOSHI_CLIENT_SECRET=... cargo run -p kyoshi-daemon --example oauth_spike
   This opens the browser and completes the loopback redirect. It then calls channels.list?mine=true and saves the refresh token with an issue timestamp to .spike/tokens.json, which is now gitignored.
5. To check refresh-token lifetime in Testing status, run the same command with refresh appended after about 7 days. Google documents a 7-day expiry for Testing apps. The command prints the token's age and whether the refresh worked.

| # | Milestone | Done when |
| --- | --- | --- |
| 0.1 | Workspace scaffold | `kyoshi-core`, `kyoshi-daemon`, `kyoshi-app` build (done) |
| 0.2 | Google Cloud project + OAuth | Streamer sign-in via loopback redirect works; refresh-token lifetime in Testing status confirmed |
| 0.3 | `tonic` client for `streamList` | `stream_list.proto` compiled with `prost`; live chat messages print from a real broadcast; reconnect with `nextPageToken` loses and duplicates nothing; disabled vs ended chat error handled |
| 0.4 | `kyoshi-stt` Swift spike | CLI emits JSON lines (start, end, text) from the mic with final results only and a loudness silence gate; 10 min of real stream talk with keyboard noise recorded |
| 0.5 | STT accuracy verdict | Pick the best English locale from `SpeechTranscriber.supportedLocales`; a summary of the transcript reads as correct. If not, decide on Whisper `tiny.en` behind a feature flag |

**Gate:** a stream where chat is read live through `tonic`, plus a recorded transcript judged good enough to summarise.

## Phase 1 — Core loop and P0 features

Goal: chat on screen and commands working, with the architecture the rest builds on.

| # | Milestone | Done when |
| --- | --- | --- |
| 1.1 | `kyoshi-core` types | Events (`ChatMessage`, `TaskDone`, ...), commands, state snapshot types and `PROTOCOL_VERSION` defined with serde |
| 1.2 | Daemon skeleton | tokio runtime, `tokio::sync::broadcast` event bus, TOML config loader, logging, graceful shutdown |
| 1.3 | Storage | SQLite with migrations; tables for chat log and tasks; survives restart |
| 1.4 | Chat ingest | Platform-neutral ingest trait; YouTube implementation normalises text, Super Chat and member messages, badges and avatars |
| 1.5 | Overlay gateway | Axum on `127.0.0.1`: `/ws` sends a full snapshot on connect, then events; `rust-embed` serves overlay pages |
| 1.6 | Vue/Vite overlay project | Transparent-background pages, shared WS client; `/overlay/chat` and `/overlay/todo` |
| 1.7 | Chat overlay | Messages appear within a couple of seconds; `!` messages hidden; Super Chat and member styles; pin, hide, highlight and word filter |
| 1.8 | Command router | Names, aliases, permission levels, per-user and global cooldowns, queue cap; built-ins `!help`, `!task`, `!todo`, `!pomo` stub |
| 1.9 | To-do list | Ordered list with one active item; owner `!todo add` and `!todo done`; overlay animation; persisted |
| 1.10 | Local API v0 | Unix socket with version handshake, request/response calls and event stream; a CLI client can drive the daemon |
| 1.11 | OBS check | Overlays loaded as Browser Sources in OBS 28+ |

**Gate:** a real stream showing the chat overlay, working `!commands` and the to-do list, started from the terminal.

## Phase 2 — Stream tools, bot, OBS and the app

Goal: the remaining stream features, the bot, and the Kyoshi app as the control surface.

| # | Milestone | Done when |
| --- | --- | --- |
| 2.1 | Notice ticker | Scroll and static modes, expiry, `!notice`; `/overlay/ticker` |
| 2.2 | Pomodoro | Timer runs in the daemon; focus, short and long breaks and rounds configurable; phase events; `!pomo` and its owner controls; `/overlay/pomodoro`; survives overlay reload |
| 2.3 | Mascot | Sprite sheet on canvas with an idle state machine; `!jump`, `!wave`, `!dance`, `!spin`, `!sleep`; action queue, cooldowns and cap; `!mascot on/off` kill switch; reacts to members, Super Chats, task done and breaks |
| 2.4 | Mascot art | Original sprite sheet delivered (open question in the PRD: who draws it, in what style, how many actions) |
| 2.5 | Bot sender and quota governor | Bot account OAuth and moderator setup; rate-limited queue; units counted per day against the 10,000 budget; replies refused below the reserve; `!help` replies in chat |
| 2.6 | OBS bridge | `obws` client: scene switch, source toggle, filter enable as command actions; connection status |
| 2.7 | Kyoshi app shell | gpui-kit app attaches to a running kyoshid over the socket client (kept off GPUI/tokio mixing) with a version handshake |
| 2.8 | App views | Live status (YouTube, OBS, mic, quota), Chat feed with feature/hide/delete, Stream tools (to-do, notices, Pomodoro, mascot test buttons), Settings (sign-in, OBS, overlay URLs) |
| 2.9 | Commands editor | Commands, permissions and cooldowns edited in a form that writes the TOML config |
| 2.10 | Global hotkeys | `global-hotkey` for tick task and start Pomodoro |
| 2.11 | Menu-bar icon | Next task and start Pomodoro without raising the window |

**Gate:** a stream run from the Kyoshi app with all non-voice features, bot replies within the quota budget, and viewers controlling the mascot.

## Phase 3 — Voice log, summaries and release

Goal: the AI feature, then harden and package for the 4-hour run.

| # | Milestone | Done when |
| --- | --- | --- |
| 3.1 | `kyoshi-stt` helper | Productionised from the spike; stdin start, pause and stop; JSON-line segments; permission handling |
| 3.2 | Helper supervision | kyoshid spawns and stops it only while live and unpaused, restarts on crash with backoff, status shown in the app |
| 3.3 | Transcript storage | Timestamped rows in SQLite with FTS5 search |
| 3.4 | `Summariser` trait + DeepSeek | `deepseek-flash`, thinking off, JSON output, stable system prompt, key in Keychain; failures keep the last good summary with its age |
| 3.5 | Rolling and stream summaries | Every 5 min rolling summary with the active task; stream summary refreshed from them and the stream title |
| 3.6 | `!whatsup` and `!about` | About 40-word answers, cached until the next summary, word-filtered, shown on `/overlay/answer`; no viewer text reaches the model |
| 3.7 | Privacy controls | Pause hotkey, visible recording indicator in the app, wipe-log button, spend per stream shown |
| 3.8 | Logs views | Searchable transcript, summaries, command history and daemon logs by stream |
| 3.9 | Token and permission health | Checked at app open and before going live; mic, speech and hotkey permission states with fix-it buttons |
| 3.10 | Packaging | One `Kyoshi.app` bundle with all three binaries; app starts kyoshid if absent; quit asks whether to stop the daemon; permission prompts tied to the bundle |
| 3.11 | Overlay themes | Theme options in TOML config |
| 3.12 | v1 acceptance stream | 4-hour stream completes with quota under 10,000 units, AI cost a few cents, and no daemon crash or stalled overlay |

**Gate (v1):** the acceptance stream.

## Cross-cutting

- Chat flooding is controlled by cooldowns, queue caps and the kill switch from the first command onward, not added later.
- Keep `kyoshi-core` the single home for shared types so the app and daemon can't drift; bump `PROTOCOL_VERSION` on breaking changes.
- Pin the gpui-kit version; keep logic in kyoshid so app upgrades stay cheap.
- Every phase ends with a real stream; record what broke before starting the next phase.

## Open items from the PRD

- ~~Mascot artist, style and action count~~: decided in 2.4, see `docs/MASCOT_ART.md`.
- Final `!ask` prompt-injection design is post-v1.
- Twitch and X stay post-v1, but ingest stays platform-neutral from 1.4.
