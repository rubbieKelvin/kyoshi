<script setup lang="ts">
import { cn } from "@/lib/utils";

const model = defineModel<string | number>();

const props = withDefaults(
  defineProps<{
    disabled?: boolean;
    class?: string;
  }>(),
  { disabled: false },
);
</script>

<template>
  <select
    v-model="model"
    :disabled="props.disabled"
    :class="
      cn(
        'flex h-9 w-full rounded-none border border-input bg-background px-3.5 py-1.5 text-sm transition-colors focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-45',
        props.class,
      )
    "
  >
    <slot />
  </select>
</template>
