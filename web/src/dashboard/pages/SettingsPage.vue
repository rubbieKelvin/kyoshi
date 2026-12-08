<script setup lang="ts">
import { computed, reactive, ref } from "vue";
import { EyeOff, Film, Globe, Image as ImageIcon, Palette, RotateCcw, Sparkles, Upload } from "lucide-vue-next";
import { useDashboard } from "@/shared/socket";
import type { AuthAccount, BrbBackground, BrbBackgroundFit, BrbBackgroundKind, HudLayout, SecretKind, SettingInfo, SettingValue } from "@/shared/types";
import BrbEnvironment from "@/hud/BrbEnvironment.vue";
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
  vision_key: "",
  obs_password: "",
});

const secretMeta: { kind: SecretKind; label: string; description: string }[] = [
  { kind: "google_client_secret", label: "Google OAuth Client Secret", description: "Required for YouTube sign-in" },
  { kind: "deepseek_key", label: "DeepSeek API Key", description: "Used for live stream summaries & AI Director" },
  { kind: "vision_key", label: "Vision API Key", description: "Used for screen context analysis (Gemini, OpenAI, or custom endpoint)" },
  { kind: "obs_password", label: "OBS WebSocket Password", description: "Used to connect to OBS Studio" },
];

const visionPresets = [
  {
    id: "gemini",
    label: "Gemini 2.5 Flash (Google)",
    provider_url: "https://generativelanguage.googleapis.com/v1beta/openai",
    model: "gemini-2.5-flash",
  },
  {
    id: "openai",
    label: "GPT-4o Mini (OpenAI)",
    provider_url: "https://api.openai.com/v1",
    model: "gpt-4o-mini",
  },
  {
    id: "ollama",
    label: "Local Ollama (qwen2.5vl)",
    provider_url: "http://127.0.0.1:11434/v1",
    model: "qwen2.5vl",
  },
];

const activeVisionPreset = computed(() => {
  const url = String(state.settings.find((s) => s.key === "screen.provider_url")?.value ?? "");
  const model = String(state.settings.find((s) => s.key === "screen.model")?.value ?? "");
  return visionPresets.find((p) => p.provider_url === url && p.model === model)?.id ?? "custom";
});

const applyVisionPreset = async (id: string) => {
  const preset = visionPresets.find((p) => p.id === id);
  if (!preset) return;
  await sendCommand({ type: "set_setting", key: "screen.provider_url", value: preset.provider_url });
  await sendCommand({ type: "set_setting", key: "screen.model", value: preset.model });
};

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

const brbBg = computed<BrbBackground>(() => ({
  kind: state.hud.brb_background?.kind ?? "default",
  value: state.hud.brb_background?.value ?? "#123524",
  fit: state.hud.brb_background?.fit ?? "cover",
  dim_percent: state.hud.brb_background?.dim_percent ?? 0,
}));

const brbKinds: { kind: BrbBackgroundKind; label: string; icon: unknown }[] = [
  { kind: "default", label: "Default Scene", icon: Sparkles },
  { kind: "color", label: "Color / Gradient", icon: Palette },
  { kind: "image", label: "Image", icon: ImageIcon },
  { kind: "video", label: "Video", icon: Film },
  { kind: "webpage", label: "Webpage", icon: Globe },
  { kind: "transparent", label: "Transparent", icon: EyeOff },
];

const colorSwatches = [
  { label: "Cozy Sage", value: "#123524" },
  { label: "Midnight", value: "#0f172a" },
  { label: "Charcoal", value: "#18181b" },
  { label: "Aurora", value: "linear-gradient(135deg, #0f172a 0%, #134e4a 55%, #1e1b4b 100%)" },
  { label: "Dusk", value: "linear-gradient(135deg, #1e1b4b 0%, #701a75 55%, #be185d 100%)" },
  { label: "Sunset", value: "linear-gradient(135deg, #451a03 0%, #9a3412 50%, #7c2d12 100%)" },
];

const isHexColor = computed(() => /^#[0-9a-fA-F]{6}$/.test(brbBg.value.value.trim()));
const uploadingMedia = ref(false);
const uploadError = ref<string | null>(null);
const fileInput = ref<HTMLInputElement | null>(null);

const commitBrbBackground = (patch: Partial<BrbBackground>) => {
  const next = JSON.parse(JSON.stringify(state.hud)) as HudLayout;
  next.brb_background = {
    ...brbBg.value,
    ...patch,
  };
  return sendCommand({ type: "set_hud_layout", layout: next });
};

const resetBrbBackground = () =>
  commitBrbBackground({ kind: "default", value: "#123524", fit: "cover", dim_percent: 0 });

const onSelectFile = async (e: Event) => {
  const input = e.target as HTMLInputElement;
  const file = input.files?.[0];
  input.value = "";
  if (!file) return;
  uploadingMedia.value = true;
  uploadError.value = null;
  try {
    const res = await fetch(`/media/brb?name=${encodeURIComponent(file.name)}`, {
      method: "POST",
      headers: { "Content-Type": file.type || "application/octet-stream" },
      body: file,
    });
    if (!res.ok) {
      throw new Error((await res.text()) || `Upload failed (${res.status})`);
    }
    const data = (await res.json()) as { url: string };
    await commitBrbBackground({ value: data.url });
  } catch (err) {
    uploadError.value = err instanceof Error ? err.message : "Upload failed";
  } finally {
    uploadingMedia.value = false;
  }
};
</script>

<template>
  <div class="space-y-6">
    <div v-if="needsRestart" class="flex flex-col gap-2 rounded-none border border-amber-500/40 bg-amber-500/10 p-3.5 text-sm sm:flex-row sm:items-center sm:justify-between">
      <span class="text-amber-300">Some changed settings require restarting kyoshid to take effect.</span>
      <Button size="sm" variant="outline" class="self-start shrink-0 sm:self-auto" @click="sendCommand({ type: 'restart_daemon' })">Restart Daemon</Button>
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
          <form class="flex flex-wrap items-center gap-2 sm:flex-nowrap" @submit.prevent="saveSecret(sec.kind)">
            <Input
              v-model="secretInputs[sec.kind]"
              type="password"
              placeholder="Enter new value…"
              class="min-w-0 flex-1 sm:w-48 sm:flex-none"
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

    <!-- BRB Mode Background -->
    <Card>
      <CardHeader class="flex flex-row items-start justify-between gap-4">
        <div>
          <CardTitle>BRB Mode Background</CardTitle>
          <CardDescription>Choose what appears behind the mascot and chat when BRB mode is active</CardDescription>
        </div>
        <Button
          v-if="brbBg.kind !== 'default' || brbBg.dim_percent !== 0"
          size="sm"
          variant="ghost"
          @click="resetBrbBackground"
        >
          <RotateCcw class="mr-1.5 size-3.5" />
          Reset
        </Button>
      </CardHeader>
      <CardContent class="grid gap-5 lg:grid-cols-[1fr_280px]">
        <div class="space-y-4">
          <!-- Kind Selector -->
          <div class="grid grid-cols-2 gap-2 sm:grid-cols-3">
            <button
              v-for="item in brbKinds"
              :key="item.kind"
              type="button"
              class="flex items-center gap-2 rounded-none border px-3 py-2 text-left text-xs font-medium transition-colors"
              :class="
                brbBg.kind === item.kind
                  ? 'border-primary bg-primary/15 text-foreground'
                  : 'bg-background/50 text-muted-foreground hover:bg-muted/50 hover:text-foreground'
              "
              @click="commitBrbBackground({ kind: item.kind })"
            >
              <component :is="item.icon" class="size-3.5 shrink-0" />
              <span class="truncate">{{ item.label }}</span>
            </button>
          </div>

          <!-- Color / Gradient Controls -->
          <div v-if="brbBg.kind === 'color'" class="space-y-3 rounded-none border bg-background/50 p-3.5">
            <div class="flex flex-wrap items-center gap-2">
              <input
                type="color"
                :value="isHexColor ? brbBg.value.trim() : '#123524'"
                class="h-9 w-12 cursor-pointer rounded-none border bg-transparent p-0.5"
                title="Pick a solid color"
                @input="commitBrbBackground({ value: ($event.target as HTMLInputElement).value })"
              />
              <Input
                :model-value="brbBg.value"
                placeholder="#123524 or linear-gradient(...)"
                class="min-w-0 flex-1 font-mono text-xs"
                @change="(e: Event) => commitBrbBackground({ value: (e.target as HTMLInputElement).value })"
              />
            </div>
            <div class="flex flex-wrap items-center gap-1.5">
              <button
                v-for="swatch in colorSwatches"
                :key="swatch.label"
                type="button"
                class="flex items-center gap-1.5 rounded-none border px-2 py-1 text-[11px] text-muted-foreground hover:text-foreground"
                @click="commitBrbBackground({ value: swatch.value })"
              >
                <span class="inline-block size-3 border border-white/20" :style="{ background: swatch.value }" />
                {{ swatch.label }}
              </button>
            </div>
          </div>

          <!-- Image / Video Controls -->
          <div v-else-if="brbBg.kind === 'image' || brbBg.kind === 'video'" class="space-y-3 rounded-none border bg-background/50 p-3.5">
            <div class="flex flex-wrap items-center gap-2">
              <Input
                :model-value="brbBg.value.startsWith('#') ? '' : brbBg.value"
                :placeholder="brbBg.kind === 'image' ? 'https://... or upload an image' : 'https://... or upload a video'"
                class="min-w-0 flex-1 text-xs"
                @change="(e: Event) => commitBrbBackground({ value: (e.target as HTMLInputElement).value })"
              />
              <input
                ref="fileInput"
                type="file"
                :accept="brbBg.kind === 'image' ? 'image/*' : 'video/*'"
                class="hidden"
                @change="onSelectFile"
              />
              <Button size="sm" variant="secondary" :disabled="uploadingMedia" @click="fileInput?.click()">
                <Upload class="mr-1.5 size-3.5" />
                {{ uploadingMedia ? "Uploading…" : "Upload" }}
              </Button>
            </div>
            <p v-if="uploadError" class="text-xs text-red-400">{{ uploadError }}</p>
            <div class="flex items-center justify-between gap-3">
              <span class="text-xs text-muted-foreground">Scaling</span>
              <Select
                :model-value="brbBg.fit"
                class="w-36"
                @update:model-value="(val) => commitBrbBackground({ fit: val as BrbBackgroundFit })"
              >
                <option value="cover">Cover (fill)</option>
                <option value="contain">Contain (fit)</option>
                <option value="fill">Stretch</option>
              </Select>
            </div>
          </div>

          <!-- Webpage Controls -->
          <div v-else-if="brbBg.kind === 'webpage'" class="space-y-2 rounded-none border bg-background/50 p-3.5">
            <Input
              :model-value="brbBg.value.startsWith('#') ? '' : brbBg.value"
              placeholder="https://example.com/scene"
              class="text-xs"
              @change="(e: Event) => commitBrbBackground({ value: (e.target as HTMLInputElement).value })"
            />
            <p class="text-[11px] text-muted-foreground">
              Renders a full-screen webpage behind the BRB overlay (great for shaders or custom HTML scenes).
            </p>
          </div>

          <!-- Transparent Info -->
          <p v-else-if="brbBg.kind === 'transparent'" class="rounded-none border bg-background/50 p-3.5 text-xs text-muted-foreground">
            No background is drawn in BRB mode, so your underlying OBS scene shows through.
          </p>

          <!-- Dimming Slider -->
          <div
            v-if="brbBg.kind !== 'default' && brbBg.kind !== 'transparent'"
            class="space-y-1.5 rounded-none border bg-background/50 p-3.5"
          >
            <div class="flex items-center justify-between">
              <span class="text-xs font-medium text-muted-foreground">Background Dimming</span>
              <span class="font-mono text-xs">{{ brbBg.dim_percent }}%</span>
            </div>
            <input
              type="range"
              min="0"
              max="90"
              step="5"
              :value="brbBg.dim_percent"
              class="w-full cursor-pointer accent-primary"
              @input="commitBrbBackground({ dim_percent: Number(($event.target as HTMLInputElement).value) })"
            />
          </div>
        </div>

        <!-- Live Preview -->
        <div class="space-y-1.5">
          <p class="text-xs font-medium text-muted-foreground">Preview</p>
          <div
            class="relative aspect-video w-full overflow-hidden rounded-none border"
            style="background-image: linear-gradient(45deg, #27272a 25%, transparent 25%), linear-gradient(-45deg, #27272a 25%, transparent 25%), linear-gradient(45deg, transparent 75%, #27272a 75%), linear-gradient(-45deg, transparent 75%, #27272a 75%); background-size: 16px 16px; background-position: 0 0, 0 8px, 8px -8px, -8px 0;"
          >
            <BrbEnvironment :background="brbBg" />
          </div>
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
          v-if="group.toLowerCase() === 'screen context'"
          class="flex flex-col gap-2 rounded-none border bg-background/50 p-3.5 sm:flex-row sm:items-center sm:justify-between"
        >
          <div class="min-w-0 space-y-0.5">
            <p class="text-sm font-medium">Vision model preset</p>
            <p class="text-xs text-muted-foreground">Quickly pick a vision-capable provider and model, or customize below.</p>
          </div>
          <Select
            :model-value="activeVisionPreset"
            class="w-full sm:w-56"
            @update:model-value="(val) => applyVisionPreset(String(val))"
          >
            <option v-for="p in visionPresets" :key="p.id" :value="p.id">{{ p.label }}</option>
            <option value="custom">Custom</option>
          </Select>
        </div>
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

          <div class="flex w-full items-center gap-2 shrink-0 sm:w-auto">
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
              class="w-full sm:w-44"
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
              class="w-full sm:w-32"
              @change="(e: Event) => onSettingChange(s, Number((e.target as HTMLInputElement).value))"
            />
            <Input
              v-else
              :disabled="!s.editable"
              :model-value="String(s.value)"
              class="w-full sm:w-56"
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
