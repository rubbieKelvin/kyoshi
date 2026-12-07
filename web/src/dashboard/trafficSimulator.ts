import { ref } from "vue";
import { useDashboard } from "@/shared/socket";
import type { Role } from "@/shared/types";

export type TrafficLevel = "chill" | "active" | "hype";

export const TRAFFIC_RANGES: Record<TrafficLevel, { label: string; minMs: number; maxMs: number }> = {
  chill: { label: "Chill (3.5–8s)", minMs: 3500, maxMs: 8000 },
  active: { label: "Active (1.2–3.5s)", minMs: 1200, maxMs: 3500 },
  hype: { label: "Hype (0.35–1.1s)", minMs: 350, maxMs: 1100 },
};

const trafficLevel = ref<TrafficLevel>("active");
const trafficUsers = ref(
  "Ada, Kai, Milo, Zuri, Leo, Maya, Sam, Nova, Ren, Tobi, Cleo, Ezra, Nia, Felix, Sora, Jace, Kira, Omar, Tessa, Ravi, Yuki, Devon, Iris, Zane",
);
const trafficMessages = ref(
  [
    "hey everyone! how's the stream going?",
    "yo kyoshi!",
    "gm chat, glad i caught this live",
    "good evening from europe!",
    "hello from the lurk zone",
    "just tuned in, hope everyone is having a good day",
    "lol that actually worked",
    "wait why did that compile on the first try",
    "classic off by one error lol",
    "what stack are we building with today?",
    "is that rust or typescript?",
    "how are you liking vue 3 for the overlays?",
    "threejs in an OBS browser source is actually sick",
    "wait how does the daemon talk to the overlay? websockets?",
    "that 3D rig looks super clean",
    "nice catch on that edge case",
    "lurking while i work on my own project",
    "yo what theme are you using in the editor?",
    "what font is that in your terminal?",
    "drink some water!",
    "hydrate check!!",
    "posture check chat",
    "stretch break soon?",
    "gg! clean fix",
    "wait that bug was sneaky",
    "hype! looks so good",
    "brb grabbing coffee",
    "refilling my water bottle brb",
    "hey kyoshi, what do you think?",
    "haha kyoshi vibing in the corner",
    "someone tell kyoshi to do a spin",
    "kyoshi looking focused today",
    "kyoshi is carrying the stream rn",
    "yo kyoshi can you wave at chat?",
    "kyoshi looks like he needs some coffee",
    "wait go back a second, what did that log say?",
    "let's goooo, tests passed!",
    "clippy had zero complaints? impossible",
    "how long have you been streaming today?",
    "this UI is coming together nicely",
    "love the chill vibes in here",
    "are we shipping this today?",
    "that animation transition is smooth",
    "coffee break soon?",
    "10/10 stream as always",
    "the green BRB background is so cozy",
    "who else is coding while watching?",
    "just finished my own PR, time to relax",
    "wait did you see that frame drop or was it just me?",
    "audio levels sound super crisp today",
    "mic quality is dialed in",
    "what OBS canvas resolution do you stream at?",
    "local speech to text on apple silicon is wild",
    "does deepseek cost much for a whole stream?",
    "love that nothing leaves the machine except summaries",
    "this codebase is surprisingly clean",
    "wait what did the last commit do?",
    "refactor time lol",
    "never touch working code right before a demo",
    "ship it!!",
    "W stream",
    "big W",
    "pog",
    "lmaooo",
    "hahaha no way",
    "sheeesh that was fast",
    "respect for writing unit tests on stream",
    "what keyboard switches are those? they sound nice",
    "do you use vim motions or normal keybinds?",
    "dark mode everything",
    "first time catching a stream live, loving the setup",
    "how long did it take to build kyoshi?",
    "do you plan to open source this?",
    "brb mode feels like a cozy game lobby",
    "give kyoshi the laptop!",
    "kyoshi is debugging harder than all of us",
    "can we see the todo list?",
    "pomodoro timer keeping us locked in",
    "focus session let's lock in",
    "take a breather when the timer ends",
    "anyone else procrastinating right now?",
    "monday energy",
    "friday vibes already",
    "wait what time is it for you?",
    "it's 2am here and i'm still watching lol",
    "don't forget to save!",
    "git commit -m 'it works'",
    "cargo check is my best friend",
    "typescript errors are humbling sometimes",
    "css centering strikes again",
    "flexbox saves lives",
    "clean architecture tbh",
    "that speech bubble looks straight out of a comic",
    "switch to another VRM model!",
    "leaf boy is undefeated",
    "astro nacho gang",
    "shoutout to the mods keeping chat chill",
    "welcome in new folks!",
    "grab a snack and settle in",
    "let's see if it passes on the first run",
    "fingers crossed",
    "boom! green checkmarks",
  ].join("\n"),
);
const trafficRunning = ref(false);
const trafficCount = ref(0);
let trafficTimer: number | undefined;

const pickRandom = <T,>(items: T[]): T => items[Math.floor(Math.random() * items.length)];

const pickRole = (): Role => {
  const r = Math.random();
  if (r < 0.1) return "moderator";
  if (r < 0.45) return "member";
  return "everyone";
};

function scheduleNext() {
  if (!trafficRunning.value) return;
  const { minMs, maxMs } = TRAFFIC_RANGES[trafficLevel.value];
  const delay = Math.round(minMs + Math.random() * (maxMs - minMs));
  trafficTimer = window.setTimeout(async () => {
    if (!trafficRunning.value) return;
    const users = trafficUsers.value
      .split(",")
      .map((u) => u.trim())
      .filter(Boolean);
    const lines = trafficMessages.value
      .split("\n")
      .map((l) => l.trim())
      .filter(Boolean);
    if (users.length > 0 && lines.length > 0) {
      const { sendCommand } = useDashboard();
      await sendCommand({
        type: "simulate_chat",
        name: pickRandom(users),
        role: pickRole(),
        text: pickRandom(lines),
      });
      trafficCount.value += 1;
    }
    scheduleNext();
  }, delay);
}

function toggleTraffic() {
  if (trafficRunning.value) {
    trafficRunning.value = false;
    if (trafficTimer !== undefined) {
      clearTimeout(trafficTimer);
      trafficTimer = undefined;
    }
    return;
  }
  trafficCount.value = 0;
  trafficRunning.value = true;
  scheduleNext();
}

export function useTrafficSimulator() {
  return {
    trafficLevel,
    trafficUsers,
    trafficMessages,
    trafficRunning,
    trafficCount,
    toggleTraffic,
  };
}
