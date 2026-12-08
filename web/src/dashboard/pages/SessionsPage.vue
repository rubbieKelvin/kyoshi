<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { RefreshCw, Search, Trash2 } from "lucide-vue-next";
import { useDashboard } from "@/shared/socket";
import type { CommandLine, SessionSummary, SummaryLine, TranscriptLine } from "@/shared/types";
import Badge from "@/components/ui/Badge.vue";
import Button from "@/components/ui/Button.vue";
import Card from "@/components/ui/Card.vue";
import CardContent from "@/components/ui/CardContent.vue";
import CardDescription from "@/components/ui/CardDescription.vue";
import CardHeader from "@/components/ui/CardHeader.vue";
import CardTitle from "@/components/ui/CardTitle.vue";
import Dialog from "@/components/ui/Dialog.vue";
import Input from "@/components/ui/Input.vue";

const { runQuery, sendCommand } = useDashboard();

const TRANSCRIPT_PAGE = 250;

const sessions = ref<SessionSummary[]>([]);
const selectedSession = ref<number | null>(null);
const searchText = ref("");
const transcript = ref<TranscriptLine[]>([]);
const hasMoreTranscript = ref(false);
const loadingMore = ref(false);
const summaries = ref<SummaryLine[]>([]);
const commandHistory = ref<CommandLine[]>([]);
const activeTab = ref<"transcript" | "summaries" | "commands">("transcript");
const confirmWipeOpen = ref(false);

const activeSession = computed(() =>
  selectedSession.value === null ? null : sessions.value.find((s) => s.info.id === selectedSession.value) ?? null,
);

const loadSessions = async () => {
  const res = await runQuery<{ type: "sessions"; sessions: SessionSummary[] }>({ type: "sessions" });
  sessions.value = res.sessions;
};

const loadDetails = async () => {
  const search = searchText.value.trim() || null;
  const [t, s, c] = await Promise.all([
    runQuery<{ type: "transcript"; lines: TranscriptLine[] }>({
      type: "transcript",
      session: selectedSession.value,
      search,
      limit: TRANSCRIPT_PAGE,
      before: null,
    }),
    runQuery<{ type: "summaries"; lines: SummaryLine[] }>({
      type: "summaries",
      session: selectedSession.value,
    }),
    runQuery<{ type: "command_history"; lines: CommandLine[] }>({
      type: "command_history",
      session: selectedSession.value,
      limit: 100,
    }),
  ]);
  transcript.value = t.lines;
  hasMoreTranscript.value = !search && t.lines.length === TRANSCRIPT_PAGE;
  summaries.value = s.lines;
  commandHistory.value = c.lines;
};

const loadEarlierTranscript = async () => {
  const oldest = transcript.value[0];
  if (!oldest || loadingMore.value) return;
  loadingMore.value = true;
  try {
    const res = await runQuery<{ type: "transcript"; lines: TranscriptLine[] }>({
      type: "transcript",
      session: selectedSession.value,
      search: null,
      limit: TRANSCRIPT_PAGE,
      before: oldest.id,
    });
    transcript.value = [...res.lines, ...transcript.value];
    hasMoreTranscript.value = res.lines.length === TRANSCRIPT_PAGE;
  } finally {
    loadingMore.value = false;
  }
};

const selectSession = async (id: number | null) => {
  selectedSession.value = id;
  await loadDetails();
};

const deleteSession = async (id: number) => {
  await sendCommand({ type: "delete_session", id });
  if (selectedSession.value === id) selectedSession.value = null;
  await loadSessions();
  await loadDetails();
};

const wipeVoiceLog = async () => {
  await sendCommand({ type: "wipe_voice_log", session: selectedSession.value });
  confirmWipeOpen.value = false;
  await loadSessions();
  await loadDetails();
};

const formatDate = (ms: number) => new Date(ms).toLocaleString();
const formatTime = (ms: number) =>
  new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit", second: "2-digit" });
const formatSpend = (microUsd: number) => `$${(microUsd / 1_000_000).toFixed(4)}`;

onMounted(async () => {
  await loadSessions();
  await loadDetails();
});
</script>

<template>
  <div class="grid gap-6 lg:grid-cols-3">
    <!-- Sessions List -->
    <Card class="lg:col-span-1">
      <CardHeader class="flex flex-row items-center justify-between">
        <div>
          <CardTitle>Sessions</CardTitle>
          <CardDescription>Past and active streams</CardDescription>
        </div>
        <Button size="icon" variant="ghost" @click="loadSessions">
          <RefreshCw class="size-4" />
        </Button>
      </CardHeader>
      <CardContent class="space-y-2 max-h-[42dvh] overflow-y-auto lg:max-h-[72vh]">
        <button
          :class="[
            'w-full rounded-none border p-3 text-left text-sm transition-colors cursor-pointer',
            selectedSession === null ? 'border-primary bg-accent' : 'bg-background/50 hover:bg-accent/50',
          ]"
          @click="selectSession(null)"
        >
          <p class="font-medium">All Sessions</p>
          <p class="text-xs text-muted-foreground">Search transcripts & summaries across all streams</p>
        </button>

        <div
          v-for="s in sessions"
          :key="s.info.id"
          :class="[
            'rounded-none border p-3 transition-colors cursor-pointer',
            selectedSession === s.info.id ? 'border-primary bg-accent' : 'bg-background/50 hover:bg-accent/50',
          ]"
          @click="selectSession(s.info.id)"
        >
          <div class="flex items-start justify-between gap-2">
            <div class="min-w-0">
              <div class="flex items-center gap-1.5">
                <span class="truncate text-sm font-medium">
                  {{ s.info.title.trim() || `Stream #${s.info.id}` }}
                </span>
                <Badge :variant="s.info.status === 'live' ? 'success' : 'secondary'">
                  {{ s.info.status }}
                </Badge>
              </div>
              <p class="mt-0.5 text-xs text-muted-foreground">{{ formatDate(s.info.created_at_ms) }}</p>
            </div>
            <Button
              v-if="s.info.status === 'ended'"
              size="icon"
              variant="ghost"
              class="h-7 w-7 text-red-400 shrink-0"
              title="Delete session"
              @click.stop="deleteSession(s.info.id)"
            >
              <Trash2 class="size-3.5" />
            </Button>
          </div>
          <div class="mt-2 flex flex-wrap gap-2 text-[11px] text-muted-foreground">
            <span>{{ s.segments }} segs</span>
            <span>·</span>
            <span>{{ s.messages }} msgs</span>
            <span>·</span>
            <span>{{ s.tasks_done }}/{{ s.tasks_total }} tasks</span>
            <span>·</span>
            <span>{{ formatSpend(s.spend_micro_usd) }}</span>
          </div>
        </div>
      </CardContent>
    </Card>

    <!-- Voice Log, Summaries & Commands -->
    <Card class="lg:col-span-2">
      <CardHeader class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div class="flex items-center gap-1 rounded-none border bg-secondary p-1">
          <button
            v-for="tab in (['transcript', 'summaries', 'commands'] as const)"
            :key="tab"
            :class="[
              'rounded-none px-3 py-1.5 text-xs font-medium capitalize transition-colors cursor-pointer',
              activeTab === tab ? 'bg-background text-foreground shadow-xs' : 'text-muted-foreground hover:text-foreground',
            ]"
            @click="activeTab = tab"
          >
            {{ tab }}
          </button>
        </div>

        <Button variant="destructive" size="sm" class="self-start sm:self-auto" @click="confirmWipeOpen = true">
          Wipe Voice Log
        </Button>
      </CardHeader>

      <CardContent class="space-y-4">
        <form v-if="activeTab === 'transcript'" class="flex gap-2" @submit.prevent="loadDetails">
          <Input v-model="searchText" placeholder="Search voice transcript…" />
          <Button type="submit" variant="secondary">
            <Search class="size-4" />
            Search
          </Button>
        </form>

        <div v-if="activeTab === 'transcript'" class="space-y-2">
          <div
            v-if="transcript.length > 0"
            class="flex items-center justify-between text-xs text-muted-foreground"
          >
            <span>
              Showing {{ transcript.length }}
              <template v-if="activeSession && !searchText.trim()">of {{ activeSession.segments }}</template>
              segments
            </span>
            <Button
              v-if="hasMoreTranscript"
              size="sm"
              variant="outline"
              class="h-7 px-2.5 text-xs"
              :disabled="loadingMore"
              @click="loadEarlierTranscript"
            >
              {{ loadingMore ? "Loading…" : "Load earlier" }}
            </Button>
          </div>

          <div
            v-if="transcript.length === 0"
            class="py-10 text-center text-sm text-muted-foreground border bg-background/50"
          >
            No transcript segments found.
          </div>

          <div
            v-else
            class="max-h-[62vh] overflow-y-auto border bg-background/50 divide-y divide-border/40"
          >
            <div
              v-for="line in transcript"
              :key="line.id || `${line.session}-${line.at_ms}`"
              class="flex items-baseline gap-2 px-2.5 py-1 text-xs leading-snug hover:bg-accent/30"
            >
              <span class="font-mono text-[11px] text-muted-foreground tabular-nums shrink-0">
                <template v-if="selectedSession === null">#{{ line.session }} </template>{{ formatTime(line.at_ms) }}
              </span>
              <span class="min-w-0 break-words">{{ line.text }}</span>
            </div>
          </div>
        </div>

        <div v-else-if="activeTab === 'summaries'" class="space-y-3 max-h-[60vh] overflow-y-auto">
          <div v-if="summaries.length === 0" class="py-10 text-center text-sm text-muted-foreground">
            No summaries recorded yet.
          </div>
          <div v-for="(sum, i) in summaries" :key="i" class="rounded-none border bg-background/50 p-3 space-y-1.5">
            <div class="flex items-center gap-2">
              <Badge variant="secondary">{{ sum.kind }}</Badge>
              <span class="text-xs text-muted-foreground">#{{ sum.session }} · {{ formatDate(sum.at_ms) }}</span>
            </div>
            <p class="text-sm">{{ sum.text }}</p>
            <div v-if="sum.topics.length > 0" class="flex flex-wrap gap-1">
              <Badge v-for="t in sum.topics" :key="t" variant="outline">{{ t }}</Badge>
            </div>
          </div>
        </div>

        <div v-else class="space-y-2 max-h-[60vh] overflow-y-auto">
          <div v-if="commandHistory.length === 0" class="py-10 text-center text-sm text-muted-foreground">
            No command executions recorded.
          </div>
          <div
            v-for="(cmd, i) in commandHistory"
            :key="i"
            class="flex flex-wrap items-center justify-between gap-2 rounded-none border bg-background/50 p-2.5 text-sm"
          >
            <div class="min-w-0 break-words">
              <span class="font-medium">{{ cmd.user }}</span>
              <span class="mx-2 font-mono text-xs text-muted-foreground break-all">{{ cmd.text }}</span>
            </div>
            <Badge variant="secondary" class="shrink-0">{{ cmd.outcome }}</Badge>
          </div>
        </div>
      </CardContent>
    </Card>

    <Dialog
      v-model:open="confirmWipeOpen"
      title="Wipe voice log?"
      description="This deletes the transcript, summaries, and cached answers for the selected session (or open session if All is selected)."
    >
      <div class="flex justify-end gap-2">
        <Button variant="outline" @click="confirmWipeOpen = false">Cancel</Button>
        <Button variant="destructive" @click="wipeVoiceLog">Wipe</Button>
      </div>
    </Dialog>
  </div>
</template>
