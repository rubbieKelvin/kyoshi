<script setup lang="ts">
import { computed } from "vue";
import { useKyoshi, type Kyoshi } from "../shared/socket";
import type { ChatEntry } from "../shared/types";
import { pinnedEntry, tierColor, visibleEntries } from "./visibility";

const props = defineProps<{ kyoshi?: Kyoshi }>();
const { state } = props.kyoshi ?? useKyoshi();
const entries = computed(() => visibleEntries(state));
const pinned = computed(() => pinnedEntry(state));

function announcement(e: ChatEntry): string | null {
  const k = e.message.kind;
  const name = e.message.author.name;
  switch (k.kind) {
    case "new_member":
      return `${name} just became a member${k.level ? ` (${k.level})` : ""}!`;
    case "member_milestone":
      return `${name} has been a member for ${k.months} month${k.months === 1 ? "" : "s"}`;
    case "membership_gift":
      return `${name} gifted ${k.count} membership${k.count === 1 ? "" : "s"}`;
    default:
      return null;
  }
}

function nameClass(e: ChatEntry): string {
  const b = e.message.author.badges;
  return b.owner ? "owner" : b.moderator ? "mod" : b.member ? "member" : "";
}
</script>

<template>
  <div class="chat">
    <div v-if="pinned" class="pinned">
      <span class="pin-label">Pinned</span>
      <span class="name" :class="nameClass(pinned)">{{ pinned.message.author.name }}</span>
      <span class="text">{{ pinned.message.text }}</span>
    </div>

    <TransitionGroup tag="ul" name="msg" class="list">
      <li v-for="e in entries" :key="e.message.id" :class="{ highlighted: e.highlighted }">
        <div
          v-if="e.message.kind.kind === 'super_chat'"
          class="super"
          :style="{ '--tier': tierColor(e.message.kind.tier) }"
        >
          <div class="super-head">
            <img v-if="e.message.author.avatar_url" :src="e.message.author.avatar_url" alt="" />
            <span class="name">{{ e.message.author.name }}</span>
            <span class="amount">{{ e.message.kind.amount_display }}</span>
          </div>
          <div v-if="e.message.text" class="super-body">{{ e.message.text }}</div>
        </div>

        <div v-else-if="announcement(e)" class="announce">
          {{ announcement(e) }}
          <span v-if="e.message.text" class="text"> — {{ e.message.text }}</span>
        </div>

        <div v-else class="line">
          <img v-if="e.message.author.avatar_url" :src="e.message.author.avatar_url" alt="" />
          <span class="name" :class="nameClass(e)">{{ e.message.author.name }}</span>
          <span class="text">{{ e.message.text }}</span>
        </div>
      </li>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.chat {
  height: 100%;
  padding: 12px;
  display: flex;
  flex-direction: column;
  justify-content: flex-end;
  gap: 8px;
  font-size: var(--k-widget-font-size, 22px);
  text-shadow: var(--k-shadow);
}
.list {
  list-style: none;
  margin: 0;
  padding: 0;
  display: flex;
  flex-direction: column;
  justify-content: flex-end;
  gap: 6px;
  overflow: hidden;
  min-height: 0;
}
li {
  flex-shrink: 0;
  border-radius: var(--k-radius);
}
.line {
  display: flex;
  align-items: baseline;
  gap: 8px;
}
img {
  width: 22px;
  height: 22px;
  border-radius: 50%;
  align-self: center;
}
.name {
  font-weight: 600;
  opacity: 0.85;
}
.name.member {
  color: #2ba640;
  opacity: 1;
}
.name.mod {
  color: #5e84f1;
  opacity: 1;
}
.name.owner {
  color: #ffd600;
  opacity: 1;
}
.highlighted {
  background: rgb(255 214 74 / 0.22);
  outline: 2px solid var(--k-accent);
  padding: 4px 8px;
}
.super {
  border-radius: var(--k-radius);
  overflow: hidden;
  background: color-mix(in srgb, var(--tier) 55%, #000);
  text-shadow: none;
}
.super-head {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  background: var(--tier);
  color: #111;
}
.amount {
  margin-left: auto;
  font-weight: 700;
}
.super-body {
  padding: 6px 10px 8px;
}
.announce {
  padding: 6px 10px;
  border-radius: var(--k-radius);
  background: #0f9d58;
  font-weight: 600;
  text-shadow: none;
}
.announce .text {
  font-weight: 400;
}
.pinned {
  display: flex;
  align-items: baseline;
  gap: 8px;
  padding: 8px 10px;
  border-radius: var(--k-radius);
  background: var(--k-panel);
  border-left: 4px solid var(--k-accent);
}
.pin-label {
  font-size: 12px;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  color: var(--k-accent);
}
.msg-enter-active {
  transition: all 0.3s ease;
}
.msg-enter-from {
  opacity: 0;
  transform: translateY(12px);
}
</style>
