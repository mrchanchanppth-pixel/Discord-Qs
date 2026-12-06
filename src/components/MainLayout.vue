<script setup lang="ts">
import { Pages, useGlobalState } from '@/composables/app-state';
import { useUpdateChecker } from '@/composables/use-update-checker';
import SettingsModal from './SettingsModal.vue';
import UpdateModal from './UpdateModal.vue';

const appState = useGlobalState();
const { page, setPage, settings, isSettingsOpen, openSettings } = appState;
const { updateInfo, openUpdateModal } = useUpdateChecker();
</script>

<template>
  <div class="flex flex-col h-dvh overflow-hidden bg-slate-50 dark:bg-slate-950 text-slate-900 dark:text-slate-100">
    <header class="shrink-0 bg-white/95 dark:bg-slate-900/95 backdrop-blur-xs border-b border-slate-200/80 dark:border-slate-800 z-30">
      <div class="max-w-5xl mx-auto px-5 h-14 flex items-center justify-between gap-4">
        <div class="flex items-center gap-2.5 min-w-0">
          <img src="/logo.svg" alt="Discord Quest & PS5 Presence Manager logo" class="h-7 w-7 shrink-0" />
          <span class="text-sm sm:text-base font-semibold tracking-tight text-slate-900 dark:text-slate-100 truncate">
            Discord Quest &amp; PS5 Presence Manager
          </span>
        </div>

        <nav aria-label="Main navigation">
          <ul class="flex items-center gap-1">
            <!-- Conditional Update Available Badge (Completely Hidden unless a newer GitHub Release exists) -->
            <li v-if="updateInfo.update_available && updateInfo.latest_tag" class="mr-1">
              <button
                type="button"
                :title="`View release notes for ${updateInfo.latest_tag}`"
                class="inline-flex items-center gap-1.5 rounded-full bg-emerald-500/15 hover:bg-emerald-500/25 text-emerald-700 dark:text-emerald-300 ring-1 ring-inset ring-emerald-500/35 px-2.5 py-1 text-xs font-semibold transition-colors"
                @click="openUpdateModal()"
              >
                <span class="h-1.5 w-1.5 rounded-full bg-emerald-500 animate-pulse" />
                <span>Update {{ updateInfo.latest_tag }}</span>
              </button>
            </li>

            <li>
              <button
                type="button"
                class="rounded-lg px-3 py-1.5 text-sm font-medium transition-colors"
                :class="
                  page === Pages.HOME
                    ? 'bg-indigo-50 text-indigo-700 dark:bg-indigo-500/15 dark:text-indigo-300'
                    : 'text-slate-600 hover:text-slate-900 hover:bg-slate-100 dark:text-slate-300 dark:hover:text-white dark:hover:bg-slate-800'
                "
                @click="setPage(Pages.HOME)"
              >
                Home
              </button>
            </li>
            <li>
              <button
                type="button"
                class="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm font-medium transition-colors"
                :class="
                  page === Pages.PLAYSTATION
                    ? 'bg-blue-50 text-blue-700 dark:bg-blue-500/15 dark:text-blue-300'
                    : 'text-slate-600 hover:text-slate-900 hover:bg-slate-100 dark:text-slate-300 dark:hover:text-white dark:hover:bg-slate-800'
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
                class="rounded-lg px-3 py-1.5 text-sm font-medium transition-colors"
                :class="
                  page === Pages.PLAYGROUND
                    ? 'bg-indigo-50 text-indigo-700 dark:bg-indigo-500/15 dark:text-indigo-300'
                    : 'text-slate-600 hover:text-slate-900 hover:bg-slate-100 dark:text-slate-300 dark:hover:text-white dark:hover:bg-slate-800'
                "
                @click="setPage(Pages.PLAYGROUND)"
              >
                Playground
              </button>
            </li>
            <li aria-hidden="true" class="mx-1 h-4 w-px bg-slate-200 dark:bg-slate-800" />
            <li>
              <button
                type="button"
                class="inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-sm font-medium transition-colors"
                :class="
                  isSettingsOpen
                    ? 'bg-slate-100 text-slate-900 dark:bg-slate-800 dark:text-white'
                    : 'text-slate-600 hover:text-slate-900 hover:bg-slate-100 dark:text-slate-300 dark:hover:text-white dark:hover:bg-slate-800'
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
    </header>

    <main class="flex-1 overflow-y-auto">
      <slot></slot>
    </main>

    <SettingsModal />
    <UpdateModal />
  </div>
</template>
