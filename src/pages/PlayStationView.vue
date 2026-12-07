<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, shallowRef, useTemplateRef, watch } from 'vue';
import { onClickOutside, refDebounced, useIntervalFn } from '@vueuse/core';
import { useFuse } from '@vueuse/integrations/useFuse';
import type { UseFuseOptions } from '@vueuse/integrations';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import Fuse from 'fuse.js';
import IconVerified from '@/components/IconVerified.vue';
import { useGlobalState } from '@/composables/app-state';
import { useFetchGameList } from '@/composables/fetch-gamelist';
import type { Game, Ps5SpoofStatus } from '@/types/types';
import { randomString } from '@/utils/random-string';

const SAVED_PS5_GAMES_KEY = 'dqc-ps5-games-v1';

const { gameDB, fetchGameList, isLoadingGH, isLoadingDiscord, isLoadingBundled } =
  useFetchGameList();

const {
  settings,
  hasDiscordToken,
  openSettings,
  refreshTokenStatus,
  addLog,
} = useGlobalState();

const isFetchingAny = computed(
  () => isLoadingGH.value || isLoadingDiscord.value || isLoadingBundled.value
);

function isTauriEnvironment(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

// Search & Custom App ID state
const searchInputRef = useTemplateRef<HTMLInputElement>('searchInputRef');
const searchContainerRef = useTemplateRef<HTMLElement>('searchContainerRef');
const searchQuery = shallowRef('');
const debouncedQuery = refDebounced(searchQuery, 200);
const searchResultsIsOpen = ref(false);
const isOnSearchResults = ref(false);

const showCustomIdForm = ref(false);
const customGameName = ref('');
const customAppId = ref('');
const customFormError = ref<string | null>(null);

onClickOutside(searchContainerRef, () => {
  searchResultsIsOpen.value = false;
});

const COPYRIGHT_SYMBOL = '\u00A9';
const TRADEMARK_SYMBOL = '\u2122';
const REGISTERED_SYMBOL = '\u00AE';
const ignoredSymbolsRegex = new RegExp(
  `[${[COPYRIGHT_SYMBOL, TRADEMARK_SYMBOL, REGISTERED_SYMBOL].join('')}]`,
  'g'
);

const fuseOptions = computed<UseFuseOptions<Game>>(() => ({
  fuseOptions: {
    keys: [
      { name: 'name', weight: 0.65 },
      { name: 'aliases', weight: 0.25 },
      { name: 'id', weight: 0.1 },
    ],
    getFn: (obj: unknown, keyPath: string[] | string) => {
      const value = Fuse.config.getFn(obj, keyPath);
      return typeof value === 'string' ? value.replace(ignoredSymbolsRegex, '') : value;
    },
    isCaseSensitive: false,
    threshold: 0.42,
    includeScore: true,
    includeMatches: false,
  },
  resultLimit: 24,
  matchAllWhenSearchEmpty: false,
}));

const { results: rawSearchResults } = useFuse(debouncedQuery, gameDB, fuseOptions);

function hasPlayStationSku(game: Game): boolean {
  return (
    game.third_party_skus?.some(
      (sku) => sku.distributor?.toLowerCase() === 'playstation'
    ) ?? false
  );
}

const searchResults = computed(() => {
  const q = debouncedQuery.value.trim();
  if (!q) return [];

  // Also check exact Application ID match in official DB
  const exactIdMatch = /^\d{10,22}$/.test(q)
    ? gameDB.value.find((g) => g.id === q)
    : undefined;

  const list = [...rawSearchResults.value].sort((a, b) => {
    const scoreDiff = (a.score ?? 1) - (b.score ?? 1);
    // Keep very close matches sorted with PlayStation SKU titles slightly favored
    if (Math.abs(scoreDiff) < 0.08) {
      const aPs = hasPlayStationSku(a.item) ? 0 : 1;
      const bPs = hasPlayStationSku(b.item) ? 0 : 1;
      if (aPs !== bPs) return aPs - bPs;
    }
    return scoreDiff;
  });

  if (exactIdMatch && !list.some((r) => r.item.id === exactIdMatch.id)) {
    list.unshift({ item: exactIdMatch, refIndex: 0, score: 0 });
  }

  return list.slice(0, 12);
});

const isNumericSearchQuery = computed(() => /^\d{15,22}$/.test(searchQuery.value.trim()));

// Pinned PS5 Games List
const ps5Games = ref<Game[]>([]);
const selectedGameUid = ref<string | null>(null);

const selectedGame = computed(() => {
  if (!selectedGameUid.value) return null;
  return ps5Games.value.find((g) => g.uid === selectedGameUid.value) || null;
});

const GAME_TITLE_ALIASES: Record<string, string> = {
  'gta vi': 'grand theft auto vi',
  'gta 6': 'grand theft auto vi',
  'grand theft auto 6': 'grand theft auto vi',
  'gta v': 'grand theft auto v',
  'gta 5': 'grand theft auto v',
  'grand theft auto 5': 'grand theft auto v',
};

const OFFICIAL_PS5_STARTER_GAMES: readonly Game[] = [
  {
    id: '1445160676522856458',
    name: 'Grand Theft Auto VI',
    executables: [],
    aliases: [],
    cover_image_hash: '0788ab1237f5801d9f72af6d34665327',
    icon_hash: '251322eb2a778edc62ecce8d791e3701',
    third_party_skus: [
      { distributor: 'playstation', id: 'PPSA01547_00' },
      { distributor: 'playstation', id: 'PPSA29660_00' },
      { distributor: 'playstation', id: 'PPSA38500_00' },
    ],
    is_custom: false,
  },
  {
    id: '1440131603887296535',
    name: 'ASTRO BOT',
    executables: [],
    aliases: ['Astro Bot'],
    cover_image_hash: '46dcf910cc031126955de3d5fb6a9cf5',
    icon_hash: '840e968de8ed1e85e3c2e297c5a8a41a',
    third_party_skus: [{ distributor: 'playstation', id: 'PPSA21564_00' }],
    is_custom: false,
  },
  {
    id: '1334583970095960095',
    name: "Marvel's Spider-Man 2",
    executables: [],
    aliases: [],
    cover_image_hash: 'bb325a72973e9eb34e54a5cfd1186ce0',
    icon_hash: 'db2f1c75c3311778623866350a465822',
    third_party_skus: [{ distributor: 'playstation', id: 'PPSA03016_00' }],
    is_custom: false,
  },
  {
    id: '1286371274003841115',
    name: 'God of War Ragnarök',
    executables: [],
    aliases: ['God of War Ragnarok'],
    cover_image_hash: 'fef3358559ec8b700b5a371da55b6726',
    icon_hash: 'aebc964fdd44eae09fe1f84705853c77',
    third_party_skus: [{ distributor: 'playstation', id: 'PPSA08329_00' }],
    is_custom: false,
  },
];

function normalizeGameTitle(name: string): string {
  const key = name
    .normalize('NFKD')
    .replace(/[\u2122\u00AE\u00A9]/g, '')
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, ' ')
    .trim();
  return GAME_TITLE_ALIASES[key] ?? key;
}

function findOfficialGame(entry: Pick<Game, 'id' | 'name'>): Game | undefined {
  const titleKey = normalizeGameTitle(entry.name);
  const catalogPool: readonly Game[] =
    gameDB.value.length > 0
      ? [...OFFICIAL_PS5_STARTER_GAMES, ...gameDB.value]
      : OFFICIAL_PS5_STARTER_GAMES;

  // Always force any GTA VI entry (regardless of stale custom ID) to resolve
  // to Discord's official detectable GTA VI entry immediately on startup/sync.
  if (titleKey === 'grand theft auto vi' || entry.id === '1445160676522856458') {
    const officialGta6 =
      gameDB.value.find((candidate) => candidate.id === '1445160676522856458') ??
      OFFICIAL_PS5_STARTER_GAMES[0];
    return officialGta6;
  }

  const byId = catalogPool.find((candidate) => candidate.id === entry.id);
  if (byId) return byId;

  if (!titleKey) return undefined;

  const candidates = catalogPool.filter((candidate) =>
    [candidate.name, ...(candidate.aliases ?? [])]
      .map(normalizeGameTitle)
      .includes(titleKey)
  );
  if (candidates.length === 0) return undefined;

  return [...candidates].sort((a, b) => {
    const psDiff = Number(hasPlayStationSku(b)) - Number(hasPlayStationSku(a));
    if (psDiff !== 0) return psDiff;
    const aExact = normalizeGameTitle(a.name) === titleKey ? 0 : 1;
    const bExact = normalizeGameTitle(b.name) === titleKey ? 0 : 1;
    return aExact - bExact;
  })[0];
}

function canonicalizePs5Game(game: Game): Game {
  const official = findOfficialGame(game);
  if (official) {
    return {
      ...official,
      uid: game.uid || randomString(),
      is_custom: false,
    };
  }

  return {
    uid: game.uid || randomString(),
    id: game.id.trim(),
    name: game.name.trim(),
    executables: game.executables || [],
    aliases: game.aliases || [],
    third_party_skus: game.third_party_skus || [],
    cover_image_hash: game.cover_image_hash,
    icon_hash: game.icon_hash,
    is_custom: game.is_custom ?? true,
  };
}

// Reconcile saved entries against the official Discord database and collapse
// duplicates by both Application ID and normalized title. This replaces stale
// custom GTA VI IDs with the official detectable ID without adding a second row.
function reconcilePs5Games(): void {
  if (ps5Games.value.length === 0) return;

  const previousSelectedUid = selectedGameUid.value;
  const previousSelected =
    ps5Games.value.find((game) => game.uid === previousSelectedUid) ?? null;
  const previousSelectedId = previousSelected?.id ?? null;
  const previousSelectedTitle = previousSelected
    ? normalizeGameTitle(previousSelected.name)
    : '';

  const resolved: Game[] = [];
  const byId = new Map<string, Game>();
  const byTitle = new Map<string, Game>();

  for (const saved of ps5Games.value) {
    const canonical = canonicalizePs5Game(saved);
    const titleKey = normalizeGameTitle(canonical.name);
    const duplicate =
      byId.get(canonical.id) ?? (titleKey ? byTitle.get(titleKey) : undefined);

    if (!duplicate) {
      resolved.push(canonical);
      byId.set(canonical.id, canonical);
      if (titleKey) byTitle.set(titleKey, canonical);
      continue;
    }

    // Keep the earliest UID so the current selection survives the merge, but
    // always prefer the verified official metadata and ID.
    if (!canonical.is_custom) {
      Object.assign(duplicate, canonical, { uid: duplicate.uid });
    } else {
      duplicate.cover_image_hash ||= canonical.cover_image_hash;
      duplicate.icon_hash ||= canonical.icon_hash;
      if (!duplicate.executables?.length) duplicate.executables = canonical.executables;
      if (!duplicate.third_party_skus?.length) {
        duplicate.third_party_skus = canonical.third_party_skus;
      }
    }

    byId.set(duplicate.id, duplicate);
    if (titleKey) byTitle.set(titleKey, duplicate);
  }

  ps5Games.value = resolved;

  let nextSelected = previousSelectedUid
    ? resolved.find((game) => game.uid === previousSelectedUid)
    : undefined;
  if (!nextSelected && previousSelectedId) {
    nextSelected = resolved.find((game) => game.id === previousSelectedId);
  }
  if (!nextSelected && previousSelectedTitle) {
    nextSelected = resolved.find(
      (game) => normalizeGameTitle(game.name) === previousSelectedTitle
    );
  }

  selectedGameUid.value = nextSelected?.uid ?? resolved[0]?.uid ?? null;
  syncPersistedPs5Games();
}

function syncPersistedPs5Games() {
  if (typeof localStorage === 'undefined') return;
  if (!settings.value.persistGames) {
    localStorage.removeItem(SAVED_PS5_GAMES_KEY);
    return;
  }
  try {
    localStorage.setItem(SAVED_PS5_GAMES_KEY, JSON.stringify(ps5Games.value));
  } catch {
    // Ignore storage quota errors
  }
}

watch(
  () => settings.value.persistGames,
  () => {
    syncPersistedPs5Games();
  }
);

watch(gameDB, () => {
  reconcilePs5Games();
});

function isGamePinned(appId: string): boolean {
  return ps5Games.value.some((g) => g.id === appId);
}

function focusSearch() {
  searchInputRef.value?.focus();
  searchResultsIsOpen.value = true;
}

function clearSearch() {
  searchQuery.value = '';
  searchInputRef.value?.focus();
  searchResultsIsOpen.value = true;
}

function handleSearchBlur() {
  setTimeout(() => {
    if (!isOnSearchResults.value) {
      searchResultsIsOpen.value = false;
    }
    isOnSearchResults.value = false;
  }, 180);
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

function pinGame(game: Game) {
  const canonical = canonicalizePs5Game(game);
  const titleKey = normalizeGameTitle(canonical.name);
  const previousSelection = selectedGameUid.value;
  const shouldSelect = settings.value.autoSelectOnAdd || !previousSelection;
  const existing = ps5Games.value.find(
    (candidate) =>
      candidate.id === canonical.id ||
      (titleKey !== '' && normalizeGameTitle(candidate.name) === titleKey)
  );

  if (existing) {
    Object.assign(existing, canonical, { uid: existing.uid });
    reconcilePs5Games();
  } else {
    ps5Games.value.push(canonical);
    reconcilePs5Games();
  }

  if (shouldSelect) {
    const pinned =
      ps5Games.value.find((candidate) => candidate.id === canonical.id) ??
      ps5Games.value.find(
        (candidate) =>
          titleKey !== '' && normalizeGameTitle(candidate.name) === titleKey
      );
    selectedGameUid.value = pinned?.uid ?? existing?.uid ?? null;
  }

  syncPersistedPs5Games();
  searchResultsIsOpen.value = false;
}

function openCustomFormWithId(prefillId?: string) {
  showCustomIdForm.value = true;
  customFormError.value = null;
  if (prefillId) {
    customAppId.value = prefillId;
  }
  searchResultsIsOpen.value = false;
}

function handleAddCustomGame() {
  customFormError.value = null;
  const cleanName = customGameName.value.trim();
  const cleanId = customAppId.value.trim();

  if (!cleanName) {
    customFormError.value = 'Enter a display name for the game.';
    return;
  }
  if (!/^\d{10,22}$/.test(cleanId)) {
    customFormError.value = 'Enter a valid numeric Discord Application ID (10–22 digits).';
    return;
  }

  pinGame({
    id: cleanId,
    name: cleanName,
    executables: [],
    is_custom: true,
  });

  customGameName.value = '';
  customAppId.value = '';
  showCustomIdForm.value = false;
}

function removePs5Game(game: Game) {
  if (isGameActivelySpoofing(game)) return;
  const uid = game.uid;
  ps5Games.value = ps5Games.value.filter((g) => g.uid !== uid);
  if (selectedGameUid.value === uid) {
    selectedGameUid.value = ps5Games.value[0]?.uid ?? null;
  }
  syncPersistedPs5Games();
}

function selectPs5Game(game: Game) {
  selectedGameUid.value = game.uid ?? null;
  searchResultsIsOpen.value = false;
}

// PS5 Gateway Spoof Status & Controls
const spoofStatus = ref<Ps5SpoofStatus>({
  state: 'disconnected',
  is_active: false,
  app_id: null,
  game_name: null,
  started_at_ms: null,
  username: null,
  error: null,
});

const actionError = ref<string | null>(null);
const isSubmittingAction = ref(false);
const nowMs = ref(Date.now());

useIntervalFn(() => {
  if (spoofStatus.value.is_active && spoofStatus.value.started_at_ms) {
    nowMs.value = Date.now();
  }
}, 1000);

const formattedElapsedTime = computed(() => {
  if (!spoofStatus.value.is_active || !spoofStatus.value.started_at_ms) {
    return '00:00:00';
  }
  const diffSec = Math.max(0, Math.floor((nowMs.value - spoofStatus.value.started_at_ms) / 1000));
  const hrs = Math.floor(diffSec / 3600);
  const mins = Math.floor((diffSec % 3600) / 60);
  const secs = diffSec % 60;
  return [hrs, mins, secs].map((n) => String(n).padStart(2, '0')).join(':');
});

function isGameActivelySpoofing(game: Game | null): boolean {
  if (!game || !spoofStatus.value.is_active) return false;
  return spoofStatus.value.app_id === game.id;
}

const gatewayBadge = computed(() => {
  switch (spoofStatus.value.state) {
    case 'connected':
      return {
        label: 'Connected',
        pill: 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 ring-1 ring-inset ring-emerald-500/30',
        dot: 'bg-emerald-500 animate-pulse',
      };
    case 'connecting':
      return {
        label: 'Connecting...',
        pill: 'bg-blue-500/15 text-blue-700 dark:text-blue-300 ring-1 ring-inset ring-blue-500/30',
        dot: 'bg-blue-500 animate-pulse',
      };
    case 'reconnecting':
      return {
        label: 'Reconnecting...',
        pill: 'bg-amber-500/15 text-amber-700 dark:text-amber-300 ring-1 ring-inset ring-amber-500/30',
        dot: 'bg-amber-500 animate-pulse',
      };
    case 'error':
      return {
        label: 'Gateway Error',
        pill: 'bg-rose-500/15 text-rose-700 dark:text-rose-300 ring-1 ring-inset ring-rose-500/30',
        dot: 'bg-rose-500',
      };
    default:
      return {
        label: 'Disconnected',
        pill: 'bg-slate-200/80 text-slate-600 dark:bg-slate-800 dark:text-slate-400',
        dot: 'bg-slate-400 dark:bg-slate-500',
      };
  }
});

// Keep the badge in sync even if a single Gateway event is missed while the
// panel is hidden or the window is backgrounded.
useIntervalFn(async () => {
  if (!isTauriEnvironment()) return;
  try {
    const current = await invoke<Ps5SpoofStatus>('get_ps5_spoof_status');
    if (current.is_active || spoofStatus.value.is_active) {
      spoofStatus.value = current;
      nowMs.value = Date.now();
    }
  } catch {
    // Ignore transient status errors; the event listener remains primary.
  }
}, 4000);

async function handleToggleSpoof(game: Game | null) {
  if (!game) return;
  actionError.value = null;

  if (isGameActivelySpoofing(game)) {
    await handleStopSpoof();
    return;
  }

  await refreshTokenStatus();
  if (!hasDiscordToken.value) {
    actionError.value =
      'No Discord User Token saved. Click "Set Token in Settings" to configure your token first.';
    return;
  }

  isSubmittingAction.value = true;
  try {
    if (isTauriEnvironment()) {
      const updated = await invoke<Ps5SpoofStatus>('start_ps5_spoof', {
        appId: game.id,
        gameName: game.name,
        coverImageHash: game.cover_image_hash ?? game.icon_hash ?? null,
      });
      spoofStatus.value = updated;
      nowMs.value = Date.now();
      addLog('info', `Started PS5 Gateway spoof for ${game.name} (${game.id})`);
    } else {
      // Browser preview simulation outside Tauri runtime
      spoofStatus.value = {
        state: 'connected',
        is_active: true,
        app_id: game.id,
        game_name: game.name,
        started_at_ms: Date.now(),
        username: 'preview_user',
        error: null,
      };
      nowMs.value = Date.now();
    }
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    actionError.value = msg;
    addLog('error', `PS5 Spoof failed: ${msg}`);
  } finally {
    isSubmittingAction.value = false;
  }
}

async function handleStopSpoof() {
  actionError.value = null;
  isSubmittingAction.value = true;
  try {
    if (isTauriEnvironment()) {
      const stopped = await invoke<Ps5SpoofStatus>('stop_ps5_spoof');
      spoofStatus.value = stopped;
      addLog('info', 'Stopped PS5 Gateway spoof');
    } else {
      spoofStatus.value = {
        state: 'disconnected',
        is_active: false,
        app_id: null,
        game_name: null,
        started_at_ms: null,
        username: null,
        error: null,
      };
    }
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    actionError.value = msg;
  } finally {
    isSubmittingAction.value = false;
  }
}

let unlistenSpoofStatus: UnlistenFn | null = null;

onMounted(async () => {
  // Hydrate pinned PS5 games (or seed official starter titles on first launch)
  if (typeof localStorage !== 'undefined') {
    try {
      const raw = localStorage.getItem(SAVED_PS5_GAMES_KEY);
      if (raw !== null && settings.value.persistGames) {
        const parsed = JSON.parse(raw);
        if (Array.isArray(parsed)) {
          ps5Games.value = parsed.map((g: Game) =>
            canonicalizePs5Game({
              ...g,
              uid: g.uid || randomString(),
            })
          );
          selectedGameUid.value = ps5Games.value[0]?.uid ?? null;
        }
      } else if (raw === null) {
        ps5Games.value = OFFICIAL_PS5_STARTER_GAMES.map((g) => ({
          ...g,
          uid: randomString(),
          executables: [...g.executables],
          aliases: [...(g.aliases ?? [])],
          third_party_skus: [...(g.third_party_skus ?? [])],
          is_custom: false,
        }));
        selectedGameUid.value = ps5Games.value[0]?.uid ?? null;
        syncPersistedPs5Games();
      }
    } catch {
      // Ignore invalid JSON
    }
  }

  await refreshTokenStatus();

  // Fold any stale custom entries into the official database rows now that
  // the saved list is hydrated and the shared game DB may already be cached.
  reconcilePs5Games();

  if (isTauriEnvironment()) {
    try {
      const current = await invoke<Ps5SpoofStatus>('get_ps5_spoof_status');
      spoofStatus.value = current;
      nowMs.value = Date.now();
    } catch {
      // Ignore if unavailable
    }

    try {
      unlistenSpoofStatus = await listen<Ps5SpoofStatus>('ps5_spoof_status', (event) => {
        spoofStatus.value = event.payload;
        nowMs.value = Date.now();
        if (event.payload.state === 'error' && event.payload.error) {
          addLog('error', `PS5 Gateway: ${event.payload.error}`);
        } else if (event.payload.state === 'connected') {
          addLog(
            'info',
            `PS5 Gateway connected${event.payload.username ? ` as @${event.payload.username}` : ''}`
          );
        }
      });
    } catch {
      // Ignore listener setup outside Tauri shell
    }
  }
});

onUnmounted(() => {
  if (unlistenSpoofStatus) {
    unlistenSpoofStatus();
    unlistenSpoofStatus = null;
  }
});
</script>

<template>
  <div class="w-full px-4 py-5 sm:px-6 lg:px-8">
    <!-- Two-Column Layout Mirroring HomeView -->
    <div class="grid grid-cols-1 items-stretch gap-5 md:grid-cols-2">
      <!-- Left Column: Search + Custom App ID + Pinned PS5 Games -->
      <section
        aria-labelledby="ps5-games-heading"
        class="flex h-full min-h-[440px] flex-col rounded-xl border border-slate-200/80 bg-white p-4 shadow-2xs dark:border-dc-border dark:bg-dc-card"
      >
        <!-- Panel Header -->
        <div class="flex items-center justify-between gap-2 mb-3">
          <div class="flex items-center gap-2">
            <h2 id="ps5-games-heading" class="text-base font-semibold text-slate-900 dark:text-slate-100">
              PS5 Games
            </h2>
            <span
              v-if="ps5Games.length > 0"
              class="inline-flex items-center justify-center rounded-full bg-slate-100 dark:bg-slate-800 px-2 py-0.5 text-xs font-medium text-slate-600 dark:text-slate-300"
            >
              {{ ps5Games.length }}
            </span>
          </div>

          <button
            type="button"
            class="inline-flex h-8 items-center gap-1 rounded-lg px-3 text-xs font-semibold transition-colors"
            :class="
              showCustomIdForm
                ? 'bg-slate-200 text-slate-800 dark:bg-slate-800 dark:text-slate-200'
                : 'bg-blue-600 text-white shadow-2xs hover:bg-blue-500'
            "
            @click="showCustomIdForm = !showCustomIdForm"
          >
            <span>{{ showCustomIdForm ? 'Close Custom ID' : '+ Custom ID' }}</span>
          </button>
        </div>

        <!-- Search Official Discord Database -->
        <div ref="searchContainerRef" class="relative mb-3">
          <div class="relative flex items-center">
            <svg
              class="pointer-events-none absolute left-3 h-4 w-4 text-slate-400 dark:text-slate-500"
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
              aria-label="Search Discord game database for PS5 spoofing"
              placeholder="Search Discord games or paste App ID..."
              class="w-full h-10 pl-9 pr-24 text-sm bg-slate-50 dark:bg-slate-950/70 text-slate-900 dark:text-slate-100 placeholder:text-slate-400 dark:placeholder:text-slate-500 border border-slate-300/90 dark:border-slate-700/90 rounded-lg transition-colors focus:border-blue-500 dark:focus:border-blue-400"
              @focus="searchResultsIsOpen = true"
              @blur="handleSearchBlur"
              @keydown="handleSearchKeydown"
            />

            <div class="absolute right-1.5 flex items-center gap-1">
              <button
                v-if="searchQuery.length > 0"
                type="button"
                aria-label="Clear PS5 game search"
                class="rounded-md p-1 text-slate-400 hover:text-slate-700 hover:bg-slate-200/70 dark:hover:text-slate-200 dark:hover:bg-slate-800 transition-colors"
                @mousedown.prevent="clearSearch"
              >
                <svg class="h-3.5 w-3.5" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
                  <path
                    d="M6.28 5.22a.75.75 0 00-1.06 1.06L8.94 10l-3.72 3.72a.75.75 0 101.06 1.06L10 11.06l3.72 3.72a.75.75 0 101.06-1.06L11.06 10l3.72-3.72a.75.75 0 00-1.06-1.06L10 8.94 6.28 5.22z"
                  />
                </svg>
              </button>

              <button
                type="button"
                :disabled="isFetchingAny"
                title="Refresh official Discord game database"
                class="inline-flex h-8 items-center gap-1 rounded-lg bg-slate-200/70 px-2.5 text-[11px] font-medium text-slate-700 transition-colors hover:bg-slate-200 disabled:opacity-60 dark:bg-slate-800 dark:text-slate-200 dark:hover:bg-slate-700"
                @click="fetchGameList()"
              >
                <svg
                  class="h-3 w-3 text-slate-500 dark:text-slate-400"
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
                <span>Sync</span>
              </button>
            </div>
          </div>

          <!-- Search Results Dropdown -->
          <div
            v-if="searchResultsIsOpen"
            class="absolute z-40 mt-1.5 w-full rounded-xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-700 shadow-xl max-h-72 overflow-y-auto"
            @mousedown="isOnSearchResults = true"
          >
            <div v-if="searchResults.length > 0" class="divide-y divide-slate-100 dark:divide-slate-800">
              <div
                v-for="entry in searchResults"
                :key="entry.item.id"
                class="px-3 py-2.5 hover:bg-slate-50 dark:hover:bg-slate-800/60 transition-colors"
              >
                <div class="flex items-center justify-between gap-2.5">
                  <div class="min-w-0 flex-1">
                    <div class="flex items-center gap-1.5 flex-wrap">
                      <span class="text-sm font-semibold text-slate-900 dark:text-slate-100 truncate">
                        {{ entry.item.name }}
                      </span>
                      <span
                        v-if="hasPlayStationSku(entry.item)"
                        class="inline-flex items-center rounded-md bg-blue-500/15 text-blue-700 dark:text-blue-300 ring-1 ring-inset ring-blue-500/30 px-1.5 py-0.5 text-[10px] font-semibold leading-none"
                      >
                        PS5 / PSN
                      </span>
                    </div>
                    <div class="mt-0.5 font-mono text-[11px] text-slate-400 dark:text-slate-500">
                      ID: {{ entry.item.id }}
                    </div>
                  </div>

                  <button
                    type="button"
                    class="inline-flex h-8 shrink-0 items-center gap-1 rounded-lg px-3 text-xs font-semibold transition-colors"
                    :class="
                      isGamePinned(entry.item.id)
                        ? 'border border-emerald-500/25 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300'
                        : 'bg-blue-600 text-white shadow-2xs hover:bg-blue-500'
                    "
                    @mousedown.prevent
                    @click="pinGame(entry.item)"
                  >
                    <span v-if="isGamePinned(entry.item.id)">✓ Added</span>
                    <template v-else>
                      <span class="text-sm leading-none">+</span>
                      <span>Add</span>
                    </template>
                  </button>
                </div>
              </div>
            </div>

            <!-- Empty / Custom ID Quick Fallback -->
            <div v-else class="px-3.5 py-4 text-center text-xs text-slate-500 dark:text-slate-400 space-y-2">
              <template v-if="searchQuery.trim().length > 0">
                <p>
                  No official game matched
                  <span class="font-medium text-slate-700 dark:text-slate-200">"{{ searchQuery }}"</span>.
                </p>
                <button
                  type="button"
                  class="inline-flex h-8 items-center gap-1 rounded-lg bg-blue-50 px-3 text-xs font-semibold text-blue-700 transition-colors hover:bg-blue-100 dark:bg-blue-500/15 dark:text-blue-300 dark:hover:bg-blue-500/25"
                  @mousedown.prevent
                  @click="openCustomFormWithId(isNumericSearchQuery ? searchQuery.trim() : undefined)"
                >
                  + Add as Custom Application ID
                </button>
              </template>
              <template v-else>
                <p>
                  Search {{ gameDB.length.toLocaleString() }} Discord games by title, or use
                  <strong class="text-blue-600 dark:text-blue-400">+ Custom ID</strong>.
                </p>
              </template>
            </div>
          </div>
        </div>

        <!-- Custom Game / Application ID Direct Input Form -->
        <Transition
          enter-active-class="transition duration-150 ease-out"
          enter-from-class="opacity-0 -translate-y-1"
          enter-to-class="opacity-100 translate-y-0"
          leave-active-class="transition duration-120 ease-in"
          leave-from-class="opacity-100"
          leave-to-class="opacity-0"
        >
          <form
            v-if="showCustomIdForm"
            class="mb-3 rounded-lg border border-blue-500/25 bg-blue-50/40 dark:bg-blue-950/20 p-3 space-y-2.5"
            @submit.prevent="handleAddCustomGame"
          >
            <div class="text-xs font-semibold text-slate-800 dark:text-slate-200">
              Add Custom PS5 Game / Application ID
            </div>

            <div class="space-y-2">
              <div>
                <label for="custom-ps5-name" class="sr-only">Custom Game Name</label>
                <input
                  id="custom-ps5-name"
                  v-model="customGameName"
                  type="text"
                  placeholder="Game Name (e.g. Astro Bot)"
                  class="w-full h-9 px-2.5 text-xs bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 placeholder:text-slate-400 dark:placeholder:text-slate-500 border border-slate-300 dark:border-slate-700 rounded-lg"
                />
              </div>
              <div>
                <label for="custom-ps5-appid" class="sr-only">Discord Application ID</label>
                <input
                  id="custom-ps5-appid"
                  v-model="customAppId"
                  type="text"
                  inputmode="numeric"
                  placeholder="Application ID (e.g. 356875221078245376)"
                  class="w-full h-9 px-2.5 font-mono text-xs bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 placeholder:text-slate-400 dark:placeholder:text-slate-500 border border-slate-300 dark:border-slate-700 rounded-lg"
                />
              </div>
            </div>

            <p v-if="customFormError" class="text-xs text-rose-600 dark:text-rose-400">
              {{ customFormError }}
            </p>

            <div class="flex items-center justify-end gap-2">
              <button
                type="button"
                class="rounded-lg px-2.5 py-1 text-xs font-medium text-slate-500 hover:text-slate-800 dark:text-slate-400 dark:hover:text-slate-200"
                @click="showCustomIdForm = false"
              >
                Cancel
              </button>
              <button
                type="submit"
                class="h-8 rounded-lg bg-blue-600 px-3 text-xs font-semibold text-white shadow-2xs transition-colors hover:bg-blue-500"
              >
                + Pin Game
              </button>
            </div>
          </form>
        </Transition>

        <!-- Empty Pinned List -->
        <div
          v-if="ps5Games.length === 0"
          class="rounded-lg border border-dashed border-slate-200 dark:border-slate-800 px-4 py-7 text-center"
        >
          <p class="text-sm font-medium text-slate-700 dark:text-slate-300">No PS5 games pinned yet</p>
          <p class="text-xs text-slate-500 dark:text-slate-400 mt-1">
            Search the official game database above or enter a custom Application ID.
          </p>
          <div class="mt-3 flex items-center justify-center gap-2 flex-wrap">
            <button
              type="button"
              class="inline-flex h-8 items-center gap-1 rounded-lg bg-blue-50 px-3 text-xs font-semibold text-blue-700 transition-colors hover:bg-blue-100 dark:bg-blue-500/15 dark:text-blue-300 dark:hover:bg-blue-500/25"
              @click="focusSearch()"
            >
              + Search Official Games
            </button>
            <button
              type="button"
              class="inline-flex h-8 items-center gap-1 rounded-lg border border-slate-200 px-3 text-xs font-medium text-slate-600 transition-colors hover:bg-slate-100 dark:border-slate-700 dark:text-slate-300 dark:hover:bg-slate-800"
              @click="openCustomFormWithId()"
            >
              Custom App ID
            </button>
          </div>
        </div>

        <!-- Pinned PS5 Games List -->
        <div v-else class="max-h-[52vh] flex-1 space-y-2 overflow-y-auto pr-0.5">
          <div
            v-for="game in ps5Games"
            :key="game.uid || game.id"
            role="button"
            tabindex="0"
            class="rounded-lg border p-3 transition-all duration-150"
            :class="
              selectedGame?.uid === game.uid
                ? 'border-blue-500/70 bg-blue-50/50 dark:border-blue-400/60 dark:bg-blue-500/10 ring-1 ring-blue-500/20'
                : 'border-slate-200/80 dark:border-slate-800 hover:border-slate-300 dark:hover:border-slate-700 hover:bg-slate-50/80 dark:hover:bg-slate-800/40'
            "
            @click="selectPs5Game(game)"
            @keydown.enter.self="selectPs5Game(game)"
            @keydown.space.prevent.self="selectPs5Game(game)"
          >
            <div class="flex items-center justify-between gap-2">
              <div class="flex items-center gap-1.5 min-w-0">
                <span class="text-sm font-semibold text-slate-900 dark:text-slate-100 truncate">
                  {{ game.name }}
                </span>
                <span
                  v-if="!game.is_custom"
                  class="relative inline-flex items-center shrink-0"
                  title="Discord Verified"
                >
                  <span
                    class="w-2 h-2 bg-white absolute rounded-full"
                    style="left: 50%; top: 50%; transform: translate(-50%, -50%)"
                  />
                  <IconVerified class="w-4.5 h-4.5 text-blue-500 dark:text-blue-400 relative" />
                </span>
              </div>

              <button
                v-if="!isGameActivelySpoofing(game)"
                type="button"
                class="shrink-0 rounded-md px-2 py-1 text-xs font-medium text-slate-400 hover:text-rose-600 hover:bg-rose-50 dark:hover:text-rose-400 dark:hover:bg-rose-500/10 transition-colors"
                @click.stop="removePs5Game(game)"
              >
                Remove
              </button>
            </div>

            <div class="mt-2 flex items-center gap-2 flex-wrap">
              <span class="inline-flex items-center rounded-md bg-blue-500/15 text-blue-700 dark:text-blue-300 ring-1 ring-inset ring-blue-500/30 px-1.5 py-0.5 text-[11px] font-semibold leading-none">
                PS5
              </span>
              <span
                v-if="game.is_custom"
                class="inline-flex items-center rounded-md bg-slate-100 dark:bg-slate-800 text-slate-600 dark:text-slate-300 px-1.5 py-0.5 text-[11px] font-medium leading-none"
              >
                Custom ID
              </span>
              <span class="font-mono text-[11px] text-slate-400 dark:text-slate-500">
                #{{ game.id }}
              </span>

              <span
                v-if="isGameActivelySpoofing(game)"
                class="inline-flex items-center gap-1.5 rounded-full bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 px-2 py-0.5 text-[11px] font-semibold leading-none"
              >
                <span class="h-1.5 w-1.5 rounded-full bg-emerald-500 animate-pulse" />
                Playing on PS5
              </span>
            </div>
          </div>
        </div>
      </section>

      <!-- Right Column: PS5 Spoof Control Panel (Game Actions) -->
      <section
        aria-labelledby="ps5-actions-heading"
        class="flex h-full min-h-[440px] flex-col gap-4 rounded-xl border border-slate-200/80 bg-white p-4 shadow-2xs dark:border-dc-border dark:bg-dc-card"
      >
        <div class="flex items-center justify-between gap-2">
          <h2 id="ps5-actions-heading" class="text-base font-semibold text-slate-900 dark:text-slate-100">
            Game Actions
          </h2>
          <span class="inline-flex items-center gap-1.5 rounded-full bg-blue-500/15 text-blue-700 dark:text-blue-300 ring-1 ring-inset ring-blue-500/30 px-2.5 py-0.5 text-xs font-semibold">
            PlayStation 5
          </span>
        </div>

        <!-- Token Readiness Prompt if Token Not Set -->
        <div
          v-if="!hasDiscordToken"
          class="rounded-lg border border-amber-500/30 bg-amber-500/10 p-3 flex items-center justify-between gap-3"
        >
          <div class="text-xs text-amber-800 dark:text-amber-200 leading-relaxed">
            <strong class="font-semibold">Discord User Token not set.</strong> Save your token in Settings to authenticate with Discord Gateway.
          </div>
          <button
            type="button"
            class="h-8 shrink-0 rounded-lg bg-amber-600 px-3 text-xs font-semibold text-white transition-colors hover:bg-amber-500"
            @click="openSettings()"
          >
            Set Token in Settings
          </button>
        </div>

        <!-- Empty Game Selection -->
        <div
          v-if="!selectedGame"
          class="rounded-lg border border-dashed border-slate-200 dark:border-slate-800 px-4 py-6 text-center text-sm text-slate-500 dark:text-slate-400"
        >
          Select or pin a game on the left to start PlayStation 5 status spoofing.
        </div>

        <!-- Selected Game Details & Primary Start / Stop Spoof Button -->
        <div v-else class="space-y-3.5">
          <div class="rounded-lg bg-slate-50 dark:bg-slate-950/60 border border-slate-200/80 dark:border-slate-800 p-3.5 space-y-2.5">
            <div class="flex items-start justify-between gap-2">
              <div>
                <div class="text-xs font-medium text-slate-500 dark:text-slate-400">Selected Title</div>
                <div class="text-base font-semibold text-slate-900 dark:text-slate-100 mt-0.5">
                  {{ selectedGame.name }}
                </div>
              </div>
              <span
                class="shrink-0 inline-flex items-center rounded-md bg-blue-500/15 text-blue-700 dark:text-blue-300 ring-1 ring-inset ring-blue-500/30 px-2 py-0.5 text-xs font-semibold"
              >
                platform: ps5
              </span>
            </div>

            <div class="flex items-center justify-between gap-2 pt-2 border-t border-slate-200/70 dark:border-slate-800/80 text-xs">
              <span class="text-slate-500 dark:text-slate-400">Application ID</span>
              <span class="font-mono font-medium text-slate-700 dark:text-slate-200 bg-white dark:bg-slate-900 border border-slate-200/80 dark:border-slate-800 rounded-md px-2 py-0.5 select-all">
                {{ selectedGame.id }}
              </span>
            </div>
          </div>

          <!-- Action / Validation Error Banner -->
          <div
            v-if="actionError || (spoofStatus.state === 'error' && spoofStatus.error)"
            class="rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 py-2.5 text-xs text-rose-700 dark:text-rose-300"
          >
            {{ actionError || spoofStatus.error }}
          </div>

          <!-- Prominent Start PS5 Spoof / Stop Spoof Toggle Button -->
          <button
            type="button"
            :disabled="isSubmittingAction"
            class="w-full h-11 rounded-xl px-4 text-sm font-semibold text-white shadow-xs transition-colors inline-flex items-center justify-center gap-2 disabled:opacity-60"
            :class="
              isGameActivelySpoofing(selectedGame)
                ? 'bg-rose-600 hover:bg-rose-500'
                : 'bg-blue-600 hover:bg-blue-500'
            "
            @click="handleToggleSpoof(selectedGame)"
          >
            <template v-if="isGameActivelySpoofing(selectedGame)">
              <span class="h-2 w-2 rounded-xs bg-white" />
              <span>Stop Spoof</span>
            </template>
            <template v-else>
              <svg
                class="h-4.5 w-4.5"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                stroke-width="2"
                stroke-linecap="round"
                stroke-linejoin="round"
                aria-hidden="true"
              >
                <path d="M6 11h4M8 9v4" />
                <circle cx="15.5" cy="10.5" r="1" fill="currentColor" stroke="none" />
                <circle cx="17.5" cy="12.5" r="1" fill="currentColor" stroke="none" />
                <path d="M7.5 6.5h9a4.5 4.5 0 0 1 4.4 5.4l-.8 3.9a2.7 2.7 0 0 1-4.6 1.3l-1.6-1.6a1.5 1.5 0 0 0-1.1-.5h-1.6a1.5 1.5 0 0 0-1.1.5l-1.6 1.6a2.7 2.7 0 0 1-4.6-1.3l-.8-3.9A4.5 4.5 0 0 1 7.5 6.5Z" />
              </svg>
              <span>Start PS5 Spoof</span>
            </template>
          </button>
        </div>

        <!-- Live Gateway Connection Status Panel -->
        <div class="mt-auto space-y-2.5 rounded-xl border border-slate-200/80 bg-slate-50/70 p-3.5 dark:border-dc-border dark:bg-slate-950/50">
          <div class="flex items-center justify-between gap-2">
            <span class="text-xs font-semibold text-slate-700 dark:text-slate-300">
              Gateway Status
            </span>

            <span
              class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-semibold"
              :class="gatewayBadge.pill"
            >
              <span class="h-1.5 w-1.5 rounded-full" :class="gatewayBadge.dot" />
              {{ gatewayBadge.label }}
            </span>
          </div>

          <div class="grid grid-cols-2 gap-2 pt-1 text-xs">
            <div class="rounded-lg border border-slate-200/70 bg-white px-2.5 py-2 dark:border-dc-border dark:bg-dc-card">
              <div class="text-[11px] text-slate-400 dark:text-slate-500">Elapsed Time</div>
              <div class="mt-0.5 font-mono text-sm font-semibold text-slate-900 dark:text-slate-100">
                {{ formattedElapsedTime }}
              </div>
            </div>

            <div class="min-w-0 rounded-lg border border-slate-200/70 bg-white px-2.5 py-2 dark:border-dc-border dark:bg-dc-card">
              <div class="text-[11px] text-slate-400 dark:text-slate-500">Active Session</div>
              <div class="mt-0.5 truncate text-xs font-medium text-slate-800 dark:text-slate-200">
                <template v-if="spoofStatus.is_active && spoofStatus.game_name">
                  {{ spoofStatus.game_name }}
                </template>
                <template v-else>Idle</template>
              </div>
            </div>
          </div>

          <div
            v-if="spoofStatus.is_active && spoofStatus.username"
            class="flex items-center justify-between text-[11px] text-slate-500 dark:text-slate-400 pt-0.5"
          >
            <span>Authenticated as <strong class="text-slate-700 dark:text-slate-200">@{{ spoofStatus.username }}</strong></span>
            <button
              v-if="!selectedGame || selectedGame.id !== spoofStatus.app_id"
              type="button"
              class="text-rose-600 dark:text-rose-400 font-semibold hover:underline"
              @click="handleStopSpoof()"
            >
              Stop Spoof
            </button>
          </div>

          <p class="text-[11px] text-slate-400 dark:text-slate-500 leading-relaxed">
            Connects directly to Discord Gateway as PlayStation 5 — no GPU or local Discord app required.
          </p>
        </div>
      </section>
    </div>
  </div>
</template>
