<script setup lang="ts">
import { cn } from "@/lib/utils";
const props = defineProps<{ class?: string }>();
</script>

<template>
  <div role="separator" :class="cn('h-px w-full bg-border', props.class)" />
</template>
