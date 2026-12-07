<script setup lang="ts">
import { computed, onBeforeUnmount, reactive, watch } from "vue";
import { useKyoshi, type Kyoshi } from "../shared/socket";
import type { KyoshiEvent } from "../shared/types";
import { newlyDone, selectItems } from "./view";

const props = defineProps<{ kyoshi?: Kyoshi }>();

const EXPAND_FALLBACK_S = 10;
const HIGHLIGHT_MS = 3000;
const LINGER_MS = 1600;

const full = new URLSearchParams(location.search).get("mode") === "full";
const ui = reactive({ expanded: false, highlighted: null as number | null });
const lingering = reactive(new Set<number>());
let expandTimer: ReturnType<typeof setTimeout> | undefined;
let highlightTimer: ReturnType<typeof setTimeout> | undefined;

function onEvent(e: KyoshiEvent) {
  if (e.type === "todo_expanded") {
    ui.expanded = true;
    clearTimeout(expandTimer);
    expandTimer = setTimeout(() => (ui.expanded = false), (e.seconds || EXPAND_FALLBACK_S) * 1000);
  } else if (e.type === "task_highlighted") {
    ui.highlighted = e.id;
    clearTimeout(highlightTimer);
    highlightTimer = setTimeout(() => (ui.highlighted = null), HIGHLIGHT_MS);
  }
}

const { state } = props.kyoshi ?? useKyoshi({ onEvent });
const unsub = props.kyoshi?.subscribe(onEvent);
onBeforeUnmount(() => unsub?.());

// Keep tasks that were just ticked off on screen long enough to play the tick animation.
const seen = new Map<number, boolean>();
watch(
  () => state.session.todo.tasks.map((t) => `${t.id}:${t.done}`).join(","),
  () => {
    for (const id of newlyDone(seen, state.session.todo.tasks)) {
      lingering.add(id);
      setTimeout(() => lingering.delete(id), LINGER_MS);
    }
    seen.clear();
    for (const t of state.session.todo.tasks) seen.set(t.id, t.done);
  },
  { immediate: true },
);

const view = computed(() => selectItems(state.session.todo, { expanded: ui.expanded, full, lingering }));
const totalCount = computed(() => state.session.todo.tasks.length);
const doneCount = computed(() => state.session.todo.tasks.filter((t) => t.done).length);
const progressPct = computed(() => (totalCount.value > 0 ? Math.round((doneCount.value / totalCount.value) * 100) : 0));
</script>

<template>
  <div v-if="view.items.length > 0" class="todo">
    <div class="head">
      <span class="head-label">Tasks</span>
      <span class="head-count">{{ doneCount }}/{{ totalCount }}</span>
    </div>
    <div class="progress-track">
      <div class="progress-fill" :style="{ width: `${progressPct}%` }" />
    </div>

    <TransitionGroup tag="ul" name="row" class="list">
      <li
        v-for="t in view.items"
        :key="t.id"
        :class="{
          done: t.done,
          active: t.id === state.session.todo.active && !t.done,
          pulse: t.id === ui.highlighted,
        }"
      >
        <span class="box">
          <svg v-if="t.done" class="tick" viewBox="0 0 16 16" fill="none">
            <path d="M3.5 8.5L6.5 11.5L12.5 4.5" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" />
          </svg>
          <span v-else-if="t.id === state.session.todo.active" class="active-dot" />
        </span>
        <span class="title">{{ t.title }}</span>
      </li>
    </TransitionGroup>

    <div v-if="view.more > 0" class="more">+{{ view.more }} more</div>
  </div>
</template>

<style scoped>
.todo {
  min-width: 240px;
  padding: 12px 16px;
  border-radius: var(--k-radius);
  background: rgb(8 10 14 / 0.84);
  border: 1px solid rgb(255 255 255 / 0.08);
  backdrop-filter: blur(10px);
  font-size: var(--k-widget-font-size, 22px);
  text-shadow: var(--k-shadow);
}
.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 6px;
}
.head-label {
  font-size: 0.55em;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.1em;
  color: rgb(255 255 255 / 0.6);
}
.head-count {
  font-size: 0.55em;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  color: rgb(255 255 255 / 0.75);
}
.progress-track {
  height: 3px;
  border-radius: 999px;
  background: rgb(255 255 255 / 0.1);
  overflow: hidden;
  margin-bottom: 10px;
}
.progress-fill {
  height: 100%;
  border-radius: 999px;
  background: var(--k-accent);
  transition: width 0.4s ease;
}
.list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 4px;
}
li {
  display: flex;
  align-items: center;
  gap: 0.5em;
  padding: 0.28em 0.45em;
  border-radius: calc(var(--k-radius) * 0.6);
  transition: background 0.25s ease, opacity 0.25s ease;
}
.title {
  line-height: 1.25;
}
.box {
  flex: none;
  width: 0.85em;
  height: 0.85em;
  border: 2px solid rgb(255 255 255 / 0.4);
  border-radius: 0.28em;
  display: grid;
  place-items: center;
  transition: background 0.2s ease, border-color 0.2s ease;
}
.tick {
  width: 0.65em;
  height: 0.65em;
  color: #fff;
  animation: pop 0.35s ease-out;
}
.active-dot {
  width: 0.34em;
  height: 0.34em;
  border-radius: 50%;
  background: var(--k-accent);
  box-shadow: 0 0 8px var(--k-accent);
}
.done {
  opacity: 0.5;
}
.done .title {
  text-decoration: line-through;
}
.done .box {
  background: #22c55e;
  border-color: #22c55e;
}
.active {
  font-weight: 600;
  color: #fff;
  background: color-mix(in srgb, var(--k-accent) 16%, transparent);
}
.active .box {
  border-color: var(--k-accent);
}
.pulse {
  animation: pulse 0.9s ease-in-out 3;
}
.more {
  margin-top: 6px;
  padding-left: 0.45em;
  font-size: 0.6em;
  font-weight: 600;
  color: rgb(255 255 255 / 0.55);
}
.row-enter-active,
.row-leave-active,
.row-move {
  transition: all 0.4s ease;
}
.row-enter-from {
  opacity: 0;
  transform: translateX(-18px);
}
.row-leave-to {
  opacity: 0;
  transform: translateX(28px);
}
.row-leave-active {
  position: absolute;
}
@keyframes pop {
  0% {
    transform: scale(0.2);
  }
  70% {
    transform: scale(1.25);
  }
  100% {
    transform: scale(1);
  }
}
@keyframes pulse {
  50% {
    transform: scale(1.04);
    box-shadow: 0 0 14px color-mix(in srgb, var(--k-accent) 45%, transparent);
  }
}
</style>
