import { reactive, ref, type Ref } from "vue";
import { applyEvent, emptySnapshot } from "./reducer";
import { applyTheme } from "./theme";
import { PROTOCOL_VERSION, type KyoshiEvent, type ServerMessage, type StateSnapshot } from "./types";

const MAX_BACKOFF_MS = 10_000;

export interface Kyoshi {
  state: StateSnapshot;
  connected: Ref<boolean>;
}

// Keeps the last known state while disconnected so a stream never flashes empty.
export interface Options {
  url?: string;
  /** Called after each event is applied; for transient effects such as highlights. */
  onEvent?: (event: KyoshiEvent) => void;
}

export function useKyoshi({
  url = `${location.protocol === "https:" ? "wss" : "ws"}://${location.host}/ws`,
  onEvent,
}: Options = {}): Kyoshi {
  const state = reactive<StateSnapshot>(emptySnapshot());
  const connected = ref(false);
  let backoff = 500;

  const open = () => {
    const ws = new WebSocket(url);
    ws.onopen = () => {
      backoff = 500;
    };
    ws.onmessage = (ev) => {
      const msg = JSON.parse(ev.data) as ServerMessage;
      switch (msg.type) {
        case "welcome":
          if (msg.protocol_version !== PROTOCOL_VERSION) {
            console.warn(`protocol mismatch: server ${msg.protocol_version}, overlay ${PROTOCOL_VERSION}`);
          }
          return;
        case "snapshot":
          Object.assign(state, msg.snapshot);
          if (msg.snapshot.theme) applyTheme(msg.snapshot.theme);
          connected.value = true;
          return;
        case "event":
          applyEvent(state, msg.event);
          if (msg.event.type === "theme_changed") applyTheme(msg.event.theme);
          onEvent?.(msg.event);
          return;
      }
    };
    ws.onclose = () => {
      connected.value = false;
      setTimeout(open, backoff);
      backoff = Math.min(backoff * 2, MAX_BACKOFF_MS);
    };
  };
  open();

  return { state, connected };
}
