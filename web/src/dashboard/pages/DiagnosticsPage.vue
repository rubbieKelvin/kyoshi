<script setup lang="ts">
import { onMounted, ref } from "vue";
import { Power, RefreshCw, RotateCw } from "lucide-vue-next";
import { useDashboard } from "@/shared/socket";
import type { DaemonLine, LogLevel } from "@/shared/types";
import Badge from "@/components/ui/Badge.vue";
import Button from "@/components/ui/Button.vue";
import Card from "@/components/ui/Card.vue";
import CardContent from "@/components/ui/CardContent.vue";
import CardDescription from "@/components/ui/CardDescription.vue";
import CardHeader from "@/components/ui/CardHeader.vue";
import CardTitle from "@/components/ui/CardTitle.vue";
import Dialog from "@/components/ui/Dialog.vue";
import Select from "@/components/ui/Select.vue";

const { state, runQuery, sendCommand } = useDashboard();

const minLevel = ref<LogLevel>("info");
const logs = ref<DaemonLine[]>([]);
const confirmStopOpen = ref(false);

const loadLogs = async () => {
  const res = await runQuery<{ type: "daemon_log"; lines: DaemonLine[] }>({
    type: "daemon_log",
    from_ms: null,
    to_ms: null,
    min_level: minLevel.value,
    limit: 200,
  });
  logs.value = res.lines;
};

const levelVariant = (lvl: LogLevel) => {
  if (lvl === "error") return "destructive";
  if (lvl === "warn") return "warning";
  return "secondary";
};

onMounted(loadLogs);
</script>

<template>
  <div class="space-y-6">
    <!-- Daemon Controls -->
    <div class="grid gap-4 sm:grid-cols-2">
      <Card>
        <CardHeader>
          <CardTitle>Daemon Controls</CardTitle>
          <CardDescription>Manage the running kyoshid process</CardDescription>
        </CardHeader>
        <CardContent class="flex flex-wrap gap-2">
          <Button variant="outline" @click="sendCommand({ type: 'check_health' })">
            <RefreshCw class="size-4" />
            Check Health
          </Button>
          <Button variant="outline" @click="sendCommand({ type: 'restart_daemon' })">
            <RotateCw class="size-4" />
            Restart Daemon
          </Button>
          <Button variant="destructive" @click="confirmStopOpen = true">
            <Power class="size-4" />
            Stop Daemon
          </Button>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle>YouTube Quota Budget</CardTitle>
          <CardDescription>
            Reserve: {{ state.quota.reserve.toLocaleString() }} units · Remaining:
            {{ Math.max(0, state.quota.budget - state.quota.used).toLocaleString() }} units
          </CardDescription>
        </CardHeader>
        <CardContent class="space-y-2">
          <div class="flex justify-between text-sm tabular-nums">
            <span>{{ state.quota.used.toLocaleString() }} used</span>
            <span>{{ state.quota.budget.toLocaleString() }} daily budget</span>
          </div>
          <div class="h-2 w-full overflow-hidden rounded-none bg-secondary">
            <div
              class="h-full bg-emerald-500 transition-all"
              :style="{ width: `${Math.min(100, (state.quota.used / Math.max(1, state.quota.budget)) * 100)}%` }"
            />
          </div>
        </CardContent>
      </Card>
    </div>

    <!-- Daemon Logs -->
    <Card>
      <CardHeader class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <CardTitle>Daemon Logs</CardTitle>
          <CardDescription>Recent log output from kyoshid</CardDescription>
        </div>
        <div class="flex items-center gap-2">
          <Select v-model="minLevel" class="w-28" @update:model-value="loadLogs">
            <option value="error">Error</option>
            <option value="warn">Warn</option>
            <option value="info">Info</option>
            <option value="debug">Debug</option>
            <option value="trace">Trace</option>
          </Select>
          <Button size="icon" variant="outline" @click="loadLogs">
            <RefreshCw class="size-4" />
          </Button>
        </div>
      </CardHeader>
      <CardContent>
        <div class="max-h-[55vh] space-y-1.5 overflow-y-auto font-mono text-xs">
          <div v-if="logs.length === 0" class="py-8 text-center font-sans text-sm text-muted-foreground">
            No log lines at this level.
          </div>
          <div
            v-for="(line, i) in logs"
            :key="i"
            class="flex flex-wrap items-start gap-x-2 gap-y-1 rounded border bg-background/50 px-2.5 py-1.5 sm:flex-nowrap"
          >
            <span class="shrink-0 text-muted-foreground tabular-nums">
              {{ new Date(line.at_ms).toLocaleTimeString() }}
            </span>
            <Badge :variant="levelVariant(line.level)" class="shrink-0 uppercase">{{ line.level }}</Badge>
            <span class="break-all">{{ line.message }}</span>
          </div>
        </div>
      </CardContent>
    </Card>

    <Dialog
      v-model:open="confirmStopOpen"
      title="Stop kyoshid?"
      description="Stopping the daemon will disconnect the web dashboard and all OBS overlays until you start it again from the terminal."
    >
      <div class="flex justify-end gap-2">
        <Button variant="outline" @click="confirmStopOpen = false">Cancel</Button>
        <Button
          variant="destructive"
          @click="
            sendCommand({ type: 'stop_daemon' });
            confirmStopOpen = false;
          "
        >
          Stop Daemon
        </Button>
      </div>
    </Dialog>
  </div>
</template>
