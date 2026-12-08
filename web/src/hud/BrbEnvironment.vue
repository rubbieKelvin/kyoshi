<template>
  <div v-if="bg.kind !== 'transparent'" class="brb-env">
    <template v-if="bg.kind === 'default'">
      <!-- Rich emerald-sage gradient sky -->
      <div class="brb-sky" />

      <!-- Warm sunbeam halo behind centered mascot -->
      <div class="brb-halo" />

      <!-- Stylized layered art hills & botanical silhouettes -->
      <svg
        class="brb-art"
        viewBox="0 0 1920 1080"
        preserveAspectRatio="xMidYMid slice"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
      >
        <!-- Soft drifting clouds -->
        <g opacity="0.16" fill="#d8f3dc">
          <rect x="180" y="160" width="290" height="44" rx="22" />
          <rect x="240" y="136" width="160" height="44" rx="22" />
          <rect x="1410" y="210" width="320" height="48" rx="24" />
          <rect x="1480" y="184" width="180" height="44" rx="22" />
        </g>

        <!-- Distant sage hills -->
        <path
          d="M0 780 Q 340 650 740 755 T 1420 730 T 1920 770 L 1920 1080 L 0 1080 Z"
          fill="#225740"
          opacity="0.85"
        />
        <!-- Midground lush hill -->
        <path
          d="M0 845 Q 480 760 960 835 T 1920 820 L 1920 1080 L 0 1080 Z"
          fill="#194230"
        />
        <!-- Foreground grounded stage hill -->
        <path
          d="M0 935 Q 520 875 960 905 T 1920 935 L 1920 1080 L 0 1080 Z"
          fill="#112f22"
        />

        <!-- Left botanical foliage cluster -->
        <g fill="#2d6a4f" opacity="0.85">
          <path d="M-20 1080 C 30 900, 140 820, 230 740 C 190 870, 130 980, 70 1080 Z" />
          <path d="M40 1080 C 110 930, 220 870, 320 840 C 240 935, 180 1015, 130 1080 Z" fill="#40916c" opacity="0.7" />
          <ellipse cx="95" cy="915" rx="48" ry="115" transform="rotate(-24 95 915)" fill="#52b788" opacity="0.35" />
        </g>

        <!-- Right botanical foliage cluster -->
        <g fill="#2d6a4f" opacity="0.85">
          <path d="M1940 1080 C 1890 890, 1780 810, 1685 725 C 1725 860, 1790 975, 1850 1080 Z" />
          <path d="M1880 1080 C 1810 925, 1700 875, 1595 845 C 1675 940, 1735 1020, 1790 1080 Z" fill="#40916c" opacity="0.7" />
          <ellipse cx="1820" cy="915" rx="48" ry="115" transform="rotate(24 1820 915)" fill="#52b788" opacity="0.35" />
        </g>
      </svg>

      <!-- Gentle floating fireflies -->
      <span v-for="n in 14" :key="n" class="firefly" :style="fireflyStyle(n)" />
    </template>

    <div
      v-else-if="bg.kind === 'color'"
      class="brb-fill"
      :style="{ background: bg.value || '#123524' }"
    />

    <img
      v-else-if="bg.kind === 'image' && safeMediaUrl"
      :src="safeMediaUrl"
      alt=""
      class="brb-media"
      :style="{ objectFit: bg.fit }"
    />

    <video
      v-else-if="bg.kind === 'video' && safeMediaUrl"
      :key="safeMediaUrl"
      :src="safeMediaUrl"
      autoplay
      loop
      muted
      playsinline
      class="brb-media"
      :style="{ objectFit: bg.fit }"
    />

    <iframe
      v-else-if="bg.kind === 'webpage' && safeWebUrl"
      :key="safeWebUrl"
      :src="safeWebUrl"
      class="brb-frame"
      sandbox="allow-scripts allow-same-origin"
      allow="autoplay"
    />

    <div v-else class="brb-sky" />

    <div
      v-if="bg.kind !== 'default' && bg.dim_percent > 0"
      class="brb-dim"
      :style="{ opacity: Math.min(0.9, Math.max(0, bg.dim_percent / 100)) }"
    />
  </div>
</template>

<script setup lang="ts">
import { computed } from "vue";
import type { BrbBackground } from "../shared/types";

const props = defineProps<{
  background?: BrbBackground;
}>();

const bg = computed<BrbBackground>(() => ({
  kind: props.background?.kind ?? "default",
  value: props.background?.value ?? "#123524",
  fit: props.background?.fit ?? "cover",
  dim_percent: props.background?.dim_percent ?? 0,
}));

function isSafeUrl(raw: string, allowDataImage: boolean): string | null {
  const v = raw.trim();
  if (!v) return null;
  if (v.startsWith("/media/")) return v;
  if (allowDataImage && v.startsWith("data:image/")) return v;
  try {
    const parsed = new URL(v);
    if (parsed.protocol === "http:" || parsed.protocol === "https:") return v;
  } catch {
    return null;
  }
  return null;
}

const safeMediaUrl = computed(() => isSafeUrl(bg.value.value, bg.value.kind === "image"));
const safeWebUrl = computed(() => isSafeUrl(bg.value.value, false));

function fireflyStyle(n: number) {
  const left = ((n * 73) % 92) + 4;
  const top = ((n * 47) % 72) + 14;
  const size = 4 + (n % 4) * 2;
  const delay = (n * 0.65).toFixed(2);
  const dur = (5 + (n % 5) * 1.4).toFixed(1);
  return {
    left: `${left}%`,
    top: `${top}%`,
    width: `${size}px`,
    height: `${size}px`,
    animationDelay: `${delay}s`,
    animationDuration: `${dur}s`,
  };
}
</script>

<style scoped>
.brb-env {
  pointer-events: none;
  position: absolute;
  inset: 0;
  z-index: 0;
  overflow: hidden;
  user-select: none;
}

.brb-sky {
  position: absolute;
  inset: 0;
  background: radial-gradient(circle at 50% 42%, #52b788 0%, #2d6a4f 42%, #1b4332 76%, #0f291e 100%);
}

.brb-halo {
  position: absolute;
  left: 50%;
  top: 50%;
  width: 540px;
  height: 540px;
  transform: translate(-50%, -50%);
  border-radius: 9999px;
  opacity: 0.45;
  filter: blur(48px);
  background: radial-gradient(circle, #b7e4c7 0%, rgba(116, 198, 157, 0.25) 48%, transparent 72%);
}

.brb-art {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}

.brb-fill {
  position: absolute;
  inset: 0;
}

.brb-media,
.brb-frame {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  border: 0;
  display: block;
}

.brb-dim {
  position: absolute;
  inset: 0;
  background: #000000;
}

.firefly {
  position: absolute;
  border-radius: 9999px;
  background: radial-gradient(circle, #d8f3dc 0%, rgba(149, 213, 178, 0.4) 60%, transparent 100%);
  box-shadow: 0 0 12px rgba(183, 228, 199, 0.75);
  animation: float-glow ease-in-out infinite;
}

@keyframes float-glow {
  0%,
  100% {
    transform: translateY(0px) scale(0.85);
    opacity: 0.25;
  }
  50% {
    transform: translateY(-22px) scale(1.2);
    opacity: 0.9;
  }
}
</style>
