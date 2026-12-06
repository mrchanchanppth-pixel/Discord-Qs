import type { Game } from '@/types/types';
import { createSharedComposable, tryOnMounted, useAsyncState } from '@vueuse/core';
import { ref, watch } from 'vue';
import { message } from '@tauri-apps/plugin-dialog';
import { invoke } from '@tauri-apps/api/core';
import { useGlobalState } from './app-state';

function createFetchGameList() {
  const { addLog } = useGlobalState();

  function decodeIpcPayload(raw: unknown): Game[] | unknown[] | undefined {
    if (raw instanceof ArrayBuffer) {
      return JSON.parse(new TextDecoder().decode(raw));
    }
    if (typeof raw === 'string') {
      return JSON.parse(raw);
    }
    return raw as Game[] | unknown[] | undefined;
  }

  async function fetchGameListGHMirror() {
    addLog('Fetching detectable game database from Discord v10 API...');
    const response = await invoke('fetch_gamelist_gh_mirror');
    return decodeIpcPayload(response);
  }

  async function fetchGameListFromDiscord() {
    addLog('Fetching detectable game database from Discord API...');
    const response = await invoke('fetch_gamelist_from_discord');
    return decodeIpcPayload(response);
  }

  const {
    state: gameListGHMirror,
    error: errorGH,
    isReady: isReadyGH,
    execute: executeGH,
    isLoading: isLoadingGH,
  } = useAsyncState<Game[] | unknown[] | undefined>(fetchGameListGHMirror, [], {
    immediate: false,
    resetOnExecute: true,
  });

  const {
    state: gameListFromDiscord,
    error: errorDiscord,
    isReady: isReadyDiscord,
    execute: executeDiscord,
    isLoading: isLoadingDiscord,
  } = useAsyncState(fetchGameListFromDiscord, [], {
    immediate: false,
    resetOnExecute: true,
  });

  const {
    state: bundledGameList,
    error: errorBundled,
    isReady: isReadyBundled,
    execute: executeBundled,
    isLoading: isLoadingBundled,
  } = useAsyncState(
    () => {
      const result = import('../assets/gamelist.json').then((res) => res.default as Game[]);
      addLog('Fetching bundled game list for fallback...');
      return result;
    },
    [],
    {
      immediate: false,
      resetOnExecute: true,
    }
  );

  const fetchError = ref<string | null>(null);
  const gameDB = ref<Game[]>([]);
  const allFetchDone = ref(false);

  function isValidGameList(data: unknown): data is Game[] {
    return (
      Array.isArray(data) &&
      data.length > 0 &&
      typeof data[0] === 'object' &&
      data[0] !== null &&
      'aliases' in data[0] &&
      'name' in data[0] &&
      'executables' in data[0]
    );
  }

  watch(
    () => isReadyGH.value,
    async (newVal) => {
      addLog('debug', 'isReadyGH: ' + newVal);
    }
  );

  watch(
    () => isReadyDiscord.value,
    async (newVal) => {
      addLog('debug', 'isReadyDiscord: ' + newVal);
    }
  );

  watch(
    () => isReadyBundled.value,
    async (newVal) => {
      addLog('debug', 'isReadyBundled: ' + newVal);
    }
  );

  let timeoutId: ReturnType<typeof setTimeout> | null = null;

  async function fetchGameList() {
    allFetchDone.value = false;
    fetchError.value = null;
    addLog('Fetching game list...');

    try {
      await Promise.all([executeGH(), executeBundled()]);
    } catch {
      addLog('error', 'Error executing fetch for GitHub mirror or bundled game list.');
    }

    if (errorGH.value) {
      fetchError.value = 'Error fetching game list from Discord v10 endpoint.';
      addLog('error', 'Error fetching game list from Discord v10 endpoint');
      await executeDiscord();
      if (errorDiscord.value) {
        fetchError.value = 'Error fetching game list from Discord.';
        addLog('error', 'Error fetching game list from Discord:');
        if (errorBundled.value) {
          fetchError.value = 'Error fetching bundled game list.';
          addLog('error', 'Error fetching bundled game list:');
        }
      } else {
        fetchError.value = null;
      }
    }

    if (errorBundled.value) {
      addLog('error', 'Error fetching bundled game list');
    }

    if (gameListGHMirror.value && isValidGameList(gameListGHMirror.value)) {
      gameDB.value = gameListGHMirror.value;
      addLog('Using game list from Discord v10 API. ' + gameListGHMirror.value.length + ' entries.');
    } else if (gameListFromDiscord.value && isValidGameList(gameListFromDiscord.value)) {
      gameDB.value = gameListFromDiscord.value;
      addLog('Using game list from Discord. ' + gameListFromDiscord.value.length + ' entries.');
    } else {
      addLog('Using bundled game list as fallback. ' + bundledGameList.value.length + ' entries.');
      gameDB.value = bundledGameList.value;
    }

    if (fetchError.value && typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
      try {
        await message('There was an error fetching the latest game list. ' + fetchError.value, {
          title: 'Game List Fetch Error',
          kind: 'error',
          okLabel: 'OK',
        });
      } catch {
        // Ignore dialog errors outside Tauri shell
      }
    }

    timeoutId = setTimeout(() => {
      allFetchDone.value = true;
    }, 1800);
  }

  watch(allFetchDone, (newVal) => {
    if (newVal && timeoutId) {
      clearTimeout(timeoutId);
    }
  });

  tryOnMounted(async () => {
    if (gameDB.value.length === 0) {
      await fetchGameList();
    }
  });

  return {
    gameListGHMirror,
    gameListFromDiscord,
    bundledGameList,
    fetchError,
    isReadyGH,
    isReadyDiscord,
    isReadyBundled,
    gameDB,
    fetchGameList,
    isLoadingGH,
    isLoadingDiscord,
    isLoadingBundled,
    allFetchDone,
  };
}

export const useFetchGameList = createSharedComposable(createFetchGameList);
