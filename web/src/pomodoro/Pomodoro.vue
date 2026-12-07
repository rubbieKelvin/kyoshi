<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { useKyoshi, type Kyoshi } from "../shared/socket";
import type { KyoshiEvent } from "../shared/types";
import { dots, formatClock, label, progress, remainingSecs } from "./view";

const props = defineProps<{ kyoshi?: Kyoshi }>();

const RING_R = 20;
const CIRC = 2 * Math.PI * RING_R;
const HIGHLIGHT_MS = 3000;

const now = ref(Date.now());
const timer = setInterval(() => (now.value = Date.now()), 250);
onBeforeUnmount(() => clearInterval(timer));

const highlighted = ref(false);
let highlightTimer: ReturnType<typeof setTimeout> | undefined;
function onEvent(e: KyoshiEvent) {
  if (e.type === "pomodoro_highlighted") {
    highlighted.value = true;
    clearTimeout(highlightTimer);
    highlightTimer = setTimeout(() => (highlighted.value = false), HIGHLIGHT_MS);
  }
}
const { state } = props.kyoshi ?? useKyoshi({ onEvent });
const unsub = props.kyoshi?.subscribe(onEvent);
onBeforeUnmount(() => unsub?.());

const p = computed(() => state.pomodoro);
const clock = computed(() => formatClock(remainingSecs(p.value, now.value)));
const offset = computed(() => CIRC * progress(p.value, now.value));
</script>

<template>
  <div v-if="p.status !== 'idle'" class="pomo" :class="[p.phase, p.status, { highlighted }]">
    <div class="dial">
      <svg viewBox="0 0 48 48" width="48" height="48">
        <circle class="track" cx="24" cy="24" :r="RING_R" />
        <circle
          class="bar"
          cx="24"
          cy="24"
          :r="RING_R"
          :stroke-dasharray="CIRC"
          :stroke-dashoffset="offset"
          transform="rotate(-90 24 24)"
        />
      </svg>
    </div>
    <div class="meta">
      <div class="top-row">
        <span class="label">{{ label(p) }}</span>
        <div class="dots">
          <span v-for="(d, i) in dots(p)" :key="i" class="dot" :class="d" />
        </div>
      </div>
      <div class="clock">{{ clock }}</div>
    </div>
  </div>
</template>

<style scoped>
.pomo {
  --accent: var(--k-accent);
  display: inline-flex;
  align-items: center;
  gap: 12px;
  padding: 10px 16px;
  border-radius: var(--k-radius);
  background: var(--k-panel);
  border: 1px solid rgb(255 255 255 / 0.1);
  backdrop-filter: blur(8px);
  text-shadow: var(--k-shadow);
  transition: transform 0.3s ease, box-shadow 0.3s ease;
}
.short_break {
  --accent: #3ecf8e;
}
.long_break {
  --accent: #4aa8ff;
}
.paused,
.idle {
  opacity: 0.78;
}
.highlighted {
  transform: scale(1.06);
  box-shadow: 0 0 18px color-mix(in srgb, var(--accent) 45%, transparent);
}
.dial {
  flex: none;
  width: 48px;
  height: 48px;
}
.track {
  fill: rgb(0 0 0 / 0.35);
  stroke: rgb(255 255 255 / 0.16);
  stroke-width: 4.5;
}
.bar {
  fill: none;
  stroke: var(--accent);
  stroke-width: 4.5;
  stroke-linecap: round;
  transition: stroke-dashoffset 0.25s linear;
}
.meta {
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.top-row {
  display: flex;
  align-items: center;
  gap: 10px;
}
.label {
  font-size: var(--k-widget-font-size, 15px);
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.05em;
  color: var(--accent);
}
.clock {
  font-size: 28px;
  font-weight: 700;
  line-height: 1.05;
  font-variant-numeric: tabular-nums;
}
.dots {
  display: flex;
  gap: 5px;
}
.dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  border: 1.5px solid rgb(255 255 255 / 0.65);
}
.dot.done {
  background: var(--accent);
  border-color: var(--accent);
}
.dot.current {
  border-color: var(--accent);
  box-shadow: 0 0 6px var(--accent);
}
</style>
