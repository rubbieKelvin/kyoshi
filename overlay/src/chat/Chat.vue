<script setup lang="ts">
import { computed } from "vue";
import { useKyoshi } from "../shared/socket";

const { state } = useKyoshi();
const visible = computed(() => state.chat.filter((c) => !c.hidden && !c.message.text.trimStart().startsWith("!")));
</script>

<template>
  <ul class="chat">
    <li v-for="c in visible" :key="c.message.id">
      <img v-if="c.message.author.avatar_url" :src="c.message.author.avatar_url" alt="" />
      <span class="name">{{ c.message.author.name }}</span>
      <span class="text">{{ c.message.text }}</span>
    </li>
  </ul>
</template>

<style scoped>
.chat {
  list-style: none;
  margin: 0;
  padding: 12px;
  height: 100vh;
  display: flex;
  flex-direction: column;
  justify-content: flex-end;
  gap: 6px;
  font-size: 18px;
  text-shadow: 0 1px 3px rgb(0 0 0 / 0.8);
}
li {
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
</style>
