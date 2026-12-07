<script setup lang="ts">
import { computed, type Component } from "vue";
import { useKyoshi } from "../shared/socket";
import type { HudWidgetId } from "../shared/types";
import Answer from "../answer/Answer.vue";
import Chat from "../chat/Chat.vue";
import Mascot from "../mascot/Mascot.vue";
import Pomodoro from "../pomodoro/Pomodoro.vue";
import Ticker from "../ticker/Ticker.vue";
import Todo from "../todo/Todo.vue";
import { HUD_ZONES, widgetBoxStyle, widgetsInZone, zoneBoxStyle } from "./layout";

const kyoshi = useKyoshi();
const layout = computed(() => kyoshi.state.hud);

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
  <div class="hud" :style="{ padding: `${layout.padding_px}px`, gap: `${layout.gap_px}px` }">
    <div
      v-for="zone in HUD_ZONES"
      :key="zone"
      class="zone"
      :data-zone="zone"
      :style="zoneBoxStyle(zone, layout)"
    >
      <div
        v-for="w in widgetsInZone(layout, zone)"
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
.zone {
  overflow: visible;
}
.widget {
  max-height: 100%;
}
</style>
