<script setup lang="ts">
import { ref, computed, useTemplateRef, shallowRef, provide, watch, onMounted, onUnmounted } from 'vue';
import { onClickOutside, onKeyStroke, refDebounced } from '@vueuse/core';
import { useFuse } from '@vueuse/integrations/useFuse';
import type { UseFuseOptions } from '@vueuse/integrations';
import { invoke } from '@tauri-apps/api/core';
import { emit, listen, type UnlistenFn } from '@tauri-apps/api/event';
import Fuse from 'fuse.js';
import { isEmpty } from 'lodash-es';
import { randomString } from '@/utils/random-string';
import type { GameActionsProvider, GameExecutable, Game } from '@/types/types';
import IconVerified from '@/components/IconVerified.vue';
import GameExecutables from '@/components/GameExecutables.vue';
import TimedNotification from '@/components/TimedNotification.vue';
import { EXECUTABLE_OS, GameActionsKey } from '@/constants/constants';
import { useFetchGameList } from '@/composables/fetch-gamelist';
import { useGlobalState } from '@/composables/app-state';

type DialogKey = 'none' | 'rpc_message_1' | 'no_game_selected';

const SAVED_GAMES_STORAGE_KEY = 'dqc-saved-games-v1';

const {
  gameDB,
  isLoadingBundled,
  isLoadingDiscord,
  isLoadingGH,
  fetchGameList,
  isReadyGH,
  isReadyBundled,
  isReadyDiscord,
  allFetchDone,
} = useFetchGameList();

const { addLog, settings, isSettingsOpen } = useGlobalState();

const isFetchingAny = computed(
  () => isLoadingGH.value || isLoadingDiscord.value || isLoadingBundled.value
);

const shouldShowNotificationContainer = computed(() => {
  return (
    isFetchingAny.value ||
    isReadyGH.value ||
    isReadyDiscord.value ||
    isReadyBundled.value
  );
});

const dialogRef = useTemplateRef<HTMLDialogElement>('dialogRef');
const searchInputRef = useTemplateRef<HTMLInputElement>('searchInputRef');
const searchResultContainerRef = useTemplateRef<HTMLElement>('searchResultContainerRef');

const dialogMessage = ref('');
const isDialogOpen = ref(false);
const dialogKey = ref<DialogKey>('none');
const isConnectedToRPC = ref(false);
const isConnecting = ref(false);

// Search functionality
const searchQuery = shallowRef('');
const debouncedSearchQuery = refDebounced(searchQuery, 200);
const searchResultsIsOpen = ref(false);
const isOnSearchResults = ref(false);

// Game status
const currentlyPlaying = ref<string | null>(null);
const homeActionError = ref<string | null>(null);
let unlistenRpcConnected: UnlistenFn | null = null;
let unlistenRpcDisconnected: UnlistenFn | null = null;

onClickOutside(searchResultContainerRef, () => {
  searchResultsIsOpen.value = false;
});

onKeyStroke('/', (e) => {
  if (isSettingsOpen.value || isDialogOpen.value) return;
  const activeTag = document.activeElement?.tagName.toLowerCase();
  if (activeTag === 'input' || activeTag === 'textarea') return;
  e.preventDefault();
  focusSearchInput();
});

const COPYRIGHT_SYMBOL = '\u00A9';
const TRADEMARK_SYMBOL = '\u2122';
const REGISTERED_SYMBOL = '\u00AE';
const ignoredSymbols = [COPYRIGHT_SYMBOL, TRADEMARK_SYMBOL, REGISTERED_SYMBOL];
const ignoredSymbolsRegex = new RegExp(`[${ignoredSymbols.join('')}]`, 'g');

const fuseOptions = computed<UseFuseOptions<Game>>(() => ({
  fuseOptions: {
    keys: [
      { name: 'name', weight: 0.7 },
      { name: 'aliases', weight: 0.2 },
      { name: 'executables.name', weight: 0.1 },
    ],
    getFn: (obj: unknown, keyPath: string[] | string) => {
      const value = Fuse.config.getFn(obj, keyPath);
      return typeof value === 'string' ? value.replace(ignoredSymbolsRegex, '') : value;
    },
    isCaseSensitive: false,
    threshold: 0.45,
    includeScore: true,
    includeMatches: false,
  },
  resultLimit: 20,
  matchAllWhenSearchEmpty: false,
}));

const { results: rawSearchResults } = useFuse(debouncedSearchQuery, gameDB, fuseOptions);

function hasWin32Executable(game: Game): boolean {
  return game.executables?.some((exe) => exe.os === EXECUTABLE_OS.WINDOWS) ?? false;
}

function getSortedExecutablesPreview(game: Game): GameExecutable[] {
  const list = settings.value.win32Only
    ? game.executables.filter((exe) => exe.os === EXECUTABLE_OS.WINDOWS)
    : game.executables;

  return [...list].sort((a, b) => {
    const aWin = a.os === EXECUTABLE_OS.WINDOWS ? 0 : 1;
    const bWin = b.os === EXECUTABLE_OS.WINDOWS ? 0 : 1;
    if (aWin !== bWin) return aWin - bWin;
    return (a.is_launcher ? 1 : 0) - (b.is_launcher ? 1 : 0);
  });
}

// Prioritize games with Windows (win32) executables cleanly in search results
const searchResults = computed(() => {
  const filtered = settings.value.win32Only
    ? rawSearchResults.value.filter((entry) => hasWin32Executable(entry.item))
    : rawSearchResults.value;

  return [...filtered]
    .sort((a, b) => {
      const aWin = hasWin32Executable(a.item) ? 0 : 1;
      const bWin = hasWin32Executable(b.item) ? 0 : 1;
      if (aWin !== bWin) return aWin - bWin;
      return (a.score ?? 1) - (b.score ?? 1);
    })
    .slice(0, 12);
});

// Selected games list
const gameList = ref<Game[]>([]);
const selectedGameId = ref<string | null | undefined>(null);

const OFFICIAL_GTA_VI_APP_ID = '1445160676522856458';

function sanitizeSavedHomeGame(g: Game): Game {
  const normalizedName = (g.name || '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, ' ')
    .trim();
  const isGtaVi =
    normalizedName === 'grand theft auto vi' ||
    normalizedName === 'grand theft auto 6' ||
    normalizedName === 'gta vi' ||
    normalizedName === 'gta 6' ||
    g.id === OFFICIAL_GTA_VI_APP_ID;

  return {
    ...g,
    id: isGtaVi ? OFFICIAL_GTA_VI_APP_ID : g.id,
    name: isGtaVi ? 'Grand Theft Auto VI' : g.name,
    is_custom: isGtaVi ? false : g.is_custom,
    uid: g.uid || randomString(),
    is_running: false,
    executables: (g.executables || []).map((exe: GameExecutable) => ({
      ...exe,
      is_running: false,
    })),
  };
}

// Hydrate persisted games if enabled & subscribe to real local Discord IPC lifecycle events
onMounted(async () => {
  if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
    try {
      unlistenRpcConnected = await listen<{ app_id?: string }>('client_connected', (evt) => {
        isConnecting.value = false;
        isConnectedToRPC.value = true;
        if (evt.payload?.app_id) {
          addLog('info', `Connected local Discord Rich Presence (App ID: ${evt.payload.app_id})`);
        }
      });

      unlistenRpcDisconnected = await listen<{ app_id?: string; error?: string }>(
        'client_disconnected',
        (evt) => {
          const wasTestingOnly = isConnecting.value || isConnectedToRPC.value;
          isConnecting.value = false;
          isConnectedToRPC.value = false;
          if (evt.payload?.error) {
            addLog('warning', `Local Discord IPC unavailable: ${evt.payload.error}`);
            // Only show error banner & clear active flag if no local Quest runner executable is running
            const anyExeRunning = gameList.value.some((g) =>
              g.executables.some((exe) => exe.is_running)
            );
            if (!anyExeRunning && wasTestingOnly) {
              homeActionError.value = evt.payload.error;
              for (const g of gameList.value) {
                g.is_running = false;
              }
              currentlyPlaying.value = null;
            }
          }
        }
      );
    } catch {
      // Ignore outside Tauri shell
    }
  }

  if (!settings.value.persistGames) return;
  try {
    const raw = localStorage.getItem(SAVED_GAMES_STORAGE_KEY);
    if (!raw) return;
    const parsed = JSON.parse(raw);
    if (Array.isArray(parsed) && parsed.length > 0) {
      const seenIds = new Set<string>();
      const cleaned: Game[] = [];
      for (const item of parsed as Game[]) {
        const sanitized = sanitizeSavedHomeGame(item);
        if (seenIds.has(sanitized.id)) continue;
        seenIds.add(sanitized.id);
        cleaned.push(sanitized);
      }
      gameList.value = cleaned;
      selectedGameId.value = gameList.value[0]?.uid ?? null;
      syncPersistedGames();
    }
  } catch {
    // Ignore corrupted storage
  }
});

onUnmounted(() => {
  if (unlistenRpcConnected) {
    unlistenRpcConnected();
    unlistenRpcConnected = null;
  }
  if (unlistenRpcDisconnected) {
    unlistenRpcDisconnected();
    unlistenRpcDisconnected = null;
  }
});

function syncPersistedGames() {
  if (typeof localStorage === 'undefined') return;
  if (!settings.value.persistGames) {
    localStorage.removeItem(SAVED_GAMES_STORAGE_KEY);
    return;
  }
  try {
    const sanitized = gameList.value.map((g) => ({
      ...g,
      is_running: false,
      executables: g.executables.map((exe) => ({ ...exe, is_running: false })),
    }));
    localStorage.setItem(SAVED_GAMES_STORAGE_KEY, JSON.stringify(sanitized));
  } catch {
    // Ignore storage quota errors
  }
}

watch(
  () => settings.value.persistGames,
  () => {
    syncPersistedGames();
  }
);

const selectedGame = computed(() => {
  if (!selectedGameId.value) return null;
  return gameList.value.find((g) => g.uid === selectedGameId.value) || null;
});

function isGameInList(gameId: string): boolean {
  return gameList.value.some((g) => g.id === gameId);
}

function focusSearchInput() {
  searchInputRef.value?.focus();
  searchResultsIsOpen.value = true;
}

function clearSearch() {
  searchQuery.value = '';
  searchInputRef.value?.focus();
  searchResultsIsOpen.value = true;
}

function handleSearchKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape') {
    if (searchQuery.value) {
      searchQuery.value = '';
    } else {
      searchResultsIsOpen.value = false;
      searchInputRef.value?.blur();
    }
  }
}

function closeSearchResults() {
  searchResultsIsOpen.value = false;
}

function openSearchResults() {
  searchResultsIsOpen.value = true;
}

// Add a game to the selected list
function addGameToList(game: Game) {
  const existing = gameList.value.find((g) => g.id === game.id);
  if (existing) {
    if (settings.value.autoSelectOnAdd || !selectedGameId.value) {
      selectedGameId.value = existing.uid;
    }
    closeSearchResults();
    return;
  }

  const newEntry: Game = {
    uid: randomString(),
    ...game,
    executables: game.executables.map((exe) => ({ ...exe })),
  };
  gameList.value.push(newEntry);

  if (settings.value.autoSelectOnAdd || !selectedGameId.value) {
    selectedGameId.value = newEntry.uid;
  }

  syncPersistedGames();
  closeSearchResults();
}

const forceRerenderKey = ref(0);

// Remove a game from the selected list
function removeGameFromList(game: Game) {
  const gameId = game.uid;
  gameList.value = gameList.value.filter((item) => item.uid !== gameId);
  if (selectedGame.value?.uid === gameId) {
    selectedGameId.value = gameList.value[0]?.uid ?? null;
    forceRerenderKey.value++;
  }
  syncPersistedGames();
}

function selectGame(game: Game) {
  homeActionError.value = null;
  selectedGameId.value = game?.uid;
  searchResultsIsOpen.value = false;
}

function canPlayGame(game: Game | null) {
  if (!game) {
    return false;
  }
  return (game.is_installed && !game.is_running) ?? false;
}

function isExecutableRunning(executable: GameExecutable) {
  return executable.is_running ?? false;
}

function isGameExecutableInstalled(executable: GameExecutable) {
  return executable.is_installed ?? false;
}

function isGameInstalled(game: Game | null) {
  if (!game) {
    return false;
  }
  return game.is_installed ?? false;
}

// Prepare local Quest runner executable
async function createDummyGame(game: Game | null, executable: GameExecutable): Promise<boolean> {
  if (!game) {
    return false;
  }
  homeActionError.value = null;
  const gameUid = game.uid;
  const gameToInstall = gameList.value.find((g) => g.uid === gameUid);
  const executableItem = gameToInstall?.executables.find((exe) => exe.name === executable.name);
  if (!gameToInstall || !executableItem) {
    return false;
  }

  try {
    const payload = {
      path: executable.path ?? '',
      executable_name: executable.filename ?? executable.name,
      path_len: executable.segments ?? 1,
      app_id: gameToInstall.id,
      display_name: gameToInstall.name,
    };
    await invoke('create_fake_game', payload);
    gameToInstall.is_installed = true;
    executableItem.is_installed = true;
    syncPersistedGames();
    return true;
  } catch (error) {
    const msg = error instanceof Error ? error.message : String(error);
    homeActionError.value = msg;
    addLog('error', `Failed to prepare Quest runner for ${gameToInstall.name}: ${msg}`);
    return false;
  }
}

async function installAndPlay({ game, executable }: { game: Game; executable: GameExecutable }) {
  if (!game) {
    return;
  }
  const gameCreated = await createDummyGame(game, executable);
  if (gameCreated) {
    await playGame({ game, executable });
  }
}

function resolveRpcCoverAsset(game: Game): string | undefined {
  if (game.id === OFFICIAL_GTA_VI_APP_ID) {
    return 'mp:external/RudOSlaJER1OIu5z4xhGl_AmVrxmhHAE08opkpOSC9c/https/image.api.playstation.com/vulcan/ap/rnd/202606/1818/9f51f0ccdb65bd29c36a0907a738c2902a712f03e2fd6470.png';
  }
  const hash = game.cover_image_hash || game.icon_hash;
  if (!hash) return undefined;
  return `mp:app-icons/${game.id}/${hash}.png`;
}

// Sends clean authentic Rich Presence (details: null, state: null) so Discord shows only the official game title & timer.
function sendRichPresence(game: Game) {
  void invoke('connect_to_discord_rpc_3', {
    activity_json: JSON.stringify({
      app_id: game.id,
      details: null,
      state: null,
      largeImageKey: resolveRpcCoverAsset(game),
      timestamp: Math.floor(Date.now() / 1000),
      activity_kind: 0,
    }),
    action: 'connect',
  }).catch((error) => {
    const msg = error instanceof Error ? error.message : String(error);
    addLog('warning', `Discord Rich Presence skipped: ${msg}`);
  });
}

// Play game function
async function playGame({ game, executable }: { game: Game; executable: GameExecutable }) {
  if (!game) {
    return;
  }
  homeActionError.value = null;
  const gameUid = game.uid;
  const gameToPlay = gameList.value.find((g) => g.uid === gameUid);
  const executableItem = gameToPlay?.executables.find((exe) => exe.name === executable.name);
  if (!gameToPlay || !executableItem) {
    return;
  }

  try {
    const payload = {
      name: game.name,
      path: executable.path ?? '',
      executable_name: executable.filename ?? executable.name,
      path_len: executable.segments ?? 1,
      app_id: gameToPlay.id,
    };
    await invoke('run_background_process', payload);
    gameToPlay.is_running = true;
    executableItem.is_running = true;
    currentlyPlaying.value = gameToPlay.id;
    addLog('info', `Started game: ${game.name} (${executable.name})`);
    sendRichPresence(gameToPlay);
  } catch (error) {
    const msg = error instanceof Error ? error.message : String(error);
    homeActionError.value = `Failed to launch ${game.name}: ${msg}`;
    addLog('error', `Failed to launch ${game.name}: ${msg}`);
  }
}

// Stop playing
async function stopPlaying({ game, executable }: { game: Game; executable: GameExecutable }) {
  if (!game) {
    return;
  }
  homeActionError.value = null;
  const gameUid = game.uid;
  currentlyPlaying.value = null;

  const gameToPlay = gameList.value.find((g) => g.uid === gameUid);
  const executableItem = gameToPlay?.executables.find((exe) => exe.name === executable.name);
  if (gameToPlay && executableItem) {
    try {
      await invoke('stop_process', {
        exec_name: executable.filename ?? executable.name,
      });
      addLog('info', `Stopped game process: ${game.name} (${executable.name})`);
    } catch (error) {
      const errorMessage = error instanceof Error ? error.message : String(error);
      homeActionError.value = `Failed to stop process: ${errorMessage}`;
      addLog('error', `Failed to stop game process: ${errorMessage}`);
    } finally {
      void emit('event_disconnect');
      isConnectedToRPC.value = false;
      isConnecting.value = false;
      gameToPlay.is_running = false;
      executableItem.is_running = false;
    }
  }
}

async function handleTestRPC(game: Game | null) {
  homeActionError.value = null;
  const state = isConnectedToRPC.value ? 'disconnect' : 'connect';

  if (!game && state === 'connect') {
    showDialog('no_game_selected');
    return;
  }
  if (state === 'disconnect' || isConnecting.value) {
    void emit('event_disconnect');
    isConnectedToRPC.value = false;
    if (game) {
      game.is_running = false;
    }
    currentlyPlaying.value = null;
    isConnecting.value = false;
    return;
  }
  showDialog('rpc_message_1');
}

async function continueRPCRisk(game: Game | null) {
  if (!game) {
    return;
  }
  homeActionError.value = null;
  const gameUid = game.uid;
  const gameToTest = gameList.value.find((g) => g.uid === gameUid);
  if (gameToTest) {
    isConnecting.value = true;
    invoke('connect_to_discord_rpc_3', {
      activity_json: JSON.stringify({
        app_id: gameToTest.id,
        details: null,
        state: null,
        largeImageKey: resolveRpcCoverAsset(gameToTest),
        timestamp: Math.floor(Date.now() / 1000),
        activity_kind: 0,
      }),
      action: 'connect',
    })
      .then(() => {
        gameToTest.is_running = true;
        currentlyPlaying.value = gameToTest.id;
      })
      .catch((error) => {
        const msg = error instanceof Error ? error.message : String(error);
        homeActionError.value = `Failed to start Discord RPC: ${msg}`;
        addLog('error', `Failed to start Discord RPC: ${msg}`);
        isConnecting.value = false;
      });

    hideDialog();
  }
}

function handleSearchBlur() {
  setTimeout(() => {
    if (!isOnSearchResults.value) {
      searchResultsIsOpen.value = false;
    }
    isOnSearchResults.value = false;
  }, 180);
}

function showDialog(message: DialogKey) {
  isDialogOpen.value = true;
  dialogMessage.value = message;
  dialogKey.value = message;
  if (!isEmpty(message)) {
    dialogRef.value?.showModal();
  }
}

function hideDialog() {
  dialogRef.value?.close();
  dialogMessage.value = '';
  isDialogOpen.value = false;
}

provide<GameActionsProvider>(GameActionsKey, {
  canPlayGame,
  isGameInstalled,
  isExecutableRunning,
  isGameExecutableInstalled,
});
</script>

<template>
  <div class="w-full px-4 py-5 sm:px-6 lg:px-8">
    <!-- RPC / Selection Dialog -->
    <dialog
      id="dialog"
      ref="dialogRef"
      class="dialogStyle fixed inset-0 m-auto max-w-md w-[calc(100%-2rem)] rounded-xl bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 border border-slate-200 dark:border-slate-800 shadow-xl p-0 z-50"
      @close="isDialogOpen = false"
    >
      <div class="p-5">
        <h3 class="text-base font-semibold text-slate-900 dark:text-slate-100 mb-2">
          {{ dialogKey === 'rpc_message_1' ? 'Experimental Discord RPC' : 'Select a Game First' }}
        </h3>
        <div class="text-sm text-slate-600 dark:text-slate-300 space-y-2 leading-relaxed">
          <template v-if="dialogKey === 'rpc_message_1'">
            <p>
              This sends Rich Presence directly via the game's App ID rather than running a local game process.
            </p>
            <p class="text-xs text-amber-700 dark:text-amber-300 bg-amber-500/10 border border-amber-500/20 rounded-lg px-3 py-2">
              Discord Quests require running an executable below, and direct RPC spoofing may carry account risk.
            </p>
          </template>
          <template v-else-if="dialogKey === 'no_game_selected'">
            <p>Select a game from your Games list on the left before testing RPC.</p>
          </template>
        </div>

        <div class="mt-5 flex items-center justify-end gap-2">
          <button
            type="button"
            class="rounded-lg border border-slate-300 dark:border-slate-700 px-3.5 py-1.5 text-sm font-medium text-slate-700 dark:text-slate-300 hover:bg-slate-100 dark:hover:bg-slate-800 transition-colors"
            @click="hideDialog()"
          >
            {{ dialogKey === 'rpc_message_1' ? 'Cancel' : 'OK' }}
          </button>
          <button
            v-if="dialogKey === 'rpc_message_1'"
            type="button"
            class="rounded-lg bg-amber-600 hover:bg-amber-500 px-3.5 py-1.5 text-sm font-medium text-white transition-colors"
            @click="continueRPCRisk(selectedGame)"
          >
            Continue anyway
          </button>
        </div>
      </div>
    </dialog>

    <!-- Search Bar + Compact Fetch Status -->
    <div class="mb-5">
      <div ref="searchResultContainerRef" class="relative">
        <div class="relative flex items-center">
          <!-- Leading Search Icon -->
          <svg
            class="pointer-events-none absolute left-3.5 h-4.5 w-4.5 text-slate-400 dark:text-slate-500"
            viewBox="0 0 20 20"
            fill="currentColor"
            aria-hidden="true"
          >
            <path
              fill-rule="evenodd"
              d="M9 3.5a5.5 5.5 0 100 11 5.5 5.5 0 000-11zM2 9a7 7 0 1112.452 4.391l3.328 3.329a.75.75 0 11-1.06 1.06l-3.329-3.328A7 7 0 012 9z"
              clip-rule="evenodd"
            />
          </svg>

          <input
            ref="searchInputRef"
            v-model="searchQuery"
            type="text"
            aria-label="Search Discord Verified games"
            placeholder="Search Discord Verified games to add..."
            class="w-full h-11 pl-10 pr-36 text-sm bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 placeholder:text-slate-400 dark:placeholder:text-slate-500 border border-slate-300/90 dark:border-slate-700/90 rounded-xl shadow-2xs transition-colors focus:border-indigo-500 dark:focus:border-indigo-400"
            @focus="openSearchResults"
            @blur="handleSearchBlur"
            @keydown="handleSearchKeydown"
          />

          <!-- Right Controls inside Search Input: Clear + Shortcut + Refresh -->
          <div class="absolute right-2 flex items-center gap-1.5">
            <button
              v-if="searchQuery.length > 0"
              type="button"
              aria-label="Clear search query"
              class="rounded-md p-1 text-slate-400 hover:text-slate-700 hover:bg-slate-100 dark:hover:text-slate-200 dark:hover:bg-slate-800 transition-colors"
              @mousedown.prevent="clearSearch"
            >
              <svg class="h-4 w-4" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
                <path
                  d="M6.28 5.22a.75.75 0 00-1.06 1.06L8.94 10l-3.72 3.72a.75.75 0 101.06 1.06L10 11.06l3.72 3.72a.75.75 0 101.06-1.06L11.06 10l3.72-3.72a.75.75 0 00-1.06-1.06L10 8.94 6.28 5.22z"
                />
              </svg>
            </button>
            <kbd
              v-else
              class="hidden sm:inline-flex items-center rounded-md border border-slate-200 dark:border-slate-700 bg-slate-50 dark:bg-slate-800/80 px-1.5 py-0.5 font-mono text-[11px] text-slate-400 dark:text-slate-500"
              title="Press / to focus search"
            >
              /
            </kbd>

            <button
              type="button"
              :disabled="isFetchingAny"
              title="Refresh Discord Verified game database"
              class="inline-flex h-8 items-center gap-1.5 rounded-lg bg-slate-100 px-2.5 text-xs font-medium text-slate-700 transition-colors hover:bg-slate-200/80 disabled:opacity-60 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
              @click="fetchGameList()"
            >
              <svg
                class="h-3.5 w-3.5 text-slate-500 dark:text-slate-400"
                :class="{ 'animate-spin': isFetchingAny }"
                viewBox="0 0 20 20"
                fill="currentColor"
                aria-hidden="true"
              >
                <path
                  fill-rule="evenodd"
                  d="M15.312 11.424a5.5 5.5 0 01-9.201 2.466l-.312-.311h2.433a.75.75 0 000-1.5H3.989a.75.75 0 00-.75.75v4.242a.75.75 0 001.5 0v-2.43l.31.31a7 7 0 0011.712-3.138.75.75 0 00-1.449-.39zm1.23-3.723a.75.75 0 00.219-.53V2.929a.75.75 0 00-1.5 0V5.36l-.31-.31A7 7 0 003.239 8.188a.75.75 0 101.448.389A5.5 5.5 0 0113.89 6.11l.311.31h-2.432a.75.75 0 000 1.5h4.243a.75.75 0 00.53-.219z"
                  clip-rule="evenodd"
                />
              </svg>
              <span class="whitespace-nowrap">Refresh</span>
            </button>
          </div>
        </div>

        <!-- Compact, Non-Intrusive Fetch Status Row -->
        <Transition
          enter-active-class="transition duration-200 ease-out"
          enter-from-class="opacity-0 -translate-y-1"
          enter-to-class="opacity-100 translate-y-0"
          leave-active-class="transition duration-300 ease-in"
          leave-from-class="opacity-100 translate-y-0"
          leave-to-class="opacity-0"
        >
          <div
            v-if="shouldShowNotificationContainer && !allFetchDone"
            class="mt-2 flex flex-wrap items-center gap-x-4 gap-y-1 text-xs text-slate-500 dark:text-slate-400 px-1"
          >
            <span v-if="isLoadingGH" class="inline-flex items-center gap-1.5">
              <span class="h-1.5 w-1.5 rounded-full bg-indigo-500 animate-pulse" />
              Syncing Discord v9 database...
            </span>
            <TimedNotification :is-ready="isReadyGH" :duration="1400" container-class="inline-flex items-center gap-1">
              <span class="text-emerald-600 dark:text-emerald-400 font-medium">✓</span> Online database synced
            </TimedNotification>

            <span v-if="isLoadingDiscord" class="inline-flex items-center gap-1.5">
              <span class="h-1.5 w-1.5 rounded-full bg-indigo-500 animate-pulse" />
              Syncing Discord API...
            </span>
            <TimedNotification :is-ready="isReadyDiscord" :duration="1400" container-class="inline-flex items-center gap-1">
              <span class="text-emerald-600 dark:text-emerald-400 font-medium">✓</span> Discord synced
            </TimedNotification>

            <span v-if="isLoadingBundled" class="inline-flex items-center gap-1.5">
              <span class="h-1.5 w-1.5 rounded-full bg-indigo-500 animate-pulse" />
              Loading local database...
            </span>
            <TimedNotification :is-ready="isReadyBundled" :duration="1400" container-class="inline-flex items-center gap-1">
              <span class="text-emerald-600 dark:text-emerald-400 font-medium">✓</span> Local database ready ({{ gameDB.length.toLocaleString() }} games)
            </TimedNotification>
          </div>
        </Transition>

        <!-- Search Results Dropdown -->
        <div
          v-if="searchResultsIsOpen"
          class="absolute z-40 mt-2 w-full rounded-xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-700/90 shadow-xl max-h-80 overflow-y-auto"
          @mousedown="isOnSearchResults = true"
        >
          <div v-if="searchResults.length > 0" class="divide-y divide-slate-100 dark:divide-slate-800">
            <div
              v-for="game in searchResults"
              :key="game.item.id"
              class="px-3.5 py-2.5 hover:bg-slate-50 dark:hover:bg-slate-800/60 transition-colors"
            >
              <div class="flex items-center justify-between gap-3">
                <div class="min-w-0 flex-1">
                  <div class="flex items-center gap-2 flex-wrap">
                    <span class="text-sm font-semibold text-slate-900 dark:text-slate-100 truncate">
                      {{ game.item.name }}
                    </span>
                    <span
                      v-if="hasWin32Executable(game.item)"
                      class="inline-flex items-center rounded-md bg-sky-500/15 text-sky-700 dark:text-sky-300 ring-1 ring-inset ring-sky-500/30 px-1.5 py-0.5 text-[11px] font-semibold leading-none"
                    >
                      win32
                    </span>
                    <span class="font-mono text-[11px] text-slate-400 dark:text-slate-500">
                      #{{ game.item.id }}
                    </span>
                  </div>

                  <!-- Prioritized Executable Preview Chips -->
                  <div
                    v-if="getSortedExecutablesPreview(game.item).length > 0"
                    class="mt-1.5 flex flex-wrap items-center gap-1"
                  >
                    <span
                      v-for="exe in getSortedExecutablesPreview(game.item).slice(0, 3)"
                      :key="exe.name"
                      class="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 font-mono text-[11px]"
                      :class="
                        exe.os === EXECUTABLE_OS.WINDOWS
                          ? 'bg-slate-100 dark:bg-slate-800 text-slate-700 dark:text-slate-200 border border-slate-200/80 dark:border-slate-700'
                          : 'bg-slate-50 dark:bg-slate-800/40 text-slate-400 dark:text-slate-500 border border-slate-200/50 dark:border-slate-800'
                      "
                    >
                      <span class="truncate max-w-[190px]">{{ exe.name }}</span>
                      <span
                        class="text-[10px] font-sans font-medium"
                        :class="
                          exe.os === EXECUTABLE_OS.WINDOWS
                            ? 'text-sky-600 dark:text-sky-400'
                            : 'text-slate-400 dark:text-slate-500'
                        "
                      >
                        {{ exe.os }}
                      </span>
                    </span>
                    <span
                      v-if="getSortedExecutablesPreview(game.item).length > 3"
                      class="text-[11px] text-slate-400 dark:text-slate-500 pl-0.5"
                    >
                      +{{ getSortedExecutablesPreview(game.item).length - 3 }} more
                    </span>
                  </div>
                </div>

                <!-- Highlighted + Add Button -->
                <button
                  type="button"
                  class="inline-flex h-8 shrink-0 items-center gap-1 rounded-lg px-3.5 text-xs font-semibold transition-colors"
                  :class="
                    isGameInList(game.item.id)
                      ? 'bg-emerald-500/10 text-emerald-700 dark:text-emerald-300 border border-emerald-500/25 hover:bg-emerald-500/15'
                      : 'bg-indigo-600 hover:bg-indigo-500 text-white shadow-2xs'
                  "
                  @mousedown.prevent
                  @click="addGameToList(game.item)"
                >
                  <template v-if="isGameInList(game.item.id)">
                    <span>✓ Added</span>
                  </template>
                  <template v-else>
                    <span class="text-sm leading-none">+</span>
                    <span>Add</span>
                  </template>
                </button>
              </div>
            </div>
          </div>

          <!-- Empty / Initial Search Prompt -->
          <div
            v-else
            class="px-4 py-5 text-center text-sm text-slate-500 dark:text-slate-400"
          >
            <template v-if="searchQuery.trim().length > 0">
              No matching Discord Verified games found for
              <span class="font-medium text-slate-700 dark:text-slate-200">"{{ searchQuery }}"</span>.
            </template>
            <template v-else>
              Type a game title above and click <strong class="text-indigo-600 dark:text-indigo-400">+ Add</strong> to add it to your list.
            </template>
          </div>
        </div>
      </div>
    </div>

    <!-- Two-Column Layout -->
    <div class="grid grid-cols-1 items-stretch gap-5 md:grid-cols-2">
      <!-- Left Column: Selected Games List -->
      <section
        aria-labelledby="games-list-heading"
        class="flex h-full min-h-[420px] flex-col rounded-xl border border-slate-200/80 bg-white p-4 shadow-2xs dark:border-dc-border dark:bg-dc-card"
      >
        <div class="flex items-center justify-between gap-2 mb-3">
          <div class="flex items-center gap-2">
            <h2 id="games-list-heading" class="text-base font-semibold text-slate-900 dark:text-slate-100">
              Games
            </h2>
            <span
              v-if="gameList.length > 0"
              class="inline-flex items-center justify-center rounded-full bg-slate-100 dark:bg-slate-800 px-2 py-0.5 text-xs font-medium text-slate-600 dark:text-slate-300"
            >
              {{ gameList.length }}
            </span>
          </div>

          <!-- Left-Panel + Add Trigger -->
          <button
            type="button"
            class="inline-flex h-8 items-center gap-1 rounded-lg bg-indigo-600 px-3 text-xs font-semibold text-white shadow-2xs transition-colors hover:bg-indigo-500"
            @click="focusSearchInput()"
          >
            <span class="text-sm leading-none">+</span>
            <span>Add</span>
          </button>
        </div>

        <!-- Empty State -->
        <div
          v-if="gameList.length === 0"
          class="rounded-lg border border-dashed border-slate-200 dark:border-slate-800 px-4 py-8 text-center"
        >
          <p class="text-sm font-medium text-slate-700 dark:text-slate-300">No games added yet</p>
          <p class="text-xs text-slate-500 dark:text-slate-400 mt-1">
            Search for any Discord Verified game above and click + Add.
          </p>
          <button
            type="button"
            class="mt-3 inline-flex h-8 items-center gap-1 rounded-lg bg-indigo-50 px-3 text-xs font-semibold text-indigo-700 transition-colors hover:bg-indigo-100 dark:bg-indigo-500/15 dark:text-indigo-300 dark:hover:bg-indigo-500/25"
            @click="focusSearchInput()"
          >
            <span>+ Search & Add Game</span>
          </button>
        </div>

        <!-- Multi-Game List -->
        <div v-else class="max-h-[58vh] flex-1 space-y-2 overflow-y-auto pr-0.5">
          <div
            v-for="game in gameList"
            :key="game.uid || game.id"
            role="button"
            tabindex="0"
            class="group rounded-lg border p-3 transition-all duration-150"
            :class="
              selectedGame?.uid === game.uid
                ? 'border-indigo-500/70 bg-indigo-50/50 dark:border-indigo-400/60 dark:bg-indigo-500/10 ring-1 ring-indigo-500/20'
                : 'border-slate-200/80 dark:border-slate-800 hover:border-slate-300 dark:hover:border-slate-700 hover:bg-slate-50/80 dark:hover:bg-slate-800/40'
            "
            @click="selectGame(game)"
            @keydown.enter.self="selectGame(game)"
            @keydown.space.prevent.self="selectGame(game)"
          >
            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center gap-1.5 min-w-0">
                <span class="text-sm font-semibold text-slate-900 dark:text-slate-100 truncate">
                  {{ game.name }}
                </span>
                <span class="relative inline-flex items-center shrink-0" title="Discord Verified">
                  <span
                    class="w-2 h-2 bg-white absolute rounded-full"
                    style="left: 50%; top: 50%; transform: translate(-50%, -50%)"
                  />
                  <IconVerified class="w-4.5 h-4.5 text-indigo-500 dark:text-indigo-400 relative" />
                </span>
              </div>

              <button
                v-if="!game.is_running"
                type="button"
                class="shrink-0 rounded-md px-2 py-1 text-xs font-medium text-slate-400 hover:text-rose-600 hover:bg-rose-50 dark:hover:text-rose-400 dark:hover:bg-rose-500/10 transition-colors"
                @click.stop="removeGameFromList(game)"
              >
                Remove
              </button>
            </div>

            <!-- Badges Row: win32 priority + Running status -->
            <div class="mt-2 flex items-center gap-2 flex-wrap">
              <span
                v-if="hasWin32Executable(game)"
                class="inline-flex items-center rounded-md bg-sky-500/15 text-sky-700 dark:text-sky-300 ring-1 ring-inset ring-sky-500/30 px-1.5 py-0.5 text-[11px] font-semibold leading-none"
              >
                win32
              </span>
              <span
                v-else
                class="inline-flex items-center rounded-md bg-slate-100 dark:bg-slate-800 text-slate-500 dark:text-slate-400 px-1.5 py-0.5 text-[11px] font-medium leading-none"
              >
                {{ game.executables[0]?.os || 'other' }}
              </span>

              <span
                v-if="game.is_running"
                class="inline-flex items-center gap-1.5 rounded-full bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 px-2 py-0.5 text-[11px] font-semibold leading-none"
              >
                <span class="h-1.5 w-1.5 rounded-full bg-emerald-500 animate-pulse" />
                Running
              </span>
            </div>
          </div>
        </div>
      </section>

      <!-- Right Column: Game Actions -->
      <section
        :key="forceRerenderKey"
        aria-labelledby="game-actions-heading"
        class="flex h-full min-h-[420px] flex-col rounded-xl border border-slate-200/80 bg-white p-4 shadow-2xs dark:border-dc-border dark:bg-dc-card"
      >
        <h2 id="game-actions-heading" class="text-base font-semibold text-slate-900 dark:text-slate-100 mb-3">
          Game Actions
        </h2>

        <div v-if="!selectedGame" class="rounded-lg border border-dashed border-slate-200 dark:border-slate-800 px-4 py-6 text-center text-sm text-slate-500 dark:text-slate-400">
          Select a game on the left to view its executables and launch it.
        </div>

        <div v-else class="flex-1 space-y-4">
          <!-- Selected Game Summary -->
          <div class="rounded-lg bg-slate-50 dark:bg-slate-950/50 border border-slate-200/70 dark:border-slate-800 p-3">
            <div class="flex items-start justify-between gap-2">
              <div class="font-semibold text-sm text-slate-900 dark:text-slate-100">
                {{ selectedGame.name }}
              </div>
              <span class="shrink-0 font-mono text-[11px] rounded-md bg-slate-200/70 dark:bg-slate-800 px-2 py-0.5 text-slate-600 dark:text-slate-400">
                ID: {{ selectedGame.id }}
              </span>
            </div>

            <div
              v-if="selectedGame.aliases && selectedGame.aliases.length > 0"
              class="mt-2 flex flex-wrap items-center gap-1"
            >
              <span class="text-[11px] text-slate-400 dark:text-slate-500 mr-0.5">Aliases:</span>
              <span
                v-for="alias in selectedGame.aliases"
                :key="alias"
                class="font-mono text-[11px] rounded-md bg-white dark:bg-slate-900 border border-slate-200/80 dark:border-slate-800 px-1.5 py-0.5 text-slate-600 dark:text-slate-300"
              >
                {{ alias }}
              </span>
            </div>
          </div>

          <!-- Inline Action Error Banner -->
          <div
            v-if="homeActionError"
            class="rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-xs text-rose-700 dark:text-rose-300"
          >
            {{ homeActionError }}
          </div>

          <!-- Core Executables Launcher -->
          <GameExecutables
            :game="selectedGame"
            @play="playGame"
            @stop="stopPlaying"
            @install_and_play="installAndPlay"
          />

          <!-- Secondary Experimental RPC Action -->
          <div v-if="settings.showExperimentalTools" class="pt-1">
            <button
              type="button"
              class="w-full py-2 px-3 rounded-lg text-xs font-medium border transition-colors"
              :class="
                isConnecting || isConnectedToRPC
                  ? 'border-rose-500/40 bg-rose-500/10 text-rose-700 dark:text-rose-300 hover:bg-rose-500/15'
                  : 'border-slate-200 dark:border-slate-700 bg-slate-50 hover:bg-slate-100 dark:bg-slate-800/70 dark:hover:bg-slate-800 text-slate-700 dark:text-slate-200'
              "
              @click="handleTestRPC(selectedGame)"
            >
              {{ isConnecting || isConnectedToRPC ? 'Disconnect Discord Gateway' : 'Test RPC (Experimental)' }}
            </button>
          </div>
        </div>

        <!-- Clean Status Footer Card -->
        <div class="mt-auto flex items-center justify-between gap-2 border-t border-slate-200/80 pt-3.5 text-xs dark:border-dc-border">
          <span class="font-medium text-slate-500 dark:text-slate-400">Status</span>
          <div
            v-if="currentlyPlaying"
            class="inline-flex items-center gap-1.5 rounded-full bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 px-2.5 py-1 font-semibold truncate max-w-[75%]"
          >
            <span class="h-2 w-2 rounded-full bg-emerald-500 animate-pulse shrink-0" />
            <span class="truncate">
              Playing {{ gameList.find((g) => g.id === currentlyPlaying)?.name }}
            </span>
          </div>
          <span
            v-else
            class="inline-flex items-center gap-1.5 rounded-full bg-slate-100 dark:bg-slate-800 text-slate-600 dark:text-slate-400 px-2.5 py-1 font-medium"
          >
            <span class="h-1.5 w-1.5 rounded-full bg-slate-400 dark:bg-slate-500" />
            Idle
          </span>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
@reference "../theme/style.css";

.dialogStyle::backdrop {
  @apply bg-slate-950/65 backdrop-blur-xs;
}
</style>
