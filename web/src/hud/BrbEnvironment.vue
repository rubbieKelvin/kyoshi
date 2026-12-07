<template>
  <div class="brb-env pointer-events-none fixed inset-0 -z-10 overflow-hidden select-none">
    <!-- Rich emerald-sage gradient sky -->
    <div
      class="absolute inset-0"
      style="
        background: radial-gradient(circle at 50% 42%, #52b788 0%, #2d6a4f 42%, #1b4332 76%, #0f291e 100%);
      "
    />

    <!-- Warm sunbeam halo behind centered mascot -->
    <div
      class="absolute left-1/2 top-1/2 h-[540px] w-[540px] -translate-x-1/2 -translate-y-1/2 rounded-full opacity-45 blur-3xl"
      style="background: radial-gradient(circle, #b7e4c7 0%, rgba(116, 198, 157, 0.25) 48%, transparent 72%)"
    />

    <!-- Stylized layered art hills & botanical silhouettes -->
    <svg
      class="absolute inset-0 h-full w-full"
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

    <!-- Subtle BRB indicator pill at bottom center -->
    <div class="absolute bottom-7 left-1/2 -translate-x-1/2">
      <div
        class="flex items-center gap-2.5 rounded-full border border-emerald-200/20 bg-emerald-950/65 px-5 py-2 text-xs font-semibold uppercase tracking-[0.22em] text-emerald-100/90 shadow-lg backdrop-blur-md"
      >
        <span class="h-2 w-2 animate-pulse rounded-full bg-emerald-400" />
        Be Right Back · Chat with Kyoshi
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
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
