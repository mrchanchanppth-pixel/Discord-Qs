<script setup lang="ts">
import { computed } from 'vue';
import { Pages, useGlobalState } from '@/composables/app-state';
import { useUpdateChecker } from '@/composables/use-update-checker';
import SettingsModal from './SettingsModal.vue';

const appState = useGlobalState();
const { page, setPage, settings, isSettingsOpen, openSettings } = appState;
const {
  isUpdateAvailable,
  availableVersion,
  isDownloadingUpdate,
  isReadyToInstall,
  isInstallingUpdate,
  downloadProgress,
  installUpdateAndRestart,
} = useUpdateChecker();

const updateButtonDisabled = computed(() => isInstallingUpdate.value);
</script>

<template>
  <div class="flex h-dvh flex-col overflow-hidden bg-slate-50 text-slate-900 dark:bg-dc-bg dark:text-slate-100">
    <header class="relative z-30 shrink-0 border-b border-slate-200/80 bg-white/95 backdrop-blur-sm dark:border-dc-border dark:bg-dc-panel/95">
      <div class="flex h-14 w-full items-center justify-between gap-3 px-4 sm:px-6 lg:px-8">
        <div class="flex min-w-0 items-center gap-2.5">
          <img src="/logo.svg" alt="DC Quest logo" class="h-7 w-7 shrink-0 rounded-lg" />
          <div class="min-w-0 leading-tight">
            <span class="block truncate text-sm font-semibold tracking-tight text-slate-900 dark:text-white sm:text-base">
              DC Quest
            </span>
            <span class="hidden truncate text-[10px] font-medium uppercase tracking-[0.16em] text-slate-400 dark:text-slate-500 sm:block">
              Discord presence manager
            </span>
          </div>
        </div>

        <nav aria-label="Main navigation">
          <ul class="flex items-center gap-0.5">
            <!-- Seamless Update Pill with Live Download Progress Bar (Hidden unless update available) -->
            <li v-if="isUpdateAvailable" class="mr-1.5">
              <button
                type="button"
                :disabled="updateButtonDisabled"
                :title="
                  availableVersion
                    ? isReadyToInstall
                      ? `Restart to apply update v${availableVersion}`
                      : `Downloading update v${availableVersion} (${downloadProgress}%)`
                    : 'Install update and restart'
                "
                class="relative inline-flex h-8 min-w-[116px] items-center justify-center gap-1.5 overflow-hidden rounded-lg bg-emerald-700/90 px-3 text-xs font-semibold text-white shadow-2xs transition-colors hover:bg-emerald-600 disabled:opacity-85"
                @click="installUpdateAndRestart()"
              >
                <span
                  v-if="isDownloadingUpdate || isInstallingUpdate"
                  aria-hidden="true"
                  class="pointer-events-none absolute inset-y-0 left-0 bg-emerald-500/55 transition-[width] duration-200 ease-out"
                  :style="{ width: `${Math.min(100, Math.max(6, downloadProgress))}%` }"
                />
                <svg
                  v-if="isDownloadingUpdate || isInstallingUpdate"
                  class="relative h-3.5 w-3.5 shrink-0 animate-spin text-white"
                  viewBox="0 0 24 24"
                  fill="none"
                  aria-hidden="true"
                >
                  <circle class="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" stroke-width="3" />
                  <path class="opacity-90" fill="currentColor" d="M4 12a8 8 0 018-8v3a5 5 0 00-5 5H4z" />
                </svg>
                <span v-else class="relative h-1.5 w-1.5 shrink-0 rounded-full bg-white animate-pulse" />
                <span class="relative">
                  {{
                    isDownloadingUpdate
                      ? `Downloading ${downloadProgress}%`
                      : isInstallingUpdate
                        ? 'Restarting...'
                        : 'Restart to Update'
                  }}
                </span>
              </button>
            </li>

            <li>
              <button
                type="button"
                class="h-8 rounded-lg px-3 text-[13px] font-medium transition-colors"
                :class="
                  page === Pages.HOME
                    ? 'bg-indigo-50 text-indigo-700 dark:bg-indigo-500/15 dark:text-indigo-300'
                    : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-slate-800 dark:hover:text-white'
                "
                @click="setPage(Pages.HOME)"
              >
                Home
              </button>
            </li>
            <li>
              <button
                type="button"
                class="inline-flex h-8 items-center gap-1.5 rounded-lg px-3 text-[13px] font-medium transition-colors"
                :class="
                  page === Pages.PLAYSTATION
                    ? 'bg-blue-50 text-blue-700 dark:bg-blue-500/15 dark:text-blue-300'
                    : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-slate-800 dark:hover:text-white'
                "
                @click="setPage(Pages.PLAYSTATION)"
              >
                <svg
                  class="h-4 w-4 shrink-0"
                  :class="
                    page === Pages.PLAYSTATION
                      ? 'text-blue-600 dark:text-blue-400'
                      : 'text-slate-500 dark:text-slate-400'
                  "
                  viewBox="0 0 24 24"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.9"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  aria-hidden="true"
                >
                  <path d="M6 11h4M8 9v4" />
                  <circle cx="15.5" cy="10.5" r="0.9" fill="currentColor" stroke="none" />
                  <circle cx="17.5" cy="12.5" r="0.9" fill="currentColor" stroke="none" />
                  <path d="M7.5 6.5h9a4.5 4.5 0 0 1 4.4 5.4l-.8 3.9a2.7 2.7 0 0 1-4.6 1.3l-1.6-1.6a1.5 1.5 0 0 0-1.1-.5h-1.6a1.5 1.5 0 0 0-1.1.5l-1.6 1.6a2.7 2.7 0 0 1-4.6-1.3l-.8-3.9A4.5 4.5 0 0 1 7.5 6.5Z" />
                </svg>
                <span>PlayStation</span>
              </button>
            </li>
            <li v-if="settings.showExperimentalTools">
              <button
                type="button"
                class="h-8 rounded-lg px-3 text-[13px] font-medium transition-colors"
                :class="
                  page === Pages.PLAYGROUND
                    ? 'bg-indigo-50 text-indigo-700 dark:bg-indigo-500/15 dark:text-indigo-300'
                    : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-slate-800 dark:hover:text-white'
                "
                @click="setPage(Pages.PLAYGROUND)"
              >
                Playground
              </button>
            </li>
            <li>
              <button
                type="button"
                class="inline-flex h-8 items-center gap-1.5 rounded-lg px-3 text-[13px] font-medium transition-colors"
                :class="
                  page === Pages.BUSY_GAME
                    ? 'bg-blue-50 text-blue-700 dark:bg-blue-500/15 dark:text-blue-300'
                    : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-slate-800 dark:hover:text-white'
                "
                @click="setPage(Pages.BUSY_GAME)"
              >
                <svg
                  class="h-4 w-4 shrink-0"
                  :class="
                    page === Pages.BUSY_GAME
                      ? 'text-blue-600 dark:text-blue-400'
                      : 'text-slate-500 dark:text-slate-400'
                  "
                  viewBox="0 0 24 24"
                  fill="none"
                  stroke="currentColor"
                  stroke-width="1.9"
                  stroke-linecap="round"
                  stroke-linejoin="round"
                  aria-hidden="true"
                >
                  <path d="M13 2L4 14h7l-1 8 9-12h-7l1-8z" />
                </svg>
                <span>Busy Game</span>
              </button>
            </li>
            <li aria-hidden="true" class="mx-1 h-4 w-px bg-slate-200 dark:bg-slate-700" />
            <li>
              <button
                type="button"
                class="inline-flex h-8 items-center gap-1.5 rounded-lg px-3 text-[13px] font-medium transition-colors"
                :class="
                  isSettingsOpen
                    ? 'bg-slate-100 text-slate-900 dark:bg-slate-800 dark:text-white'
                    : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900 dark:text-slate-300 dark:hover:bg-slate-800 dark:hover:text-white'
                "
                @click="openSettings()"
              >
                <svg class="h-4 w-4 text-slate-500 dark:text-slate-400" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
                  <path
                    fill-rule="evenodd"
                    d="M7.84 1.804A1 1 0 018.82 1h2.36a1 1 0 01.98.804l.331 1.652a6.993 6.993 0 011.929 1.115l1.598-.54a1 1 0 011.186.447l1.18 2.044a1 1 0 01-.205 1.251l-1.267 1.113a7.047 7.047 0 010 2.228l1.267 1.113a1 1 0 01.206 1.25l-1.18 2.045a1 1 0 01-1.187.447l-1.598-.54a6.993 6.993 0 01-1.929 1.115l-.33 1.652a1 1 0 01-.98.804H8.82a1 1 0 01-.98-.804l-.331-1.652a6.993 6.993 0 01-1.929-1.115l-1.598.54a1 1 0 01-1.186-.447l-1.18-2.044a1 1 0 01.205-1.251l1.267-1.114a7.05 7.05 0 010-2.227L1.821 7.773a1 1 0 01-.206-1.25l1.18-2.045a1 1 0 011.187-.447l1.598.54A6.993 6.993 0 017.51 3.456l.33-1.652zM10 13a3 3 0 100-6 3 3 0 000 6z"
                    clip-rule="evenodd"
                  />
                </svg>
                <span>Settings</span>
              </button>
            </li>
          </ul>
        </nav>
      </div>

      <!-- Thin Seamless Update Download Progress Bar -->
      <div
        v-if="isUpdateAvailable && (isDownloadingUpdate || isInstallingUpdate)"
        role="progressbar"
        aria-label="Update download progress"
        :aria-valuenow="downloadProgress"
        aria-valuemin="0"
        aria-valuemax="100"
        class="h-0.5 w-full overflow-hidden bg-emerald-950/30"
      >
        <div
          class="h-full bg-emerald-400 transition-[width] duration-200 ease-out"
          :style="{ width: `${downloadProgress}%` }"
        />
      </div>
    </header>

    <main class="flex-1 overflow-y-auto">
      <slot></slot>
    </main>

    <SettingsModal />
  </div>
</template>
