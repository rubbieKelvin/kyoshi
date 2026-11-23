// Mirrors kyoshi-core's serde output. Keep in sync with crates/kyoshi-core and bump PROTOCOL_VERSION there.
export const PROTOCOL_VERSION = 2;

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

export interface Notice {
  id: number;
  text: string;
  mode: "scroll" | "static";
  expires_at_ms: number | null;
}

export type PomodoroPhase = "focus" | "short_break" | "long_break";

export interface PomodoroState {
  phase: PomodoroPhase;
  status: "idle" | "running" | "paused";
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

export type AnswerKind = "whatsup" | "about";

export interface Answer {
  kind: AnswerKind;
  text: string;
  as_of: string | null;
  seconds: number;
}

export type MascotAction = "jump" | "wave" | "dance" | "spin" | "sleep";

export type SessionStatus = "planned" | "live" | "ended";

/** The parts of a session the overlays use; the daemon sends more. */
export interface SessionInfo {
  id: number;
  title: string;
  status: SessionStatus;
}

/** Everything that belongs to the open session. Replaced whole when a new session opens. */
export interface SessionState {
  info: SessionInfo;
  chat: ChatEntry[];
  pinned: string | null;
  todo: TodoList;
  notices: Notice[];
}

export interface StateSnapshot {
  session: SessionState;
  word_filter: string[];
  pomodoro: PomodoroState;
  mascot: { enabled: boolean };
  theme: Theme;
}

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
  | { type: "mascot_play"; action: MascotAction }
  | { type: "mascot_enabled_changed"; enabled: boolean };

export type ServerMessage =
  | { type: "welcome"; protocol_version: number }
  | { type: "version_mismatch"; server: number; client: number }
  | { type: "snapshot"; snapshot: StateSnapshot }
  | { type: "event"; event: KyoshiEvent };
