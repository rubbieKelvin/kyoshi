<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  AlertTriangle,
  Check,
  CheckCircle2,
  Coffee,
  Copy,
  ExternalLink,
  Layers,
  Play,
  RefreshCw,
  Square,
  XCircle,
  Youtube,
} from "lucide-vue-next";
import { useDashboard } from "@/shared/socket";
import type { HealthFix } from "@/shared/types";
import Badge from "@/components/ui/Badge.vue";
import Button from "@/components/ui/Button.vue";
import Card from "@/components/ui/Card.vue";
import CardContent from "@/components/ui/CardContent.vue";
import CardDescription from "@/components/ui/CardDescription.vue";
import CardHeader from "@/components/ui/CardHeader.vue";
import CardTitle from "@/components/ui/CardTitle.vue";
import Dialog from "@/components/ui/Dialog.vue";
import Input from "@/components/ui/Input.vue";

const { state, sendCommand } = useDashboard();

const titleInput = ref(state.session.info.title);
const topicInput = ref(state.session.info.topic);
const confirmEndOpen = ref(false);
const copiedWidget = ref<string | null>(null);

watch(
  () => [state.session.info.id, state.session.info.title, state.session.info.topic],
  ([, title, topic]) => {
    titleInput.value = String(title ?? "");
    topicInput.value = String(topic ?? "");
  },
);

const saveSession = async () => {
  await sendCommand({
    type: "update_session",
    title: titleInput.value,
    topic: topicInput.value,
  });
};

const canCarryOver = computed(() => {
  const prev = state.session.previous;
  return (
    state.session.info.status === "planned" &&
    !state.session.info.carried_over &&
    prev !== null &&
    prev.open_tasks + prev.lasting_notices > 0
  );
});

const runHealthFix = (fix: HealthFix) => {
  switch (fix.type) {
    case "sign_in":
      return sendCommand({ type: "sign_in", account: fix.account });
    case "request_microphone":
      return sendCommand({ type: "request_microphone" });
    case "prepare_speech":
      return sendCommand({ type: "prepare_speech" });
    case "open_microphone_settings":
      alert("Open macOS System Settings > Privacy & Security > Microphone to grant access.");
  }
};

const fixLabel = (fix: HealthFix) => {
  switch (fix.type) {
    case "sign_in":
      return `Sign in (${fix.account})`;
    case "request_microphone":
      return "Request Mic";
    case "prepare_speech":
      return "Prepare Speech";
    case "open_microphone_settings":
      return "Mic Settings";
  }
};

const overlays = [
  { name: "hud", label: "Unified HUD (All Overlays)" },
  { name: "chat", label: "Chat Overlay" },
  { name: "todo", label: "To-Do List" },
  { name: "ticker", label: "Notice Ticker" },
  { name: "pomodoro", label: "Pomodoro Timer" },
  { name: "mascot", label: "Mascot" },
  { name: "answer", label: "Voice Answer (!whatsup / !about)" },
];

const overlayUrl = (name: string) => `${location.origin}/overlay/${name}`;

const copyUrl = async (name: string) => {
  await navigator.clipboard.writeText(overlayUrl(name));
  copiedWidget.value = name;
  setTimeout(() => {
    if (copiedWidget.value === name) copiedWidget.value = null;
  }, 1800);
};
</script>

<template>
  <div class="space-y-6">
    <!-- Session Hero Card -->
    <Card>
      <CardHeader class="flex flex-col gap-4 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <div class="flex items-center gap-2.5">
            <CardTitle class="text-xl">
              {{ state.session.info.title.trim() || `Stream #${state.session.info.id}` }}
            </CardTitle>
            <Badge :variant="state.session.info.status === 'live' ? 'success' : 'secondary'">
              {{ state.session.info.status === "live" ? "Live" : "Planned" }}
            </Badge>
          </div>
          <CardDescription class="mt-1">
            {{
              state.session.info.status === "planned"
                ? "Set up your title, topic, tasks, and notices before going live."
                : "Your stream is live. Overlays and voice summaries are active."
            }}
          </CardDescription>
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <Button
            :variant="state.mascot.brb_mode ? 'default' : 'outline'"
            :class="state.mascot.brb_mode ? 'bg-emerald-600 hover:bg-emerald-700 text-white' : ''"
            @click="sendCommand({ type: 'set_brb_mode', enabled: !state.mascot.brb_mode })"
          >
            <Coffee class="size-4" />
            {{ state.mascot.brb_mode ? "Back from BRB" : "BRB Mode" }}
          </Button>
          <Button v-if="canCarryOver" variant="outline" @click="sendCommand({ type: 'carry_over' })">
            Carry Over ({{ (state.session.previous?.open_tasks ?? 0) + (state.session.previous?.lasting_notices ?? 0) }})
          </Button>
          <Button
            v-if="state.session.info.status === 'planned'"
            @click="sendCommand({ type: 'start_session' })"
          >
            <Play class="size-4" />
            Go Live
          </Button>
          <Button
            v-else-if="state.session.info.status === 'live'"
            variant="destructive"
            @click="confirmEndOpen = true"
          >
            <Square class="size-4" />
            End Stream
          </Button>
        </div>
      </CardHeader>

      <CardContent>
        <form class="grid gap-4 sm:grid-cols-2" @submit.prevent="saveSession">
          <div class="space-y-1.5">
            <label class="text-xs font-medium text-muted-foreground">Stream Title</label>
            <Input v-model="titleInput" placeholder="e.g. Building Kyoshi Web UI" />
          </div>
          <div class="space-y-1.5">
            <label class="text-xs font-medium text-muted-foreground">Topic (used by AI summaries)</label>
            <div class="flex gap-2">
              <Input v-model="topicInput" placeholder="What is this stream about?" />
              <Button type="submit" variant="secondary">Save</Button>
            </div>
          </div>
        </form>
      </CardContent>
    </Card>

    <!-- Live Integrations Grid -->
    <div class="grid gap-4 sm:grid-cols-3">
      <Card>
        <CardHeader class="pb-3">
          <CardDescription>YouTube Live Chat</CardDescription>
          <CardTitle class="flex items-center justify-between text-base">
            <span class="capitalize">{{ state.youtube.status.replace("_", " ") }}</span>
            <Youtube class="size-4 text-red-400" />
          </CardTitle>
        </CardHeader>
        <CardContent class="flex items-center justify-between gap-2">
          <span class="truncate text-xs text-muted-foreground">
            {{ state.youtube.detail ?? (state.youtube.bot_ready ? "Bot ready" : "Bot not ready") }}
          </span>
          <Button
            v-if="state.youtube.status === 'disconnected' || state.youtube.status === 'ended'"
            size="sm"
            variant="outline"
            @click="sendCommand({ type: 'connect_youtube' })"
          >
            Connect
          </Button>
          <Button
            v-else-if="state.youtube.status === 'live' || state.youtube.status === 'connecting'"
            size="sm"
            variant="outline"
            @click="sendCommand({ type: 'disconnect_youtube' })"
          >
            Disconnect
          </Button>
        </CardContent>
      </Card>

      <Card>
        <CardHeader class="pb-3">
          <CardDescription>OBS Studio</CardDescription>
          <CardTitle class="flex items-center justify-between text-base">
            <span class="capitalize">{{ state.obs.status }}</span>
            <Layers class="size-4 text-blue-400" />
          </CardTitle>
        </CardHeader>
        <CardContent>
          <span class="text-xs text-muted-foreground">
            {{ state.obs.scene ? `Active scene: ${state.obs.scene}` : "No active scene" }}
          </span>
        </CardContent>
      </Card>

      <Card>
        <CardHeader class="pb-3">
          <CardDescription>YouTube API Quota</CardDescription>
          <CardTitle class="text-base tabular-nums">
            {{ state.quota.used.toLocaleString() }} / {{ state.quota.budget.toLocaleString() }}
          </CardTitle>
        </CardHeader>
        <CardContent>
          <div class="h-1.5 w-full overflow-hidden rounded-none bg-secondary">
            <div
              class="h-full bg-emerald-500 transition-all"
              :style="{ width: `${Math.min(100, (state.quota.used / Math.max(1, state.quota.budget)) * 100)}%` }"
            />
          </div>
        </CardContent>
      </Card>
    </div>

    <div class="grid gap-6 lg:grid-cols-2">
      <!-- Health & Readiness -->
      <Card>
        <CardHeader class="flex flex-row items-center justify-between gap-3">
          <div>
            <CardTitle>Stream Readiness</CardTitle>
            <CardDescription>System checks for auth, OBS, mic, and speech</CardDescription>
          </div>
          <Button variant="outline" size="sm" class="shrink-0" :disabled="state.health.checking" @click="sendCommand({ type: 'check_health' })">
            <RefreshCw class="size-3.5" :class="{ 'animate-spin': state.health.checking }" />
            Check
          </Button>
        </CardHeader>
        <CardContent class="space-y-2.5">
          <div v-if="state.health.items.length === 0" class="text-sm text-muted-foreground">
            No health checks reported yet.
          </div>
          <div
            v-for="item in state.health.items"
            :key="item.id"
            class="flex flex-col gap-2.5 rounded-none border bg-background/50 p-3.5 sm:flex-row sm:items-center sm:justify-between sm:gap-3"
          >
            <div class="flex items-start gap-2.5 min-w-0">
              <CheckCircle2 v-if="item.status === 'ok'" class="mt-0.5 size-4 shrink-0 text-emerald-400" />
              <AlertTriangle v-else-if="item.status === 'warning'" class="mt-0.5 size-4 shrink-0 text-amber-400" />
              <XCircle v-else class="mt-0.5 size-4 shrink-0 text-red-400" />
              <div class="min-w-0">
                <p class="text-sm font-medium">{{ item.label }}</p>
                <p v-if="item.detail" class="text-xs text-muted-foreground break-words">{{ item.detail }}</p>
              </div>
            </div>
            <Button v-if="item.fix" size="sm" variant="secondary" class="self-start shrink-0 sm:self-auto" @click="runHealthFix(item.fix)">
              {{ fixLabel(item.fix) }}
            </Button>
          </div>
        </CardContent>
      </Card>

      <!-- OBS Browser Source URLs -->
      <Card>
        <CardHeader>
          <CardTitle>OBS Browser Sources</CardTitle>
          <CardDescription>Copy these transparent overlay URLs into OBS</CardDescription>
        </CardHeader>
        <CardContent class="space-y-2">
          <div
            v-for="o in overlays"
            :key="o.name"
            class="flex items-center justify-between gap-2 rounded-none border bg-background/50 px-3.5 py-2.5"
          >
            <div class="min-w-0">
              <p class="text-sm font-medium">{{ o.label }}</p>
              <p class="truncate font-mono text-xs text-muted-foreground">{{ overlayUrl(o.name) }}</p>
            </div>
            <div class="flex items-center gap-1 shrink-0">
              <Button size="icon" variant="ghost" title="Copy URL" @click="copyUrl(o.name)">
                <Check v-if="copiedWidget === o.name" class="size-4 text-emerald-400" />
                <Copy v-else class="size-4" />
              </Button>
              <a
                :href="`/overlay/${o.name}`"
                target="_blank"
                class="inline-flex h-9 w-9 items-center justify-center rounded-none text-muted-foreground hover:bg-accent hover:text-foreground"
                title="Open in new tab"
              >
                <ExternalLink class="size-4" />
              </a>
            </div>
          </div>
        </CardContent>
      </Card>
    </div>

    <Dialog
      v-model:open="confirmEndOpen"
      title="End current stream?"
      description="This ends the live session and opens a new planned session."
    >
      <div class="flex justify-end gap-2">
        <Button variant="outline" @click="confirmEndOpen = false">Cancel</Button>
        <Button
          variant="destructive"
          @click="
            sendCommand({ type: 'end_session' });
            confirmEndOpen = false;
          "
        >
          End Stream
        </Button>
      </div>
    </Dialog>
  </div>
</template>
