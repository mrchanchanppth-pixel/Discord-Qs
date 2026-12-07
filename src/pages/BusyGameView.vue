<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { useIntervalFn } from '@vueuse/core';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { useGlobalState } from '@/composables/app-state';
import type {
  BadgeKitPresets,
  BadgeLevelingProgress,
  HoursTierPreset,
  HypeSquadHouseKey,
  HypeSquadStatus,
  VarietyTierPreset,
  VerifiedGameEntry,
} from '@/types/types';

type BusyUiMode = 'game_time' | 'game_variety' | 'streaming_time' | 'hypesquad';
type BadgePaletteTheme = 'purple' | 'orange' | 'teal' | 'blue' | 'neutral';

const VARIETY_STEP_SECONDS = 3;
const GAME_TIME_SPEED_MULTIPLIER = 4;

const DEFAULT_GAME_TIME_TIERS: readonly HoursTierPreset[] = [
  { tier: 1, name: 'Casual', hours: 1 },
  { tier: 2, name: 'Recreational', hours: 5 },
  { tier: 3, name: 'Dedicated', hours: 20 },
  { tier: 4, name: 'Committed', hours: 75 },
  { tier: 5, name: 'Serious', hours: 150 },
  { tier: 6, name: 'Devoted', hours: 300 },
  { tier: 7, name: 'Seasoned', hours: 500 },
  { tier: 8, name: 'Ironclad', hours: 1000 },
  { tier: 9, name: 'Unshakeable', hours: 2000 },
  { tier: 10, name: 'Eternal', hours: 5000 },
];

const DEFAULT_VARIETY_TIERS: readonly VarietyTierPreset[] = [
  { tier: 1, name: 'Sampler', games_required: 2 },
  { tier: 2, name: 'Dabbler', games_required: 5 },
  { tier: 3, name: 'Enthusiast', games_required: 10 },
  { tier: 4, name: 'Ranger', games_required: 15 },
  { tier: 5, name: 'Explorer', games_required: 20 },
  { tier: 6, name: 'Adventurer', games_required: 30 },
  { tier: 7, name: 'Voyager', games_required: 40 },
  { tier: 8, name: 'Maverick', games_required: 60 },
  { tier: 9, name: 'Polymath', games_required: 80 },
  { tier: 10, name: 'Universalist', games_required: 100 },
];

const DEFAULT_STREAMING_TIERS: readonly HoursTierPreset[] = [
  { tier: 1, name: 'Newcomer', hours: 1 },
  { tier: 2, name: 'Fledgling', hours: 5 },
  { tier: 3, name: 'Breakout', hours: 20 },
  { tier: 4, name: 'Standout', hours: 75 },
  { tier: 5, name: 'Trendsetter', hours: 150 },
  { tier: 6, name: 'Headliner', hours: 300 },
  { tier: 7, name: 'Star', hours: 500 },
  { tier: 8, name: 'Sensation', hours: 1000 },
  { tier: 9, name: 'Visionary', hours: 2000 },
  { tier: 10, name: 'Phenomenon', hours: 5000 },
];

const DEFAULT_4X_GAMES: readonly VerifiedGameEntry[] = [
  { app_id: '356875221078245376', name: 'Overwatch' },
  { app_id: '356875988589740042', name: 'Dota 2' },
  { app_id: '356877880938070016', name: 'Rocket League' },
  { app_id: '356876590342340608', name: 'Rainbow Six Siege' },
];

const UNIFIED_CONTROL_CLASSES =
  'w-full h-10 px-3 text-sm bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 placeholder:text-slate-400 dark:placeholder:text-slate-500 border border-slate-300/90 dark:border-slate-700/90 rounded-lg transition-colors focus:border-blue-500 dark:focus:border-blue-400';

const UNIFIED_LABEL_CLASSES = 'block text-xs font-semibold text-slate-700 dark:text-slate-300';

function isTauriEnvironment(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

const { hasDiscordToken, openSettings, refreshTokenStatus, addLog } = useGlobalState();

// Presets hydrated from Rust backend (with exact built-in defaults ready immediately)
const gameTimeTiers = ref<HoursTierPreset[]>([...DEFAULT_GAME_TIME_TIERS]);
const varietyTiers = ref<VarietyTierPreset[]>([...DEFAULT_VARIETY_TIERS]);
const streamingTiers = ref<HoursTierPreset[]>([...DEFAULT_STREAMING_TIERS]);
const default4xGames = ref<VerifiedGameEntry[]>([...DEFAULT_4X_GAMES]);

// Mode & Tier / Custom Input Selection State
const selectedMode = ref<BusyUiMode>('game_time');

const gameTimeSelection = ref<string>('tier:3');
const gameTimeCustomHours = ref<string | number>('');

const varietySelection = ref<string>('tier:5');

const streamingSelection = ref<string>('tier:2');
const streamingCustomHours = ref<string | number>('');

// HypeSquad State & Live Hover/Focus Emblem Preview
const hypesquadStatus = ref<HypeSquadStatus>({
  house: 'none',
  house_id: null,
  house_name: 'None',
  username: null,
});
const previewHypesquadHouse = ref<HypeSquadHouseKey>('bravery');
const isUpdatingHypesquad = ref<HypeSquadHouseKey | null>(null);
const hypesquadFeedback = ref<{ type: 'success' | 'error'; message: string } | null>(null);

// Live Leveling Progress State
function createIdleProgress(): BadgeLevelingProgress {
  return {
    mode: null,
    state: 'idle',
    is_active: false,
    current_step: 0,
    total_steps: 0,
    current_label: null,
    active_app_ids: [],
    elapsed_seconds: 0,
    target_seconds: 0,
    effective_elapsed_seconds: 0,
    target_effective_seconds: 0,
    multiplier: 1,
    percentage: 0,
    tier: null,
    tier_name: null,
    target_hours: null,
    started_at_ms: null,
    username: null,
    error: null,
  };
}

const levelingProgress = ref<BadgeLevelingProgress>(createIdleProgress());
const actionError = ref<string | null>(null);
const isSubmittingAction = ref(false);

const modeCards = computed(() => [
  {
    id: 'game_time' as const,
    title: 'Game Time (4x Speed)',
    subtitle: 'Spoofs 4 simultaneous verified PC titles',
    badge: '4x Speed',
    isRunning: levelingProgress.value.is_active && levelingProgress.value.mode === 'game_time',
  },
  {
    id: 'game_variety' as const,
    title: 'Game Variety',
    subtitle: 'Cycles unique verified PC game IDs (3s / game)',
    badge: '3s Cycle',
    isRunning: levelingProgress.value.is_active && levelingProgress.value.mode === 'game_variety',
  },
  {
    id: 'streaming_time' as const,
    title: 'Streaming Time',
    subtitle: 'Discord Gateway type: 1 Streaming presence',
    badge: 'Live Stream',
    isRunning:
      levelingProgress.value.is_active && levelingProgress.value.mode === 'streaming_time',
  },
  {
    id: 'hypesquad' as const,
    title: 'HypeSquad House',
    subtitle: 'Switch Bravery, Brilliance, Balance, or remove',
    badge: 'Instant',
    isRunning: false,
  },
]);

// Keep custom inputs & tier dropdowns smoothly synchronized
function normalizeHoursText(val: string | number | null | undefined): string {
  return String(val ?? '').trim();
}

function handleGameTimeSelectChange() {
  actionError.value = null;
  if (gameTimeSelection.value !== 'custom') {
    gameTimeCustomHours.value = '';
  } else if (!normalizeHoursText(gameTimeCustomHours.value)) {
    gameTimeCustomHours.value = '2';
  }
}

function handleGameTimeCustomInput() {
  actionError.value = null;
  if (normalizeHoursText(gameTimeCustomHours.value).length > 0) {
    gameTimeSelection.value = 'custom';
  } else {
    gameTimeSelection.value = 'tier:1';
  }
}

function handleStreamingSelectChange() {
  actionError.value = null;
  if (streamingSelection.value !== 'custom') {
    streamingCustomHours.value = '';
  } else if (!normalizeHoursText(streamingCustomHours.value)) {
    streamingCustomHours.value = '2';
  }
}

function handleStreamingCustomInput() {
  actionError.value = null;
  if (normalizeHoursText(streamingCustomHours.value).length > 0) {
    streamingSelection.value = 'custom';
  } else {
    streamingSelection.value = 'tier:1';
  }
}

// Variety dropdown options (Tiers 1–10 + 25 Verified Games batch preset sorted by game count)
interface VarietyOption {
  key: string;
  label: string;
  summaryTarget: string;
  gamesCount: number;
  tier: number | null;
  tierName: string;
}

const varietyOptions = computed<VarietyOption[]>(() => {
  const opts: VarietyOption[] = varietyTiers.value.map((t) => ({
    key: `tier:${t.tier}`,
    label: `Tier ${t.tier} — ${t.name} (${t.games_required} Games)`,
    summaryTarget: `Tier ${t.tier} — ${t.name} (${t.games_required} Games)`,
    gamesCount: t.games_required,
    tier: t.tier,
    tierName: t.name,
  }));

  if (!opts.some((o) => o.gamesCount === 25)) {
    opts.push({
      key: 'batch:25',
      label: 'Batch Preset — 25 Verified Games',
      summaryTarget: '25 Verified Games (Batch Preset)',
      gamesCount: 25,
      tier: 5,
      tierName: 'Explorer+',
    });
  }

  return opts.sort((a, b) => a.gamesCount - b.gamesCount);
});

// Resolved target parameters & real-time estimations
function parsePositiveHours(raw: string | number | null | undefined): number | null {
  const text = normalizeHoursText(raw);
  if (!text) return null;
  const num = Number(text);
  if (!Number.isFinite(num) || num <= 0 || num > 10000) {
    return null;
  }
  return num;
}

function formatHoursLabel(hours: number): string {
  return Number.isInteger(hours) ? `${hours.toLocaleString()}h` : `${hours}h`;
}

function formatDurationHuman(totalSeconds: number): string {
  const safe = Math.max(1, Math.ceil(totalSeconds));
  if (safe < 60) {
    return `${safe}s`;
  }
  const hrs = Math.floor(safe / 3600);
  const mins = Math.floor((safe % 3600) / 60);
  const secs = safe % 60;

  if (hrs === 0) {
    return secs > 0 ? `${mins}m ${String(secs).padStart(2, '0')}s` : `${mins}m 00s`;
  }
  return `${hrs.toLocaleString()}h ${String(mins).padStart(2, '0')}m`;
}

function formatClockHhMmSs(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds));
  const hrs = Math.floor(safe / 3600);
  const mins = Math.floor((safe % 3600) / 60);
  const secs = safe % 60;
  return [hrs, mins, secs].map((n) => String(n).padStart(2, '0')).join(':');
}

function matchTierForHours(
  hours: number,
  ladder: readonly HoursTierPreset[]
): HoursTierPreset | null {
  let matched: HoursTierPreset | null = null;
  for (const t of ladder) {
    if (hours >= t.hours) {
      matched = t;
    }
  }
  return matched;
}

const resolvedGameTimeTarget = computed(() => {
  if (gameTimeSelection.value === 'custom') {
    const custom = parsePositiveHours(gameTimeCustomHours.value);
    if (custom === null) {
      return {
        valid: false,
        tier: null as number | null,
        visualTier: 1,
        tierName: 'Custom',
        hours: 0,
        targetLabel: 'Enter valid custom hours (> 0)',
        realSeconds: 0,
      };
    }
    const matched = matchTierForHours(custom, gameTimeTiers.value);
    const realSeconds = Math.ceil((custom * 3600) / GAME_TIME_SPEED_MULTIPLIER);
    return {
      valid: true,
      tier: null as number | null,
      visualTier: matched?.tier ?? 1,
      tierName: matched ? `${matched.name} Milestone` : 'Custom Session',
      hours: custom,
      targetLabel: `Custom Target (${formatHoursLabel(custom)})`,
      realSeconds,
    };
  }

  const tierNum = Number(gameTimeSelection.value.replace('tier:', '')) || 1;
  const found =
    gameTimeTiers.value.find((t) => t.tier === tierNum) ?? DEFAULT_GAME_TIME_TIERS[0];
  const realSeconds = Math.ceil((found.hours * 3600) / GAME_TIME_SPEED_MULTIPLIER);
  return {
    valid: true,
    tier: found.tier,
    visualTier: found.tier,
    tierName: found.name,
    hours: found.hours,
    targetLabel: `Tier ${found.tier} — ${found.name} (${formatHoursLabel(found.hours)})`,
    realSeconds,
  };
});

const resolvedVarietyTarget = computed(() => {
  const found =
    varietyOptions.value.find((o) => o.key === varietySelection.value) ?? varietyOptions.value[4];
  const count = found?.gamesCount ?? 20;
  return {
    valid: true,
    gamesCount: count,
    visualTier: found?.tier ?? 5,
    tierName: found?.tierName ?? 'Explorer',
    targetLabel: found?.summaryTarget ?? `${count} Verified Games`,
    realSeconds: count * VARIETY_STEP_SECONDS,
  };
});

const resolvedStreamingTarget = computed(() => {
  if (streamingSelection.value === 'custom') {
    const custom = parsePositiveHours(streamingCustomHours.value);
    if (custom === null) {
      return {
        valid: false,
        tier: null as number | null,
        visualTier: 1,
        tierName: 'Custom',
        hours: 0,
        targetLabel: 'Enter valid custom hours (> 0)',
        realSeconds: 0,
      };
    }
    const matched = matchTierForHours(custom, streamingTiers.value);
    return {
      valid: true,
      tier: null as number | null,
      visualTier: matched?.tier ?? 1,
      tierName: matched ? `${matched.name} Milestone` : 'Custom Stream',
      hours: custom,
      targetLabel: `Custom Target (${formatHoursLabel(custom)})`,
      realSeconds: Math.round(custom * 3600),
    };
  }

  const tierNum = Number(streamingSelection.value.replace('tier:', '')) || 1;
  const found =
    streamingTiers.value.find((t) => t.tier === tierNum) ?? DEFAULT_STREAMING_TIERS[0];
  return {
    valid: true,
    tier: found.tier,
    visualTier: found.tier,
    tierName: found.name,
    hours: found.hours,
    targetLabel: `Tier ${found.tier} — ${found.name} (${formatHoursLabel(found.hours)})`,
    realSeconds: Math.round(found.hours * 3600),
  };
});

// ============================================================================
// Right-Column Discord SVG Badge & Tier Unlock Visual Banner Model
// ============================================================================

function paletteForTier(tier: number, defaultTheme: BadgePaletteTheme): BadgePaletteTheme {
  if (tier >= 8) return 'orange';
  if (tier >= 5) return 'purple';
  return defaultTheme;
}

const badgeBannerPreview = computed(() => {
  if (selectedMode.value === 'hypesquad') {
    const activeHouse = previewHypesquadHouse.value;
    if (activeHouse === 'bravery') {
      return {
        kind: 'hypesquad_bravery' as const,
        theme: 'purple' as BadgePaletteTheme,
        eyebrow:
          hypesquadStatus.value.house === 'bravery' ? 'Equipped Profile Emblem' : 'HypeSquad Emblem Preview',
        title: 'HypeSquad Bravery',
        subtitle: 'Royal purple shield crest · Instant Discord profile badge',
        ribbon: 'HOUSE I',
      };
    }
    if (activeHouse === 'brilliance') {
      return {
        kind: 'hypesquad_brilliance' as const,
        theme: 'orange' as BadgePaletteTheme,
        eyebrow:
          hypesquadStatus.value.house === 'brilliance'
            ? 'Equipped Profile Emblem'
            : 'HypeSquad Emblem Preview',
        title: 'HypeSquad Brilliance',
        subtitle: 'Coral-orange sunburst crest · Instant Discord profile badge',
        ribbon: 'HOUSE II',
      };
    }
    if (activeHouse === 'balance') {
      return {
        kind: 'hypesquad_balance' as const,
        theme: 'teal' as BadgePaletteTheme,
        eyebrow:
          hypesquadStatus.value.house === 'balance' ? 'Equipped Profile Emblem' : 'HypeSquad Emblem Preview',
        title: 'HypeSquad Balance',
        subtitle: 'Turquoise-teal equilibrium crest · Instant Discord profile badge',
        ribbon: 'HOUSE III',
      };
    }
    return {
      kind: 'hypesquad_none' as const,
      theme: 'neutral' as BadgePaletteTheme,
      eyebrow: 'Profile Badge Action',
      title: 'Remove HypeSquad Badge',
      subtitle: 'Clears your active HypeSquad house emblem from your Discord profile',
      ribbon: 'CLEAR',
    };
  }

  if (selectedMode.value === 'game_time') {
    const t = resolvedGameTimeTarget.value;
    const theme = paletteForTier(t.visualTier, 'blue');
    const isRunningThis =
      levelingProgress.value.is_active && levelingProgress.value.mode === 'game_time';
    return {
      kind: 'activity_game_time' as const,
      theme,
      eyebrow: isRunningThis ? 'Unlocking Live · 4x Speed' : 'Game Time Activity Badge',
      title: t.tier ? `Tier ${t.tier} — ${t.tierName}` : `${t.tierName} (${formatHoursLabel(t.hours)})`,
      subtitle: t.valid
        ? `${formatHoursLabel(t.hours)} cumulative playtime · ${formatDurationHuman(t.realSeconds)} real time at 4x speed`
        : 'Enter custom target hours to preview badge milestone',
      ribbon: t.tier ? `TIER ${t.tier}` : '4X CUSTOM',
    };
  }

  if (selectedMode.value === 'game_variety') {
    const t = resolvedVarietyTarget.value;
    const theme = paletteForTier(t.visualTier, 'teal');
    const isRunningThis =
      levelingProgress.value.is_active && levelingProgress.value.mode === 'game_variety';
    return {
      kind: 'activity_variety' as const,
      theme,
      eyebrow: isRunningThis ? 'Cycling Verified Games Live' : 'Game Variety Activity Badge',
      title:
        varietySelection.value === 'batch:25'
          ? '25 Verified Games Batch'
          : `Tier ${t.visualTier} — ${t.tierName}`,
      subtitle: `${t.gamesCount} unique verified desktop titles · ${formatDurationHuman(t.realSeconds)} total cycle`,
      ribbon: varietySelection.value === 'batch:25' ? '25 GAMES' : `TIER ${t.visualTier}`,
    };
  }

  const t = resolvedStreamingTarget.value;
  const theme = t.visualTier >= 8 ? 'orange' : 'purple';
  const isRunningThis =
    levelingProgress.value.is_active && levelingProgress.value.mode === 'streaming_time';
  return {
    kind: 'activity_streaming' as const,
    theme: theme as BadgePaletteTheme,
    eyebrow: isRunningThis ? 'Broadcasting Live Presence' : 'Streaming Activity Badge',
    title: t.tier ? `Tier ${t.tier} — ${t.tierName}` : `${t.tierName} (${formatHoursLabel(t.hours)})`,
    subtitle: t.valid
      ? `${formatHoursLabel(t.hours)} live streaming milestone · Discord Gateway Type 1`
      : 'Enter custom streaming hours to preview badge milestone',
    ribbon: t.tier ? `TIER ${t.tier}` : 'LIVE',
  };
});

const bannerSurfaceClasses = computed(() => {
  switch (badgeBannerPreview.value.theme) {
    case 'purple':
      return {
        card: 'border-violet-500/35 bg-gradient-to-br from-violet-500/15 via-indigo-500/8 to-slate-900/40 dark:from-violet-500/18 dark:via-indigo-950/35 dark:to-slate-950/80',
        glow: 'bg-violet-500/25',
        emblemWrap: 'border-violet-400/35 bg-violet-500/15 shadow-violet-500/20',
        eyebrow: 'text-violet-700 dark:text-violet-300',
        ribbon: 'bg-violet-500/20 text-violet-700 dark:text-violet-200 ring-violet-400/35',
      };
    case 'orange':
      return {
        card: 'border-amber-500/35 bg-gradient-to-br from-amber-500/15 via-orange-500/8 to-slate-900/40 dark:from-orange-500/18 dark:via-amber-950/35 dark:to-slate-950/80',
        glow: 'bg-orange-500/25',
        emblemWrap: 'border-amber-400/35 bg-orange-500/15 shadow-orange-500/20',
        eyebrow: 'text-amber-700 dark:text-amber-300',
        ribbon: 'bg-amber-500/20 text-amber-800 dark:text-amber-200 ring-amber-400/35',
      };
    case 'teal':
      return {
        card: 'border-teal-500/35 bg-gradient-to-br from-teal-500/15 via-cyan-500/8 to-slate-900/40 dark:from-teal-500/18 dark:via-cyan-950/35 dark:to-slate-950/80',
        glow: 'bg-teal-400/25',
        emblemWrap: 'border-teal-400/35 bg-teal-500/15 shadow-teal-500/20',
        eyebrow: 'text-teal-700 dark:text-teal-300',
        ribbon: 'bg-teal-500/20 text-teal-800 dark:text-teal-200 ring-teal-400/35',
      };
    case 'blue':
      return {
        card: 'border-blue-500/35 bg-gradient-to-br from-blue-500/15 via-sky-500/8 to-slate-900/40 dark:from-blue-500/18 dark:via-sky-950/35 dark:to-slate-950/80',
        glow: 'bg-sky-500/25',
        emblemWrap: 'border-sky-400/35 bg-blue-500/15 shadow-blue-500/20',
        eyebrow: 'text-blue-700 dark:text-sky-300',
        ribbon: 'bg-blue-500/20 text-blue-800 dark:text-sky-200 ring-sky-400/35',
      };
    default:
      return {
        card: 'border-slate-300/80 bg-slate-100/70 dark:border-slate-700/80 dark:bg-slate-900/60',
        glow: 'bg-slate-500/15',
        emblemWrap: 'border-slate-400/30 bg-slate-500/10 shadow-none',
        eyebrow: 'text-slate-600 dark:text-slate-400',
        ribbon: 'bg-slate-500/15 text-slate-700 dark:text-slate-300 ring-slate-400/30',
      };
  }
});

const preStartSummary = computed(() => {
  switch (selectedMode.value) {
    case 'game_time': {
      const t = resolvedGameTimeTarget.value;
      return {
        modeName: 'Game Time (4x Speed)',
        protocolPill: '4x Speed · Gateway v10',
        targetText: t.targetLabel,
        estimatedTime: t.valid ? `${formatDurationHuman(t.realSeconds)} (at 4x speed)` : '—',
        canStart: t.valid,
      };
    }
    case 'game_variety': {
      const t = resolvedVarietyTarget.value;
      return {
        modeName: 'Game Variety',
        protocolPill: '3s Cycle · Gateway v10',
        targetText: t.targetLabel,
        estimatedTime: `${formatDurationHuman(t.realSeconds)} (${VARIETY_STEP_SECONDS}s / game)`,
        canStart: true,
      };
    }
    case 'streaming_time': {
      const t = resolvedStreamingTarget.value;
      return {
        modeName: 'Streaming Time',
        protocolPill: 'Type 1 Stream · Gateway v10',
        targetText: t.targetLabel,
        estimatedTime: t.valid ? formatDurationHuman(t.realSeconds) : '—',
        canStart: t.valid,
      };
    }
    case 'hypesquad': {
      const currentName =
        hypesquadStatus.value.house === 'none'
          ? 'None Equipped'
          : `HypeSquad ${hypesquadStatus.value.house_name}`;
      return {
        modeName: 'HypeSquad House',
        protocolPill: 'REST API v9',
        targetText: `Current Badge: ${currentName}`,
        estimatedTime: 'Instant (~1s)',
        canStart: false,
      };
    }
  }
});

// Status Pill & Telemetry Formatting
const statusBadge = computed(() => {
  switch (levelingProgress.value.state) {
    case 'running':
      return {
        label: 'Running',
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
    case 'completed':
      return {
        label: 'Completed',
        pill: 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 ring-1 ring-inset ring-emerald-500/30',
        dot: 'bg-emerald-500',
      };
    case 'stopped':
      return {
        label: 'Stopped',
        pill: 'bg-slate-200/80 text-slate-600 dark:bg-slate-800 dark:text-slate-300',
        dot: 'bg-slate-400 dark:bg-slate-500',
      };
    case 'error':
      return {
        label: 'Gateway Error',
        pill: 'bg-rose-500/15 text-rose-700 dark:text-rose-300 ring-1 ring-inset ring-rose-500/30',
        dot: 'bg-rose-500',
      };
    default:
      return {
        label: 'Idle',
        pill: 'bg-slate-200/80 text-slate-600 dark:bg-slate-800 dark:text-slate-400',
        dot: 'bg-slate-400 dark:bg-slate-500',
      };
  }
});

const formattedPercentage = computed(() => {
  const pct = Math.min(100, Math.max(0, levelingProgress.value.percentage || 0));
  return pct >= 100 || pct === 0 ? `${Math.round(pct)}` : pct.toFixed(1);
});

const formattedElapsedTime = computed(() =>
  formatClockHhMmSs(levelingProgress.value.elapsed_seconds)
);

const formattedEffectiveTime = computed(() =>
  formatClockHhMmSs(levelingProgress.value.effective_elapsed_seconds)
);

const secondaryMetricLabel = computed(() => {
  const p = levelingProgress.value;
  if (p.mode === 'game_variety' && p.total_steps > 0) {
    return `Game ${p.current_step} / ${p.total_steps}`;
  }
  if (p.target_seconds > 0 && (p.is_active || p.state === 'completed' || p.state === 'stopped')) {
    const remaining = Math.max(0, p.target_seconds - p.elapsed_seconds);
    return `${formatClockHhMmSs(remaining)} left`;
  }
  return 'Ready';
});

const authenticatedUsername = computed(
  () => levelingProgress.value.username || hypesquadStatus.value.username || null
);

// Browser Preview Simulation (only used outside Tauri desktop shell)
let previewSimTimer: ReturnType<typeof setInterval> | null = null;

function stopPreviewSimulation() {
  if (previewSimTimer !== null) {
    clearInterval(previewSimTimer);
    previewSimTimer = null;
  }
}

function startPreviewSimulation(initial: BadgeLevelingProgress) {
  stopPreviewSimulation();
  levelingProgress.value = {
    ...initial,
    state: 'running',
    username: 'preview_user',
  };

  previewSimTimer = setInterval(() => {
    const cur = levelingProgress.value;
    if (!cur.is_active) {
      stopPreviewSimulation();
      return;
    }
    const nextElapsed = cur.elapsed_seconds + 1;
    if (nextElapsed >= cur.target_seconds) {
      levelingProgress.value = {
        ...cur,
        state: 'completed',
        is_active: false,
        current_step: cur.total_steps,
        elapsed_seconds: cur.target_seconds,
        effective_elapsed_seconds: cur.target_effective_seconds,
        percentage: 100,
      };
      stopPreviewSimulation();
      return;
    }

    const nextEffective = Math.min(
      cur.target_effective_seconds,
      nextElapsed * cur.multiplier
    );
    const nextStep =
      cur.mode === 'game_variety'
        ? Math.min(cur.total_steps, Math.floor(nextElapsed / VARIETY_STEP_SECONDS) + 1)
        : 1;
    const nextPct =
      cur.target_effective_seconds > 0
        ? Math.min(100, (nextEffective / cur.target_effective_seconds) * 100)
        : 100;

    levelingProgress.value = {
      ...cur,
      current_step: nextStep,
      current_label:
        cur.mode === 'game_variety'
          ? `Verified Game #${nextStep} (${nextStep}/${cur.total_steps})`
          : cur.current_label,
      elapsed_seconds: nextElapsed,
      effective_elapsed_seconds: nextEffective,
      percentage: Number(nextPct.toFixed(2)),
    };
  }, 1000);
}

// HypeSquad Actions
async function fetchCurrentHypesquad() {
  if (!isTauriEnvironment() || !hasDiscordToken.value) return;
  try {
    const status = await invoke<HypeSquadStatus>('get_hypesquad_house');
    hypesquadStatus.value = status;
    if (status.house !== 'none') {
      previewHypesquadHouse.value = status.house;
    }
  } catch {
    // Non-blocking profile badge check
  }
}

async function handleSelectHypesquadHouse(house: HypeSquadHouseKey) {
  previewHypesquadHouse.value = house;
  hypesquadFeedback.value = null;
  actionError.value = null;

  if (isTauriEnvironment()) {
    await refreshTokenStatus();
    if (!hasDiscordToken.value) {
      hypesquadFeedback.value = {
        type: 'error',
        message: 'No Discord User Token saved. Click "Set Token in Settings" first.',
      };
      return;
    }
  }

  isUpdatingHypesquad.value = house;
  try {
    if (isTauriEnvironment()) {
      const updated = await invoke<HypeSquadStatus>('set_hypesquad_house', { house });
      hypesquadStatus.value = updated;
      const msg =
        house === 'none'
          ? 'Removed HypeSquad badge from your Discord profile.'
          : `Switched HypeSquad house to ${updated.house_name}.`;
      hypesquadFeedback.value = { type: 'success', message: msg };
      addLog('info', msg);
    } else {
      const displayMap: Record<HypeSquadHouseKey, { id: number | null; name: string }> = {
        bravery: { id: 1, name: 'Bravery' },
        brilliance: { id: 2, name: 'Brilliance' },
        balance: { id: 3, name: 'Balance' },
        none: { id: null, name: 'None' },
      };
      const meta = displayMap[house];
      hypesquadStatus.value = {
        house,
        house_id: meta.id,
        house_name: meta.name,
        username: 'preview_user',
      };
      hypesquadFeedback.value = {
        type: 'success',
        message:
          house === 'none'
            ? 'Removed HypeSquad badge (Preview).'
            : `Switched HypeSquad house to ${meta.name} (Preview).`,
      };
    }
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    hypesquadFeedback.value = { type: 'error', message: msg };
    addLog('error', `HypeSquad update failed: ${msg}`);
  } finally {
    isUpdatingHypesquad.value = null;
  }
}

// Start / Stop Leveling Actions
async function handlePrimaryAction() {
  actionError.value = null;

  if (levelingProgress.value.is_active) {
    await handleStopBusyGame();
    return;
  }

  if (selectedMode.value === 'hypesquad') {
    return;
  }

  if (!preStartSummary.value.canStart) {
    actionError.value = 'Please enter a valid number of custom hours greater than 0.';
    return;
  }

  if (isTauriEnvironment()) {
    await refreshTokenStatus();
    if (!hasDiscordToken.value) {
      actionError.value =
        'No Discord User Token saved. Click "Set Token in Settings" to authenticate first.';
      return;
    }
  }

  isSubmittingAction.value = true;
  try {
    if (isTauriEnvironment()) {
      let started: BadgeLevelingProgress;
      if (selectedMode.value === 'game_time') {
        const t = resolvedGameTimeTarget.value;
        started = await invoke<BadgeLevelingProgress>('start_game_time_leveling', {
          tier: t.tier,
          targetHours: t.tier === null ? t.hours : null,
        });
      } else if (selectedMode.value === 'game_variety') {
        const t = resolvedVarietyTarget.value;
        started = await invoke<BadgeLevelingProgress>('start_game_variety_leveling', {
          gameCount: t.gamesCount,
          intervalSeconds: VARIETY_STEP_SECONDS,
        });
      } else {
        const t = resolvedStreamingTarget.value;
        started = await invoke<BadgeLevelingProgress>('start_streaming_time_leveling', {
          tier: t.tier,
          targetHours: t.tier === null ? t.hours : null,
        });
      }
      levelingProgress.value = started;
      addLog(
        'info',
        `Started Busy Game: ${preStartSummary.value.modeName} (${preStartSummary.value.targetText})`
      );
    } else {
      if (selectedMode.value === 'game_time') {
        const t = resolvedGameTimeTarget.value;
        const effSecs = Math.max(4, Math.round(t.hours * 3600));
        startPreviewSimulation({
          mode: 'game_time',
          state: 'running',
          is_active: true,
          current_step: 1,
          total_steps: 1,
          current_label: `4x Simultaneous PC Presence (${default4xGames.value.map((g) => g.name).join(', ')})`,
          active_app_ids: default4xGames.value.map((g) => g.app_id),
          elapsed_seconds: 0,
          target_seconds: t.realSeconds,
          effective_elapsed_seconds: 0,
          target_effective_seconds: effSecs,
          multiplier: GAME_TIME_SPEED_MULTIPLIER,
          percentage: 0,
          tier: t.tier,
          tier_name: null,
          target_hours: t.hours,
          started_at_ms: Date.now(),
          username: 'preview_user',
          error: null,
        });
      } else if (selectedMode.value === 'game_variety') {
        const t = resolvedVarietyTarget.value;
        startPreviewSimulation({
          mode: 'game_variety',
          state: 'running',
          is_active: true,
          current_step: 1,
          total_steps: t.gamesCount,
          current_label: `Overwatch (1/${t.gamesCount})`,
          active_app_ids: ['356875221078245376'],
          elapsed_seconds: 0,
          target_seconds: t.realSeconds,
          effective_elapsed_seconds: 0,
          target_effective_seconds: t.realSeconds,
          multiplier: 1,
          percentage: 0,
          tier: null,
          tier_name: null,
          target_hours: null,
          started_at_ms: Date.now(),
          username: 'preview_user',
          error: null,
        });
      } else {
        const t = resolvedStreamingTarget.value;
        startPreviewSimulation({
          mode: 'streaming_time',
          state: 'running',
          is_active: true,
          current_step: 1,
          total_steps: 1,
          current_label: 'Streaming: Discord Stream (https://www.twitch.tv/discord)',
          active_app_ids: ['356875221078245376'],
          elapsed_seconds: 0,
          target_seconds: t.realSeconds,
          effective_elapsed_seconds: 0,
          target_effective_seconds: t.realSeconds,
          multiplier: 1,
          percentage: 0,
          tier: t.tier,
          tier_name: null,
          target_hours: t.hours,
          started_at_ms: Date.now(),
          username: 'preview_user',
          error: null,
        });
      }
    }
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    actionError.value = msg;
    addLog('error', `Busy Game failed: ${msg}`);
  } finally {
    isSubmittingAction.value = false;
  }
}

async function handleStopBusyGame() {
  actionError.value = null;
  isSubmittingAction.value = true;
  try {
    if (isTauriEnvironment()) {
      const stopped = await invoke<BadgeLevelingProgress>('stop_badge_leveling');
      levelingProgress.value = stopped;
      addLog('info', 'Stopped Busy Game session');
    } else {
      stopPreviewSimulation();
      levelingProgress.value = {
        ...levelingProgress.value,
        state: 'stopped',
        is_active: false,
      };
    }
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    actionError.value = msg;
  } finally {
    isSubmittingAction.value = false;
  }
}

// Keep status synced periodically while active
useIntervalFn(async () => {
  if (!isTauriEnvironment()) return;
  try {
    const current = await invoke<BadgeLevelingProgress>('get_badge_leveling_status');
    if (current.is_active || levelingProgress.value.is_active) {
      levelingProgress.value = current;
    }
  } catch {
    // Event listener remains primary
  }
}, 4000);

watch(hasDiscordToken, (hasToken) => {
  if (hasToken) {
    void fetchCurrentHypesquad();
  }
});

let unlistenBadgeProgress: UnlistenFn | null = null;
let unlistenHypesquad: UnlistenFn | null = null;

onMounted(async () => {
  await refreshTokenStatus();

  if (isTauriEnvironment()) {
    try {
      const presets = await invoke<BadgeKitPresets>('get_badge_kit_presets');
      if (presets.game_time_tiers?.length) {
        gameTimeTiers.value = presets.game_time_tiers;
      }
      if (presets.game_variety_tiers?.length) {
        varietyTiers.value = presets.game_variety_tiers;
      }
      if (presets.streaming_tiers?.length) {
        streamingTiers.value = presets.streaming_tiers;
      }
      if (presets.default_game_time_games?.length) {
        default4xGames.value = presets.default_game_time_games;
      }
    } catch {
      // Built-in defaults remain active
    }

    try {
      const current = await invoke<BadgeLevelingProgress>('get_badge_leveling_status');
      levelingProgress.value = current;
      if (current.is_active && current.mode) {
        selectedMode.value = current.mode;
      }
    } catch {
      // Ignore if idle
    }

    if (hasDiscordToken.value) {
      void fetchCurrentHypesquad();
    }

    try {
      unlistenBadgeProgress = await listen<BadgeLevelingProgress>(
        'badge_leveling_progress',
        (event) => {
          levelingProgress.value = event.payload;
          if (event.payload.state === 'error' && event.payload.error) {
            addLog('error', `Busy Game: ${event.payload.error}`);
          } else if (event.payload.state === 'completed') {
            addLog('info', 'Busy Game target completed (100%)');
          }
        }
      );

      unlistenHypesquad = await listen<HypeSquadStatus>('hypesquad_house_updated', (event) => {
        hypesquadStatus.value = event.payload;
        if (event.payload.house !== 'none') {
          previewHypesquadHouse.value = event.payload.house;
        }
      });
    } catch {
      // Ignore outside Tauri runtime
    }
  }
});

onUnmounted(() => {
  stopPreviewSimulation();
  if (unlistenBadgeProgress) {
    unlistenBadgeProgress();
    unlistenBadgeProgress = null;
  }
  if (unlistenHypesquad) {
    unlistenHypesquad();
    unlistenHypesquad = null;
  }
});
</script>

<template>
  <div class="w-full px-4 py-5 sm:px-6 lg:px-8">
    <!-- Full-Width Responsive Two-Column Layout -->
    <div class="grid grid-cols-1 items-stretch gap-5 md:grid-cols-2">
      <!-- Left Column: Clean Text Mode & Tier Selection (No Game Cover Images) -->
      <section
        aria-labelledby="busy-modes-heading"
        class="flex h-full min-h-[460px] flex-col rounded-xl border border-slate-200/80 bg-white p-4 shadow-2xs dark:border-dc-border dark:bg-dc-card"
      >
        <div class="flex items-center justify-between gap-2 mb-3">
          <div class="flex items-center gap-2">
            <h2 id="busy-modes-heading" class="text-base font-semibold text-slate-900 dark:text-slate-100">
              Mode &amp; Tier Selection
            </h2>
            <span
              class="inline-flex items-center justify-center rounded-full bg-slate-100 dark:bg-slate-800 px-2 py-0.5 text-xs font-medium text-slate-600 dark:text-slate-300"
            >
              4 Modes
            </span>
          </div>
        </div>

        <!-- 4 Clean Text-Only Selectable Mode Cards -->
        <div role="radiogroup" aria-label="Busy Game mode" class="space-y-2 mb-4">
          <button
            v-for="mode in modeCards"
            :key="mode.id"
            type="button"
            role="radio"
            :aria-checked="selectedMode === mode.id"
            class="w-full text-left rounded-lg border p-3 transition-all duration-150"
            :class="
              selectedMode === mode.id
                ? 'border-blue-500/70 bg-blue-50/50 dark:border-blue-400/60 dark:bg-blue-500/10 ring-1 ring-blue-500/20'
                : 'border-slate-200/80 dark:border-slate-800 hover:border-slate-300 dark:hover:border-slate-700 hover:bg-slate-50/80 dark:hover:bg-slate-800/40'
            "
            @click="selectedMode = mode.id"
          >
            <div class="flex items-center justify-between gap-2">
              <span class="text-sm font-semibold text-slate-900 dark:text-slate-100">
                {{ mode.title }}
              </span>

              <div class="flex items-center gap-1.5 shrink-0">
                <span
                  v-if="mode.isRunning"
                  class="inline-flex items-center gap-1.5 rounded-full bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 px-2 py-0.5 text-[11px] font-semibold leading-none"
                >
                  <span class="h-1.5 w-1.5 rounded-full bg-emerald-500 animate-pulse" />
                  Active
                </span>
                <span
                  class="inline-flex items-center rounded-md bg-blue-500/15 text-blue-700 dark:text-blue-300 ring-1 ring-inset ring-blue-500/30 px-1.5 py-0.5 text-[11px] font-semibold leading-none"
                >
                  {{ mode.badge }}
                </span>
              </div>
            </div>

            <p class="mt-1 text-xs text-slate-500 dark:text-slate-400">
              {{ mode.subtitle }}
            </p>
          </button>
        </div>

        <!-- Mode-Specific Configuration Controls -->
        <div class="mt-auto rounded-xl border border-slate-200/80 bg-slate-50/70 p-3.5 dark:border-dc-border dark:bg-slate-950/50 space-y-3">
          <!-- Mode 1: Game Time (4x Speed) Tier & Aligned Custom Hours Input -->
          <template v-if="selectedMode === 'game_time'">
            <div class="space-y-1.5">
              <label for="busy-game-time-tier" :class="UNIFIED_LABEL_CLASSES">
                Target Tier / Level
              </label>
              <select
                id="busy-game-time-tier"
                v-model="gameTimeSelection"
                :class="UNIFIED_CONTROL_CLASSES"
                @change="handleGameTimeSelectChange"
              >
                <option
                  v-for="t in gameTimeTiers"
                  :key="t.tier"
                  :value="`tier:${t.tier}`"
                >
                  Tier {{ t.tier }} — {{ t.name }} ({{ formatHoursLabel(t.hours) }})
                </option>
                <option value="custom">Custom Hours...</option>
              </select>
            </div>

            <div class="space-y-1.5">
              <label for="busy-game-time-custom" :class="UNIFIED_LABEL_CLASSES">
                Custom Target Hours
              </label>
              <input
                id="busy-game-time-custom"
                v-model="gameTimeCustomHours"
                type="number"
                min="0.1"
                max="10000"
                step="0.5"
                placeholder="Enter custom hours (e.g. 2.5 or 12)"
                :class="UNIFIED_CONTROL_CLASSES"
                @input="handleGameTimeCustomInput"
              />
            </div>

            <div class="flex flex-wrap items-center gap-1.5 pt-0.5">
              <span
                v-for="g in default4xGames"
                :key="g.app_id"
                class="inline-flex items-center rounded-md bg-white dark:bg-dc-card border border-slate-200/80 dark:border-dc-border px-2 py-0.5 text-[11px] font-medium text-slate-600 dark:text-slate-300"
              >
                {{ g.name }}
              </span>
            </div>
          </template>

          <!-- Mode 2: Game Variety Tier / Games Selector -->
          <template v-else-if="selectedMode === 'game_variety'">
            <div class="space-y-1.5">
              <label for="busy-variety-tier" :class="UNIFIED_LABEL_CLASSES">
                Target Tier / Level
              </label>
              <select
                id="busy-variety-tier"
                v-model="varietySelection"
                :class="UNIFIED_CONTROL_CLASSES"
              >
                <option
                  v-for="opt in varietyOptions"
                  :key="opt.key"
                  :value="opt.key"
                >
                  {{ opt.label }}
                </option>
              </select>
            </div>

            <p class="text-[11px] text-slate-500 dark:text-slate-400 leading-relaxed">
              Cycles clean text-verified desktop Discord game IDs automatically at {{ VARIETY_STEP_SECONDS }} seconds per title.
            </p>
          </template>

          <!-- Mode 3: Streaming Time Tier & Aligned Custom Hours Input -->
          <template v-else-if="selectedMode === 'streaming_time'">
            <div class="space-y-1.5">
              <label for="busy-streaming-tier" :class="UNIFIED_LABEL_CLASSES">
                Target Tier / Level
              </label>
              <select
                id="busy-streaming-tier"
                v-model="streamingSelection"
                :class="UNIFIED_CONTROL_CLASSES"
                @change="handleStreamingSelectChange"
              >
                <option
                  v-for="t in streamingTiers"
                  :key="t.tier"
                  :value="`tier:${t.tier}`"
                >
                  Tier {{ t.tier }} — {{ t.name }} ({{ formatHoursLabel(t.hours) }})
                </option>
                <option value="custom">Custom Hours...</option>
              </select>
            </div>

            <div class="space-y-1.5">
              <label for="busy-streaming-custom" :class="UNIFIED_LABEL_CLASSES">
                Custom Target Hours
              </label>
              <input
                id="busy-streaming-custom"
                v-model="streamingCustomHours"
                type="number"
                min="0.1"
                max="10000"
                step="0.5"
                placeholder="Enter custom streaming hours (e.g. 1.5 or 10)"
                :class="UNIFIED_CONTROL_CLASSES"
                @input="handleStreamingCustomInput"
              />
            </div>
          </template>

          <!-- Mode 4: HypeSquad House Direct Action Buttons -->
          <template v-else-if="selectedMode === 'hypesquad'">
            <div class="flex items-center justify-between gap-2">
              <span class="text-xs font-semibold text-slate-700 dark:text-slate-300">
                Choose HypeSquad House
              </span>
              <span
                class="inline-flex items-center rounded-full bg-white dark:bg-dc-card border border-slate-200/80 dark:border-dc-border px-2 py-0.5 text-[11px] font-medium text-slate-600 dark:text-slate-300"
              >
                Equipped: {{ hypesquadStatus.house_name }}
              </span>
            </div>

            <div class="grid grid-cols-2 gap-2">
              <button
                type="button"
                :disabled="isUpdatingHypesquad !== null"
                class="inline-flex h-10 items-center justify-center gap-2 rounded-lg border px-3 text-xs font-semibold transition-colors disabled:opacity-60"
                :class="
                  hypesquadStatus.house === 'bravery'
                    ? 'border-violet-500/70 bg-violet-500/15 text-violet-700 dark:text-violet-300 ring-1 ring-violet-500/25'
                    : 'border-slate-200/90 bg-white text-slate-800 hover:bg-violet-50/60 dark:border-slate-700 dark:bg-dc-card dark:text-slate-100 dark:hover:bg-violet-500/10'
                "
                @mouseenter="previewHypesquadHouse = 'bravery'"
                @focus="previewHypesquadHouse = 'bravery'"
                @click="handleSelectHypesquadHouse('bravery')"
              >
                <span class="h-2.5 w-2.5 rounded-full bg-[#9C84EF]" />
                <span>{{ isUpdatingHypesquad === 'bravery' ? 'Applying...' : 'Bravery' }}</span>
              </button>

              <button
                type="button"
                :disabled="isUpdatingHypesquad !== null"
                class="inline-flex h-10 items-center justify-center gap-2 rounded-lg border px-3 text-xs font-semibold transition-colors disabled:opacity-60"
                :class="
                  hypesquadStatus.house === 'brilliance'
                    ? 'border-amber-500/70 bg-amber-500/15 text-amber-700 dark:text-amber-300 ring-1 ring-amber-500/25'
                    : 'border-slate-200/90 bg-white text-slate-800 hover:bg-amber-50/60 dark:border-slate-700 dark:bg-dc-card dark:text-slate-100 dark:hover:bg-amber-500/10'
                "
                @mouseenter="previewHypesquadHouse = 'brilliance'"
                @focus="previewHypesquadHouse = 'brilliance'"
                @click="handleSelectHypesquadHouse('brilliance')"
              >
                <span class="h-2.5 w-2.5 rounded-full bg-[#F47B67]" />
                <span>{{ isUpdatingHypesquad === 'brilliance' ? 'Applying...' : 'Brilliance' }}</span>
              </button>

              <button
                type="button"
                :disabled="isUpdatingHypesquad !== null"
                class="inline-flex h-10 items-center justify-center gap-2 rounded-lg border px-3 text-xs font-semibold transition-colors disabled:opacity-60"
                :class="
                  hypesquadStatus.house === 'balance'
                    ? 'border-teal-500/70 bg-teal-500/15 text-teal-700 dark:text-teal-300 ring-1 ring-teal-500/25'
                    : 'border-slate-200/90 bg-white text-slate-800 hover:bg-teal-50/60 dark:border-slate-700 dark:bg-dc-card dark:text-slate-100 dark:hover:bg-teal-500/10'
                "
                @mouseenter="previewHypesquadHouse = 'balance'"
                @focus="previewHypesquadHouse = 'balance'"
                @click="handleSelectHypesquadHouse('balance')"
              >
                <span class="h-2.5 w-2.5 rounded-full bg-[#45DDC0]" />
                <span>{{ isUpdatingHypesquad === 'balance' ? 'Applying...' : 'Balance' }}</span>
              </button>

              <button
                type="button"
                :disabled="isUpdatingHypesquad !== null"
                class="inline-flex h-10 items-center justify-center gap-1.5 rounded-lg border border-rose-500/35 bg-rose-500/10 px-3 text-xs font-semibold text-rose-700 transition-colors hover:bg-rose-500/20 disabled:opacity-60 dark:text-rose-300"
                @mouseenter="previewHypesquadHouse = 'none'"
                @focus="previewHypesquadHouse = 'none'"
                @click="handleSelectHypesquadHouse('none')"
              >
                <span>{{ isUpdatingHypesquad === 'none' ? 'Removing...' : 'Remove Badge' }}</span>
              </button>
            </div>

            <div
              v-if="hypesquadFeedback"
              class="rounded-lg border px-3 py-2 text-xs"
              :class="
                hypesquadFeedback.type === 'success'
                  ? 'border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300'
                  : 'border-rose-500/30 bg-rose-500/10 text-rose-700 dark:text-rose-300'
              "
            >
              {{ hypesquadFeedback.message }}
            </div>
          </template>
        </div>
      </section>

      <!-- Right Column: Busy Game Actions + Discord SVG Badge & Status Banner Preview -->
      <section
        aria-labelledby="busy-actions-heading"
        class="flex h-full min-h-[460px] flex-col gap-3.5 rounded-xl border border-slate-200/80 bg-white p-4 shadow-2xs dark:border-dc-border dark:bg-dc-card"
      >
        <div class="flex items-center justify-between gap-2">
          <h2 id="busy-actions-heading" class="text-base font-semibold text-slate-900 dark:text-slate-100">
            Busy Game Actions
          </h2>
          <span
            class="inline-flex items-center gap-1.5 rounded-full bg-blue-500/15 text-blue-700 dark:text-blue-300 ring-1 ring-inset ring-blue-500/30 px-2.5 py-0.5 text-xs font-semibold"
          >
            {{ preStartSummary.protocolPill }}
          </span>
        </div>

        <!-- Token Readiness Prompt if Token Not Set -->
        <div
          v-if="!hasDiscordToken"
          class="rounded-lg border border-amber-500/30 bg-amber-500/10 p-3 flex items-center justify-between gap-3"
        >
          <div class="text-xs text-amber-800 dark:text-amber-200 leading-relaxed">
            <strong class="font-semibold">Discord User Token not set.</strong> Save your token once in Settings to authenticate automatically.
          </div>
          <button
            type="button"
            class="h-8 shrink-0 rounded-lg bg-amber-600 px-3 text-xs font-semibold text-white transition-colors hover:bg-amber-500"
            @click="openSettings()"
          >
            Set Token in Settings
          </button>
        </div>

        <!-- Visual Focal Point: Official Discord SVG Badge & Unlock Status Banner -->
        <div
          class="relative overflow-hidden rounded-xl border p-3.5 transition-all duration-200"
          :class="bannerSurfaceClasses.card"
        >
          <div
            aria-hidden="true"
            class="pointer-events-none absolute -right-10 -top-10 h-36 w-36 rounded-full blur-2xl"
            :class="bannerSurfaceClasses.glow"
          />

          <div class="relative flex items-center gap-3.5">
            <!-- Crisp Vector Discord Emblem Frame -->
            <div
              class="flex h-15 w-15 shrink-0 items-center justify-center rounded-2xl border shadow-md"
              :class="bannerSurfaceClasses.emblemWrap"
            >
              <!-- HypeSquad Bravery Official Royal Purple Shield Crest -->
              <svg
                v-if="badgeBannerPreview.kind === 'hypesquad_bravery'"
                class="h-10 w-10 drop-shadow-xs"
                viewBox="0 0 64 64"
                fill="none"
                aria-hidden="true"
              >
                <defs>
                  <linearGradient id="dc-hs-bravery" x1="10" y1="6" x2="54" y2="58" gradientUnits="userSpaceOnUse">
                    <stop offset="0%" stop-color="#C4B5FD" />
                    <stop offset="48%" stop-color="#9C84EF" />
                    <stop offset="100%" stop-color="#6D4AFF" />
                  </linearGradient>
                </defs>
                <path
                  d="M32 5L53 14.5V31.5C53 45.4 43.9 55.2 32 59C20.1 55.2 11 45.4 11 31.5V14.5L32 5Z"
                  fill="url(#dc-hs-bravery)"
                />
                <path
                  d="M32 10.5L47.5 17.6V31.2C47.5 41.8 40.8 49.6 32 53C23.2 49.6 16.5 41.8 16.5 31.2V17.6L32 10.5Z"
                  stroke="#F5F3FF"
                  stroke-opacity="0.45"
                  stroke-width="1.6"
                />
                <path
                  d="M32 17L41.5 28.5L36.5 29.5L39 43L32 37.2L25 43L27.5 29.5L22.5 28.5L32 17Z"
                  fill="#FFFFFF"
                />
              </svg>

              <!-- HypeSquad Brilliance Official Coral-Orange Sunburst Crest -->
              <svg
                v-else-if="badgeBannerPreview.kind === 'hypesquad_brilliance'"
                class="h-10 w-10 drop-shadow-xs"
                viewBox="0 0 64 64"
                fill="none"
                aria-hidden="true"
              >
                <defs>
                  <linearGradient id="dc-hs-brilliance" x1="10" y1="6" x2="54" y2="58" gradientUnits="userSpaceOnUse">
                    <stop offset="0%" stop-color="#FDBA74" />
                    <stop offset="50%" stop-color="#F47B67" />
                    <stop offset="100%" stop-color="#EA580C" />
                  </linearGradient>
                </defs>
                <path
                  d="M32 5L51 16V38L32 59L13 38V16L32 5Z"
                  fill="url(#dc-hs-brilliance)"
                />
                <path
                  d="M32 10.8L46 19.2V36.4L32 52.5L18 36.4V19.2L32 10.8Z"
                  stroke="#FFF7ED"
                  stroke-opacity="0.48"
                  stroke-width="1.6"
                />
                <path
                  d="M32 16L36.4 25.6L46.5 27.2L39.2 34.4L41 44.5L32 39.6L23 44.5L24.8 34.4L17.5 27.2L27.6 25.6L32 16Z"
                  fill="#FFFFFF"
                />
              </svg>

              <!-- HypeSquad Balance Official Teal-Aqua Diamond Equilibrium Crest -->
              <svg
                v-else-if="badgeBannerPreview.kind === 'hypesquad_balance'"
                class="h-10 w-10 drop-shadow-xs"
                viewBox="0 0 64 64"
                fill="none"
                aria-hidden="true"
              >
                <defs>
                  <linearGradient id="dc-hs-balance" x1="10" y1="6" x2="54" y2="58" gradientUnits="userSpaceOnUse">
                    <stop offset="0%" stop-color="#99F6E4" />
                    <stop offset="50%" stop-color="#45DDC0" />
                    <stop offset="100%" stop-color="#0D9488" />
                  </linearGradient>
                </defs>
                <path
                  d="M32 5L56 24L47 55H17L8 24L32 5Z"
                  fill="url(#dc-hs-balance)"
                />
                <path
                  d="M32 11L50.2 25.5L43.4 49.5H20.6L13.8 25.5L32 11Z"
                  stroke="#F0FDFA"
                  stroke-opacity="0.5"
                  stroke-width="1.6"
                />
                <path
                  d="M32 17L43 28L32 39L21 28L32 17ZM23 43H41V46.5H23V43Z"
                  fill="#FFFFFF"
                />
              </svg>

              <!-- HypeSquad Clear / Neutral Outline Crest -->
              <svg
                v-else-if="badgeBannerPreview.kind === 'hypesquad_none'"
                class="h-9 w-9 text-slate-500 dark:text-slate-400"
                viewBox="0 0 64 64"
                fill="none"
                aria-hidden="true"
              >
                <path
                  d="M32 7L52 16.5V32C52 44.5 43.4 53.6 32 57.5C20.6 53.6 12 44.5 12 32V16.5L32 7Z"
                  stroke="currentColor"
                  stroke-width="3"
                  stroke-dasharray="5 4"
                />
                <path
                  d="M24 24L40 40M40 24L24 40"
                  stroke="currentColor"
                  stroke-width="3.2"
                  stroke-linecap="round"
                />
              </svg>

              <!-- Game Time (4x Speed) Hexagonal Chronometer-Controller Tier Emblem -->
              <svg
                v-else-if="badgeBannerPreview.kind === 'activity_game_time'"
                class="h-10 w-10 drop-shadow-xs"
                viewBox="0 0 64 64"
                fill="none"
                aria-hidden="true"
              >
                <defs>
                  <linearGradient id="dc-act-gametime" x1="8" y1="6" x2="56" y2="58" gradientUnits="userSpaceOnUse">
                    <stop
                      offset="0%"
                      :stop-color="
                        badgeBannerPreview.theme === 'orange'
                          ? '#FDBA74'
                          : badgeBannerPreview.theme === 'purple'
                            ? '#C4B5FD'
                            : '#7DD3FC'
                      "
                    />
                    <stop
                      offset="55%"
                      :stop-color="
                        badgeBannerPreview.theme === 'orange'
                          ? '#F47B67'
                          : badgeBannerPreview.theme === 'purple'
                            ? '#9C84EF'
                            : '#38BDF8'
                      "
                    />
                    <stop
                      offset="100%"
                      :stop-color="
                        badgeBannerPreview.theme === 'orange'
                          ? '#EA580C'
                          : badgeBannerPreview.theme === 'purple'
                            ? '#6D4AFF'
                            : '#2563EB'
                      "
                    />
                  </linearGradient>
                </defs>
                <path d="M32 5L55 18.2V45.8L32 59L9 45.8V18.2L32 5Z" fill="url(#dc-act-gametime)" />
                <path
                  d="M32 10.5L50 21V43L32 53.5L14 43V21L32 10.5Z"
                  stroke="#FFFFFF"
                  stroke-opacity="0.42"
                  stroke-width="1.6"
                />
                <path
                  d="M23.5 25H40.5C43.8 25 46.2 28 45.6 31.3L44.4 37.8C43.9 40.3 41 41.3 39.2 39.5L36.6 37H27.4L24.8 39.5C23 41.3 20.1 40.3 19.6 37.8L18.4 31.3C17.8 28 20.2 25 23.5 25Z"
                  fill="#FFFFFF"
                />
                <path
                  d="M25.5 29V33M23.5 31H27.5"
                  stroke="#1E293B"
                  stroke-width="2.2"
                  stroke-linecap="round"
                />
                <circle cx="37.5" cy="30" r="1.4" fill="#1E293B" />
                <circle cx="40.5" cy="32.5" r="1.4" fill="#1E293B" />
              </svg>

              <!-- Game Variety Prismatic Multi-Game Star Emblem -->
              <svg
                v-else-if="badgeBannerPreview.kind === 'activity_variety'"
                class="h-10 w-10 drop-shadow-xs"
                viewBox="0 0 64 64"
                fill="none"
                aria-hidden="true"
              >
                <defs>
                  <linearGradient id="dc-act-variety" x1="8" y1="6" x2="56" y2="58" gradientUnits="userSpaceOnUse">
                    <stop
                      offset="0%"
                      :stop-color="
                        badgeBannerPreview.theme === 'orange'
                          ? '#FDE68A'
                          : badgeBannerPreview.theme === 'purple'
                            ? '#DDD6FE'
                            : '#99F6E4'
                      "
                    />
                    <stop
                      offset="52%"
                      :stop-color="
                        badgeBannerPreview.theme === 'orange'
                          ? '#F59E0B'
                          : badgeBannerPreview.theme === 'purple'
                            ? '#9C84EF'
                            : '#2DD4BF'
                      "
                    />
                    <stop
                      offset="100%"
                      :stop-color="
                        badgeBannerPreview.theme === 'orange'
                          ? '#D97706'
                          : badgeBannerPreview.theme === 'purple'
                            ? '#6D4AFF'
                            : '#0284C7'
                      "
                    />
                  </linearGradient>
                </defs>
                <path d="M32 5L54 17.5V46.5L32 59L10 46.5V17.5L32 5Z" fill="url(#dc-act-variety)" />
                <path
                  d="M32 10.6L49 20.4V43.6L32 53.4L15 43.6V20.4L32 10.6Z"
                  stroke="#FFFFFF"
                  stroke-opacity="0.45"
                  stroke-width="1.6"
                />
                <rect x="20" y="20" width="10.5" height="10.5" rx="2.5" fill="#FFFFFF" />
                <rect x="33.5" y="20" width="10.5" height="10.5" rx="2.5" fill="#FFFFFF" fill-opacity="0.88" />
                <rect x="20" y="33.5" width="10.5" height="10.5" rx="2.5" fill="#FFFFFF" fill-opacity="0.88" />
                <path
                  d="M38.8 32.5L40.5 36.8L44.8 38.5L40.5 40.2L38.8 44.5L37.1 40.2L32.8 38.5L37.1 36.8L38.8 32.5Z"
                  fill="#FFFFFF"
                />
              </svg>

              <!-- Streaming Time Official Discord Go-Live Purple Broadcast Emblem -->
              <svg
                v-else
                class="h-10 w-10 drop-shadow-xs"
                viewBox="0 0 64 64"
                fill="none"
                aria-hidden="true"
              >
                <defs>
                  <linearGradient id="dc-act-streaming" x1="8" y1="6" x2="56" y2="58" gradientUnits="userSpaceOnUse">
                    <stop
                      offset="0%"
                      :stop-color="badgeBannerPreview.theme === 'orange' ? '#FDBA74' : '#E9D5FF'"
                    />
                    <stop
                      offset="50%"
                      :stop-color="badgeBannerPreview.theme === 'orange' ? '#F47B67' : '#A855F7'"
                    />
                    <stop
                      offset="100%"
                      :stop-color="badgeBannerPreview.theme === 'orange' ? '#EA580C' : '#6D28D9'"
                    />
                  </linearGradient>
                </defs>
                <circle cx="32" cy="32" r="26" fill="url(#dc-act-streaming)" />
                <circle
                  cx="32"
                  cy="32"
                  r="21.2"
                  stroke="#FFFFFF"
                  stroke-opacity="0.42"
                  stroke-width="1.6"
                />
                <path d="M27.5 23.5L41.5 32L27.5 40.5V23.5Z" fill="#FFFFFF" />
                <path
                  d="M21 22.5C17.8 25.5 17.8 38.5 21 41.5M43 22.5C46.2 25.5 46.2 38.5 43 41.5"
                  stroke="#FFFFFF"
                  stroke-width="2.4"
                  stroke-linecap="round"
                />
              </svg>
            </div>

            <!-- Banner Title, Tier Ribbon & Milestone Details -->
            <div class="min-w-0 flex-1">
              <div class="flex items-center justify-between gap-2">
                <span class="text-[11px] font-semibold tracking-wide" :class="bannerSurfaceClasses.eyebrow">
                  {{ badgeBannerPreview.eyebrow }}
                </span>
                <span
                  class="shrink-0 inline-flex items-center rounded-md px-2 py-0.5 font-mono text-[10px] font-bold tracking-wider ring-1 ring-inset"
                  :class="bannerSurfaceClasses.ribbon"
                >
                  {{ badgeBannerPreview.ribbon }}
                </span>
              </div>

              <div class="mt-0.5 truncate text-base font-bold tracking-tight text-slate-900 dark:text-white">
                {{ badgeBannerPreview.title }}
              </div>

              <p class="mt-0.5 text-xs text-slate-600 dark:text-slate-300 leading-snug">
                {{ badgeBannerPreview.subtitle }}
              </p>
            </div>
          </div>
        </div>

        <!-- Pre-Start Summary Box & Primary Start / Stop Button -->
        <div class="space-y-3">
          <div class="rounded-lg bg-slate-50 dark:bg-slate-950/60 border border-slate-200/80 dark:border-slate-800 p-3.5 space-y-2">
            <div class="flex items-center justify-between gap-2 text-xs">
              <span class="text-slate-500 dark:text-slate-400">Selected Mode</span>
              <span class="inline-flex items-center gap-1.5 font-semibold text-slate-900 dark:text-slate-100">
                <span>{{ preStartSummary.modeName }}</span>
                <span
                  v-if="selectedMode === 'game_time'"
                  class="inline-flex items-center rounded-md bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 ring-1 ring-inset ring-emerald-500/30 px-1.5 py-0.5 text-[10px] font-semibold"
                >
                  4x Faster
                </span>
              </span>
            </div>

            <div class="flex items-center justify-between gap-2 pt-2 border-t border-slate-200/70 dark:border-slate-800/80 text-xs">
              <span class="text-slate-500 dark:text-slate-400">Target Level / Games</span>
              <span class="font-medium text-slate-800 dark:text-slate-200 text-right">
                {{ preStartSummary.targetText }}
              </span>
            </div>

            <div class="flex items-center justify-between gap-2 pt-2 border-t border-slate-200/70 dark:border-slate-800/80 text-xs">
              <span class="text-slate-500 dark:text-slate-400">Estimated Real Time Required</span>
              <span class="font-mono font-semibold text-slate-900 dark:text-slate-100 bg-white dark:bg-slate-900 border border-slate-200/80 dark:border-slate-800 rounded-md px-2 py-0.5">
                {{ preStartSummary.estimatedTime }}
              </span>
            </div>
          </div>

          <!-- Action / Gateway Error Banner -->
          <div
            v-if="actionError || (levelingProgress.state === 'error' && levelingProgress.error)"
            class="rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 py-2.5 text-xs text-rose-700 dark:text-rose-300"
          >
            {{ actionError || levelingProgress.error }}
          </div>

          <!-- Primary Blue Start Busy Game / Red Stop Toggle Button -->
          <button
            type="button"
            :disabled="
              isSubmittingAction ||
              (!levelingProgress.is_active &&
                (selectedMode === 'hypesquad' || !preStartSummary.canStart))
            "
            class="w-full h-11 rounded-xl px-4 text-sm font-semibold text-white shadow-xs transition-colors inline-flex items-center justify-center gap-2 disabled:opacity-55"
            :class="
              levelingProgress.is_active
                ? 'bg-rose-600 hover:bg-rose-500'
                : 'bg-blue-600 hover:bg-blue-500'
            "
            @click="handlePrimaryAction"
          >
            <template v-if="levelingProgress.is_active">
              <span class="h-2.5 w-2.5 rounded-xs bg-white" />
              <span>Stop</span>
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
                <path d="M13 2L4 14h7l-1 8 9-12h-7l1-8z" />
              </svg>
              <span>Start Busy Game</span>
            </template>
          </button>

          <p
            v-if="selectedMode === 'hypesquad' && !levelingProgress.is_active"
            class="text-xs text-slate-500 dark:text-slate-400 text-center"
          >
            Click <strong class="text-slate-700 dark:text-slate-200">Bravery</strong>,
            <strong class="text-slate-700 dark:text-slate-200">Brilliance</strong>,
            <strong class="text-slate-700 dark:text-slate-200">Balance</strong>, or
            <strong class="text-slate-700 dark:text-slate-200">Remove Badge</strong> on the left to apply immediately.
          </p>
        </div>

        <!-- Live Progress Bar (%), Elapsed Time Counter, and Status Indicator -->
        <div class="mt-auto space-y-3 rounded-xl border border-slate-200/80 bg-slate-50/70 p-3.5 dark:border-dc-border dark:bg-slate-950/50">
          <div class="flex items-center justify-between gap-2">
            <span class="text-xs font-semibold text-slate-700 dark:text-slate-300">
              Live Progress &amp; Status
            </span>

            <span
              class="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 text-xs font-semibold"
              :class="statusBadge.pill"
            >
              <span class="h-1.5 w-1.5 rounded-full" :class="statusBadge.dot" />
              {{ statusBadge.label }}
            </span>
          </div>

          <!-- Progress Bar -->
          <div class="space-y-1.5">
            <div class="flex items-center justify-between gap-2 text-xs">
              <span class="truncate text-slate-600 dark:text-slate-300 font-medium">
                {{ levelingProgress.current_label || 'Waiting to start session' }}
              </span>
              <span class="shrink-0 font-mono font-semibold text-slate-900 dark:text-slate-100">
                {{ formattedPercentage }}%
              </span>
            </div>

            <div
              role="progressbar"
              aria-label="Busy Game completion progress"
              :aria-valuenow="Math.round(levelingProgress.percentage)"
              aria-valuemin="0"
              aria-valuemax="100"
              class="h-2.5 w-full overflow-hidden rounded-full bg-slate-200/80 dark:bg-slate-800"
            >
              <div
                class="h-full rounded-full transition-[width] duration-300 ease-out"
                :class="
                  levelingProgress.state === 'completed'
                    ? 'bg-emerald-500'
                    : levelingProgress.state === 'error'
                      ? 'bg-rose-500'
                      : 'bg-blue-600 dark:bg-blue-500'
                "
                :style="{ width: `${Math.min(100, Math.max(0, levelingProgress.percentage))}%` }"
              />
            </div>
          </div>

          <!-- Elapsed Time & Step / Remaining Metrics -->
          <div class="grid grid-cols-2 gap-2 pt-0.5 text-xs">
            <div class="rounded-lg border border-slate-200/70 bg-white px-2.5 py-2 dark:border-dc-border dark:bg-dc-card">
              <div class="text-[11px] text-slate-400 dark:text-slate-500">Elapsed Time</div>
              <div class="mt-0.5 font-mono text-sm font-semibold text-slate-900 dark:text-slate-100">
                {{ formattedElapsedTime }}
              </div>
              <div
                v-if="levelingProgress.multiplier > 1 && (levelingProgress.is_active || levelingProgress.elapsed_seconds > 0)"
                class="mt-0.5 font-mono text-[10px] text-emerald-600 dark:text-emerald-400"
              >
                {{ formattedEffectiveTime }} credited ({{ levelingProgress.multiplier }}x)
              </div>
            </div>

            <div class="min-w-0 rounded-lg border border-slate-200/70 bg-white px-2.5 py-2 dark:border-dc-border dark:bg-dc-card">
              <div class="text-[11px] text-slate-400 dark:text-slate-500">Progress Detail</div>
              <div class="mt-0.5 truncate font-mono text-sm font-semibold text-slate-900 dark:text-slate-100">
                {{ secondaryMetricLabel }}
              </div>
            </div>
          </div>

          <div
            v-if="authenticatedUsername"
            class="flex items-center justify-between text-[11px] text-slate-500 dark:text-slate-400 pt-0.5"
          >
            <span>
              Authenticated as
              <strong class="text-slate-700 dark:text-slate-200">@{{ authenticatedUsername }}</strong>
            </span>
          </div>

          <p class="text-[11px] text-slate-400 dark:text-slate-500 leading-relaxed">
            Uses your saved Discord account automatically over Gateway v10 — no extra token entry required.
          </p>
        </div>
      </section>
    </div>
  </div>
</template>
