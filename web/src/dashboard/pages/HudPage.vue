<script setup lang="ts">
import { computed, ref } from "vue";
import {
  AlignCenter,
  AlignLeft,
  AlignRight,
  ArrowDown,
  ArrowUp,
  Check,
  Copy,
  ExternalLink,
  RotateCcw,
} from "lucide-vue-next";
import { useDashboard } from "@/shared/socket";
import type { HudAlign, HudLayout, HudWidgetConfig, HudWidgetId, HudZone } from "@/shared/types";
import {
  HUD_WIDGET_META,
  HUD_ZONES,
  HUD_ZONE_LABELS,
  alignToFlex,
  widgetsInZone,
} from "@/hud/layout";
import Badge from "@/components/ui/Badge.vue";
import Button from "@/components/ui/Button.vue";
import Card from "@/components/ui/Card.vue";
import CardContent from "@/components/ui/CardContent.vue";
import CardDescription from "@/components/ui/CardDescription.vue";
import CardHeader from "@/components/ui/CardHeader.vue";
import CardTitle from "@/components/ui/CardTitle.vue";
import Input from "@/components/ui/Input.vue";
import Switch from "@/components/ui/Switch.vue";

const { state, sendCommand } = useDashboard();

const selectedId = ref<HudWidgetId>("chat");
const draggingId = ref<HudWidgetId | null>(null);
const dragOverZone = ref<HudZone | null>(null);
const copied = ref(false);

const layout = computed(() => state.hud);
const hudUrl = computed(() => `${location.origin}/overlay/hud`);

const selectedWidget = computed(
  () => layout.value.widgets.find((w) => w.id === selectedId.value) ?? layout.value.widgets[0],
);

const cloneLayout = (): HudLayout => JSON.parse(JSON.stringify(layout.value)) as HudLayout;

const commitLayout = (next: HudLayout) => sendCommand({ type: "set_hud_layout", layout: next });

const updateWidget = (id: HudWidgetId, patch: Partial<HudWidgetConfig>) => {
  const next = cloneLayout();
  const target = next.widgets.find((w) => w.id === id);
  if (!target) return;
  Object.assign(target, patch);
  return commitLayout(next);
};

const moveToZone = (id: HudWidgetId, zone: HudZone) => {
  const next = cloneLayout();
  const target = next.widgets.find((w) => w.id === id);
  if (!target) return;
  if (target.zone !== zone) {
    const maxOrder = next.widgets
      .filter((w) => w.zone === zone && w.id !== id)
      .reduce((m, w) => Math.max(m, w.order), -1);
    target.zone = zone;
    target.order = maxOrder + 1;
  }
  return commitLayout(next);
};

const nudgeOrder = (id: HudWidgetId, delta: -1 | 1) => {
  const next = cloneLayout();
  const current = next.widgets.find((w) => w.id === id);
  if (!current) return;
  const siblings = next.widgets
    .filter((w) => w.enabled && w.zone === current.zone)
    .sort((a, b) => a.order - b.order);
  const idx = siblings.findIndex((w) => w.id === id);
  const swapIdx = idx + delta;
  if (idx < 0 || swapIdx < 0 || swapIdx >= siblings.length) return;
  siblings.forEach((w, i) => {
    w.order = i;
  });
  const a = siblings[idx];
  const b = siblings[swapIdx];
  const tmp = a.order;
  a.order = b.order;
  b.order = tmp;
  return commitLayout(next);
};

const updateSpacing = (field: "padding_px" | "gap_px", raw: string | number | undefined) => {
  if (raw === undefined) return;
  const num = Number(raw);
  if (Number.isNaN(num)) return;
  const next = cloneLayout();
  next[field] = Math.max(0, Math.round(num));
  return commitLayout(next);
};

const updateBrbMascotScale = (raw: string | number | undefined) => {
  const num = Number(raw);
  if (Number.isNaN(num)) return;
  const next = cloneLayout();
  next.brb_mascot_scale_percent = Math.min(500, Math.max(50, Math.round(num)));
  return commitLayout(next);
};

const updateOptionalPx = (
  id: HudWidgetId,
  field: "font_size_px" | "width_px" | "max_height_px",
  raw: string | number | undefined,
) => {
  const str = String(raw ?? "").trim();
  if (str === "") return updateWidget(id, { [field]: null });
  const num = Number(str);
  if (Number.isNaN(num) || num <= 0) return;
  return updateWidget(id, { [field]: Math.round(num) });
};

const copyHudUrl = async () => {
  await navigator.clipboard.writeText(hudUrl.value);
  copied.value = true;
  setTimeout(() => (copied.value = false), 1800);
};

const onDragStart = (id: HudWidgetId) => {
  draggingId.value = id;
  selectedId.value = id;
};

const onDropZone = (zone: HudZone) => {
  if (draggingId.value) {
    moveToZone(draggingId.value, zone);
  }
  draggingId.value = null;
  dragOverZone.value = null;
};

const alignments: { value: HudAlign; label: string; icon: typeof AlignLeft }[] = [
  { value: "start", label: "Start", icon: AlignLeft },
  { value: "center", label: "Center", icon: AlignCenter },
  { value: "end", label: "End", icon: AlignRight },
];
</script>

<template>
  <div class="space-y-6">
    <!-- Single OBS Browser Source Bar -->
    <Card>
      <CardContent class="flex flex-col gap-3 p-4 sm:flex-row sm:items-center sm:justify-between">
        <div class="min-w-0">
          <div class="flex items-center gap-2">
            <p class="text-sm font-semibold">Unified HUD Browser Source</p>
            <Badge variant="success">Single OBS Source</Badge>
          </div>
          <p class="mt-0.5 truncate font-mono text-xs text-muted-foreground">{{ hudUrl }}</p>
        </div>
        <div class="flex flex-wrap items-center gap-2 shrink-0">
          <Button size="sm" variant="outline" @click="copyHudUrl">
            <Check v-if="copied" class="size-4 text-emerald-400" />
            <Copy v-else class="size-4" />
            {{ copied ? "Copied" : "Copy URL" }}
          </Button>
          <a
            href="/overlay/hud"
            target="_blank"
            class="inline-flex h-8 items-center gap-1.5 rounded-none border border-input bg-background px-3 text-xs font-medium hover:bg-accent hover:text-accent-foreground"
          >
            <ExternalLink class="size-3.5" />
            Preview
          </a>
          <Button size="sm" variant="ghost" @click="sendCommand({ type: 'reset_hud_layout' })">
            <RotateCcw class="size-4" />
            Reset
          </Button>
        </div>
      </CardContent>
    </Card>

    <div class="grid gap-6 xl:grid-cols-[1fr_360px]">
      <!-- 16:9 Interactive Layout Canvas -->
      <Card>
        <CardHeader>
          <CardTitle>Screen Placement</CardTitle>
          <CardDescription>
            Drag widgets between zones, or click a widget and click any zone to place it there.
          </CardDescription>
        </CardHeader>
        <CardContent class="space-y-4">
          <div
            class="relative min-h-[260px] w-full overflow-hidden rounded-none border bg-neutral-950 p-1.5 sm:aspect-video sm:min-h-0 sm:p-3"
          >
            <!-- Subtle 16:9 stream frame guides -->
            <div class="grid h-full min-h-[248px] w-full grid-cols-3 grid-rows-3 gap-1.5 sm:min-h-0 sm:gap-2">
              <div
                v-for="zone in HUD_ZONES"
                :key="zone"
                :class="[
                  'flex flex-col gap-1 rounded-none border border-dashed p-1 transition-colors cursor-pointer overflow-hidden sm:gap-1.5 sm:p-2',
                  dragOverZone === zone
                    ? 'border-primary bg-primary/15'
                    : 'border-border/60 bg-background/20 hover:border-border hover:bg-background/35',
                  zone.startsWith('top_')
                    ? 'justify-start'
                    : zone.startsWith('bottom_')
                      ? 'justify-end'
                      : 'justify-center',
                ]"
                @click="moveToZone(selectedId, zone)"
                @dragover.prevent="dragOverZone = zone"
                @dragleave="if (dragOverZone === zone) dragOverZone = null;"
                @drop.prevent="onDropZone(zone)"
              >
                <span class="pointer-events-none truncate text-[9px] font-medium uppercase tracking-wider text-muted-foreground/60 sm:text-[10px]">
                  {{ HUD_ZONE_LABELS[zone] }}
                </span>

                <button
                  v-for="w in widgetsInZone(layout, zone)"
                  :key="w.id"
                  type="button"
                  draggable="true"
                  :style="{ alignSelf: alignToFlex(w.align) }"
                  :class="[
                    'flex max-w-full items-center gap-1 rounded-none border px-1.5 py-1 text-[10px] font-medium transition-all sm:gap-1.5 sm:px-2.5 sm:py-1.5 sm:text-xs',
                    selectedId === w.id
                      ? 'border-primary bg-primary text-primary-foreground ring-2 ring-primary/40'
                      : 'border-border bg-card text-foreground hover:border-primary/60',
                  ]"
                  @click.stop="selectedId = w.id"
                  @dragstart="onDragStart(w.id)"
                  @dragend="draggingId = null; dragOverZone = null"
                >
                  <span class="truncate">{{ HUD_WIDGET_META[w.id].label }}</span>
                  <span class="shrink-0 opacity-70 text-[9px] sm:text-[10px]">
                    {{ w.align === "start" ? "L" : w.align === "center" ? "C" : "R" }}
                  </span>
                </button>
              </div>
            </div>
          </div>

          <!-- Global Spacing -->
          <div class="grid gap-4 sm:grid-cols-2">
            <div class="space-y-1.5">
              <label class="text-xs font-medium text-muted-foreground">Screen Edge Padding (px)</label>
              <Input
                type="number"
                min="0"
                max="200"
                :model-value="layout.padding_px"
                @update:model-value="updateSpacing('padding_px', $event)"
              />
            </div>
            <div class="space-y-1.5">
              <label class="text-xs font-medium text-muted-foreground">Stack Gap (px)</label>
              <Input
                type="number"
                min="0"
                max="120"
                :model-value="layout.gap_px"
                @update:model-value="updateSpacing('gap_px', $event)"
              />
            </div>
          </div>
        </CardContent>
      </Card>

      <!-- Widget List & Inspector -->
      <div class="space-y-6">
        <Card>
          <CardHeader>
            <CardTitle>Widgets</CardTitle>
            <CardDescription>Toggle visibility and pick a widget to configure</CardDescription>
          </CardHeader>
          <CardContent class="space-y-2">
            <div
              v-for="w in layout.widgets"
              :key="w.id"
              :class="[
                'flex items-center justify-between gap-2 rounded-none border px-3 py-2.5 cursor-pointer transition-colors',
                selectedId === w.id
                  ? 'border-primary bg-primary/10'
                  : 'bg-background/50 hover:bg-accent/50',
              ]"
              @click="selectedId = w.id"
            >
              <div class="min-w-0">
                <p class="text-sm font-medium">{{ HUD_WIDGET_META[w.id].label }}</p>
                <p class="truncate text-xs text-muted-foreground">
                  {{ w.enabled ? `${HUD_ZONE_LABELS[w.zone]} · ${w.align}` : "Hidden" }}
                </p>
              </div>
              <div @click.stop>
                <Switch
                  :model-value="w.enabled"
                  @update:model-value="updateWidget(w.id, { enabled: $event })"
                />
              </div>
            </div>
          </CardContent>
        </Card>

        <Card v-if="selectedWidget">
          <CardHeader>
            <CardTitle>{{ HUD_WIDGET_META[selectedWidget.id].label }}</CardTitle>
            <CardDescription>{{ HUD_WIDGET_META[selectedWidget.id].description }}</CardDescription>
          </CardHeader>
          <CardContent class="space-y-4">
            <!-- 3x3 Mini Zone Picker -->
            <div class="space-y-1.5">
              <label class="text-xs font-medium text-muted-foreground">Placement Zone</label>
              <div class="grid grid-cols-3 gap-1.5">
                <button
                  v-for="zone in HUD_ZONES"
                  :key="zone"
                  type="button"
                  :class="[
                    'rounded border px-2 py-1.5 text-[11px] font-medium transition-colors',
                    selectedWidget.zone === zone
                      ? 'border-primary bg-primary text-primary-foreground'
                      : 'border-border bg-background/60 text-muted-foreground hover:bg-accent hover:text-foreground',
                  ]"
                  @click="moveToZone(selectedWidget.id, zone)"
                >
                  {{ HUD_ZONE_LABELS[zone] }}
                </button>
              </div>
            </div>

            <!-- Alignment -->
            <div class="space-y-1.5">
              <label class="text-xs font-medium text-muted-foreground">Alignment</label>
              <div class="grid grid-cols-3 gap-1.5">
                <Button
                  v-for="a in alignments"
                  :key="a.value"
                  size="sm"
                  :variant="selectedWidget.align === a.value ? 'default' : 'outline'"
                  @click="updateWidget(selectedWidget.id, { align: a.value })"
                >
                  <component :is="a.icon" class="size-3.5" />
                  {{ a.label }}
                </Button>
              </div>
            </div>

            <!-- Stack Order -->
            <div class="flex items-center justify-between gap-2">
              <span class="text-xs font-medium text-muted-foreground">Stack Order in Zone</span>
              <div class="flex items-center gap-1">
                <Button
                  size="icon"
                  variant="outline"
                  title="Move up"
                  @click="nudgeOrder(selectedWidget.id, -1)"
                >
                  <ArrowUp class="size-3.5" />
                </Button>
                <Button
                  size="icon"
                  variant="outline"
                  title="Move down"
                  @click="nudgeOrder(selectedWidget.id, 1)"
                >
                  <ArrowDown class="size-3.5" />
                </Button>
              </div>
            </div>

            <!-- Scale -->
            <div class="space-y-1.5">
              <div class="flex items-center justify-between">
                <label class="text-xs font-medium text-muted-foreground">Scale</label>
                <span class="font-mono text-xs font-medium">{{ selectedWidget.scale_percent }}%</span>
              </div>
              <input
                type="range"
                min="50"
                max="500"
                step="10"
                :value="selectedWidget.scale_percent"
                class="w-full accent-primary cursor-pointer"
                @input="updateWidget(selectedWidget.id, { scale_percent: Number(($event.target as HTMLInputElement).value) })"
              />
              <div class="flex justify-between text-[10px] text-muted-foreground">
                <span>50%</span>
                <span>100%</span>
                <span>500%</span>
              </div>
            </div>

            <!-- BRB Mascot Scale -->
            <div v-if="selectedWidget.id === 'mascot'" class="space-y-1.5">
              <div class="flex items-center justify-between">
                <label class="text-xs font-medium text-muted-foreground">BRB Mode Scale</label>
                <span class="font-mono text-xs font-medium">{{ layout.brb_mascot_scale_percent ?? 100 }}%</span>
              </div>
              <input
                type="range"
                min="50"
                max="500"
                step="10"
                :value="layout.brb_mascot_scale_percent ?? 100"
                class="w-full accent-primary cursor-pointer"
                @input="updateBrbMascotScale(($event.target as HTMLInputElement).value)"
              />
              <div class="flex justify-between text-[10px] text-muted-foreground">
                <span>50%</span>
                <span>100%</span>
                <span>500%</span>
              </div>
            </div>

            <!-- Font Size -->
            <div class="space-y-1.5">
              <label class="text-xs font-medium text-muted-foreground">Font Size (px)</label>
              <Input
                type="number"
                min="10"
                max="120"
                placeholder="Default"
                :model-value="selectedWidget.font_size_px ?? ''"
                @update:model-value="updateOptionalPx(selectedWidget.id, 'font_size_px', $event)"
              />
            </div>

            <!-- Optional Width / Max Height -->
            <div class="grid grid-cols-2 gap-3">
              <div class="space-y-1.5">
                <label class="text-xs font-medium text-muted-foreground">Width (px)</label>
                <Input
                  type="number"
                  min="120"
                  max="3840"
                  placeholder="Auto"
                  :model-value="selectedWidget.width_px ?? ''"
                  @update:model-value="updateOptionalPx(selectedWidget.id, 'width_px', $event)"
                />
              </div>
              <div class="space-y-1.5">
                <label class="text-xs font-medium text-muted-foreground">Max Height (px)</label>
                <Input
                  type="number"
                  min="80"
                  max="2160"
                  placeholder="Auto"
                  :model-value="selectedWidget.max_height_px ?? ''"
                  @update:model-value="updateOptionalPx(selectedWidget.id, 'max_height_px', $event)"
                />
              </div>
            </div>
          </CardContent>
        </Card>
      </div>
    </div>
  </div>
</template>
