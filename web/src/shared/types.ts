// Mirrors kyoshi-core's serde output. Keep in sync with crates/kyoshi-core and bump PROTOCOL_VERSION there.
export const PROTOCOL_VERSION = 5;

export type Role = "everyone" | "member" | "moderator" | "owner";

export interface Badges {
  owner: boolean;
  moderator: boolean;
  member: boolean;
  verified: boolean;
}

export interface Author {
  id: string;
  name: string;
  avatar_url: string | null;
  badges: Badges;
}

export type MessageKind =
  | { kind: "text" }
  | { kind: "super_chat"; amount_micros: number; currency: string; amount_display: string; tier: number }
  | { kind: "new_member"; level: string | null }
  | { kind: "member_milestone"; level: string | null; months: number }
  | { kind: "membership_gift"; count: number };

export interface ChatMessage {
  id: string;
  platform: string;
  author: Author;
  text: string;
  kind: MessageKind;
  published_at_ms: number;
}

export interface ChatEntry {
  message: ChatMessage;
  hidden: boolean;
  highlighted: boolean;
}

export interface Task {
  id: number;
  title: string;
  done: boolean;
}

export interface TodoList {
  tasks: Task[];
  active: number | null;
}

export type NoticeMode = "scroll" | "static";

export interface Notice {
  id: number;
  text: string;
  mode: NoticeMode;
  expires_at_ms: number | null;
}

export type PomodoroPhase = "focus" | "short_break" | "long_break";
export type PomodoroStatus = "idle" | "running" | "paused";
export type PomodoroAction = "start" | "pause" | "skip" | "reset";

export interface PomodoroState {
  phase: PomodoroPhase;
  status: PomodoroStatus;
  round: number;
  rounds_before_long: number;
  duration_secs: number;
  remaining_secs: number;
  ends_at_ms: number | null;
}

export interface Theme {
  font_family: string;
  font_scale_percent: number;
  text_color: string;
  accent: string;
  panel_background: string;
  corner_radius: number;
  text_shadow: boolean;
}

export type HudWidgetId = "chat" | "todo" | "ticker" | "pomodoro" | "mascot" | "answer";

export type HudZone =
  | "top_left"
  | "top_center"
  | "top_right"
  | "middle_left"
  | "center"
  | "middle_right"
  | "bottom_left"
  | "bottom_center"
  | "bottom_right";

export type HudAlign = "start" | "center" | "end";

export interface HudWidgetConfig {
  id: HudWidgetId;
  enabled: boolean;
  zone: HudZone;
  align: HudAlign;
  order: number;
  scale_percent: number;
  font_size_px: number | null;
  width_px: number | null;
  max_height_px: number | null;
}

export type BrbBackgroundKind = "default" | "color" | "image" | "video" | "webpage" | "transparent";

export type BrbBackgroundFit = "cover" | "contain" | "fill";

export interface BrbBackground {
  kind: BrbBackgroundKind;
  value: string;
  fit: BrbBackgroundFit;
  dim_percent: number;
}

export interface HudLayout {
  padding_px: number;
  gap_px: number;
  brb_mascot_scale_percent: number;
  brb_background: BrbBackground;
  widgets: HudWidgetConfig[];
}

export type AnswerKind = "whatsup" | "about";

export interface Answer {
  kind: AnswerKind;
  text: string;
  as_of: string | null;
  seconds: number;
}

export interface SummaryInfo {
  text: string;
  topics: string[];
  current_task: string | null;
  at_ms: number;
}

export interface SummaryState {
  rolling: SummaryInfo | null;
  stream: SummaryInfo | null;
  error: string | null;
  spend_micro_usd: number;
}

export type MascotAction =
  | "jump"
  | "wave"
  | "dance"
  | "spin"
  | "sleep"
  | "nod"
  | "laugh"
  | "think"
  | "surprised"
  | "celebrate"
  | "type"
  | "brush_hair"
  | "drink"
  | "read"
  | "inspect"
  | "chill";

export type MascotMood =
  | "neutral"
  | "happy"
  | "focused"
  | "curious"
  | "playful"
  | "sleepy"
  | "excited"
  | "hyped";

export type MascotProp =
  | "none"
  | "laptop"
  | "comb"
  | "water_bottle"
  | "coffee"
  | "book"
  | "magnifying_glass"
  | "gamepad"
  | "headphones";

export interface MascotSpeech {
  id: number;
  text: string;
  duration_secs: number;
  mood: MascotMood;
}

export type MascotDecisionSource =
  | "ai_director"
  | "local_transcript"
  | "local_chat"
  | "chat_command"
  | "stream_reaction"
  | "manual";

export interface MascotTelemetryEntry {
  id: number;
  at_ms: number;
  source: MascotDecisionSource;
  summary: string;
  context: string | null;
  action: MascotAction | null;
  mood: MascotMood | null;
  prop: MascotProp | null;
  raw_speech: string | null;
  final_speech: string | null;
  blocked_reason: string | null;
  tokens_in: number | null;
  tokens_out: number | null;
}

export interface MascotState {
  enabled: boolean;
  ai_enabled: boolean;
  brb_mode: boolean;
  mood: MascotMood;
  prop: MascotProp;
  model: string;
  telemetry: MascotTelemetryEntry[];
}

export interface QuotaState {
  used: number;
  budget: number;
  reserve: number;
  resets_at_ms: number;
}

export type ObsStatus = "disabled" | "disconnected" | "connecting" | "connected";

export interface ObsState {
  status: ObsStatus;
  scene: string | null;
}

export type ObsAction =
  | { type: "switch_scene"; scene: string }
  | { type: "set_source_visible"; scene: string; source: string; visible: boolean | null }
  | { type: "set_filter_enabled"; source: string; filter: string; enabled: boolean | null };

export type YoutubeStatus = "not_configured" | "disconnected" | "connecting" | "live" | "ended";

export interface YoutubeState {
  status: YoutubeStatus;
  detail: string | null;
  bot_ready: boolean;
}

export type VoiceStatus =
  | "idle"
  | "starting"
  | "listening"
  | "paused"
  | "needs_permission"
  | "restarting"
  | "unavailable"
  | "failed";

export interface VoiceState {
  status: VoiceStatus;
  detail: string | null;
  restarts: number;
}

export type HealthStatus = "ok" | "warning" | "problem";
export type AuthAccount = "streamer" | "bot";
export type SecretKind = "google_client_secret" | "obs_password" | "deepseek_key" | "vision_key";
export type SignInStatus = "signed_out" | "signing_in" | "signed_in" | "failed";

export type HealthFix =
  | { type: "sign_in"; account: AuthAccount }
  | { type: "request_microphone" }
  | { type: "open_microphone_settings" }
  | { type: "prepare_speech" }
  | { type: "capture_screen_now" };

export interface HealthItem {
  id: string;
  label: string;
  status: HealthStatus;
  detail: string | null;
  fix: HealthFix | null;
}

export interface HealthState {
  items: HealthItem[];
  checked_at_ms: number | null;
  checking: boolean;
}

export interface AuthEntry {
  status: SignInStatus;
  channel: string | null;
  detail: string | null;
}

export interface AuthState {
  streamer: AuthEntry;
  bot: AuthEntry;
}

export interface SecretsState {
  google_client_secret: boolean;
  obs_password: boolean;
  deepseek_key: boolean;
  vision_key: boolean;
}

export type CommandAction =
  | { type: "reply"; text: string }
  | { type: "switch_scene"; scene: string }
  | { type: "set_source_visible"; scene: string; source: string; visible: boolean | null }
  | { type: "set_filter_enabled"; source: string; filter: string; enabled: boolean | null };

export interface CommandInfo {
  name: string;
  builtin: boolean;
  enabled: boolean;
  aliases: string[];
  permission: Role;
  user_cooldown_secs: number;
  global_cooldown_secs: number;
  actions: CommandAction[];
  description: string;
}

export interface CommandPatch {
  enabled?: boolean;
  aliases?: string[];
  permission?: Role;
  user_cooldown_secs?: number;
  global_cooldown_secs?: number;
  actions?: CommandAction[];
}

export interface CustomCommandSpec {
  name: string;
  aliases: string[];
  permission: Role;
  user_cooldown_secs: number;
  global_cooldown_secs: number;
  actions: CommandAction[];
}

export type SettingValue = boolean | number | string;

export type SettingKind =
  | { type: "bool" }
  | { type: "int"; min: number; max: number }
  | { type: "float"; min: number; max: number }
  | { type: "text" }
  | { type: "choice"; options: string[] };

export type SettingApply = "live" | "restart";

export interface SettingInfo {
  key: string;
  group: string;
  label: string;
  description: string;
  kind: SettingKind;
  value: SettingValue;
  default: SettingValue;
  apply: SettingApply;
  editable: boolean;
  customised: boolean;
}

export interface DaemonInfo {
  overlay_port: number;
  hotkeys: {
    tick_task: string;
    start_pomodoro: string;
    toggle_voice: string;
  };
}

export type SessionStatus = "planned" | "live" | "ended";

export interface SessionSource {
  platform: string;
  live_chat_id: string;
  broadcast_id: string | null;
  title: string | null;
  linked_at_ms: number;
}

export interface SessionInfo {
  id: number;
  title: string;
  topic: string;
  status: SessionStatus;
  created_at_ms: number;
  started_at_ms: number | null;
  ended_at_ms: number | null;
  sources: SessionSource[];
  carried_over: boolean;
  quota_units: number;
}

export interface PreviousSession {
  id: number;
  title: string;
  ended_at_ms: number | null;
  open_tasks: number;
  lasting_notices: number;
}

export interface ScreenSnapshotInfo {
  id: number;
  session_id: number;
  at_ms: number;
  image_url: string;
  width: number;
  height: number;
  bytes: number;
  summary: string;
  vibe: string;
  activity: string;
}

export interface SessionState {
  info: SessionInfo;
  chat: ChatEntry[];
  pinned: string | null;
  todo: TodoList;
  notices: Notice[];
  summary: SummaryState;
  screen_snapshots?: ScreenSnapshotInfo[];
  previous: PreviousSession | null;
}

export interface SessionSummary {
  info: SessionInfo;
  messages: number;
  tasks_done: number;
  tasks_total: number;
  segments: number;
  summaries: number;
  commands: number;
  spend_micro_usd: number;
  recap: string | null;
}

export interface StateSnapshot {
  session: SessionState;
  word_filter: string[];
  pomodoro: PomodoroState;
  mascot: MascotState;
  quota: QuotaState;
  obs: ObsState;
  youtube: YoutubeState;
  voice: VoiceState;
  health: HealthState;
  theme: Theme;
  hud: HudLayout;
  info: DaemonInfo;
  commands: CommandInfo[];
  settings: SettingInfo[];
  auth: AuthState;
  secrets: SecretsState;
}

export type ModerationAction = "hide" | "unhide" | "highlight" | "unhighlight" | "pin" | "unpin";

export type Command =
  | { type: "start_session" }
  | { type: "end_session" }
  | { type: "update_session"; title: string | null; topic: string | null }
  | { type: "carry_over" }
  | { type: "delete_session"; id: number }
  | { type: "add_task"; title: string }
  | { type: "complete_task"; id: number }
  | { type: "remove_task"; id: number }
  | { type: "complete_active_task" }
  | { type: "set_active_task"; id: number | null }
  | { type: "reorder_tasks"; order: number[] }
  | { type: "moderate"; message_id: string; action: ModerationAction }
  | { type: "set_word_filter"; words: string[] }
  | { type: "simulate_chat"; name: string; role: Role; text: string; kind?: MessageKind }
  | { type: "add_notice"; text: string; mode: NoticeMode; duration_secs: number | null }
  | { type: "remove_notice"; id: number }
  | { type: "clear_notices" }
  | { type: "pomodoro"; action: PomodoroAction }
  | { type: "play_mascot"; action: MascotAction }
  | { type: "set_mascot_enabled"; enabled: boolean }
  | { type: "set_mascot_ai_enabled"; enabled: boolean }
  | { type: "set_brb_mode"; enabled: boolean }
  | { type: "mascot_speak"; text: string; mood?: MascotMood | null; prop?: MascotProp | null }
  | { type: "mascot_set_prop"; prop: MascotProp }
  | { type: "mascot_set_mood"; mood: MascotMood }
  | { type: "set_mascot_model"; model: string }
  | { type: "clear_mascot_telemetry" }
  | { type: "obs"; action: ObsAction }
  | { type: "delete_message"; message_id: string }
  | { type: "update_command"; name: string; patch: CommandPatch }
  | { type: "add_custom_command"; spec: CustomCommandSpec }
  | { type: "delete_custom_command"; name: string }
  | { type: "set_setting"; key: string; value: SettingValue }
  | { type: "reset_setting"; key: string }
  | { type: "set_hud_layout"; layout: HudLayout }
  | { type: "reset_hud_layout" }
  | { type: "set_secret"; kind: SecretKind; value: string }
  | { type: "clear_secret"; kind: SecretKind }
  | { type: "sign_in"; account: AuthAccount }
  | { type: "sign_out"; account: AuthAccount }
  | { type: "connect_youtube" }
  | { type: "disconnect_youtube" }
  | { type: "set_voice_paused"; paused: boolean }
  | { type: "toggle_voice_paused" }
  | { type: "check_health" }
  | { type: "request_microphone" }
  | { type: "prepare_speech" }
  | { type: "capture_screen_now" }
  | { type: "wipe_voice_log"; session?: number | null }
  | { type: "restart_daemon" }
  | { type: "stop_daemon" }
  | { type: "get_snapshot" };

export type LogLevel = "error" | "warn" | "info" | "debug" | "trace";

export type LogQuery =
  | { type: "sessions" }
  | { type: "chat"; session: number; limit: number }
  | { type: "tasks"; session: number }
  | { type: "transcript"; session: number | null; search: string | null; limit: number; before?: number | null }
  | { type: "summaries"; session: number | null }
  | { type: "command_history"; session: number | null; limit: number }
  | { type: "daemon_log"; from_ms: number | null; to_ms: number | null; min_level: LogLevel; limit: number };

export interface TranscriptLine {
  id: number;
  at_ms: number;
  session: number;
  text: string;
}

export interface SummaryLine {
  at_ms: number;
  session: number;
  kind: string;
  text: string;
  topics: string[];
}

export interface CommandLine {
  at_ms: number;
  session: number;
  user: string;
  text: string;
  outcome: string;
}

export interface DaemonLine {
  at_ms: number;
  level: LogLevel;
  message: string;
}

export type LogResult =
  | { type: "sessions"; sessions: SessionSummary[] }
  | { type: "chat"; session: number; entries: ChatEntry[] }
  | { type: "tasks"; session: number; todo: TodoList }
  | { type: "transcript"; lines: TranscriptLine[] }
  | { type: "summaries"; lines: SummaryLine[] }
  | { type: "command_history"; lines: CommandLine[] }
  | { type: "daemon_log"; lines: DaemonLine[] };

export type CommandError =
  | { code: "not_found" }
  | { code: "invalid"; reason: string };

export type KyoshiResult<T> = { Ok: T } | { Err: CommandError };

export type ClientMessage =
  | { type: "hello"; protocol_version: number }
  | { type: "request"; id: number; command: Command }
  | { type: "query"; id: number; query: LogQuery };

export type KyoshiEvent =
  | { type: "session_opened"; state: SessionState }
  | { type: "session_changed"; info: SessionInfo }
  | { type: "chat_message"; message: ChatMessage }
  | { type: "message_hidden"; id: string; hidden: boolean }
  | { type: "message_highlighted"; id: string; highlighted: boolean }
  | { type: "message_pinned"; id: string | null }
  | { type: "word_filter_changed"; words: string[] }
  | { type: "task_added"; task: Task }
  | { type: "task_done"; id: number }
  | { type: "task_removed"; id: number }
  | { type: "task_activated"; id: number | null }
  | { type: "tasks_reordered"; order: number[] }
  | { type: "task_highlighted"; id: number }
  | { type: "todo_expanded"; seconds: number }
  | { type: "notice_added"; notice: Notice }
  | { type: "notice_removed"; id: number }
  | { type: "pomodoro_changed"; state: PomodoroState }
  | { type: "pomodoro_phase_changed"; phase: PomodoroPhase }
  | { type: "pomodoro_highlighted" }
  | { type: "answer_shown"; answer: Answer }
  | { type: "theme_changed"; theme: Theme }
  | { type: "hud_layout_changed"; layout: HudLayout }
  | { type: "mascot_play"; action: MascotAction }
  | { type: "mascot_cursor"; x: number; y: number }
  | { type: "mascot_enabled_changed"; enabled: boolean }
  | { type: "mascot_ai_enabled_changed"; enabled: boolean }
  | { type: "brb_mode_changed"; enabled: boolean }
  | { type: "mascot_model_changed"; model: string }
  | {
      type: "mascot_direct";
      action: MascotAction | null;
      mood: MascotMood | null;
      prop: MascotProp | null;
      speech: MascotSpeech | null;
    }
  | { type: "mascot_telemetry"; entry: MascotTelemetryEntry }
  | { type: "mascot_telemetry_cleared" }
  | { type: "summary_changed"; state: SummaryState }
  | { type: "quota_changed"; state: QuotaState }
  | { type: "obs_changed"; state: ObsState }
  | { type: "youtube_changed"; state: YoutubeState }
  | { type: "voice_changed"; state: VoiceState }
  | { type: "health_changed"; state: HealthState }
  | { type: "commands_changed"; commands: CommandInfo[] }
  | { type: "auth_changed"; auth: AuthState }
  | { type: "secrets_changed"; secrets: SecretsState }
  | { type: "settings_changed"; settings: SettingInfo[]; info: DaemonInfo }
  | { type: "screen_context_updated"; snapshot: ScreenSnapshotInfo };

export type ServerMessage =
  | { type: "welcome"; protocol_version: number }
  | { type: "version_mismatch"; server: number; client: number }
  | { type: "snapshot"; snapshot: StateSnapshot }
  | { type: "event"; event: KyoshiEvent }
  | { type: "response"; id: number; result: KyoshiResult<null> }
  | { type: "query_result"; id: number; result: KyoshiResult<LogResult> };
