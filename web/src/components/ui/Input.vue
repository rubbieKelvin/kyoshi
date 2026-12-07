<script setup lang="ts">
import { cn } from "@/lib/utils";

const model = defineModel<string | number>();

const props = withDefaults(
  defineProps<{
    type?: string;
    placeholder?: string;
    disabled?: boolean;
    min?: number | string;
    max?: number | string;
    step?: string | number;
    class?: string;
  }>(),
  {
    type: "text",
    disabled: false,
  },
);
</script>

<template>
  <input
    v-model="model"
    :type="props.type"
    :placeholder="props.placeholder"
    :disabled="props.disabled"
    :min="props.min"
    :max="props.max"
    :step="props.step"
    :class="
      cn(
        'flex h-9 w-full rounded-none border border-input bg-background px-3.5 py-1.5 text-sm transition-colors placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ring disabled:cursor-not-allowed disabled:opacity-45',
        props.class,
      )
    "
  />
</template>
