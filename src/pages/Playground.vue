<template>
  <div class="max-w-5xl mx-auto px-5 py-5 space-y-4">
    <div class="flex flex-wrap items-center justify-between gap-3 rounded-xl bg-white dark:bg-slate-900 border border-slate-200/80 dark:border-slate-800 p-4 shadow-2xs">
      <div>
        <h2 class="text-sm font-semibold text-slate-900 dark:text-slate-100">Discord RPC Test</h2>
        <p class="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
          Send a sample Rich Presence payload to your local Discord client.
        </p>
      </div>
      <button
        type="button"
        class="inline-flex items-center gap-2 rounded-lg px-4 py-2 text-sm font-medium text-white shadow-2xs transition-colors"
        :class="isConnected ? 'bg-rose-600 hover:bg-rose-500' : 'bg-indigo-600 hover:bg-indigo-500'"
        @click="discordTest"
      >
        <span
          class="h-2 w-2 rounded-full"
          :class="isConnected ? 'bg-white animate-pulse' : 'bg-indigo-200'"
        />
        <span>{{ isConnected ? 'Disconnect RPC Test' : 'Connect RPC Test' }}</span>
      </button>
    </div>

    <!-- Logs Section -->
    <div class="rounded-xl bg-white dark:bg-slate-900 border border-slate-200/80 dark:border-slate-800 p-4 shadow-2xs">
      <div class="flex items-center justify-between mb-3">
        <h2 class="text-sm font-semibold text-slate-900 dark:text-slate-100">Application Logs</h2>
        <button
          type="button"
          class="rounded-lg px-3 py-1.5 text-xs font-medium bg-slate-100 hover:bg-slate-200 text-slate-700 dark:bg-slate-800 dark:hover:bg-slate-700 dark:text-slate-200 transition-colors"
          @click="clearLogs"
        >
          Clear Logs
        </button>
      </div>

      <div class="max-h-72 overflow-y-auto rounded-lg bg-slate-50 dark:bg-slate-950/70 border border-slate-200/60 dark:border-slate-800/80 p-3 font-mono text-xs">
        <div v-if="logs.length === 0" class="text-slate-400 dark:text-slate-500 py-6 text-center font-sans text-sm">
          No logs recorded yet.
        </div>
        <ul v-else class="space-y-1.5 list-none">
          <li v-for="(log, index) in logs" :key="index" class="leading-relaxed break-words">
            <span class="text-slate-400 dark:text-slate-500">[{{ new Date(log.timestamp).toLocaleTimeString() }}]</span>
            <span
              class="ml-1.5 font-semibold"
              :class="{
                'text-sky-600 dark:text-sky-400': log.type === 'info',
                'text-rose-600 dark:text-rose-400': log.type === 'error',
                'text-amber-600 dark:text-amber-400': log.type === 'warning',
                'text-emerald-600 dark:text-emerald-400': log.type === 'debug',
              }"
            >
              [{{ log.type.toUpperCase() }}]
            </span>
            <span class="ml-1.5 text-slate-700 dark:text-slate-200">{{ log.message }}</span>
          </li>
        </ul>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { onMounted, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { emit } from '@tauri-apps/api/event';
import { useGlobalState } from '@/composables/app-state';

const ActivityKind = {
  Playing: 0,
  Listening: 2,
  Watching: 3,
  Competing: 5,
} as const;

const isConnected = ref(false);

const { logs, clearLogs } = useGlobalState();

function discordTest() {
  const appIdCode = '1361728268088381706';

  if (isConnected.value) {
    console.log('Disconnecting from Discord');
    emit('event_disconnect');
    isConnected.value = false;
    return;
  }

  invoke('connect_to_discord_rpc_3', {
    activity_json: JSON.stringify({
      app_id: appIdCode,
      details: 'Testing Rich Presence',
      state: 'Playground Session',
      activity_kind: ActivityKind.Watching,
      timestamp: createAgoTimestamp('1h 30m'),
    }),
    action: 'connect',
  });
  isConnected.value = true;
}

function createAgoTimestamp(input: string) {
  const time = input.split(' ');
  let hours = 0;
  let minutes = 0;

  for (let i = 0; i < time.length; i++) {
    if (time[i].includes('h')) {
      hours = parseInt(time[i]);
    } else if (time[i].includes('m')) {
      minutes = parseInt(time[i]);
    }
  }

  const date = new Date();
  date.setHours(date.getHours() - hours);
  date.setMinutes(date.getMinutes() - minutes);

  return Math.floor(date.getTime() / 1000);
}

onMounted(() => {});
</script>

<style scoped></style>
