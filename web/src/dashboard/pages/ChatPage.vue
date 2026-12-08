<script setup lang="ts">
import { ref } from "vue";
import { Eye, EyeOff, Pause, Pin, PinOff, Play, Send, Sparkles, Trash2, X } from "lucide-vue-next";
import { useDashboard } from "@/shared/socket";
import { TRAFFIC_RANGES, useTrafficSimulator } from "@/dashboard/trafficSimulator";
import type { ChatEntry, ModerationAction, Role } from "@/shared/types";
import Badge from "@/components/ui/Badge.vue";
import Button from "@/components/ui/Button.vue";
import Card from "@/components/ui/Card.vue";
import CardContent from "@/components/ui/CardContent.vue";
import CardDescription from "@/components/ui/CardDescription.vue";
import CardHeader from "@/components/ui/CardHeader.vue";
import CardTitle from "@/components/ui/CardTitle.vue";
import Input from "@/components/ui/Input.vue";
import Select from "@/components/ui/Select.vue";
import Separator from "@/components/ui/Separator.vue";

const { state, sendCommand } = useDashboard();

const newWord = ref("");
const simName = ref("Ada");
const simRole = ref<Role>("member");
const simText = ref("");

const { trafficLevel, trafficUsers, trafficMessages, trafficRunning, trafficCount, toggleTraffic } =
  useTrafficSimulator();

const moderate = (message_id: string, action: ModerationAction) =>
  sendCommand({ type: "moderate", message_id, action });

const isPinned = (entry: ChatEntry) => state.session.pinned === entry.message.id;

const addWord = async () => {
  const w = newWord.value.trim();
  if (!w) return;
  if (!state.word_filter.includes(w)) {
    await sendCommand({ type: "set_word_filter", words: [...state.word_filter, w] });
  }
  newWord.value = "";
};

const removeWord = (word: string) =>
  sendCommand({
    type: "set_word_filter",
    words: state.word_filter.filter((w) => w !== word),
  });

const simulate = async () => {
  const text = simText.value.trim();
  if (!text) return;
  await sendCommand({
    type: "simulate_chat",
    name: simName.value.trim() || "Viewer",
    role: simRole.value,
    text,
  });
  simText.value = "";
};

const formatTime = (ms: number) => new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
</script>

<template>
  <div class="grid gap-6 lg:grid-cols-3">
    <!-- Live Chat Feed -->
    <Card class="lg:col-span-2 flex flex-col">
      <CardHeader class="flex flex-row items-center justify-between gap-3">
        <div>
          <CardTitle>Live Chat</CardTitle>
          <CardDescription>Highlight, pin, hide, or delete messages in real time</CardDescription>
        </div>
        <Badge variant="secondary" class="shrink-0">{{ state.session.chat.length }} messages</Badge>
      </CardHeader>

      <CardContent class="flex-1 space-y-2 max-h-[55dvh] overflow-y-auto lg:max-h-[68vh]">
        <div v-if="state.session.chat.length === 0" class="py-12 text-center text-sm text-muted-foreground">
          No chat messages yet. Simulate a message on the right to preview your overlay.
        </div>

        <div
          v-for="entry in state.session.chat"
          :key="entry.message.id"
          :class="[
            'group flex flex-col gap-2 rounded-none border p-3 transition-colors sm:flex-row sm:items-start sm:justify-between sm:gap-3 sm:p-3.5',
            entry.hidden ? 'opacity-45 bg-muted/30' : 'bg-background/50',
            entry.highlighted ? 'border-amber-500/50 bg-amber-500/10' : '',
            isPinned(entry) ? 'border-emerald-500/50 bg-emerald-500/10' : '',
          ]"
        >
          <div class="min-w-0 space-y-1">
            <div class="flex flex-wrap items-center gap-1.5">
              <span class="text-xs text-muted-foreground tabular-nums">
                {{ formatTime(entry.message.published_at_ms) }}
              </span>
              <span class="text-sm font-semibold">{{ entry.message.author.name }}</span>
              <Badge v-if="entry.message.author.badges.owner" variant="destructive">Owner</Badge>
              <Badge v-else-if="entry.message.author.badges.moderator" variant="default">Mod</Badge>
              <Badge v-else-if="entry.message.author.badges.member" variant="success">Member</Badge>
              <Badge v-if="isPinned(entry)" variant="success">Pinned</Badge>
              <Badge v-if="entry.highlighted" variant="warning">Highlighted</Badge>
            </div>
            <p class="text-sm break-words">{{ entry.message.text }}</p>
          </div>

          <div class="flex items-center gap-1 self-end shrink-0 sm:self-auto sm:opacity-80 sm:group-hover:opacity-100">
            <Button
              size="icon"
              variant="ghost"
              class="h-8 w-8"
              :title="entry.highlighted ? 'Unhighlight' : 'Highlight'"
              @click="moderate(entry.message.id, entry.highlighted ? 'unhighlight' : 'highlight')"
            >
              <Sparkles class="size-3.5" :class="{ 'text-amber-400': entry.highlighted }" />
            </Button>
            <Button
              size="icon"
              variant="ghost"
              class="h-8 w-8"
              :title="isPinned(entry) ? 'Unpin' : 'Pin'"
              @click="moderate(entry.message.id, isPinned(entry) ? 'unpin' : 'pin')"
            >
              <PinOff v-if="isPinned(entry)" class="size-3.5 text-emerald-400" />
              <Pin v-else class="size-3.5" />
            </Button>
            <Button
              size="icon"
              variant="ghost"
              class="h-8 w-8"
              :title="entry.hidden ? 'Unhide' : 'Hide from overlay'"
              @click="moderate(entry.message.id, entry.hidden ? 'unhide' : 'hide')"
            >
              <EyeOff v-if="entry.hidden" class="size-3.5" />
              <Eye v-else class="size-3.5" />
            </Button>
            <Button
              size="icon"
              variant="ghost"
              class="h-8 w-8 text-red-400 hover:text-red-300"
              title="Delete on YouTube"
              @click="sendCommand({ type: 'delete_message', message_id: entry.message.id })"
            >
              <Trash2 class="size-3.5" />
            </Button>
          </div>
        </div>
      </CardContent>
    </Card>

    <!-- Moderation & Simulator -->
    <div class="space-y-6">
      <Card>
        <CardHeader>
          <CardTitle>Word Filter</CardTitle>
          <CardDescription>Messages matching these words are hidden automatically</CardDescription>
        </CardHeader>
        <CardContent class="space-y-3">
          <form class="flex gap-2" @submit.prevent="addWord">
            <Input v-model="newWord" placeholder="Add blocked word…" />
            <Button type="submit" variant="secondary">Add</Button>
          </form>
          <div class="flex flex-wrap gap-1.5">
            <Badge v-for="word in state.word_filter" :key="word" variant="secondary" class="gap-1.5 pr-1">
              <span>{{ word }}</span>
              <button class="rounded hover:bg-accent p-0.5" @click="removeWord(word)">
                <X class="size-3" />
              </button>
            </Badge>
            <span v-if="state.word_filter.length === 0" class="text-xs text-muted-foreground">
              No blocked words configured.
            </span>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>Simulate Chat</CardTitle>
          <CardDescription>Test chat overlays & !commands without going live</CardDescription>
        </CardHeader>
        <CardContent class="space-y-4">
          <form class="space-y-3" @submit.prevent="simulate">
            <div class="grid grid-cols-2 gap-2">
              <Input v-model="simName" placeholder="Author name" />
              <Select v-model="simRole">
                <option value="everyone">Viewer</option>
                <option value="member">Member</option>
                <option value="moderator">Moderator</option>
                <option value="owner">Owner</option>
              </Select>
            </div>
            <div class="flex gap-2">
              <Input v-model="simText" placeholder="Message or !command…" />
              <Button type="submit">
                <Send class="size-4" />
              </Button>
            </div>
          </form>

          <Separator />

          <div class="space-y-3">
            <div class="flex items-center justify-between">
              <span class="text-xs font-semibold uppercase tracking-wider text-muted-foreground">
                Traffic Simulator
              </span>
              <Badge v-if="trafficRunning" variant="success">{{ trafficCount }} sent</Badge>
            </div>

            <div class="grid grid-cols-3 gap-1.5">
              <Button
                v-for="(meta, key) in TRAFFIC_RANGES"
                :key="key"
                type="button"
                size="sm"
                :variant="trafficLevel === key ? 'default' : 'outline'"
                class="text-xs capitalize"
                @click="trafficLevel = key"
              >
                {{ key }}
              </Button>
            </div>
            <p class="text-[11px] text-muted-foreground">
              Interval: {{ TRAFFIC_RANGES[trafficLevel].label }}
            </p>

            <div class="space-y-1">
              <label class="text-xs text-muted-foreground">Users (comma-separated)</label>
              <Input v-model="trafficUsers" placeholder="Ada, Kai, Milo…" />
            </div>

            <div class="space-y-1">
              <label class="text-xs text-muted-foreground">Messages (one per line)</label>
              <textarea
                v-model="trafficMessages"
                rows="4"
                class="w-full rounded-none border border-input bg-background px-3.5 py-2 text-xs placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring"
                placeholder="One chat line per line…"
              />
            </div>

            <Button
              type="button"
              class="w-full"
              :variant="trafficRunning ? 'destructive' : 'secondary'"
              @click="toggleTraffic"
            >
              <Pause v-if="trafficRunning" class="size-4" />
              <Play v-else class="size-4" />
              {{ trafficRunning ? "Stop Traffic" : "Start Traffic" }}
            </Button>
          </div>
        </CardContent>
      </Card>
    </div>
  </div>
</template>
