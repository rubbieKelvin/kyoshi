<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from "vue";
import { useKyoshi } from "../shared/socket";
import { loopSeconds, marqueeText, rotationIndex, splitNotices } from "./lanes";

const { state } = useKyoshi();
const now = ref(Date.now());
const timer = setInterval(() => (now.value = Date.now()), 1000);
onBeforeUnmount(() => clearInterval(timer));

const lanes = computed(() => splitNotices(state.notices, now.value));
const text = computed(() => (lanes.value.scroll.length ? marqueeText(lanes.value.scroll) : ""));
const current = computed(() => lanes.value.static[rotationIndex(now.value, lanes.value.static.length)]);
</script>

<template>
  <div class="ticker">
    <Transition name="swap" mode="out-in">
      <div v-if="current" :key="current.id" class="bar static">{{ current.text }}</div>
    </Transition>
    <div v-if="text" class="bar scroll">
      <!-- Keyed on the text so the animation restarts when the set of notices changes. -->
      <div :key="text" class="track" :style="{ animationDuration: loopSeconds(text) + 's' }">
        <span>{{ text }}</span><span aria-hidden="true">{{ text }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.ticker {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 8px;
  font-size: 26px;
  font-weight: 600;
  text-shadow: 0 1px 3px rgb(0 0 0 / 0.7);
}
.bar {
  border-radius: 10px;
  background: rgb(0 0 0 / 0.6);
  padding: 8px 18px;
  overflow: hidden;
  white-space: nowrap;
}
.static {
  text-align: center;
  white-space: normal;
}
.track {
  display: inline-flex;
  animation: scroll linear infinite;
}
.track span {
  white-space: pre;
}
@keyframes scroll {
  to {
    transform: translateX(-50%);
  }
}
.swap-enter-active,
.swap-leave-active {
  transition: all 0.4s ease;
}
.swap-enter-from {
  opacity: 0;
  transform: translateY(-8px);
}
.swap-leave-to {
  opacity: 0;
  transform: translateY(8px);
}
</style>
