import { reactive, ref, type Ref } from "vue";
import { applyEvent, emptySnapshot } from "./reducer";
import { applyTheme } from "./theme";
import {
  PROTOCOL_VERSION,
  type Command,
  type CommandError,
  type KyoshiEvent,
  type KyoshiResult,
  type LogQuery,
  type LogResult,
  type ServerMessage,
  type StateSnapshot,
} from "./types";

const MAX_BACKOFF_MS = 10_000;

export interface Kyoshi {
  state: StateSnapshot;
  connected: Ref<boolean>;
  lastError: Ref<string | null>;
  clearError: () => void;
  sendCommand: (command: Command) => Promise<void>;
  runQuery: <T extends LogResult = LogResult>(query: LogQuery) => Promise<T>;
  subscribe: (listener: (event: KyoshiEvent) => void) => () => void;
}

// Keeps the last known state while disconnected so a stream never flashes empty.
export interface Options {
  url?: string;
  /** Called after each event is applied; for transient effects such as highlights. */
  onEvent?: (event: KyoshiEvent) => void;
  /** Overlay pages apply daemon theme CSS vars to :root; dashboard pages skip this. */
  applyThemeVars?: boolean;
}

function formatError(err: CommandError): string {
  if (err.code === "not_found") return "Item not found";
  return err.reason;
}

function unwrapResult<T>(res: KyoshiResult<T>): { ok: true; value: T } | { ok: false; error: string } {
  if ("Ok" in res) return { ok: true, value: res.Ok };
  return { ok: false, error: formatError(res.Err) };
}

export function useKyoshi({
  url = `${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/ws`,
  onEvent,
  applyThemeVars = true,
}: Options = {}): Kyoshi {
  const state = reactive<StateSnapshot>(emptySnapshot());
  const connected = ref(false);
  const lastError = ref<string | null>(null);
  let backoff = 500;
  let nextId = 1;
  let socket: WebSocket | null = null;

  const pendingResponses = new Map<number, { resolve: () => void; reject: (err: Error) => void }>();
  const pendingQueries = new Map<number, { resolve: (res: LogResult) => void; reject: (err: Error) => void }>();
  const listeners = new Set<(event: KyoshiEvent) => void>();

  const rejectAllPending = (reason: string) => {
    for (const p of pendingResponses.values()) p.reject(new Error(reason));
    pendingResponses.clear();
    for (const p of pendingQueries.values()) p.reject(new Error(reason));
    pendingQueries.clear();
  };

  const open = () => {
    const ws = new WebSocket(url);
    socket = ws;
    ws.onopen = () => {
      backoff = 500;
    };
    ws.onmessage = (ev) => {
      const msg = JSON.parse(ev.data) as ServerMessage;
      switch (msg.type) {
        case "welcome":
          if (msg.protocol_version !== PROTOCOL_VERSION) {
            console.warn(`protocol mismatch: server ${msg.protocol_version}, web ${PROTOCOL_VERSION}`);
          }
          return;
        case "snapshot":
          Object.assign(state, msg.snapshot);
          if (applyThemeVars && msg.snapshot.theme) applyTheme(msg.snapshot.theme);
          connected.value = true;
          return;
        case "event":
          applyEvent(state, msg.event);
          if (applyThemeVars && msg.event.type === "theme_changed") applyTheme(msg.event.theme);
          onEvent?.(msg.event);
          for (const listener of listeners) listener(msg.event);
          return;
        case "response": {
          const p = pendingResponses.get(msg.id);
          if (!p) return;
          pendingResponses.delete(msg.id);
          const unwrapped = unwrapResult(msg.result);
          if (unwrapped.ok) {
            p.resolve();
          } else {
            lastError.value = unwrapped.error;
            p.reject(new Error(unwrapped.error));
          }
          return;
        }
        case "query_result": {
          const p = pendingQueries.get(msg.id);
          if (!p) return;
          pendingQueries.delete(msg.id);
          const unwrapped = unwrapResult(msg.result);
          if (unwrapped.ok) {
            p.resolve(unwrapped.value);
          } else {
            lastError.value = unwrapped.error;
            p.reject(new Error(unwrapped.error));
          }
          return;
        }
      }
    };
    ws.onclose = () => {
      connected.value = false;
      if (socket === ws) socket = null;
      rejectAllPending("Disconnected from kyoshid");
      setTimeout(open, backoff);
      backoff = Math.min(backoff * 2, MAX_BACKOFF_MS);
    };
  };
  open();

  const sendCommand = (command: Command): Promise<void> => {
    if (!socket || socket.readyState !== WebSocket.OPEN) {
      const msg = "Not connected to kyoshid";
      lastError.value = msg;
      return Promise.reject(new Error(msg));
    }
    const id = nextId++;
    return new Promise((resolve, reject) => {
      pendingResponses.set(id, { resolve, reject });
      socket!.send(JSON.stringify({ type: "request", id, command }));
    });
  };

  const runQuery = <T extends LogResult = LogResult>(query: LogQuery): Promise<T> => {
    if (!socket || socket.readyState !== WebSocket.OPEN) {
      const msg = "Not connected to kyoshid";
      lastError.value = msg;
      return Promise.reject(new Error(msg));
    }
    const id = nextId++;
    return new Promise((resolve, reject) => {
      pendingQueries.set(id, {
        resolve: (res) => resolve(res as T),
        reject,
      });
      socket!.send(JSON.stringify({ type: "query", id, query }));
    });
  };

  const clearError = () => {
    lastError.value = null;
  };

  const subscribe = (listener: (event: KyoshiEvent) => void): (() => void) => {
    listeners.add(listener);
    return () => {
      listeners.delete(listener);
    };
  };

  return { state, connected, lastError, clearError, sendCommand, runQuery, subscribe };
}

let sharedDashboardClient: Kyoshi | null = null;

export function useDashboard(): Kyoshi {
  if (!sharedDashboardClient) {
    sharedDashboardClient = useKyoshi({ applyThemeVars: false });
  }
  return sharedDashboardClient;
}
