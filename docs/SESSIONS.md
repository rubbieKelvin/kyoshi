# Sessions

A **session** is one stream as Kyoshi sees it. Everything the stream tools produce belongs to exactly one session: chat, moderation, to-dos, notices, the voice log, summaries, answers and the command log. Settings, commands, themes, accounts and the YouTube quota are shared across sessions.

## Why Kyoshi owns the id

Sessions are Kyoshi's own records (`sessions.id`, shown as `#14`), not YouTube's. A session links to zero or more platform broadcasts in `session_sources`. This keeps chat ingest platform-neutral (Twitch or X can add a source later) and lets a stream that crashed and came back as a new YouTube broadcast stay one session. The live chat id is not used as a key: the reusable "Stream now" broadcast can keep the same chat across streams.

## Lifecycle

```
planned ──go live──▶ live ──end──▶ ended
   ▲                                  │
   └──────── a new planned session ◀──┘
```

- There is always exactly one **open** session (`planned` or `live`). The app's stream pages and every overlay show it. When a session ends, a new planned one opens at once, so overlays clear for the next stream.
- **planned**: the next stream. Tasks and notices added while offline land here, so a stream can be prepared ahead.
- **live**: from going live until it ends. Its `started_at_ms` is when it went live.
- **ended**: read-only history, shown on the Sessions page. Ending stops the Pomodoro and clears the summary and answer caches.

### Automatic and manual mode

`[sessions] auto = true` (the default):

- When chat ingest is reading a live broadcast, the planned session goes live and the broadcast is linked as a source.
- When the broadcast goes away (chat ended, disconnected), the session stays live for `rejoin_minutes` (default 10). A broadcast found in that window joins the same session. After it, the session ends.
- A daemon restart mid-stream keeps the live session; the rejoin window starts again from the restart.

`auto = false`: the streamer presses **Start stream** and **End stream** in the app. Broadcasts are still linked to whatever session is open.

**End stream** works in both modes and ends at once.

## Carry-over

A planned session offers to carry over the previous session's unfinished tasks and notices that don't expire. Carrying copies them (the old session's history is untouched) and can be done once per session. The offer goes away when the session goes live.

## What belongs where

| Per session | Shared |
| --- | --- |
| Chat messages, hidden/highlighted, pinned message | Word filter |
| Tasks, active task | Commands and cooldowns |
| Notices | Settings, themes, hotkeys |
| Transcript, summaries, answers, DeepSeek spend | Accounts and secrets |
| Command log | YouTube quota per Pacific day (each session also counts the units it used) |
| Title, topic (given to the summariser) | Pomodoro and mascot settings, mascot kill switch |

## Data model

```sql
sessions (id, title, topic, status, created_at_ms, started_at_ms, ended_at_ms,
          active_task_id, pinned_message_id, carried_over, quota_units)
session_sources (session_id, platform, live_chat_id, broadcast_id, title, linked_at_ms)
```

`chat_messages`, `tasks`, `notices`, `transcript`, `summaries` and `command_log` carry `session_id REFERENCES sessions(id) ON DELETE CASCADE`. Deleting an ended session deletes everything recorded in it.

Migration `0007_sessions.sql` turns each old `stream` value into an ended session, files old chat messages by time, and moves the current tasks, notices, active task and pinned message onto a new planned session.

## Protocol

`StateSnapshot.session` holds everything that belongs to the open session (`SessionState`: info, chat, pinned, todo, notices, summary, and the previous session for carry-over). The other snapshot fields are shared.

- `Event::SessionOpened { state }` replaces the whole session part; it is sent when a new session opens.
- `Event::SessionChanged { info }` updates title, topic, status or sources.
- Commands: `StartSession`, `EndSession`, `UpdateSession { title, topic }`, `CarryOver`, `DeleteSession { id }`, `WipeVoiceLog { session }`.
- Queries: `Sessions` lists them with counts; `Chat`, `Tasks`, `Transcript`, `Summaries` and `CommandHistory` take a session id.

## App

- The sidebar header always shows the open session: `● LIVE #14 Building the mascot · 1:42`, or `Next stream · planned`.
- Navigation is grouped. **This stream**: Overview, Chat, Stream tools, which all act on the open session. **Kyoshi**: Sessions, Commands, Settings, Diagnostics.
- Overview depends on status. Planned: title, topic, carry-over, readiness checks and Start stream. Live: running time, the stream's numbers and End stream.
- Sessions lists every stream with its date, length and counts. Opening one shows its overview, chat, tasks, transcript, summaries and commands, with rename, wipe voice log and delete.
- Diagnostics holds the daemon log, which isn't tied to a stream.
