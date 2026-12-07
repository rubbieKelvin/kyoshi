<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import {
  Activity,
  CheckCircle2,
  History,
  LayoutDashboard,
  LayoutGrid,
  Menu,
  MessageSquare,
  Mic,
  MicOff,
  Moon,
  Radio,
  Settings,
  Sun,
  Terminal,
  Timer,
  Wrench,
  X,
} from "lucide-vue-next";
import { useDashboard } from "@/shared/socket";
import Badge from "@/components/ui/Badge.vue";
import Button from "@/components/ui/Button.vue";

const route = useRoute();
const router = useRouter();
const { state, connected, lastError, clearError, sendCommand } = useDashboard();

const mobileOpen = ref(false);
const isDark = ref(true);
const nowMs = ref(Date.now());
let timerId: number | undefined;

onMounted(() => {
  isDark.value = document.documentElement.classList.contains("dark");
  timerId = window.setInterval(() => {
    nowMs.value = Date.now();
  }, 1000);
});

onUnmounted(() => {
  if (timerId !== undefined) clearInterval(timerId);
});

const toggleTheme = () => {
  isDark.value = !isDark.value;
  document.documentElement.classList.toggle("dark", isDark.value);
};

const streamNav = [
  { to: "/", label: "Overview", icon: LayoutDashboard },
  { to: "/chat", label: "Chat", icon: MessageSquare },
  { to: "/tools", label: "Stream Tools", icon: Wrench },
  { to: "/hud", label: "HUD Layout", icon: LayoutGrid },
];

const kyoshiNav = [
  { to: "/sessions", label: "Sessions", icon: History },
  { to: "/commands", label: "Commands", icon: Terminal },
  { to: "/settings", label: "Settings", icon: Settings },
  { to: "/diagnostics", label: "Diagnostics", icon: Activity },
];

const sessionName = computed(() => {
  const title = state.session.info.title.trim();
  return title || `Stream #${state.session.info.id}`;
});

const activeTask = computed(() => {
  const id = state.session.todo.active;
  if (id === null) return null;
  return state.session.todo.tasks.find((t) => t.id === id && !t.done) ?? null;
});

const pomoDisplay = computed(() => {
  const p = state.pomodoro;
  let secs = p.remaining_secs;
  if (p.status === "running" && p.ends_at_ms !== null) {
    secs = Math.max(0, Math.ceil((p.ends_at_ms - nowMs.value) / 1000));
  }
  const m = Math.floor(secs / 60)
    .toString()
    .padStart(2, "0");
  const s = (secs % 60).toString().padStart(2, "0");
  return `${m}:${s}`;
});

const voiceLabel = computed(() => {
  switch (state.voice.status) {
    case "listening":
      return "Voice: Live";
    case "paused":
      return "Voice: Paused";
    case "needs_permission":
      return "Voice: No Mic";
    default:
      return `Voice: ${state.voice.status}`;
  }
});

const healthIssues = computed(() =>
  state.health.items.filter((i) => i.status === "problem" || i.status === "warning").length,
);

const navigate = (to: string) => {
  router.push(to);
  mobileOpen.value = false;
};
</script>

<template>
  <div class="flex h-screen w-screen overflow-hidden bg-background text-foreground">
    <!-- Mobile backdrop -->
    <div v-if="mobileOpen" class="fixed inset-0 z-40 bg-black/60 lg:hidden" @click="mobileOpen = false" />

    <!-- Sidebar -->
    <aside
      :class="[
        'fixed inset-y-0 left-0 z-50 flex w-60 flex-col border-r bg-card transition-transform duration-200 lg:static lg:translate-x-0',
        mobileOpen ? 'translate-x-0' : '-translate-x-full',
      ]"
    >
      <div class="flex h-14 items-center justify-between border-b px-4">
        <div class="flex items-center gap-2.5">
          <div class="flex h-7 w-7 items-center justify-center rounded-lg bg-primary text-xs font-bold text-primary-foreground">
            K
          </div>
          <span class="font-semibold tracking-tight">Kyoshi</span>
        </div>
        <button class="rounded-md p-1 text-muted-foreground hover:bg-accent lg:hidden" @click="mobileOpen = false">
          <X class="size-4" />
        </button>
      </div>

      <nav class="flex-1 space-y-6 overflow-y-auto p-3">
        <div>
          <p class="mb-2 px-2.5 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">Stream</p>
          <div class="space-y-1">
            <button
              v-for="item in streamNav"
              :key="item.to"
              :class="[
                'flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-sm font-medium transition-colors cursor-pointer',
                route.path === item.to
                  ? 'bg-accent text-accent-foreground'
                  : 'text-muted-foreground hover:bg-accent/60 hover:text-foreground',
              ]"
              @click="navigate(item.to)"
            >
              <component :is="item.icon" class="size-4 shrink-0" />
              <span>{{ item.label }}</span>
              <span
                v-if="item.to === '/chat' && state.session.chat.length > 0"
                class="ml-auto rounded-full bg-secondary px-1.5 py-0.5 text-[10px] text-muted-foreground"
              >
                {{ state.session.chat.length }}
              </span>
            </button>
          </div>
        </div>

        <div>
          <p class="mb-2 px-2.5 text-[11px] font-semibold uppercase tracking-wider text-muted-foreground">Kyoshi</p>
          <div class="space-y-1">
            <button
              v-for="item in kyoshiNav"
              :key="item.to"
              :class="[
                'flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-sm font-medium transition-colors cursor-pointer',
                route.path === item.to
                  ? 'bg-accent text-accent-foreground'
                  : 'text-muted-foreground hover:bg-accent/60 hover:text-foreground',
              ]"
              @click="navigate(item.to)"
            >
              <component :is="item.icon" class="size-4 shrink-0" />
              <span>{{ item.label }}</span>
              <span
                v-if="item.to === '/diagnostics' && healthIssues > 0"
                class="ml-auto rounded-full bg-amber-500/20 px-1.5 py-0.5 text-[10px] text-amber-400"
              >
                {{ healthIssues }}
              </span>
            </button>
          </div>
        </div>
      </nav>

      <div class="flex items-center justify-between border-t p-3">
        <div class="flex items-center gap-2 text-xs text-muted-foreground">
          <span :class="['h-2 w-2 rounded-full', connected ? 'bg-emerald-500' : 'bg-amber-500 animate-pulse']" />
          <span>{{ connected ? "Connected" : "Reconnecting…" }}</span>
        </div>
        <Button variant="ghost" size="icon" class="h-8 w-8" title="Toggle theme" @click="toggleTheme">
          <Sun v-if="isDark" class="size-4" />
          <Moon v-else class="size-4" />
        </Button>
      </div>
    </aside>

    <!-- Main area -->
    <div class="flex flex-1 flex-col overflow-hidden">
      <!-- Top Status Bar -->
      <header class="flex h-14 shrink-0 items-center justify-between gap-3 border-b bg-card/60 px-4 backdrop-blur-xs">
        <div class="flex items-center gap-3 min-w-0">
          <button class="rounded-md p-1.5 text-muted-foreground hover:bg-accent lg:hidden" @click="mobileOpen = true">
            <Menu class="size-5" />
          </button>
          <Badge :variant="state.session.info.status === 'live' ? 'success' : 'secondary'" class="shrink-0">
            <Radio v-if="state.session.info.status === 'live'" class="size-3 animate-pulse" />
            {{ state.session.info.status === "live" ? "LIVE" : "PLANNED" }}
          </Badge>
          <span class="truncate text-sm font-medium">{{ sessionName }}</span>
        </div>

        <div class="flex items-center gap-2 shrink-0">
          <!-- Active Task quick-tick -->
          <Button
            v-if="activeTask"
            variant="outline"
            size="sm"
            class="hidden sm:inline-flex max-w-52"
            title="Click to mark active task done"
            @click="sendCommand({ type: 'complete_active_task' })"
          >
            <CheckCircle2 class="size-3.5 text-emerald-400 shrink-0" />
            <span class="truncate">{{ activeTask.title }}</span>
          </Button>

          <!-- Pomodoro quick pill -->
          <Button variant="outline" size="sm" @click="navigate('/tools')">
            <Timer class="size-3.5" :class="state.pomodoro.status === 'running' ? 'text-emerald-400' : 'text-muted-foreground'" />
            <span class="tabular-nums">{{ pomoDisplay }}</span>
          </Button>

          <!-- Voice Log quick toggle -->
          <Button
            variant="outline"
            size="sm"
            title="Pause or resume voice log"
            @click="sendCommand({ type: 'toggle_voice_paused' })"
          >
            <Mic v-if="state.voice.status === 'listening'" class="size-3.5 text-emerald-400" />
            <MicOff v-else class="size-3.5 text-muted-foreground" />
            <span class="hidden md:inline">{{ voiceLabel }}</span>
          </Button>
        </div>
      </header>

      <!-- Error Banner -->
      <div
        v-if="lastError"
        class="flex items-center justify-between gap-3 border-b border-red-500/30 bg-red-500/10 px-4 py-2 text-sm text-red-400"
      >
        <span>{{ lastError }}</span>
        <button class="rounded p-0.5 hover:bg-red-500/20" @click="clearError">
          <X class="size-4" />
        </button>
      </div>

      <!-- Page Content -->
      <main class="flex-1 overflow-y-auto p-4 md:p-6">
        <div class="mx-auto max-w-6xl">
          <slot />
        </div>
      </main>
    </div>
  </div>
</template>
