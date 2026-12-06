<script setup lang="ts">
const props = defineProps<{
  title: string;
  description?: string;
  imageUrl?: string;
  launchId?: string;
}>();

const emit = defineEmits(['launch']);

function launchGame() {
  emit('launch', props.launchId);
}
</script>

<template>
  <div class="overflow-hidden rounded-xl border border-slate-200/80 bg-white shadow-2xs transition-transform hover:-translate-y-0.5 hover:shadow-lg dark:border-dc-border dark:bg-dc-card">
    <div class="relative h-48 bg-slate-100 dark:bg-slate-950">
      <img v-if="imageUrl" :src="imageUrl" alt="Game cover" class="h-full w-full object-cover" />
      <div v-else class="flex h-full w-full items-center justify-center">
        <span class="text-lg text-slate-400 dark:text-slate-500">No image</span>
      </div>
    </div>
    <div class="p-4">
      <h3 class="mb-2 text-lg font-semibold text-slate-800 dark:text-white">{{ title }}</h3>
      <p v-if="description" class="mb-4 text-sm text-slate-600 dark:text-slate-300">{{ description }}</p>
      <button 
        @click="launchGame" 
        class="w-full bg-indigo-600 hover:bg-indigo-700 text-white font-medium py-2 px-4 rounded transition-colors"
      >
        Launch
      </button>
    </div>
  </div>
</template>