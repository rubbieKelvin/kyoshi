<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from "vue";
import { useRoute, useRouter } from "vue-router";
import {
  Activity,
  Check,
  CheckCircle2,
  ChevronDown,
  Coffee,
  History,
  LayoutDashboard,
  LayoutGrid,
  MessageSquare,
  Mic,
  MicOff,
  Moon,
  Radio,
  Search,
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

const isDark = ref(true);
const nowMs = ref(Date.now());
const toolsMenuOpen = ref(false);
const toolsMenuPos = ref({ left: 0, top: 0 });
const toolsTabRef = ref<HTMLElement | null>(null);
const mobileNavOpen = ref(false);
const mobileNavSearch = ref("");
const mobileSearchRef = ref<HTMLInputElement | null>(null);
let timerId: number | undefined;

const toolSubItems = [
  { key: "todo", label: "To-Do List" },
  { key: "ticker", label: "Notice Ticker" },
  { key: "pomodoro", label: "Pomodoro Timer" },
  { key: "mascot", label: "3D Mascot" },
];

const onWindowClick = () => {
  toolsMenuOpen.value = false;
  mobileNavOpen.value = false;
};

onMounted(() => {
  isDark.value = document.documentElement.classList.contains("dark");
  window.addEventListener("click", onWindowClick);
  timerId = window.setInterval(() => {
    nowMs.value = Date.now();
  }, 1000);
});

onUnmounted(() => {
  window.removeEventListener("click", onWindowClick);
  if (timerId !== undefined) clearInterval(timerId);
});

const toggleTheme = () => {
  isDark.value = !isDark.value;
  document.documentElement.classList.toggle("dark", isDark.value);
};

const navTabs = [
  { to: "/", label: "Overview", icon: LayoutDashboard },
  { to: "/chat", label: "Chat", icon: MessageSquare },
  { to: "/tools", label: "Stream Tools", icon: Wrench },
  { to: "/hud", label: "HUD Layout", icon: LayoutGrid },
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
  toolsMenuOpen.value = false;
  mobileNavOpen.value = false;
  mobileNavSearch.value = "";
  router.push(to);
};

const mobileNavItems = computed(() => [
  { to: "/", label: "Overview", icon: LayoutDashboard, keywords: "home stream status health obs" },
  { to: "/chat", label: "Chat", icon: MessageSquare, keywords: "live messages moderation simulator filter" },
  ...toolSubItems.map((t) => ({
    to: `/tools?tool=${t.key}`,
    label: `Stream Tools · ${t.label}`,
    icon: Wrench,
    keywords: `tools ${t.key} ${t.label.toLowerCase()}`,
  })),
  { to: "/hud", label: "HUD Layout", icon: LayoutGrid, keywords: "overlay placement widgets zones" },
  { to: "/sessions", label: "Sessions", icon: History, keywords: "transcript summaries history" },
  { to: "/commands", label: "Commands", icon: Terminal, keywords: "custom !commands" },
  { to: "/settings", label: "Settings", icon: Settings, keywords: "accounts secrets keychain brb config" },
  { to: "/diagnostics", label: "Diagnostics", icon: Activity, keywords: "logs daemon quota" },
]);

const filteredMobileNavItems = computed(() => {
  const q = mobileNavSearch.value.trim().toLowerCase();
  if (!q) return mobileNavItems.value;
  return mobileNavItems.value.filter(
    (item) => item.label.toLowerCase().includes(q) || item.keywords.includes(q),
  );
});

const isMobileItemActive = (to: string) => {
  if (to.startsWith("/tools?tool=")) {
    const key = to.split("tool=")[1];
    return route.path === "/tools" && String(route.query.tool ?? "todo") === key;
  }
  return route.path === to;
};

const currentMobileNavItem = computed(
  () => mobileNavItems.value.find((item) => isMobileItemActive(item.to)) ?? mobileNavItems.value[0],
);

const toggleMobileNav = async (ev: MouseEvent) => {
  ev.stopPropagation();
  toolsMenuOpen.value = false;
  mobileNavOpen.value = !mobileNavOpen.value;
  if (mobileNavOpen.value) {
    mobileNavSearch.value = "";
    await nextTick();
    mobileSearchRef.value?.focus();
  }
};

const toggleToolsMenu = (ev: MouseEvent) => {
  ev.stopPropagation();
  if (toolsMenuOpen.value) {
    toolsMenuOpen.value = false;
    return;
  }
  const el = (ev.currentTarget as HTMLElement) ?? toolsTabRef.value;
  if (el) {
    const rect = el.getBoundingClientRect();
    const menuWidth = 192;
    const maxLeft = Math.max(8, window.innerWidth - menuWidth - 8);
    toolsMenuPos.value = { left: Math.min(rect.left, maxLeft), top: rect.bottom };
  }
  toolsMenuOpen.value = true;
};

const activeToolLabel = computed(() => {
  if (route.path !== "/tools") return "Stream Tools";
  const key = String(route.query.tool ?? "todo");
  return toolSubItems.find((t) => t.key === key)?.label ?? "Stream Tools";
});
</script>

<template>
  <div class="flex h-dvh w-full flex-col overflow-hidden bg-background text-foreground">
    <!-- Top Header Bar -->
    <header class="flex h-14 shrink-0 items-center justify-between gap-2 border-b bg-card px-3 sm:gap-4 sm:px-6">
      <div class="flex min-w-0 items-center gap-2 sm:gap-4">
        <div class="flex shrink-0 items-center gap-2.5">
          <div class="flex h-7 w-7 items-center justify-center border bg-primary text-xs font-bold text-primary-foreground">
            K
          </div>
          <span class="hidden text-sm font-semibold tracking-tight sm:inline">Kyoshi</span>
        </div>

        <span class="h-4 w-px shrink-0 bg-border" />

        <div class="flex min-w-0 items-center gap-2">
          <Badge :variant="state.session.info.status === 'live' ? 'success' : 'secondary'" class="shrink-0">
            <Radio v-if="state.session.info.status === 'live'" class="size-3 animate-pulse" />
            {{ state.session.info.status === "live" ? "LIVE" : "PLANNED" }}
          </Badge>
          <span class="truncate text-xs text-muted-foreground sm:text-sm">{{ sessionName }}</span>
        </div>
      </div>

      <div class="flex shrink-0 items-center gap-1.5 sm:gap-2">
        <Button
          v-if="activeTask"
          variant="outline"
          size="sm"
          class="hidden max-w-48 sm:inline-flex"
          title="Click to mark active task done"
          @click="sendCommand({ type: 'complete_active_task' })"
        >
          <CheckCircle2 class="size-3.5 shrink-0 text-emerald-400" />
          <span class="truncate">{{ activeTask.title }}</span>
        </Button>

        <Button
          :variant="state.mascot.brb_mode ? 'default' : 'outline'"
          size="sm"
          title="Toggle BRB Mode"
          @click="sendCommand({ type: 'set_brb_mode', enabled: !state.mascot.brb_mode })"
        >
          <Coffee class="size-3.5" />
          <span class="hidden sm:inline">{{ state.mascot.brb_mode ? "BRB On" : "BRB" }}</span>
        </Button>

        <Button variant="outline" size="sm" @click="navigate('/tools')">
          <Timer class="size-3.5" :class="state.pomodoro.status === 'running' ? 'text-emerald-400' : 'text-muted-foreground'" />
          <span class="tabular-nums">{{ pomoDisplay }}</span>
        </Button>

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

        <span class="mx-0.5 hidden h-4 w-px bg-border sm:mx-1 sm:inline-block" />

        <div class="flex items-center gap-2 px-1 text-xs text-muted-foreground" :title="connected ? 'Connected' : 'Reconnecting'">
          <span :class="['h-2 w-2', connected ? 'bg-emerald-500' : 'bg-amber-500 animate-pulse']" />
          <span class="hidden lg:inline">{{ connected ? "Connected" : "Reconnecting…" }}</span>
        </div>

        <Button variant="ghost" size="icon" class="h-8 w-8" title="Toggle theme" @click="toggleTheme">
          <Sun v-if="isDark" class="size-4" />
          <Moon v-else class="size-4" />
        </Button>
      </div>
    </header>

    <!-- Mobile Searchable Navigation Dropdown -->
    <div class="relative shrink-0 border-b bg-background md:hidden" @click.stop>
      <button
        type="button"
        class="flex w-full items-center justify-between gap-2 px-3 py-2.5 text-left text-xs font-medium tracking-wide text-foreground transition-colors hover:bg-accent/50 cursor-pointer"
        @click="toggleMobileNav"
      >
        <div class="flex min-w-0 items-center gap-2">
          <component :is="currentMobileNavItem.icon" class="size-4 shrink-0 text-muted-foreground" />
          <span class="truncate">{{ currentMobileNavItem.label }}</span>
          <span
            v-if="currentMobileNavItem.to === '/chat' && state.session.chat.length > 0"
            class="border bg-secondary px-1.5 py-0.5 text-[10px] leading-none text-muted-foreground tabular-nums"
          >
            {{ state.session.chat.length }}
          </span>
          <span
            v-if="currentMobileNavItem.to === '/diagnostics' && healthIssues > 0"
            class="border border-amber-500/30 bg-amber-500/15 px-1.5 py-0.5 text-[10px] leading-none text-amber-400 tabular-nums"
          >
            {{ healthIssues }}
          </span>
        </div>
        <ChevronDown
          class="size-4 shrink-0 text-muted-foreground transition-transform"
          :class="mobileNavOpen ? 'rotate-180' : ''"
        />
      </button>

      <div
        v-if="mobileNavOpen"
        class="absolute inset-x-0 top-full z-50 border-b bg-card text-card-foreground shadow-lg"
      >
        <div class="flex items-center gap-2 border-b px-3 py-2">
          <Search class="size-3.5 shrink-0 text-muted-foreground" />
          <input
            ref="mobileSearchRef"
            v-model="mobileNavSearch"
            type="text"
            placeholder="Search pages…"
            class="w-full bg-transparent text-xs text-foreground placeholder:text-muted-foreground focus:outline-none"
            @keydown.escape="mobileNavOpen = false"
          />
          <button
            v-if="mobileNavSearch"
            type="button"
            class="p-0.5 text-muted-foreground hover:text-foreground"
            @click="mobileNavSearch = ''"
          >
            <X class="size-3.5" />
          </button>
        </div>

        <div class="max-h-[60dvh] overflow-y-auto py-1">
          <div
            v-if="filteredMobileNavItems.length === 0"
            class="px-3 py-4 text-center text-xs text-muted-foreground"
          >
            No matching pages
          </div>
          <button
            v-for="item in filteredMobileNavItems"
            :key="item.to"
            type="button"
            :class="[
              'flex w-full items-center justify-between gap-2 px-3 py-2.5 text-left text-xs font-medium transition-colors cursor-pointer',
              isMobileItemActive(item.to)
                ? 'bg-accent text-accent-foreground'
                : 'text-muted-foreground hover:bg-accent/60 hover:text-foreground',
            ]"
            @click="navigate(item.to)"
          >
            <div class="flex min-w-0 items-center gap-2.5">
              <component :is="item.icon" class="size-3.5 shrink-0" />
              <span class="truncate">{{ item.label }}</span>
              <span
                v-if="item.to === '/chat' && state.session.chat.length > 0"
                class="border bg-secondary px-1.5 py-0.5 text-[10px] leading-none text-muted-foreground tabular-nums"
              >
                {{ state.session.chat.length }}
              </span>
              <span
                v-if="item.to === '/diagnostics' && healthIssues > 0"
                class="border border-amber-500/30 bg-amber-500/15 px-1.5 py-0.5 text-[10px] leading-none text-amber-400 tabular-nums"
              >
                {{ healthIssues }}
              </span>
            </div>
            <Check v-if="isMobileItemActive(item.to)" class="size-3.5 shrink-0 text-primary" />
          </button>
        </div>
      </div>
    </div>

    <!-- Horizontal Navigation Tabs (Desktop) -->
    <nav class="hidden shrink-0 overflow-x-auto border-b bg-background px-6 md:block">
      <div class="mx-auto flex max-w-6xl items-center gap-1">
        <template v-for="item in navTabs" :key="item.to">
          <button
            v-if="item.to === '/tools'"
            ref="toolsTabRef"
            :class="[
              'relative flex shrink-0 items-center gap-1.5 border-b-2 px-3 py-2.5 text-xs font-medium tracking-wide transition-colors cursor-pointer sm:gap-2 sm:px-4 sm:py-3',
              route.path === '/tools'
                ? 'border-primary text-foreground'
                : 'border-transparent text-muted-foreground hover:text-foreground',
            ]"
            @click="toggleToolsMenu"
          >
            <component :is="item.icon" class="size-3.5 shrink-0" />
            <span>{{ activeToolLabel }}</span>
            <ChevronDown
              class="size-3.5 shrink-0 transition-transform"
              :class="toolsMenuOpen ? 'rotate-180' : ''"
            />
          </button>
          <button
            v-else
            :class="[
              'relative flex shrink-0 items-center gap-1.5 border-b-2 px-3 py-2.5 text-xs font-medium tracking-wide transition-colors cursor-pointer sm:gap-2 sm:px-4 sm:py-3',
              route.path === item.to
                ? 'border-primary text-foreground'
                : 'border-transparent text-muted-foreground hover:text-foreground',
            ]"
            @click="navigate(item.to)"
          >
            <component :is="item.icon" class="size-3.5 shrink-0" />
            <span>{{ item.label }}</span>
            <span
              v-if="item.to === '/chat' && state.session.chat.length > 0"
              class="border bg-secondary px-1.5 py-0.5 text-[10px] leading-none text-muted-foreground tabular-nums"
            >
              {{ state.session.chat.length }}
            </span>
            <span
              v-if="item.to === '/diagnostics' && healthIssues > 0"
              class="border border-amber-500/30 bg-amber-500/15 px-1.5 py-0.5 text-[10px] leading-none text-amber-400 tabular-nums"
            >
              {{ healthIssues }}
            </span>
          </button>
        </template>
      </div>
    </nav>

    <!-- Stream Tools Dropdown Menu -->
    <div
      v-if="toolsMenuOpen"
      class="fixed z-50 min-w-48 border bg-card py-1 text-card-foreground"
      :style="{ left: `${toolsMenuPos.left}px`, top: `${toolsMenuPos.top}px` }"
      @click.stop
    >
      <button
        v-for="tool in toolSubItems"
        :key="tool.key"
        :class="[
          'flex w-full items-center justify-between px-4 py-2.5 text-left text-xs font-medium transition-colors cursor-pointer',
          route.path === '/tools' && (route.query.tool ?? 'todo') === tool.key
            ? 'bg-accent text-accent-foreground'
            : 'text-muted-foreground hover:bg-accent/60 hover:text-foreground',
        ]"
        @click="navigate(`/tools?tool=${tool.key}`)"
      >
        <span>{{ tool.label }}</span>
      </button>
    </div>

    <!-- Error Banner -->
    <div
      v-if="lastError"
      class="flex shrink-0 items-center justify-between gap-3 border-b border-red-500/30 bg-red-500/10 px-3.5 py-2.5 text-sm text-red-400 sm:px-6"
    >
      <span class="min-w-0 break-words">{{ lastError }}</span>
      <button class="shrink-0 p-0.5 hover:bg-red-500/20" @click="clearError">
        <X class="size-4" />
      </button>
    </div>

    <!-- Page Content -->
    <main class="flex-1 overflow-y-auto p-3.5 sm:p-6 md:p-8">
      <div class="mx-auto max-w-6xl">
        <slot />
      </div>
    </main>
  </div>
</template>
