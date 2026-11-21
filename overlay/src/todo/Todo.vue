<script setup lang="ts">
import { useKyoshi } from "../shared/socket";

const { state } = useKyoshi();
</script>

<template>
  <ul class="todo">
    <li
      v-for="t in state.todo.tasks"
      :key="t.id"
      :class="{ done: t.done, active: t.id === state.todo.active }"
    >
      <span class="box">{{ t.done ? "✓" : "" }}</span>
      {{ t.title }}
    </li>
  </ul>
</template>

<style scoped>
.todo {
  list-style: none;
  margin: 0;
  padding: 12px;
  display: flex;
  flex-direction: column;
  gap: 8px;
  font-size: 20px;
  text-shadow: 0 1px 3px rgb(0 0 0 / 0.8);
}
li {
  display: flex;
  align-items: center;
  gap: 10px;
}
.box {
  width: 20px;
  height: 20px;
  border: 2px solid #fff;
  border-radius: 5px;
  font-size: 14px;
  text-align: center;
  line-height: 16px;
}
.done {
  opacity: 0.55;
  text-decoration: line-through;
}
.active {
  font-weight: 700;
  color: #ffd54a;
}
</style>
