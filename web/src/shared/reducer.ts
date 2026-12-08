import { DEFAULT_THEME } from "./theme";
import type { HudLayout, KyoshiEvent, SessionState, StateSnapshot } from "./types";

export function defaultHudLayout(): HudLayout {
  return {
    padding_px: 24,
    gap_px: 12,
    brb_mascot_scale_percent: 100,
    brb_background: {
      kind: "default",
      value: "#123524",
      fit: "cover",
      dim_percent: 0,
    },
    widgets: [
      { id: "chat", enabled: true, zone: "bottom_left", align: "start", order: 0, scale_percent: 100, font_size_px: null, width_px: 380, max_height_px: 420 },
      { id: "todo", enabled: true, zone: "top_left", align: "start", order: 0, scale_percent: 100, font_size_px: null, width_px: null, max_height_px: null },
      { id: "ticker", enabled: true, zone: "top_center", align: "center", order: 0, scale_percent: 100, font_size_px: null, width_px: 900, max_height_px: null },
      { id: "pomodoro", enabled: true, zone: "top_right", align: "end", order: 0, scale_percent: 100, font_size_px: null, width_px: null, max_height_px: null },
      { id: "mascot", enabled: true, zone: "bottom_right", align: "end", order: 0, scale_percent: 150, font_size_px: null, width_px: null, max_height_px: null },
      { id: "answer", enabled: true, zone: "bottom_center", align: "center", order: 0, scale_percent: 100, font_size_px: null, width_px: null, max_height_px: null },
    ],
  };
}

export const MAX_CHAT = 200;

export function emptySession(): SessionState {
  return {
    info: {
      id: 0,
      title: "",
      topic: "",
      status: "planned",
      created_at_ms: 0,
      started_at_ms: null,
      ended_at_ms: null,
      sources: [],
      carried_over: false,
      quota_units: 0,
    },
    chat: [],
    pinned: null,
    todo: { tasks: [], active: null },
    notices: [],
    summary: { rolling: null, stream: null, error: null, spend_micro_usd: 0 },
    screen_snapshots: [],
    previous: null,
  };
}

export function emptySnapshot(): StateSnapshot {
  return {
    session: emptySession(),
    word_filter: [],
    pomodoro: { phase: "focus", status: "idle", round: 1, rounds_before_long: 4, duration_secs: 1500, remaining_secs: 1500, ends_at_ms: null },
    mascot: { enabled: true, ai_enabled: true, brb_mode: false, mood: "neutral", prop: "none", model: "AstroNacho_VRM.vrm", telemetry: [] },
    quota: { used: 0, budget: 10000, reserve: 1000, resets_at_ms: 0 },
    obs: { status: "disabled", scene: null },
    youtube: { status: "not_configured", detail: null, bot_ready: false },
    voice: { status: "idle", detail: null, restarts: 0 },
    health: { items: [], checked_at_ms: null, checking: false },
    theme: { ...DEFAULT_THEME },
    hud: defaultHudLayout(),
    info: { overlay_port: 7878, hotkeys: { tick_task: "", start_pomodoro: "", toggle_voice: "" } },
    commands: [],
    settings: [],
    auth: {
      streamer: { status: "signed_out", channel: null, detail: null },
      bot: { status: "signed_out", channel: null, detail: null },
    },
    secrets: { google_client_secret: false, obs_password: false, deepseek_key: false, vision_key: false },
  };
}

// Events can repeat what a snapshot already contains (see gateway.rs), so every case is idempotent.
export function applyEvent(snap: StateSnapshot, e: KyoshiEvent): void {
  const s = snap.session;
  switch (e.type) {
    case "session_opened":
      snap.session = e.state;
      return;
    case "session_changed":
      if (s.info.id === e.info.id) s.info = e.info;
      return;
    case "chat_message":
      if (s.chat.some((c) => c.message.id === e.message.id)) return;
      s.chat.push({ message: e.message, hidden: false, highlighted: false });
      if (s.chat.length > MAX_CHAT) s.chat.splice(0, s.chat.length - MAX_CHAT);
      return;
    case "message_hidden": {
      const c = s.chat.find((c) => c.message.id === e.id);
      if (c) c.hidden = e.hidden;
      return;
    }
    case "message_highlighted": {
      const c = s.chat.find((c) => c.message.id === e.id);
      if (c) c.highlighted = e.highlighted;
      return;
    }
    case "message_pinned":
      s.pinned = e.id;
      return;
    case "word_filter_changed":
      snap.word_filter = e.words;
      return;
    case "task_added":
      if (!s.todo.tasks.some((t) => t.id === e.task.id)) s.todo.tasks.push(e.task);
      return;
    case "task_done": {
      const t = s.todo.tasks.find((t) => t.id === e.id);
      if (t) t.done = true;
      return;
    }
    case "task_removed":
      s.todo.tasks = s.todo.tasks.filter((t) => t.id !== e.id);
      if (s.todo.active === e.id) s.todo.active = null;
      return;
    case "task_activated":
      s.todo.active = e.id;
      return;
    case "tasks_reordered": {
      const rank = new Map(e.order.map((id, i) => [id, i]));
      const after = e.order.length;
      s.todo.tasks = s.todo.tasks
        .map((t, i) => ({ t, k: rank.get(t.id) ?? after + i }))
        .sort((a, b) => a.k - b.k)
        .map((x) => x.t);
      return;
    }
    case "notice_added":
      if (!s.notices.some((n) => n.id === e.notice.id)) s.notices.push(e.notice);
      return;
    case "notice_removed":
      s.notices = s.notices.filter((n) => n.id !== e.id);
      return;
    case "summary_changed":
      s.summary = e.state;
      return;
    case "pomodoro_changed":
      snap.pomodoro = e.state;
      return;
    case "theme_changed":
      snap.theme = e.theme;
      return;
    case "hud_layout_changed":
      snap.hud = e.layout;
      return;
    case "mascot_enabled_changed":
      snap.mascot.enabled = e.enabled;
      return;
    case "mascot_ai_enabled_changed":
      snap.mascot.ai_enabled = e.enabled;
      return;
    case "brb_mode_changed":
      snap.mascot.brb_mode = e.enabled;
      return;
    case "mascot_model_changed":
      snap.mascot.model = e.model;
      return;
    case "mascot_direct":
      if (e.mood !== null) snap.mascot.mood = e.mood;
      if (e.prop !== null) snap.mascot.prop = e.prop;
      return;
    case "mascot_telemetry":
      if (snap.mascot.telemetry.some((t) => t.id === e.entry.id)) return;
      snap.mascot.telemetry.push(e.entry);
      if (snap.mascot.telemetry.length > 50) {
        snap.mascot.telemetry.splice(0, snap.mascot.telemetry.length - 50);
      }
      return;
    case "mascot_telemetry_cleared":
      snap.mascot.telemetry = [];
      return;
    case "quota_changed":
      snap.quota = e.state;
      return;
    case "obs_changed":
      snap.obs = e.state;
      return;
    case "youtube_changed":
      snap.youtube = e.state;
      return;
    case "voice_changed":
      snap.voice = e.state;
      return;
    case "health_changed":
      snap.health = e.state;
      return;
    case "commands_changed":
      snap.commands = e.commands;
      return;
    case "auth_changed":
      snap.auth = e.auth;
      return;
    case "secrets_changed":
      snap.secrets = e.secrets;
      return;
    case "settings_changed":
      snap.settings = e.settings;
      snap.info = e.info;
      return;
    case "screen_context_updated":
      if (snap.session.info.id === e.snapshot.session_id) {
        const list = snap.session.screen_snapshots ?? (snap.session.screen_snapshots = []);
        if (!list.some((s) => s.id === e.snapshot.id)) {
          list.push(e.snapshot);
        }
      }
      return;
    // Transient effects: pages that animate them listen separately.
    case "task_highlighted":
    case "todo_expanded":
    case "pomodoro_phase_changed":
    case "pomodoro_highlighted":
    case "answer_shown":
    case "mascot_play":
    case "mascot_cursor":
      return;
  }
}
