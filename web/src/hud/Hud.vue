<script setup lang="ts">
import { computed, type Component } from "vue";
import { useKyoshi } from "../shared/socket";
import type { HudWidgetId, HudZone } from "../shared/types";
import Answer from "../answer/Answer.vue";
import Chat from "../chat/Chat.vue";
import Mascot from "../mascot/Mascot.vue";
import Pomodoro from "../pomodoro/Pomodoro.vue";
import Ticker from "../ticker/Ticker.vue";
import Todo from "../todo/Todo.vue";
import BrbEnvironment from "./BrbEnvironment.vue";
import { HUD_ZONES, brbWidgetsInZone, widgetBoxStyle, widgetsInZone, zoneBoxStyle } from "./layout";

const kyoshi = useKyoshi();
const layout = computed(() => kyoshi.state.hud);
const isBrb = computed(() => kyoshi.state.mascot.brb_mode);

function visibleInZone(zone: HudZone) {
  return isBrb.value ? brbWidgetsInZone(layout.value, zone) : widgetsInZone(layout.value, zone);
}

const COMPONENTS: Record<HudWidgetId, Component> = {
  chat: Chat,
  todo: Todo,
  ticker: Ticker,
  pomodoro: Pomodoro,
  mascot: Mascot,
  answer: Answer,
};
</script>

<template>
  <div
    class="hud relative"
    :class="{ 'is-brb': isBrb }"
    :style="{ padding: `${layout.padding_px}px`, gap: `${layout.gap_px}px` }"
  >
    <Transition name="brb-fade">
      <BrbEnvironment v-if="isBrb" />
    </Transition>
    <div
      v-for="zone in HUD_ZONES"
      :key="zone"
      class="zone"
      :data-zone="zone"
      :style="zoneBoxStyle(zone, layout)"
    >
      <div
        v-for="w in visibleInZone(zone)"
        :key="w.id"
        class="widget"
        :data-widget="w.id"
        :style="widgetBoxStyle(w)"
      >
        <component :is="COMPONENTS[w.id]" :kyoshi="kyoshi" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.hud {
  width: 100%;
  height: 100%;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr);
  grid-template-rows: minmax(0, 1fr) auto minmax(0, 1fr);
  overflow: hidden;
}
.hud.is-brb {
  background: #123524;
}
.zone {
  position: relative;
  z-index: 10;
  overflow: visible;
}
.widget {
  flex-shrink: 0;
}
.brb-fade-enter-active,
.brb-fade-leave-active {
  transition: opacity 0.45s ease;
}
.brb-fade-enter-from,
.brb-fade-leave-to {
  opacity: 0;
}
</style>
