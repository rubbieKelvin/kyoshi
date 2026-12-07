<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue";
import { loadSheet } from "../mascot/load";
import { Machine } from "../mascot/machine";
import type { LoadedSheet } from "../mascot/placeholder";
import type { Anim } from "../mascot/sheet";
import { avatarColor, avatarInitial } from "../shared/avatar";
import { useKyoshi, type Kyoshi } from "../shared/socket";
import type { Answer, KyoshiEvent } from "../shared/types";
import { asOf, heading, latestHighlighted } from "./view";

const props = defineProps<{ kyoshi?: Kyoshi }>();
const current = ref<Answer | null>(null);
const brokenAvatars = reactive(new Set<string>());
let hideTimer: ReturnType<typeof setTimeout> | undefined;

const AI_ANIMS: readonly Anim[] = ["wave", "dance", "jump", "spin"];
const SPRITE_BOX = 64;
const canvas = ref<HTMLCanvasElement>();
let machine: Machine | undefined;
let sheet: LoadedSheet | undefined;
let raf = 0;
let last = 0;
let activeAnim: Anim = "wave";

function pickRandomAnim(): Anim {
  return AI_ANIMS[Math.floor(Math.random() * AI_ANIMS.length)];
}

function replayAnim(anim: Anim) {
  activeAnim = anim;
  if (machine) {
    machine.play(anim);
  }
}

function onEvent(e: KyoshiEvent) {
  if (e.type !== "answer_shown") return;
  current.value = e.answer;
  replayAnim(pickRandomAnim());
  clearTimeout(hideTimer);
  hideTimer = setTimeout(() => (current.value = null), e.answer.seconds * 1000);
}

const { state } = props.kyoshi ?? useKyoshi({ onEvent });
const unsub = props.kyoshi?.subscribe(onEvent);

const highlighted = computed(() => latestHighlighted(state));

const mode = computed<"answer" | "chat" | null>(() => {
  if (current.value) return "answer";
  if (highlighted.value) return "chat";
  return null;
});

function draw(now: number) {
  const el = canvas.value;
  if (el && machine && sheet && current.value) {
    const dt = last ? Math.min(now - last, 100) : 0;
    machine.update(dt);
    // Replay the chosen animation while the AI answer is on screen.
    if (machine.anim === "idle") {
      machine.play(activeAnim);
    }
    const ctx = el.getContext("2d")!;
    const { spec } = sheet;
    const a = spec.anims[machine.anim];
    ctx.clearRect(0, 0, SPRITE_BOX, SPRITE_BOX);
    const scale = Math.min(SPRITE_BOX / spec.frameWidth, SPRITE_BOX / spec.frameHeight);
    const dw = spec.frameWidth * scale;
    const dh = spec.frameHeight * scale;
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(
      sheet.image,
      machine.frame * spec.frameWidth,
      a.row * spec.frameHeight,
      spec.frameWidth,
      spec.frameHeight,
      (SPRITE_BOX - dw) / 2,
      SPRITE_BOX - dh,
      dw,
      dh,
    );
  }
  last = now;
  raf = requestAnimationFrame(draw);
}

function setupCanvas() {
  const el = canvas.value;
  if (!el) return;
  const dpr = window.devicePixelRatio || 1;
  el.width = SPRITE_BOX * dpr;
  el.height = SPRITE_BOX * dpr;
  const ctx = el.getContext("2d");
  if (ctx) {
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  }
}

watch(canvas, () => setupCanvas());

onMounted(async () => {
  setupCanvas();
  sheet = await loadSheet();
  machine = new Machine(sheet.spec);
  if (current.value) machine.play(activeAnim);
  raf = requestAnimationFrame(draw);
});

onBeforeUnmount(() => {
  unsub?.();
  clearTimeout(hideTimer);
  cancelAnimationFrame(raf);
});
</script>

<template>
  <Transition name="pop" mode="out-in">
    <div v-if="mode === 'answer' && current" :key="'ans-' + current.text" class="spotlight">
      <div class="side">
        <canvas ref="canvas" class="sprite" />
      </div>
      <div class="body">
        <div class="title-row">
          <span class="title">Kyoshi</span>
          <span class="tag">{{ heading(current.kind) }}</span>
          <span v-if="current.as_of" class="age">{{ asOf(current.as_of) }}</span>
        </div>
        <p class="content">{{ current.text }}</p>
      </div>
    </div>

    <div v-else-if="mode === 'chat' && highlighted" :key="'chat-' + highlighted.message.id" class="spotlight">
      <div class="side">
        <img
          v-if="highlighted.message.author.avatar_url && !brokenAvatars.has(highlighted.message.id)"
          class="avatar"
          :src="highlighted.message.author.avatar_url"
          alt=""
          @error="brokenAvatars.add(highlighted.message.id)"
        />
        <span
          v-else
          class="avatar avatar-fallback"
          :style="{ background: avatarColor(highlighted.message.author.name) }"
        >
          {{ avatarInitial(highlighted.message.author.name) }}
        </span>
      </div>
      <div class="body">
        <div class="title-row">
          <span class="title">{{ highlighted.message.author.name }}</span>
        </div>
        <p class="content">{{ highlighted.message.text }}</p>
      </div>
    </div>
  </Transition>
</template>

<style scoped>
.spotlight {
  width: 560px;
  max-width: 100%;
  display: flex;
  align-items: center;
  gap: 14px;
  padding: 10px 16px;
  border-radius: var(--k-radius);
  background: rgb(8 10 14 / 0.86);
  border: 1px solid rgb(255 255 255 / 0.08);
  backdrop-filter: blur(10px);
  text-shadow: var(--k-shadow);
}
.side {
  flex: none;
  width: 64px;
  height: 64px;
  display: grid;
  place-items: center;
}
.sprite {
  width: 64px;
  height: 64px;
  display: block;
  image-rendering: pixelated;
}
.avatar {
  width: 56px;
  height: 56px;
  border-radius: calc(var(--k-radius) * 0.75);
  object-fit: cover;
}
.avatar-fallback {
  display: grid;
  place-items: center;
  font-size: 24px;
  font-weight: 700;
  color: #111;
  text-shadow: none;
}
.body {
  min-width: 0;
  flex: 1;
}
.title-row {
  display: flex;
  align-items: baseline;
  gap: 8px;
}
.title {
  font-size: 16px;
  font-weight: 600;
  color: rgb(255 255 255 / 0.75);
}
.tag {
  font-size: 12px;
  font-weight: 600;
  color: var(--k-accent);
  opacity: 0.9;
}
.age {
  margin-left: auto;
  font-size: 12px;
  opacity: 0.55;
}
.content {
  margin: 4px 0 0;
  font-size: var(--k-widget-font-size, 22px);
  line-height: 1.3;
  color: var(--k-text);
  overflow-wrap: anywhere;
}
.pop-enter-active,
.pop-leave-active {
  transition: opacity 0.28s ease, transform 0.28s ease;
}
.pop-enter-from,
.pop-leave-to {
  opacity: 0;
  transform: translateY(10px);
}
</style>
