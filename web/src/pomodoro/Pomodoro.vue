<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { useKyoshi, type Kyoshi } from "../shared/socket";
import type { KyoshiEvent } from "../shared/types";
import { dots, formatClock, label, progress, remainingSecs } from "./view";

const props = defineProps<{ kyoshi?: Kyoshi }>();

const RING_R = 54;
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
  <div class="pomo" :class="[p.phase, p.status, { highlighted }]">
    <div class="label">{{ label(p) }}</div>
    <div class="dial">
      <svg viewBox="0 0 120 120" width="200" height="200">
        <circle class="track" cx="60" cy="60" :r="RING_R" />
        <circle
          class="bar"
          cx="60"
          cy="60"
          :r="RING_R"
          :stroke-dasharray="CIRC"
          :stroke-dashoffset="offset"
          transform="rotate(-90 60 60)"
        />
      </svg>
      <div class="clock">{{ clock }}</div>
    </div>
    <div class="dots">
      <span v-for="(d, i) in dots(p)" :key="i" class="dot" :class="d" />
    </div>
  </div>
</template>

<style scoped>
.pomo {
  --accent: var(--k-accent);
  width: 240px;
  padding: 12px;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 8px;
  text-shadow: var(--k-shadow);
  transition: transform 0.3s ease;
}
.short_break {
  --accent: #3ecf8e;
}
.long_break {
  --accent: #4aa8ff;
}
.paused,
.idle {
  opacity: 0.75;
}
.highlighted {
  transform: scale(1.12);
  filter: drop-shadow(0 0 14px var(--accent));
}
.label {
  font-size: var(--k-widget-font-size, 22px);
  font-weight: 700;
  color: var(--accent);
}
.dial {
  position: relative;
  width: 200px;
  height: 200px;
}
.track {
  fill: rgb(0 0 0 / 0.45);
  stroke: rgb(255 255 255 / 0.18);
  stroke-width: 8;
}
.bar {
  fill: none;
  stroke: var(--accent);
  stroke-width: 8;
  stroke-linecap: round;
  transition: stroke-dashoffset 0.25s linear;
}
.clock {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  font-size: 46px;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
}
.dots {
  display: flex;
  gap: 8px;
}
.dot {
  width: 12px;
  height: 12px;
  border-radius: 50%;
  border: 2px solid rgb(255 255 255 / 0.7);
}
.dot.done {
  background: var(--accent);
  border-color: var(--accent);
}
.dot.current {
  border-color: var(--accent);
  box-shadow: 0 0 8px var(--accent);
}
</style>
