<template>
  <div class="space-y-2.5">
    <p v-if="isMac" class="text-xs text-slate-500 dark:text-slate-400">
      A small game window opens while playing so Discord on macOS can detect it.
    </p>

    <div v-if="filteredExecutables.length > 0" class="flex items-center justify-between">
      <h3 class="text-xs font-semibold text-slate-600 dark:text-slate-300">
        Executables ({{ filteredExecutables.length }})
      </h3>
      <span
        v-if="hasWin32InList"
        class="text-[11px] font-medium text-sky-700 dark:text-sky-300"
      >
        Windows (win32) prioritized
      </span>
    </div>

    <p
      v-if="usingCrossPlatformFallback && !settings.win32Only"
      class="rounded-lg bg-amber-500/10 border border-amber-500/20 px-3 py-2 text-xs text-amber-700 dark:text-amber-300"
    >
      No native {{ currentPlatform }} executable registered. Showing cross-platform executables.
    </p>

    <p
      v-if="filteredExecutables.length === 0"
      class="rounded-lg bg-amber-500/10 border border-amber-500/20 px-3 py-2.5 text-xs text-amber-700 dark:text-amber-300"
    >
      <template v-if="settings.win32Only && validExecutables.length > 0">
        No Windows (<span class="font-mono">win32</span>) executables found for this game. Disable the
        <strong>Windows executables only</strong> filter in Settings to view other platforms.
      </template>
      <template v-else>
        No launchable executables registered by Discord for this game ({{ currentPlatform }}).
      </template>
    </p>

    <div v-if="filteredExecutables.length > 0" class="space-y-2">
      <div
        v-for="executable in filteredExecutables"
        :key="executable.name"
        class="grid grid-cols-[auto_1fr_auto] gap-2.5 items-center rounded-lg border px-2.5 py-2 transition-colors"
        :class="
          gameActions?.isExecutableRunning(executable)
            ? 'border-emerald-500/40 bg-emerald-50/50 dark:bg-emerald-500/10'
            : executable.os === EXECUTABLE_OS.WINDOWS
              ? 'border-slate-200/90 dark:border-slate-800 bg-slate-50/80 dark:bg-slate-950/50 hover:border-sky-500/30'
              : 'border-slate-200/70 dark:border-slate-800/80 bg-slate-50/40 dark:bg-slate-950/30'
        "
      >
        <!-- OS Badge -->
        <div>
          <span
            class="inline-flex items-center rounded-md px-2 py-0.5 text-[11px] leading-4 tracking-tight"
            :class="
              executable.os === EXECUTABLE_OS.WINDOWS
                ? 'bg-sky-500/15 text-sky-700 dark:text-sky-300 ring-1 ring-inset ring-sky-500/30 font-semibold'
                : 'bg-slate-200/80 text-slate-600 dark:bg-slate-800 dark:text-slate-400 font-medium'
            "
          >
            {{ executable.os }}
          </span>
        </div>

        <!-- Path Breadcrumbs -->
        <div class="relative overflow-hidden min-w-0">
          <div class="flex flex-nowrap items-center overflow-x-auto scrollbar-none max-w-full pr-4 fade-right gap-1">
            <span
              v-for="(section, i) in splitExecutableName(executable)"
              :key="i"
              class="font-mono text-xs rounded-md border border-slate-200/90 dark:border-slate-700/80 bg-white dark:bg-slate-900 text-slate-700 dark:text-slate-200 px-2 py-0.5 whitespace-nowrap"
            >
              {{ section }}
            </span>
          </div>
        </div>

        <!-- Launch / Stop Button -->
        <div class="justify-self-end">
          <button
            type="button"
            class="rounded-lg px-3 py-1.5 text-xs font-semibold text-white shadow-2xs transition-colors min-w-[60px]"
            :class="
              gameActions?.isExecutableRunning(executable)
                ? 'bg-rose-600 hover:bg-rose-500'
                : 'bg-indigo-600 hover:bg-indigo-500'
            "
            @click="handleLaunch(executable)"
          >
            {{ gameActions?.isExecutableRunning(executable) ? 'Stop' : 'Play' }}
          </button>
        </div>
      </div>
    </div>
  </div>
</template>

<script setup lang="ts">
import { useGlobalState } from '@/composables/app-state';
import { EXECUTABLE_OS, GameActionsKey, getCurrentOS, isMacOS } from '@/constants/constants';
import type { GameActionsProvider, Game, GameExecutable } from '@/types/types';
import { path } from '@tauri-apps/api';
import { computed, inject } from 'vue';

const props = defineProps<{
  game: Game;
}>();

const emit = defineEmits<{
  play: [{ game: Game; executable: GameExecutable }];
  stop: [{ game: Game; executable: GameExecutable }];
  install_and_play: [{ game: Game; executable: GameExecutable }];
}>();

const { settings } = useGlobalState();
const gameActions = inject<GameActionsProvider>(GameActionsKey);

function isValidPath(name: string) {
  const illegalChars = ['>', '<', ':', '"', '|', '?', '*'];
  return !illegalChars.some((char) => name.includes(char));
}

function prioritizeExecutables(list: GameExecutable[]): GameExecutable[] {
  return [...list].sort((a, b) => {
    const aWin = a.os === EXECUTABLE_OS.WINDOWS ? 0 : 1;
    const bWin = b.os === EXECUTABLE_OS.WINDOWS ? 0 : 1;
    if (aWin !== bWin) return aWin - bWin;

    const aLauncher = a.is_launcher ? 1 : 0;
    const bLauncher = b.is_launcher ? 1 : 0;
    return aLauncher - bLauncher;
  });
}

const validExecutables = computed(() =>
  props.game.executables.filter((executable) => isValidPath(executable.name))
);

const currentPlatform = getCurrentOS();
const isMac = isMacOS();

const filteredExecutables = computed(() => {
  if (settings.value.win32Only) {
    return prioritizeExecutables(
      validExecutables.value.filter((executable) => executable.os === EXECUTABLE_OS.WINDOWS)
    );
  }

  const win32Matches = validExecutables.value.filter(
    (executable) => executable.os === EXECUTABLE_OS.WINDOWS
  );
  const platformMatches = validExecutables.value.filter(
    (executable) => executable.os === currentPlatform
  );

  // On Windows (or when win32 executables exist alongside others), keep win32 prioritized clearly
  if (currentPlatform === EXECUTABLE_OS.WINDOWS && win32Matches.length > 0) {
    return prioritizeExecutables(win32Matches);
  }

  if (platformMatches.length > 0) {
    return prioritizeExecutables(platformMatches);
  }

  return prioritizeExecutables(validExecutables.value);
});

const hasWin32InList = computed(() =>
  filteredExecutables.value.some((executable) => executable.os === EXECUTABLE_OS.WINDOWS)
);

const usingCrossPlatformFallback = computed(() => {
  if (validExecutables.value.length === 0) {
    return false;
  }
  return !validExecutables.value.some((executable) => executable.os === currentPlatform);
});

function splitExecutableName(executable: GameExecutable) {
  const allSections = executable.name.split(/\\|\//);
  const last = executable.name.split(/\\|\//).pop();
  const name = last?.split('.').slice(0, -1).join('.') || last;
  return [...allSections.slice(0, -1), name];
}

function getExecutablePath(executable: GameExecutable) {
  const allSections = executable.name.split(/\\|\//);
  return [...allSections.slice(0, -1)].join(path.sep());
}

function getFilename(executable: GameExecutable) {
  return executable.name.split(/\\|\//).pop();
}

function handleLaunch(executable: GameExecutable) {
  console.log('Launching game:', props.game);
  if (executable.is_running) {
    emit('stop', {
      game: props.game,
      executable: {
        path: getExecutablePath(executable),
        segments: splitExecutableName(executable).length,
        filename: getFilename(executable),
        ...executable,
      },
    });
  } else if (!gameActions?.isGameExecutableInstalled(executable)) {
    emit('install_and_play', {
      game: props.game,
      executable: {
        path: getExecutablePath(executable),
        segments: splitExecutableName(executable).length,
        filename: getFilename(executable),
        ...executable,
      },
    });
  } else {
    emit('play', {
      game: props.game,
      executable: {
        path: getExecutablePath(executable),
        segments: splitExecutableName(executable).length,
        filename: getFilename(executable),
        ...executable,
      },
    });
  }
}
</script>

<style scoped>
.fade-right {
  -webkit-mask-image: linear-gradient(to right, black 85%, transparent 100%);
  mask-image: linear-gradient(to right, black 85%, transparent 100%);
}

.scrollbar-none {
  scrollbar-width: none;
  -ms-overflow-style: none;
}

.scrollbar-none::-webkit-scrollbar {
  display: none;
}
</style>
