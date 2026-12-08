<template>
  <div class="w-full space-y-4 px-4 py-5 sm:px-6 lg:px-8">
    <div class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-slate-200/80 bg-white p-4 shadow-2xs dark:border-dc-border dark:bg-dc-card">
      <div>
        <h2 class="text-sm font-semibold text-slate-900 dark:text-slate-100">Discord RPC Test</h2>
        <p class="mt-0.5 text-xs text-slate-500 dark:text-slate-400">
          Send a full Rich Presence activity card to your local Discord client.
        </p>
      </div>
      <button
        type="button"
        class="inline-flex h-9 items-center gap-2 rounded-lg px-4 text-sm font-medium text-white shadow-2xs transition-colors"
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
    <div class="rounded-xl border border-slate-200/80 bg-white p-4 shadow-2xs dark:border-dc-border dark:bg-dc-card">
      <div class="mb-3 flex items-center justify-between">
        <h2 class="text-sm font-semibold text-slate-900 dark:text-slate-100">Application Logs</h2>
        <button
          type="button"
          class="h-8 rounded-lg bg-slate-100 px-3 text-xs font-medium text-slate-700 transition-colors hover:bg-slate-200 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
          @click="clearLogs"
        >
          Clear Logs
        </button>
      </div>

      <div class="min-h-[18rem] max-h-72 overflow-y-auto rounded-lg border border-slate-200/60 bg-slate-50 p-3 font-mono text-xs dark:border-dc-border dark:bg-slate-950/70">
        <div v-if="logs.length === 0" class="py-6 text-center font-sans text-sm text-slate-400 dark:text-slate-500">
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
import { onMounted, onUnmounted, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { emit, listen, type UnlistenFn } from '@tauri-apps/api/event';
import { useGlobalState } from '@/composables/app-state';

const ActivityKind = {
  Playing: 0,
  Listening: 2,
  Watching: 3,
  Competing: 5,
} as const;

const isConnected = ref(false);
let unlistenConnected: UnlistenFn | null = null;
let unlistenDisconnected: UnlistenFn | null = null;

const { logs, addLog, clearLogs } = useGlobalState();

async function discordTest() {
  const appIdCode = '356875221078245376';

  if (isConnected.value) {
    await emit('event_disconnect');
    isConnected.value = false;
    addLog('info', 'Disconnected local Discord RPC test');
    return;
  }

  try {
    await invoke('connect_to_discord_rpc_3', {
      activity_json: JSON.stringify({
        app_id: appIdCode,
        details: null,
        state: null,
        activity_kind: ActivityKind.Playing,
        timestamp: createAgoTimestamp('1h 30m'),
      }),
      action: 'connect',
    });
    isConnected.value = true;
    addLog('info', 'Connecting clean local Discord Rich Presence...');
  } catch (error) {
    const msg = error instanceof Error ? error.message : String(error);
    isConnected.value = false;
    addLog('error', `Discord RPC test failed: ${msg}`);
  }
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

onMounted(async () => {
  if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
    try {
      unlistenConnected = await listen<{ app_id?: string }>('client_connected', (evt) => {
        isConnected.value = true;
        addLog('info', `Discord IPC connected (App ID: ${evt.payload?.app_id ?? 'unknown'})`);
      });
      unlistenDisconnected = await listen<{ error?: string }>('client_disconnected', (evt) => {
        isConnected.value = false;
        if (evt.payload?.error) {
          addLog('error', `Discord IPC disconnected: ${evt.payload.error}`);
        }
      });
    } catch {
      // Ignore outside Tauri shell
    }
  }
});

onUnmounted(() => {
  if (unlistenConnected) {
    unlistenConnected();
    unlistenConnected = null;
  }
  if (unlistenDisconnected) {
    unlistenDisconnected();
    unlistenDisconnected = null;
  }
});
</script>

<style scoped></style>
