<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useRoute } from "vue-router";
import {
  ArrowDown,
  ArrowUp,
  Camera,
  Check,
  Coffee,
  MessageSquare,
  Pause,
  Play,
  Plus,
  RotateCcw,
  SkipForward,
  Sparkles,
  Star,
  Trash2,
} from "lucide-vue-next";
import { useDashboard } from "@/shared/socket";
import { VRM_CATALOG } from "@/mascot/vrmCatalog";
import type { MascotAction, MascotDecisionSource, MascotMood, MascotProp, NoticeMode } from "@/shared/types";
import Badge from "@/components/ui/Badge.vue";
import Button from "@/components/ui/Button.vue";
import Card from "@/components/ui/Card.vue";
import CardContent from "@/components/ui/CardContent.vue";
import CardDescription from "@/components/ui/CardDescription.vue";
import CardHeader from "@/components/ui/CardHeader.vue";
import CardTitle from "@/components/ui/CardTitle.vue";
import Input from "@/components/ui/Input.vue";
import Select from "@/components/ui/Select.vue";
import Switch from "@/components/ui/Switch.vue";

const route = useRoute();
const { state, sendCommand } = useDashboard();

type StreamTool = "todo" | "ticker" | "pomodoro" | "mascot";
const selectedTool = computed<StreamTool>(() => {
  const q = String(route.query.tool ?? "todo");
  if (q === "ticker" || q === "pomodoro" || q === "mascot") return q;
  return "todo";
});

const newTask = ref("");
const noticeText = ref("");
const noticeMode = ref<NoticeMode>("scroll");
const noticeMinutes = ref("");
const nowMs = ref(Date.now());
let timerId: number | undefined;

onMounted(() => {
  timerId = window.setInterval(() => {
    nowMs.value = Date.now();
  }, 1000);
});

onUnmounted(() => {
  if (timerId !== undefined) clearInterval(timerId);
});

const addTask = async () => {
  const title = newTask.value.trim();
  if (!title) return;
  await sendCommand({ type: "add_task", title });
  newTask.value = "";
};

const moveTask = (index: number, delta: -1 | 1) => {
  const tasks = [...state.session.todo.tasks];
  const target = index + delta;
  if (target < 0 || target >= tasks.length) return;
  const [item] = tasks.splice(index, 1);
  tasks.splice(target, 0, item);
  return sendCommand({ type: "reorder_tasks", order: tasks.map((t) => t.id) });
};

const addNotice = async () => {
  const text = noticeText.value.trim();
  if (!text) return;
  const mins = Number(noticeMinutes.value);
  const duration_secs = noticeMinutes.value.trim() && Number.isFinite(mins) && mins > 0 ? Math.round(mins * 60) : null;
  await sendCommand({ type: "add_notice", text, mode: noticeMode.value, duration_secs });
  noticeText.value = "";
  noticeMinutes.value = "";
};

const pomoSeconds = computed(() => {
  const p = state.pomodoro;
  if (p.status === "running" && p.ends_at_ms !== null) {
    return Math.max(0, Math.ceil((p.ends_at_ms - nowMs.value) / 1000));
  }
  return p.remaining_secs;
});

const pomoFormatted = computed(() => {
  const m = Math.floor(pomoSeconds.value / 60)
    .toString()
    .padStart(2, "0");
  const s = (pomoSeconds.value % 60).toString().padStart(2, "0");
  return `${m}:${s}`;
});

const mascotActions: MascotAction[] = [
  "wave",
  "jump",
  "dance",
  "spin",
  "celebrate",
  "laugh",
  "nod",
  "think",
  "surprised",
  "type",
  "brush_hair",
  "drink",
  "read",
  "inspect",
  "chill",
  "sleep",
];

const mascotMoods: MascotMood[] = [
  "neutral",
  "happy",
  "focused",
  "curious",
  "playful",
  "sleepy",
  "excited",
  "hyped",
];

const mascotProps: MascotProp[] = [
  "none",
  "laptop",
  "comb",
  "water_bottle",
  "coffee",
  "book",
  "magnifying_glass",
  "gamepad",
  "headphones",
];

const speechInput = ref("");

const sendMascotSpeech = async () => {
  const text = speechInput.value.trim();
  if (!text) return;
  await sendCommand({ type: "mascot_speak", text });
  speechInput.value = "";
};

const updateBrbMascotScale = (raw: string) => {
  const num = Number(raw);
  if (Number.isNaN(num)) return;
  const next = JSON.parse(JSON.stringify(state.hud));
  next.brb_mascot_scale_percent = Math.min(500, Math.max(50, Math.round(num)));
  return sendCommand({ type: "set_hud_layout", layout: next });
};

type TelemetryFilter = "all" | MascotDecisionSource;
const telemetryFilter = ref<TelemetryFilter>("all");

const formatBytes = (bytes: number) => `${Math.round(bytes / 1024)} KB`;
const capturingScreen = ref(false);
const captureScreenNow = async () => {
  capturingScreen.value = true;
  try {
    await sendCommand({ type: "capture_screen_now" });
  } finally {
    capturingScreen.value = false;
  }
};
const recentScreenSnapshots = computed(() =>
  [...(state.session.screen_snapshots ?? [])].reverse().slice(0, 8),
);

const sourceLabels: Record<MascotDecisionSource, string> = {
  ai_director: "AI Director",
  local_transcript: "Local Voice",
  local_chat: "Local Chat",
  chat_command: "Chat !cmd",
  stream_reaction: "Reaction",
  manual: "Manual",
};

const filteredTelemetry = computed(() => {
  const list = state.mascot.telemetry.slice().reverse();
  if (telemetryFilter.value === "all") return list;
  return list.filter((t) => t.source === telemetryFilter.value);
});

const formatTelemetryTime = (ms: number) =>
  new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
</script>

<template>
  <div class="space-y-6">
    <!-- To-Do List -->
    <Card v-if="selectedTool === 'todo'">
      <CardHeader>
        <CardTitle>To-Do List</CardTitle>
        <CardDescription>Manage stream tasks synced to /overlay/todo</CardDescription>
      </CardHeader>
      <CardContent class="space-y-4">
        <form class="flex gap-2" @submit.prevent="addTask">
          <Input v-model="newTask" placeholder="Add a task…" />
          <Button type="submit">
            <Plus class="size-4" />
            Add
          </Button>
        </form>

        <div class="space-y-2">
          <div v-if="state.session.todo.tasks.length === 0" class="py-6 text-center text-sm text-muted-foreground">
            No tasks yet.
          </div>
          <div
            v-for="(task, index) in state.session.todo.tasks"
            :key="task.id"
            :class="[
              'flex flex-col gap-2 rounded-none border p-3 sm:flex-row sm:items-center sm:justify-between',
              state.session.todo.active === task.id ? 'border-emerald-500/50 bg-emerald-500/10' : 'bg-background/50',
            ]"
          >
            <div class="flex items-center gap-2.5 min-w-0">
              <button
                :class="[
                  'flex h-5 w-5 shrink-0 items-center justify-center rounded border transition-colors cursor-pointer',
                  task.done ? 'border-emerald-500 bg-emerald-500 text-white' : 'border-input hover:border-primary',
                ]"
                @click="!task.done && sendCommand({ type: 'complete_task', id: task.id })"
              >
                <Check v-if="task.done" class="size-3.5" />
              </button>
              <span :class="['text-sm break-words sm:truncate', task.done && 'line-through text-muted-foreground']">
                {{ task.title }}
              </span>
            </div>

            <div class="flex items-center gap-0.5 self-end shrink-0 sm:self-auto">
              <Button
                v-if="!task.done"
                size="icon"
                variant="ghost"
                class="h-7 w-7"
                title="Set active"
                @click="
                  sendCommand({
                    type: 'set_active_task',
                    id: state.session.todo.active === task.id ? null : task.id,
                  })
                "
              >
                <Star
                  class="size-3.5"
                  :class="state.session.todo.active === task.id ? 'fill-amber-400 text-amber-400' : ''"
                />
              </Button>
              <Button size="icon" variant="ghost" class="h-7 w-7" :disabled="index === 0" @click="moveTask(index, -1)">
                <ArrowUp class="size-3.5" />
              </Button>
              <Button
                size="icon"
                variant="ghost"
                class="h-7 w-7"
                :disabled="index === state.session.todo.tasks.length - 1"
                @click="moveTask(index, 1)"
              >
                <ArrowDown class="size-3.5" />
              </Button>
              <Button
                size="icon"
                variant="ghost"
                class="h-7 w-7 text-red-400"
                @click="sendCommand({ type: 'remove_task', id: task.id })"
              >
                <Trash2 class="size-3.5" />
              </Button>
            </div>
          </div>
        </div>
      </CardContent>
    </Card>

    <!-- Notice Ticker -->
    <Card v-else-if="selectedTool === 'ticker'">
      <CardHeader class="flex flex-row items-center justify-between gap-3">
        <div>
          <CardTitle>Notice Ticker</CardTitle>
          <CardDescription>Banners & scrolling notices on /overlay/ticker</CardDescription>
        </div>
        <Button
          v-if="state.session.notices.length > 0"
          size="sm"
          variant="outline"
          class="shrink-0"
          @click="sendCommand({ type: 'clear_notices' })"
        >
          Clear All
        </Button>
      </CardHeader>
      <CardContent class="space-y-4">
        <form class="space-y-2.5" @submit.prevent="addNotice">
          <Input v-model="noticeText" placeholder="Notice text…" />
          <div class="grid grid-cols-2 gap-2 sm:flex">
            <Select v-model="noticeMode" class="sm:w-32">
              <option value="scroll">Scroll</option>
              <option value="static">Static</option>
            </Select>
            <Input v-model="noticeMinutes" type="number" min="1" placeholder="Mins (blank = lasting)" />
            <Button type="submit" class="col-span-2 sm:col-span-1">Add</Button>
          </div>
        </form>

        <div class="space-y-2">
          <div v-if="state.session.notices.length === 0" class="py-6 text-center text-sm text-muted-foreground">
            No active notices.
          </div>
          <div
            v-for="notice in state.session.notices"
            :key="notice.id"
            class="flex items-center justify-between gap-2 rounded-none border bg-background/50 p-3"
          >
            <div class="min-w-0 space-y-0.5">
              <p class="truncate text-sm">{{ notice.text }}</p>
              <div class="flex items-center gap-1.5">
                <Badge variant="secondary">{{ notice.mode }}</Badge>
                <span class="text-xs text-muted-foreground">
                  {{ notice.expires_at_ms ? "Timed" : "Lasting" }}
                </span>
              </div>
            </div>
            <Button
              size="icon"
              variant="ghost"
              class="h-7 w-7 text-red-400 shrink-0"
              @click="sendCommand({ type: 'remove_notice', id: notice.id })"
            >
              <Trash2 class="size-3.5" />
            </Button>
          </div>
        </div>
      </CardContent>
    </Card>

    <!-- Pomodoro -->
    <Card v-else-if="selectedTool === 'pomodoro'">
      <CardHeader class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <CardTitle>Pomodoro Timer</CardTitle>
          <CardDescription>Focus & break timer synced to /overlay/pomodoro</CardDescription>
        </div>
        <Badge variant="secondary" class="self-start capitalize sm:self-auto">
          {{ state.pomodoro.phase.replace("_", " ") }} · Round {{ state.pomodoro.round }}/{{ state.pomodoro.rounds_before_long }}
        </Badge>
      </CardHeader>
      <CardContent class="flex flex-col items-center space-y-5 py-6">
        <div class="text-5xl font-bold tracking-tight tabular-nums">{{ pomoFormatted }}</div>
        <div class="flex flex-wrap items-center justify-center gap-2">
          <Button
            v-if="state.pomodoro.status !== 'running'"
            @click="sendCommand({ type: 'pomodoro', action: 'start' })"
          >
            <Play class="size-4" />
            {{ state.pomodoro.status === "paused" ? "Resume" : "Start" }}
          </Button>
          <Button v-else variant="secondary" @click="sendCommand({ type: 'pomodoro', action: 'pause' })">
            <Pause class="size-4" />
            Pause
          </Button>
          <Button variant="outline" @click="sendCommand({ type: 'pomodoro', action: 'skip' })">
            <SkipForward class="size-4" />
            Skip
          </Button>
          <Button variant="outline" @click="sendCommand({ type: 'pomodoro', action: 'reset' })">
            <RotateCcw class="size-4" />
            Reset
          </Button>
        </div>
      </CardContent>
    </Card>

    <!-- Mascot -->
    <div v-else-if="selectedTool === 'mascot'" class="space-y-6">
    <Card>
      <CardHeader class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <div class="flex items-center gap-2">
            <CardTitle>3D Mascot</CardTitle>
            <Badge variant="secondary" class="capitalize">{{ state.mascot.mood }}</Badge>
            <Badge v-if="state.mascot.prop !== 'none'" variant="outline" class="capitalize">
              {{ state.mascot.prop.replace("_", " ") }}
            </Badge>
          </div>
          <CardDescription>Trigger animations, moods, contextual props, AI brain & BRB mode</CardDescription>
        </div>
        <div class="flex flex-wrap items-center gap-4">
          <div class="flex items-center gap-2">
            <span class="text-xs text-muted-foreground">BRB</span>
            <Switch
              :model-value="state.mascot.brb_mode"
              @update:model-value="(val) => sendCommand({ type: 'set_brb_mode', enabled: val })"
            />
          </div>
          <div class="flex items-center gap-2">
            <span class="text-xs text-muted-foreground">AI</span>
            <Switch
              :model-value="state.mascot.ai_enabled"
              @update:model-value="(val) => sendCommand({ type: 'set_mascot_ai_enabled', enabled: val })"
            />
          </div>
          <div class="flex items-center gap-2">
            <span class="text-xs text-muted-foreground">Chat !cmds</span>
            <Switch
              :model-value="state.mascot.enabled"
              @update:model-value="(val) => sendCommand({ type: 'set_mascot_enabled', enabled: val })"
            />
          </div>
        </div>
      </CardHeader>
      <CardContent class="space-y-4">
        <form class="flex flex-col gap-2 sm:flex-row" @submit.prevent="sendMascotSpeech">
          <Input v-model="speechInput" placeholder="Speak in speech bubble (moderated)..." />
          <div class="flex gap-2 shrink-0">
            <Button type="submit" variant="secondary" class="flex-1 sm:flex-none">
              <MessageSquare class="size-4" />
              Say
            </Button>
            <Button
              type="button"
              :variant="state.mascot.brb_mode ? 'default' : 'outline'"
              :class="
                state.mascot.brb_mode
                  ? 'flex-1 sm:flex-none bg-emerald-600 hover:bg-emerald-700 text-white'
                  : 'flex-1 sm:flex-none'
              "
              @click="sendCommand({ type: 'set_brb_mode', enabled: !state.mascot.brb_mode })"
            >
              <Coffee class="size-4" />
              {{ state.mascot.brb_mode ? "Exit BRB" : "BRB" }}
            </Button>
          </div>
        </form>

        <div class="space-y-1.5">
          <div class="flex items-center justify-between">
            <p class="text-xs font-medium text-muted-foreground">BRB Mascot Scale</p>
            <span class="font-mono text-xs font-medium">{{ state.hud.brb_mascot_scale_percent ?? 100 }}%</span>
          </div>
          <input
            type="range"
            min="50"
            max="500"
            step="10"
            :value="state.hud.brb_mascot_scale_percent ?? 100"
            class="w-full cursor-pointer accent-primary"
            @input="updateBrbMascotScale(($event.target as HTMLInputElement).value)"
          />
        </div>

        <div class="space-y-1.5">
          <p class="text-xs font-medium text-muted-foreground">Character (VRM)</p>
          <div class="flex flex-wrap gap-1.5">
            <Button
              v-for="vrm in VRM_CATALOG"
              :key="vrm.file"
              size="sm"
              :variant="state.mascot.model === vrm.file ? 'default' : 'outline'"
              @click="sendCommand({ type: 'set_mascot_model', model: vrm.file })"
            >
              {{ vrm.label }}
            </Button>
          </div>
        </div>

        <div class="space-y-1.5">
          <p class="text-xs font-medium text-muted-foreground">Actions</p>
          <div class="flex flex-wrap gap-1.5">
            <Button
              v-for="action in mascotActions"
              :key="action"
              size="sm"
              variant="outline"
              class="capitalize"
              @click="sendCommand({ type: 'play_mascot', action })"
            >
              <Sparkles class="size-3" />
              {{ action.replace("_", " ") }}
            </Button>
          </div>
        </div>

        <div class="space-y-1.5">
          <p class="text-xs font-medium text-muted-foreground">Summon Prop</p>
          <div class="flex flex-wrap gap-1.5">
            <Button
              v-for="prop in mascotProps"
              :key="prop"
              size="sm"
              :variant="state.mascot.prop === prop ? 'default' : 'outline'"
              class="capitalize"
              @click="sendCommand({ type: 'mascot_set_prop', prop })"
            >
              {{ prop.replace("_", " ") }}
            </Button>
          </div>
        </div>

        <div class="space-y-1.5">
          <p class="text-xs font-medium text-muted-foreground">Mood</p>
          <div class="flex flex-wrap gap-1.5">
            <Button
              v-for="mood in mascotMoods"
              :key="mood"
              size="sm"
              :variant="state.mascot.mood === mood ? 'default' : 'outline'"
              class="capitalize"
              @click="sendCommand({ type: 'mascot_set_mood', mood })"
            >
              {{ mood }}
            </Button>
          </div>
        </div>
      </CardContent>
    </Card>

    <Card>
      <CardHeader class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <div class="flex items-center gap-2">
            <CardTitle>Mascot Telemetry</CardTitle>
            <Badge variant="secondary">{{ state.mascot.telemetry.length }}</Badge>
          </div>
          <CardDescription>Every AI & local decision, chosen action/prop/mood, speech & full context</CardDescription>
        </div>
        <div class="flex flex-wrap items-center gap-2">
          <Select v-model="telemetryFilter" class="w-36 h-8 text-xs">
            <option value="all">All sources</option>
            <option value="ai_director">AI Director</option>
            <option value="local_transcript">Local Voice</option>
            <option value="local_chat">Local Chat</option>
            <option value="chat_command">Chat !cmd</option>
            <option value="stream_reaction">Reaction</option>
            <option value="manual">Manual</option>
          </Select>
          <Button
            size="sm"
            variant="outline"
            :disabled="state.mascot.telemetry.length === 0"
            @click="sendCommand({ type: 'clear_mascot_telemetry' })"
          >
            <Trash2 class="size-3.5" />
            Clear
          </Button>
        </div>
      </CardHeader>
      <CardContent class="space-y-2.5 max-h-[60dvh] overflow-y-auto">
        <div v-if="filteredTelemetry.length === 0" class="py-8 text-center text-sm text-muted-foreground">
          No mascot decisions recorded yet.
        </div>
        <div
          v-for="entry in filteredTelemetry"
          :key="entry.id"
          class="border bg-background/50 p-3 space-y-2 sm:p-4"
        >
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div class="flex flex-wrap items-center gap-2">
              <span class="font-mono text-xs text-muted-foreground tabular-nums">
                {{ formatTelemetryTime(entry.at_ms) }}
              </span>
              <Badge :variant="entry.source === 'ai_director' ? 'default' : 'secondary'">
                {{ sourceLabels[entry.source] }}
              </Badge>
              <span class="text-sm font-medium">{{ entry.summary }}</span>
            </div>
            <span
              v-if="entry.tokens_in !== null && entry.tokens_out !== null"
              class="font-mono text-[11px] text-muted-foreground tabular-nums"
            >
              {{ entry.tokens_in }} in / {{ entry.tokens_out }} out
            </span>
          </div>

          <div
            v-if="entry.action || entry.mood || entry.prop"
            class="flex flex-wrap items-center gap-1.5"
          >
            <Badge v-if="entry.action" variant="outline">action: {{ entry.action }}</Badge>
            <Badge v-if="entry.mood" variant="outline">mood: {{ entry.mood }}</Badge>
            <Badge v-if="entry.prop" variant="outline">prop: {{ entry.prop }}</Badge>
          </div>

          <div v-if="entry.final_speech" class="border-l-2 border-primary bg-card px-3 py-2 text-sm">
            “{{ entry.final_speech }}”
          </div>
          <div
            v-else-if="entry.blocked_reason"
            class="border-l-2 border-red-500 bg-red-500/10 px-3 py-2 text-xs text-red-400"
          >
            Blocked ({{ entry.blocked_reason }}): {{ entry.raw_speech }}
          </div>

          <details v-if="entry.context" class="text-xs text-muted-foreground">
            <summary class="cursor-pointer select-none hover:text-foreground">View context</summary>
            <pre class="mt-2 whitespace-pre-wrap break-words border bg-card p-3 font-mono text-[11px] leading-relaxed text-foreground/85">{{ entry.context }}</pre>
          </details>
        </div>
      </CardContent>
    </Card>

    <Card>
      <CardHeader class="flex flex-row items-center justify-between gap-2">
        <div>
          <CardTitle class="flex items-center gap-2">
            <Camera class="size-4 text-primary" />
            Screen Context Log
          </CardTitle>
          <CardDescription>
            Compressed screenshots logged in this session (auto-pruned after the next stream ends).
          </CardDescription>
        </div>
        <Button size="sm" variant="outline" :disabled="capturingScreen" @click="captureScreenNow">
          <Camera class="size-3.5" />
          {{ capturingScreen ? "Capturing..." : "Capture Now" }}
        </Button>
      </CardHeader>
      <CardContent class="space-y-3">
        <p v-if="!recentScreenSnapshots.length" class="py-4 text-center text-sm text-muted-foreground">
          No screen snapshots logged in this session yet.
        </p>
        <div
          v-for="snap in recentScreenSnapshots"
          :key="snap.id"
          class="flex flex-col gap-3 rounded-none border bg-background/50 p-3 sm:flex-row"
        >
          <a :href="snap.image_url" target="_blank" class="shrink-0 overflow-hidden border bg-black/40 sm:w-44">
            <img :src="snap.image_url" :alt="snap.activity || 'Screen snapshot'" class="h-24 w-full object-cover" />
          </a>
          <div class="min-w-0 flex-1 space-y-1.5">
            <div class="flex flex-wrap items-center gap-1.5 text-xs">
              <Badge v-if="snap.activity" variant="secondary">{{ snap.activity }}</Badge>
              <Badge v-if="snap.vibe" variant="outline">{{ snap.vibe }}</Badge>
              <span class="font-mono text-muted-foreground">
                {{ new Date(snap.at_ms).toLocaleTimeString() }} · {{ snap.width }}×{{ snap.height }} · {{ formatBytes(snap.bytes) }}
              </span>
            </div>
            <p class="text-sm text-foreground/90">{{ snap.summary }}</p>
          </div>
        </div>
      </CardContent>
    </Card>
    </div>
  </div>
</template>
