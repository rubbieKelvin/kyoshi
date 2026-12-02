<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import { useKyoshi } from "../shared/socket";
import { Machine } from "./machine";
import { loadSheet } from "./load";
import type { LoadedSheet } from "./placeholder";

const SIZE = 160;
const canvas = ref<HTMLCanvasElement>();
let machine: Machine | undefined;
let sheet: LoadedSheet | undefined;
let raf = 0;
let last = 0;
const pending: Parameters<Machine["play"]>[0][] = [];

useKyoshi({
  onEvent(e) {
    if (e.type !== "mascot_play") return;
    if (machine) machine.play(e.action);
    else pending.push(e.action);
  },
});

function draw(now: number) {
  const el = canvas.value;
  if (el && machine && sheet) {
    machine.update(last ? Math.min(now - last, 100) : 0);
    const ctx = el.getContext("2d")!;
    const { spec } = sheet;
    const a = spec.anims[machine.anim];
    ctx.clearRect(0, 0, SIZE, SIZE);
    ctx.drawImage(
      sheet.image,
      machine.frame * spec.frameWidth,
      a.row * spec.frameHeight,
      spec.frameWidth,
      spec.frameHeight,
      (SIZE - spec.frameWidth) / 2,
      SIZE - spec.frameHeight,
      spec.frameWidth,
      spec.frameHeight,
    );
    el.dataset.anim = machine.anim;
    el.dataset.frame = String(machine.frame);
  }
  last = now;
  raf = requestAnimationFrame(draw);
}

onMounted(async () => {
  const el = canvas.value!;
  const dpr = window.devicePixelRatio || 1;
  el.width = SIZE * dpr;
  el.height = SIZE * dpr;
  el.getContext("2d")!.scale(dpr, dpr);
  sheet = await loadSheet();
  machine = new Machine(sheet.spec);
  pending.splice(0).forEach((a) => machine!.play(a));
  raf = requestAnimationFrame(draw);
});
onBeforeUnmount(() => cancelAnimationFrame(raf));
</script>

<template>
  <canvas ref="canvas" :style="{ width: SIZE + 'px', height: SIZE + 'px' }" data-anim="idle" />
</template>

<style scoped>
canvas {
  display: block;
}
</style>
