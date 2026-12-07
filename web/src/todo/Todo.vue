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
</script>

<template>
  <div v-if="view.items.length > 0" class="todo">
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
        <span class="box"><span v-if="t.done" class="tick">✓</span></span>
        <span class="title">{{ t.title }}</span>
      </li>
    </TransitionGroup>
    <div v-if="view.more > 0" class="more">+{{ view.more }} more</div>
  </div>
</template>

<style scoped>
.todo {
  padding: 12px 16px;
  border-radius: var(--k-radius);
  background: var(--k-panel);
  border: 1px solid rgb(255 255 255 / 0.08);
  backdrop-filter: blur(8px);
  font-size: var(--k-widget-font-size, 24px);
  text-shadow: var(--k-shadow);
}
.list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
}
li {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 4px 8px;
  border-radius: calc(var(--k-radius) / 2);
}
.box {
  flex: none;
  width: 22px;
  height: 22px;
  border: 2px solid rgb(255 255 255 / 0.65);
  border-radius: calc(var(--k-radius) / 2);
  display: grid;
  place-items: center;
}
.tick {
  font-size: 15px;
  line-height: 1;
  animation: pop 0.35s ease-out;
}
.done {
  opacity: 0.55;
}
.done .title {
  text-decoration: line-through;
}
.done .box {
  background: #0f9d58;
  border-color: #0f9d58;
}
.active {
  font-weight: 700;
  color: #ffd54a;
  background: rgb(255 213 74 / 0.1);
}
.active .box {
  border-color: #ffd54a;
}
.pulse {
  animation: pulse 0.9s ease-in-out 3;
}
.more {
  margin: 8px 0 0 32px;
  font-size: 15px;
  opacity: 0.7;
}
.row-enter-active,
.row-leave-active,
.row-move {
  transition: all 0.45s ease;
}
.row-enter-from {
  opacity: 0;
  transform: translateX(-24px);
}
.row-leave-to {
  opacity: 0;
  transform: translateX(40px);
}
.row-leave-active {
  position: absolute;
}
@keyframes pop {
  0% {
    transform: scale(0.2);
  }
  70% {
    transform: scale(1.35);
  }
  100% {
    transform: scale(1);
  }
}
@keyframes pulse {
  50% {
    transform: scale(1.06);
    filter: drop-shadow(0 0 10px #ffd54a);
  }
}
</style>
