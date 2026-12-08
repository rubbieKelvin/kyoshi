<script setup lang="ts">
import * as THREE from "three";
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useKyoshi, type Kyoshi } from "../shared/socket";
import type { KyoshiEvent, MascotAction, MascotMood, MascotProp, MascotSpeech } from "../shared/types";
import { MascotAnimator } from "./animator";
import { loadMascotRig } from "./modelLoader";
import { PropManager } from "./props";
import type { MascotRig } from "./rig";
import SpeechBubble from "./SpeechBubble.vue";

const props = defineProps<{ kyoshi?: Kyoshi; brbMode?: boolean }>();

const canvas = ref<HTMLCanvasElement>();
const activeSpeech = ref<MascotSpeech | null>(null);
let speechTimer: number | undefined;

const client = props.kyoshi ?? useKyoshi();
const isBrb = computed(() => props.brbMode ?? client.state.mascot.brb_mode);

let renderer: THREE.WebGLRenderer | undefined;
let scene: THREE.Scene | undefined;
let camera: THREE.PerspectiveCamera | undefined;
let rig: MascotRig | undefined;
let propManager: PropManager | undefined;
let animator: MascotAnimator | undefined;
let shadowMesh: THREE.Mesh | undefined;
let raf = 0;
let last = 0;
let loadSeq = 0;

const pendingActions: MascotAction[] = [];

async function swapRig(modelFile: string) {
  if (!scene) return;
  const seq = ++loadSeq;
  const nextRig = await loadMascotRig(modelFile);
  if (seq !== loadSeq || !scene) {
    nextRig.dispose();
    return;
  }
  propManager?.dispose();
  if (rig) {
    scene.remove(rig.root);
    rig.dispose();
  }
  rig = nextRig;
  scene.add(rig.root);
  propManager = new PropManager(rig);
  animator = new MascotAnimator(rig);
  animator.bindProps(propManager);
  animator.setMood(client.state.mascot.mood);
  animator.setProp(client.state.mascot.prop);
  propManager.setProp(client.state.mascot.prop);
  animator.setSpeaking(activeSpeech.value !== null);
  pendingActions.splice(0).forEach((a) => animator!.play(a));
}

function showSpeech(speech: MascotSpeech) {
  activeSpeech.value = speech;
  animator?.setSpeaking(true);
  if (speechTimer !== undefined) window.clearTimeout(speechTimer);
  speechTimer = window.setTimeout(() => {
    activeSpeech.value = null;
    animator?.setSpeaking(false);
    speechTimer = undefined;
  }, Math.max(2, speech.duration_secs) * 1000);
}

function applyDirect(
  action: MascotAction | null,
  mood: MascotMood | null,
  prop: MascotProp | null,
  speech: MascotSpeech | null,
) {
  if (mood !== null) animator?.setMood(mood);
  if (prop !== null) {
    animator?.setProp(prop);
    propManager?.setProp(prop);
  }
  if (action !== null) {
    if (animator) animator.play(action);
    else pendingActions.push(action);
  }
  if (speech !== null) {
    showSpeech(speech);
  }
}

// The pointer arrives as thousandths of the main display. The overlay covers the stream canvas, so the
// mascot finds its own spot on that canvas and looks from there toward the pointer.
// Normalize by the distance to the furthest screen edge so corner-placed mascots (e.g. bottom_right)
// still track cursor movement smoothly across the entire screen without saturating.
function lookAtPointer(px: number, py: number) {
  const el = canvas.value;
  if (!el || !animator) return;
  const box = el.getBoundingClientRect();
  const w = window.innerWidth || 1;
  const h = window.innerHeight || 1;
  const headX = box.left + box.width / 2;
  const headY = box.top + box.height * 0.3;
  const spanX = Math.max(headX, w - headX, 1);
  const spanY = Math.max(headY, h - headY, 1);
  animator.setLook(((px / 1000) * w - headX) / spanX, -(((py / 1000) * h - headY) / spanY));
}

function onLocalPointerMove(ev: PointerEvent) {
  const w = window.innerWidth || 1;
  const h = window.innerHeight || 1;
  lookAtPointer((ev.clientX / w) * 1000, (ev.clientY / h) * 1000);
}

function onEvent(e: KyoshiEvent) {
  if (e.type === "mascot_cursor") {
    lookAtPointer(e.x, e.y);
    return;
  }
  if (e.type === "chat_message") animator?.attend();
  if (e.type === "mascot_play") {
    if (animator) animator.play(e.action);
    else pendingActions.push(e.action);
    return;
  }
  if (e.type === "mascot_direct") {
    applyDirect(e.action, e.mood, e.prop, e.speech);
  }
}

const unsub = client.subscribe(onEvent);

watch(
  () => client.state.mascot,
  (m) => {
    animator?.setMood(m.mood);
    animator?.setProp(m.prop);
    propManager?.setProp(m.prop);
  },
  { deep: true },
);

watch(
  () => client.state.mascot.model,
  (nextModel) => {
    if (nextModel) void swapRig(nextModel);
  },
);

watch(isBrb, (brb) => {
  if (shadowMesh) shadowMesh.visible = brb;
});

function resizeRenderer() {
  const el = canvas.value;
  if (!el || !renderer || !camera) return;
  const w = el.clientWidth || 220;
  const h = el.clientHeight || 240;
  renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
  renderer.setSize(w, h, false);
  camera.aspect = w / h;
  camera.updateProjectionMatrix();
}

function tick(now: number) {
  const dt = last ? Math.min((now - last) / 1000, 0.05) : 0.016;
  last = now;
  animator?.update(dt);
  if (renderer && scene && camera) {
    renderer.render(scene, camera);
  }
  raf = requestAnimationFrame(tick);
}

let resizeObserver: ResizeObserver | undefined;

onMounted(async () => {
  const el = canvas.value!;
  scene = new THREE.Scene();

  camera = new THREE.PerspectiveCamera(34, (el.clientWidth || 220) / (el.clientHeight || 240), 0.1, 30);
  camera.position.set(0, 1.12, 4.15);
  camera.lookAt(0, 0.96, 0);

  renderer = new THREE.WebGLRenderer({ canvas: el, alpha: true, antialias: true, powerPreference: "high-performance" });
  renderer.outputColorSpace = THREE.SRGBColorSpace;
  renderer.setClearColor(0x000000, 0);

  // Stylized 3-point lighting
  const hemi = new THREE.HemisphereLight(0xfff6eb, 0x2d4a3e, 1.25);
  scene.add(hemi);

  const keyLight = new THREE.DirectionalLight(0xfff1dc, 1.65);
  keyLight.position.set(2.4, 3.8, 3.2);
  scene.add(keyLight);

  const rimLight = new THREE.DirectionalLight(0x74c69d, 0.9);
  rimLight.position.set(-2.6, 2.2, -2.5);
  scene.add(rimLight);

  // Ground shadow disc for BRB environment
  const shadowGeo = new THREE.CircleGeometry(0.56, 24);
  const shadowMat = new THREE.MeshBasicMaterial({ color: 0x0b2217, transparent: true, opacity: 0.35 });
  shadowMesh = new THREE.Mesh(shadowGeo, shadowMat);
  shadowMesh.rotation.x = -Math.PI / 2;
  shadowMesh.position.y = 0.01;
  shadowMesh.visible = isBrb.value;
  scene.add(shadowMesh);

  const devParams = import.meta.env.DEV ? new URLSearchParams(location.search) : null;
  await swapRig(devParams?.get("model") || client.state.mascot.model);

  if (import.meta.env.DEV && devParams) {
    (window as unknown as Record<string, unknown>).__mascot = {
      model: (m: string) => swapRig(m),
      mood: (m: MascotMood) => animator?.setMood(m),
      play: (a: MascotAction) => animator?.play(a),
      prop: (p: MascotProp) => {
        animator?.setProp(p);
        propManager?.setProp(p);
      },
      look: (x: number, y: number) => animator?.setLook(x, y),
      pointer: lookAtPointer,
    };
    const mood = devParams.get("mood");
    if (mood) animator?.setMood(mood as MascotMood);
    const p = devParams.get("prop");
    if (p) {
      animator?.setProp(p as MascotProp);
      propManager?.setProp(p as MascotProp);
    }
    const act = devParams.get("action");
    if (act) animator?.play(act as MascotAction);
    const look = devParams.get("look");
    if (look) {
      const [lx, ly] = look.split(",").map(Number);
      animator?.setLook(lx, ly);
    }
  }

  resizeRenderer();
  resizeObserver = new ResizeObserver(() => resizeRenderer());
  resizeObserver.observe(el);
  window.addEventListener("pointermove", onLocalPointerMove, { passive: true });

  raf = requestAnimationFrame(tick);
});

onBeforeUnmount(() => {
  loadSeq++;
  unsub?.();
  window.removeEventListener("pointermove", onLocalPointerMove);
  cancelAnimationFrame(raf);
  if (speechTimer !== undefined) window.clearTimeout(speechTimer);
  resizeObserver?.disconnect();
  propManager?.dispose();
  rig?.dispose();
  if (shadowMesh) {
    shadowMesh.geometry.dispose();
    (shadowMesh.material as THREE.Material).dispose();
  }
  renderer?.dispose();
});
</script>

<template>
  <div
    class="mascot-wrap"
    :style="{
      width: isBrb ? '320px' : '220px',
      height: isBrb ? '410px' : '265px',
    }"
  >
    <div class="bubble-slot">
      <SpeechBubble :speech="activeSpeech" />
    </div>
    <canvas
      ref="canvas"
      class="mascot-canvas"
      :style="{
        width: isBrb ? '320px' : '220px',
        height: isBrb ? '340px' : '225px',
      }"
    />
  </div>
</template>

<style scoped>
.mascot-wrap {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: flex-end;
  overflow: visible;
  user-select: none;
}

.bubble-slot {
  position: absolute;
  bottom: calc(100% - 26px);
  left: 50%;
  transform: translateX(-50%);
  z-index: 20;
  pointer-events: none;
  display: flex;
  justify-content: center;
  width: max-content;
  max-width: 270px;
}

.mascot-canvas {
  position: relative;
  z-index: 1;
  display: block;
}
</style>
