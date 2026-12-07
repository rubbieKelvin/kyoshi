<script setup lang="ts">
import { computed, reactive, ref } from "vue";
import { RotateCcw } from "lucide-vue-next";
import { useDashboard } from "@/shared/socket";
import type { AuthAccount, SecretKind, SettingInfo, SettingValue } from "@/shared/types";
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

const { state, sendCommand } = useDashboard();

const secretInputs = reactive<Record<SecretKind, string>>({
  google_client_secret: "",
  deepseek_key: "",
  obs_password: "",
});

const secretMeta: { kind: SecretKind; label: string; description: string }[] = [
  { kind: "google_client_secret", label: "Google OAuth Client Secret", description: "Required for YouTube sign-in" },
  { kind: "deepseek_key", label: "DeepSeek API Key", description: "Used for live stream summaries" },
  { kind: "obs_password", label: "OBS WebSocket Password", description: "Used to connect to OBS Studio" },
];

const saveSecret = async (kind: SecretKind) => {
  const value = secretInputs[kind].trim();
  if (!value) return;
  await sendCommand({ type: "set_secret", kind, value });
  secretInputs[kind] = "";
};

const groupedSettings = computed(() => {
  const groups = new Map<string, SettingInfo[]>();
  for (const s of state.settings) {
    if (s.group === "hotkeys") continue;
    const list = groups.get(s.group) ?? [];
    list.push(s);
    groups.set(s.group, list);
  }
  return Array.from(groups.entries());
});

const updateSetting = (s: SettingInfo, raw: SettingValue) => {
  let value: SettingValue = raw;
  if (s.kind.type === "int") value = Math.round(Number(raw));
  else if (s.kind.type === "float") value = Number(raw);
  return sendCommand({ type: "set_setting", key: s.key, value });
};

const accountList: { key: AuthAccount; label: string; description: string }[] = [
  { key: "streamer", label: "Streamer Account", description: "Reads your YouTube Live chat" },
  { key: "bot", label: "Bot Account", description: "Sends !command replies in chat" },
];

const authEntry = (account: AuthAccount) => state.auth[account];
const needsRestart = ref(false);

const onSettingChange = async (s: SettingInfo, val: SettingValue) => {
  await updateSetting(s, val);
  if (s.apply === "restart") needsRestart.value = true;
};
</script>

<template>
  <div class="space-y-6">
    <div v-if="needsRestart" class="flex items-center justify-between rounded-none border border-amber-500/40 bg-amber-500/10 p-3.5 text-sm">
      <span class="text-amber-300">Some changed settings require restarting kyoshid to take effect.</span>
      <Button size="sm" variant="outline" @click="sendCommand({ type: 'restart_daemon' })">Restart Daemon</Button>
    </div>

    <!-- Google Accounts -->
    <Card>
      <CardHeader>
        <CardTitle>YouTube Accounts</CardTitle>
        <CardDescription>Connect your Streamer and Bot Google accounts</CardDescription>
      </CardHeader>
      <CardContent class="grid gap-4 sm:grid-cols-2">
        <div
          v-for="acc in accountList"
          :key="acc.key"
          class="flex items-center justify-between gap-3 rounded-none border bg-background/50 p-4"
        >
          <div class="min-w-0">
            <div class="flex items-center gap-2">
              <p class="text-sm font-medium">{{ acc.label }}</p>
              <Badge :variant="authEntry(acc.key).status === 'signed_in' ? 'success' : 'secondary'">
                {{ authEntry(acc.key).status.replace("_", " ") }}
              </Badge>
            </div>
            <p class="mt-0.5 truncate text-xs text-muted-foreground">
              {{ authEntry(acc.key).channel ?? authEntry(acc.key).detail ?? acc.description }}
            </p>
          </div>
          <Button
            v-if="authEntry(acc.key).status === 'signed_in'"
            size="sm"
            variant="outline"
            @click="sendCommand({ type: 'sign_out', account: acc.key })"
          >
            Sign Out
          </Button>
          <Button
            v-else
            size="sm"
            :disabled="authEntry(acc.key).status === 'signing_in'"
            @click="sendCommand({ type: 'sign_in', account: acc.key })"
          >
            {{ authEntry(acc.key).status === "signing_in" ? "Signing in…" : "Sign In" }}
          </Button>
        </div>
      </CardContent>
    </Card>

    <!-- Secrets (macOS Keychain) -->
    <Card>
      <CardHeader>
        <CardTitle>Secrets (macOS Keychain)</CardTitle>
        <CardDescription>Stored securely in your Keychain and never sent back to the UI</CardDescription>
      </CardHeader>
      <CardContent class="space-y-3">
        <div
          v-for="sec in secretMeta"
          :key="sec.kind"
          class="flex flex-col gap-2 rounded-none border bg-background/50 p-3.5 sm:flex-row sm:items-center sm:justify-between"
        >
          <div>
            <div class="flex items-center gap-2">
              <p class="text-sm font-medium">{{ sec.label }}</p>
              <Badge :variant="state.secrets[sec.kind] ? 'success' : 'secondary'">
                {{ state.secrets[sec.kind] ? "Set" : "Not set" }}
              </Badge>
            </div>
            <p class="text-xs text-muted-foreground">{{ sec.description }}</p>
          </div>
          <form class="flex items-center gap-2" @submit.prevent="saveSecret(sec.kind)">
            <Input
              v-model="secretInputs[sec.kind]"
              type="password"
              placeholder="Enter new value…"
              class="w-48"
            />
            <Button type="submit" size="sm" variant="secondary">Save</Button>
            <Button
              v-if="state.secrets[sec.kind]"
              type="button"
              size="sm"
              variant="ghost"
              class="text-red-400"
              @click="sendCommand({ type: 'clear_secret', kind: sec.kind })"
            >
              Clear
            </Button>
          </form>
        </div>
      </CardContent>
    </Card>

    <!-- TOML Settings -->
    <Card v-for="[group, items] in groupedSettings" :key="group">
      <CardHeader>
        <CardTitle class="capitalize">{{ group }}</CardTitle>
      </CardHeader>
      <CardContent class="space-y-3">
        <div
          v-for="s in items"
          :key="s.key"
          class="flex flex-col gap-2 rounded-none border bg-background/50 p-3.5 sm:flex-row sm:items-center sm:justify-between"
        >
          <div class="min-w-0 space-y-0.5">
            <div class="flex items-center gap-2">
              <p class="text-sm font-medium">{{ s.label }}</p>
              <Badge v-if="s.apply === 'restart'" variant="warning">Restart</Badge>
            </div>
            <p class="text-xs text-muted-foreground">{{ s.description }}</p>
          </div>

          <div class="flex items-center gap-2 shrink-0">
            <Switch
              v-if="s.kind.type === 'bool'"
              :disabled="!s.editable"
              :model-value="Boolean(s.value)"
              @update:model-value="(val) => onSettingChange(s, val)"
            />
            <Select
              v-else-if="s.kind.type === 'choice'"
              :disabled="!s.editable"
              :model-value="String(s.value)"
              class="w-44"
              @update:model-value="(val) => onSettingChange(s, String(val))"
            >
              <option v-for="opt in s.kind.options" :key="opt" :value="opt">{{ opt }}</option>
            </Select>
            <Input
              v-else-if="s.kind.type === 'int' || s.kind.type === 'float'"
              type="number"
              :min="s.kind.min"
              :max="s.kind.max"
              :step="s.kind.type === 'float' ? '0.1' : '1'"
              :disabled="!s.editable"
              :model-value="Number(s.value)"
              class="w-32"
              @change="(e: Event) => onSettingChange(s, Number((e.target as HTMLInputElement).value))"
            />
            <Input
              v-else
              :disabled="!s.editable"
              :model-value="String(s.value)"
              class="w-56"
              @change="(e: Event) => onSettingChange(s, (e.target as HTMLInputElement).value)"
            />

            <Button
              v-if="s.customised && s.editable"
              size="icon"
              variant="ghost"
              title="Reset to default"
              @click="sendCommand({ type: 'reset_setting', key: s.key })"
            >
              <RotateCcw class="size-3.5" />
            </Button>
          </div>
        </div>
      </CardContent>
    </Card>
  </div>
</template>
