<script setup lang="ts">
import { computed } from "vue";
import type { MascotSpeech } from "../shared/types";

const props = defineProps<{
  speech: MascotSpeech | null;
}>();

const moodDotColor = computed(() => {
  switch (props.speech?.mood) {
    case "excited":
    case "hyped":
      return "#f59e0b";
    case "curious":
      return "#0ea5e9";
    case "playful":
      return "#a855f7";
    case "happy":
      return "#10b981";
    default:
      return "#18181b";
  }
});
</script>

<template>
  <Transition name="comic-pop">
    <div v-if="speech" :key="speech.id" class="comic-wrap">
      <div class="comic-bubble">
        <span class="mood-dot" :style="{ backgroundColor: moodDotColor }" />
        <span class="comic-text">{{ speech.text }}</span>
      </div>
      <svg
        class="comic-tail"
        width="26"
        height="14"
        viewBox="0 0 26 14"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
      >
        <path
          d="M4 0 L13 12 L22 0"
          fill="#fffdf4"
          stroke="#18181b"
          stroke-width="3"
          stroke-linejoin="round"
          stroke-linecap="round"
        />
        <path d="M6 0 L20 0" stroke="#fffdf4" stroke-width="4" />
      </svg>
    </div>
  </Transition>
</template>

<style scoped>
.comic-wrap {
  pointer-events: none;
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  max-width: 260px;
}

.comic-bubble {
  position: relative;
  background: #fffdf4;
  border: 3px solid #18181b;
  border-radius: 18px;
  padding: 8px 14px;
  text-align: center;
  box-shadow: 4px 4px 0 #18181b;
}

.mood-dot {
  display: inline-block;
  width: 8px;
  height: 8px;
  border-radius: 9999px;
  margin-right: 6px;
  vertical-align: middle;
}

.comic-text {
  color: #18181b;
  font-family: "Comic Sans MS", "Chalkboard SE", "Marker Felt", ui-rounded, system-ui, sans-serif;
  font-size: 13px;
  font-weight: 700;
  line-height: 1.3;
  letter-spacing: 0.01em;
  vertical-align: middle;
}

.comic-tail {
  display: block;
  width: 26px;
  height: 14px;
  margin-top: -3px;
  overflow: visible;
  filter: drop-shadow(3px 3px 0 #18181b);
}

.comic-pop-enter-active {
  transition:
    opacity 0.18s ease,
    transform 0.26s cubic-bezier(0.22, 1.4, 0.36, 1);
}
.comic-pop-leave-active {
  transition:
    opacity 0.16s ease,
    transform 0.16s ease;
}
.comic-pop-enter-from,
.comic-pop-leave-to {
  opacity: 0;
  transform: translateY(8px) scale(0.82);
}
</style>
