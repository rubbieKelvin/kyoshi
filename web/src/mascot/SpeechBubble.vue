<script setup lang="ts">
import { computed } from "vue";
import type { MascotSpeech } from "../shared/types";

const props = defineProps<{
  speech: MascotSpeech | null;
}>();

const accentClass = computed(() => {
  switch (props.speech?.mood) {
    case "excited":
    case "hyped":
      return "border-amber-400/70 shadow-amber-500/20";
    case "curious":
      return "border-sky-400/70 shadow-sky-500/20";
    case "playful":
      return "border-purple-400/70 shadow-purple-500/20";
    case "happy":
      return "border-emerald-400/70 shadow-emerald-500/20";
    default:
      return "border-white/25 shadow-black/40";
  }
});
</script>

<template>
  <Transition name="bubble-pop">
    <div v-if="speech" :key="speech.id" class="pointer-events-none relative max-w-[260px]">
      <div
        class="rounded-2xl border px-3.5 py-2 text-center text-[13px] font-medium leading-snug text-white shadow-xl backdrop-blur-md"
        :class="accentClass"
        style="background: rgba(15, 23, 20, 0.88)"
      >
        {{ speech.text }}
      </div>
      <div
        class="mx-auto -mt-1.5 h-3 w-3 rotate-45 border-b border-r"
        :class="accentClass"
        style="background: rgba(15, 23, 20, 0.88)"
      />
    </div>
  </Transition>
</template>

<style scoped>
.bubble-pop-enter-active {
  transition:
    opacity 0.22s ease,
    transform 0.28s cubic-bezier(0.22, 1.35, 0.36, 1);
}
.bubble-pop-leave-active {
  transition:
    opacity 0.2s ease,
    transform 0.2s ease;
}
.bubble-pop-enter-from,
.bubble-pop-leave-to {
  opacity: 0;
  transform: translateY(8px) scale(0.86);
}
</style>
