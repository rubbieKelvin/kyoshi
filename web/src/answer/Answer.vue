<script setup lang="ts">
import { onBeforeUnmount, ref } from "vue";
import { useKyoshi, type Kyoshi } from "../shared/socket";
import type { Answer, KyoshiEvent } from "../shared/types";
import { asOf, heading } from "./view";

const props = defineProps<{ kyoshi?: Kyoshi }>();
const current = ref<Answer | null>(null);
let hideTimer: ReturnType<typeof setTimeout> | undefined;

function onEvent(e: KyoshiEvent) {
  if (e.type !== "answer_shown") return;
  current.value = e.answer;
  clearTimeout(hideTimer);
  hideTimer = setTimeout(() => (current.value = null), e.answer.seconds * 1000);
}

if (!props.kyoshi) {
  useKyoshi({ onEvent });
}
const unsub = props.kyoshi?.subscribe(onEvent);
onBeforeUnmount(() => unsub?.());
</script>

<template>
  <Transition name="pop">
    <div v-if="current" :key="current.text" class="card" :class="current.kind">
      <div class="head">
        <span class="title">{{ heading(current.kind) }}</span>
        <span v-if="current.as_of" class="age">{{ asOf(current.as_of) }}</span>
      </div>
      <p class="text">{{ current.text }}</p>
    </div>
  </Transition>
</template>

<style scoped>
.card {
  --accent: var(--k-accent);
  width: 560px;
  padding: 14px 18px;
  border-radius: var(--k-radius);
  background: var(--k-panel);
  border-left: 5px solid var(--accent);
  text-shadow: var(--k-shadow);
}
.about {
  --accent: #b388ff;
}
.head {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
  gap: 12px;
}
.title {
  font-size: 18px;
  font-weight: 700;
  color: var(--accent);
}
.age {
  font-size: 13px;
  opacity: 0.7;
}
.text {
  margin: 6px 0 0;
  font-size: var(--k-widget-font-size, 26px);
  line-height: 1.3;
}
.pop-enter-active,
.pop-leave-active {
  transition: opacity 0.3s ease, transform 0.3s ease;
}
.pop-enter-from,
.pop-leave-to {
  opacity: 0;
  transform: translateY(12px);
}
</style>
