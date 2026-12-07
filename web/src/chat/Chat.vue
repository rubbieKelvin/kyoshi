<script setup lang="ts">
import { computed, onBeforeUnmount, reactive } from "vue";
import { useKyoshi, type Kyoshi } from "../shared/socket";
import type { ChatEntry, KyoshiEvent } from "../shared/types";
import { ChimeLimiter, playChime } from "./chime";
import { pinnedEntry, tierColor, visibleEntries } from "./visibility";

const props = defineProps<{ kyoshi?: Kyoshi }>();
const limiter = new ChimeLimiter();
const brokenAvatars = reactive(new Set<string>());

function onEvent(e: KyoshiEvent) {
  if (e.type === "chat_message" && limiter.shouldChime(e.message.author.id)) {
    playChime();
  }
}

const { state } = props.kyoshi ?? useKyoshi({ onEvent });
const unsub = props.kyoshi?.subscribe(onEvent);
onBeforeUnmount(() => unsub?.());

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

const AVATAR_COLORS = ["#e06c75", "#e5c07b", "#98c379", "#56b6c2", "#61afef", "#c678dd", "#ff6b4a"];

function avatarInitial(name: string): string {
  const clean = name.replace(/^@+/, "").trim();
  return (clean[0] ?? "?").toUpperCase();
}

function avatarColor(name: string): string {
  let hash = 0;
  for (let i = 0; i < name.length; i++) hash = (hash * 31 + name.charCodeAt(i)) | 0;
  return AVATAR_COLORS[Math.abs(hash) % AVATAR_COLORS.length];
}

function hasAvatar(e: ChatEntry): boolean {
  return Boolean(e.message.author.avatar_url) && !brokenAvatars.has(e.message.id);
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
            <img
              v-if="hasAvatar(e)"
              :src="e.message.author.avatar_url!"
              alt=""
              @error="brokenAvatars.add(e.message.id)"
            />
            <span v-else class="avatar-fallback" :style="{ background: avatarColor(e.message.author.name) }">
              {{ avatarInitial(e.message.author.name) }}
            </span>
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
          <img
            v-if="hasAvatar(e)"
            :src="e.message.author.avatar_url!"
            alt=""
            @error="brokenAvatars.add(e.message.id)"
          />
          <span v-else class="avatar-fallback" :style="{ background: avatarColor(e.message.author.name) }">
            {{ avatarInitial(e.message.author.name) }}
          </span>
          <div class="msg-body">
            <span class="name" :class="nameClass(e)">{{ e.message.author.name }}</span>
            <span class="text">{{ e.message.text }}</span>
          </div>
        </div>
      </li>
    </TransitionGroup>
  </div>
</template>

<style scoped>
.chat {
  height: 100%;
  padding: 10px;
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
  align-items: flex-start;
  gap: 10px;
  padding: 7px 12px;
  border-radius: var(--k-radius);
  background: var(--k-panel);
  border: 1px solid rgb(255 255 255 / 0.08);
  backdrop-filter: blur(8px);
}
.msg-body {
  min-width: 0;
  line-height: 1.3;
  overflow-wrap: anywhere;
}
.msg-body .name {
  margin-right: 8px;
}
img,
.avatar-fallback {
  flex: none;
  width: 26px;
  height: 26px;
  border-radius: 50%;
  margin-top: 2px;
}
img {
  object-fit: cover;
}
.avatar-fallback {
  display: grid;
  place-items: center;
  font-size: 13px;
  font-weight: 700;
  color: #111;
  text-shadow: none;
}
.name {
  font-weight: 700;
  opacity: 0.9;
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
.highlighted .line {
  background: rgb(255 214 74 / 0.24);
  border-color: var(--k-accent);
  box-shadow: 0 0 12px rgb(255 214 74 / 0.25);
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
  padding: 6px 12px;
  background: var(--tier);
  color: #111;
}
.amount {
  margin-left: auto;
  font-weight: 700;
}
.super-body {
  padding: 8px 12px;
}
.announce {
  padding: 8px 12px;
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
  padding: 8px 12px;
  border-radius: var(--k-radius);
  background: var(--k-panel);
  border: 1px solid rgb(255 255 255 / 0.1);
  border-left: 4px solid var(--k-accent);
  backdrop-filter: blur(8px);
}
.pin-label {
  font-size: 12px;
  font-weight: 700;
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
