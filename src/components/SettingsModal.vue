<script setup lang="ts">
import { ref, watch } from 'vue';
import { onKeyStroke } from '@vueuse/core';
import { useGlobalState, type AppSettings } from '@/composables/app-state';

const {
  settings,
  isSettingsOpen,
  closeSettings,
  resetSettings,
  hasDiscordToken,
  maskedTokenPreview,
  refreshTokenStatus,
  saveDiscordToken,
} = useGlobalState();

const tokenInput = ref('');
const isTokenVisible = ref(false);
const isSavingToken = ref(false);
const tokenFeedback = ref<{ kind: 'saved' | 'cleared' | 'error'; message: string } | null>(null);
let feedbackTimer: ReturnType<typeof setTimeout> | null = null;

onKeyStroke('Escape', (e) => {
  if (isSettingsOpen.value) {
    e.preventDefault();
    closeSettings();
  }
});

watch(
  isSettingsOpen,
  async (open) => {
    if (typeof document !== 'undefined') {
      document.body.style.overflow = open ? 'hidden' : '';
    }
    if (open) {
      isTokenVisible.value = false;
      tokenFeedback.value = null;
      tokenInput.value = '';
      await refreshTokenStatus();
    } else {
      isTokenVisible.value = false;
      tokenInput.value = '';
    }
  },
  { immediate: true }
);

function setTimedFeedback(kind: 'saved' | 'cleared' | 'error', message: string) {
  tokenFeedback.value = { kind, message };
  if (feedbackTimer) {
    clearTimeout(feedbackTimer);
  }
  feedbackTimer = setTimeout(() => {
    tokenFeedback.value = null;
  }, 3500);
}

async function handleSaveToken() {
  const trimmed = tokenInput.value.trim();
  if (!trimmed) {
    if (hasDiscordToken.value) {
      setTimedFeedback('saved', 'Encrypted token is active on this device.');
    } else {
      setTimedFeedback('error', 'Paste your Discord User Token before saving.');
    }
    return;
  }

  isSavingToken.value = true;
  try {
    const status = await saveDiscordToken(trimmed);
    tokenInput.value = '';
    isTokenVisible.value = false;
    if (status.has_token) {
      setTimedFeedback('saved', 'Token encrypted & saved on this device.');
    } else {
      setTimedFeedback('cleared', 'Stored token cleared.');
    }
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    setTimedFeedback('error', `Failed to save token: ${msg}`);
  } finally {
    isSavingToken.value = false;
  }
}

async function handleClearToken() {
  isSavingToken.value = true;
  try {
    await saveDiscordToken('');
    tokenInput.value = '';
    isTokenVisible.value = false;
    setTimedFeedback('cleared', 'Stored token cleared.');
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    setTimedFeedback('error', `Failed to clear token: ${msg}`);
  } finally {
    isSavingToken.value = false;
  }
}

interface SettingItem {
  key: keyof AppSettings;
  label: string;
  description: string;
}

const appearanceSettings: SettingItem[] = [
  {
    key: 'darkMode',
    label: 'Dark mode',
    description: 'Use high-contrast dark surfaces across the app.',
  },
  {
    key: 'persistGames',
    label: 'Remember added games',
    description: 'Keep your selected games list saved between launches.',
  },
];

const workflowSettings: SettingItem[] = [
  {
    key: 'win32Only',
    label: 'Windows (win32) executables only',
    description: 'Hide macOS and Linux executables in search and game actions.',
  },
  {
    key: 'autoSelectOnAdd',
    label: 'Auto-select game when added',
    description: 'Open Game Actions immediately after clicking + Add.',
  },
  {
    key: 'showExperimentalTools',
    label: 'Experimental RPC & Playground',
    description: 'Show the Test RPC button and Playground tab.',
  },
];

function toggleSetting(key: keyof AppSettings) {
  settings.value[key] = !settings.value[key];
}
</script>

<template>
  <Teleport to="body">
    <Transition
      enter-active-class="transition duration-150 ease-out"
      enter-from-class="opacity-0"
      enter-to-class="opacity-100"
      leave-active-class="transition duration-120 ease-in"
      leave-from-class="opacity-100"
      leave-to-class="opacity-0"
    >
      <div
        v-if="isSettingsOpen"
        class="fixed inset-0 z-50 flex items-center justify-center bg-slate-950/65 backdrop-blur-xs p-4"
        @click.self="closeSettings()"
      >
        <div
          role="dialog"
          aria-modal="true"
          aria-labelledby="settings-modal-title"
          class="w-full max-w-md rounded-xl bg-white dark:bg-slate-900 border border-slate-200 dark:border-slate-800 shadow-xl overflow-hidden"
        >
          <!-- Header -->
          <div class="flex items-center justify-between px-5 py-4 border-b border-slate-200/80 dark:border-slate-800">
            <div>
              <h2 id="settings-modal-title" class="text-base font-semibold text-slate-900 dark:text-slate-100">
                Settings
              </h2>
              <p class="text-xs text-slate-500 dark:text-slate-400 mt-0.5">
                Configure Discord authentication, appearance, and game controls.
              </p>
            </div>
            <button
              type="button"
              aria-label="Close settings"
              class="inline-flex h-8 w-8 items-center justify-center rounded-lg text-slate-400 transition-colors hover:bg-slate-100 hover:text-slate-700 dark:hover:bg-slate-800 dark:hover:text-slate-200"
              @click="closeSettings()"
            >
              <svg class="h-4 w-4" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">
                <path
                  d="M6.28 5.22a.75.75 0 00-1.06 1.06L8.94 10l-3.72 3.72a.75.75 0 101.06 1.06L10 11.06l3.72 3.72a.75.75 0 101.06-1.06L11.06 10l3.72-3.72a.75.75 0 00-1.06-1.06L10 8.94 6.28 5.22z"
                />
              </svg>
            </button>
          </div>

          <!-- Body -->
          <div class="px-5 py-4 space-y-5 max-h-[72vh] overflow-y-auto">
            <!-- Discord User Token Management -->
            <section aria-labelledby="settings-token-heading">
              <div class="flex items-center justify-between gap-2 mb-2">
                <h3
                  id="settings-token-heading"
                  class="text-xs font-semibold text-slate-500 dark:text-slate-400"
                >
                  Discord Account Authentication
                </h3>
                <span
                  v-if="hasDiscordToken"
                  class="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 text-emerald-700 dark:text-emerald-300 px-2 py-0.5 text-[11px] font-medium font-mono"
                >
                  <span class="h-1.5 w-1.5 rounded-full bg-emerald-500" />
                  {{ maskedTokenPreview }}
                </span>
                <span
                  v-else
                  class="inline-flex items-center rounded-full bg-slate-100 dark:bg-slate-800 text-slate-500 dark:text-slate-400 px-2 py-0.5 text-[11px] font-medium"
                >
                  Not set
                </span>
              </div>

              <div class="rounded-xl border border-slate-200/80 dark:border-slate-800 bg-slate-50/60 dark:bg-slate-950/40 p-3.5 space-y-2.5">
                <div>
                  <label
                    for="discord-user-token-input"
                    class="block text-sm font-medium text-slate-900 dark:text-slate-100"
                  >
                    Discord User Token
                  </label>
                  <p class="text-xs text-slate-500 dark:text-slate-400 mt-0.5 leading-relaxed">
                    Used automatically by PlayStation 5 and Busy Game modes. Saved strictly on your own PC.
                  </p>
                </div>

                <div class="relative flex items-center">
                  <input
                    id="discord-user-token-input"
                    v-model="tokenInput"
                    :type="isTokenVisible ? 'text' : 'password'"
                    autocomplete="off"
                    autocapitalize="off"
                    spellcheck="false"
                    :placeholder="
                      hasDiscordToken
                        ? 'Encrypted token active — paste new token to replace...'
                        : 'Paste Discord User Token...'
                    "
                    class="w-full h-9.5 pl-3 pr-9 font-mono text-xs bg-white dark:bg-slate-900 text-slate-900 dark:text-slate-100 placeholder:text-slate-400 dark:placeholder:text-slate-500 border border-slate-300/90 dark:border-slate-700 rounded-lg transition-colors focus:border-indigo-500 dark:focus:border-indigo-400"
                    @keydown.enter.prevent="handleSaveToken()"
                  />
                  <button
                    type="button"
                    :aria-label="isTokenVisible ? 'Hide Discord User Token' : 'Show Discord User Token'"
                    :title="isTokenVisible ? 'Hide token' : 'Show token'"
                    class="absolute right-1.5 rounded-md p-1.5 text-slate-400 hover:text-slate-700 hover:bg-slate-100 dark:hover:text-slate-200 dark:hover:bg-slate-800 transition-colors"
                    @click="isTokenVisible = !isTokenVisible"
                  >
                    <!-- Eye-Off Icon when visible -->
                    <svg
                      v-if="isTokenVisible"
                      class="h-4 w-4"
                      viewBox="0 0 20 20"
                      fill="currentColor"
                      aria-hidden="true"
                    >
                      <path
                        fill-rule="evenodd"
                        d="M3.28 2.22a.75.75 0 00-1.06 1.06l14.5 14.5a.75.75 0 101.06-1.06l-1.745-1.745a10.029 10.029 0 003.3-4.38 1.651 1.651 0 000-1.185A10.004 10.004 0 009.999 3a9.956 9.956 0 00-4.744 1.194L3.28 2.22zM7.752 6.69l1.092 1.092a2.5 2.5 0 013.374 3.373l1.091 1.092a4 4 0 00-5.557-5.557z"
                        clip-rule="evenodd"
                      />
                      <path
                        d="M10.748 13.93l2.523 2.523a9.987 9.987 0 01-3.27.547c-4.258 0-7.894-2.66-9.337-6.41a1.651 1.651 0 010-1.186A10.007 10.007 0 012.839 6.02L6.07 9.252a4 4 0 004.678 4.678z"
                      />
                    </svg>
                    <!-- Eye Icon when masked -->
                    <svg
                      v-else
                      class="h-4 w-4"
                      viewBox="0 0 20 20"
                      fill="currentColor"
                      aria-hidden="true"
                    >
                      <path d="M10 12.5a2.5 2.5 0 100-5 2.5 2.5 0 000 5z" />
                      <path
                        fill-rule="evenodd"
                        d="M.664 10.59a1.651 1.651 0 010-1.186A10.004 10.004 0 0110 3c4.257 0 7.893 2.66 9.336 6.41.147.381.146.804 0 1.186A10.004 10.004 0 0110 17c-4.257 0-7.893-2.66-9.336-6.41zM14 10a4 4 0 11-8 0 4 4 0 018 0z"
                        clip-rule="evenodd"
                      />
                    </svg>
                  </button>
                </div>

                <div class="flex items-center justify-between gap-2 pt-0.5">
                  <div class="min-w-0">
                    <Transition
                      enter-active-class="transition duration-150 ease-out"
                      enter-from-class="opacity-0 -translate-y-0.5"
                      enter-to-class="opacity-100 translate-y-0"
                      leave-active-class="transition duration-150 ease-in"
                      leave-from-class="opacity-100"
                      leave-to-class="opacity-0"
                    >
                      <span
                        v-if="tokenFeedback"
                        class="inline-flex items-center gap-1 text-xs font-medium"
                        :class="{
                          'text-emerald-600 dark:text-emerald-400': tokenFeedback.kind === 'saved',
                          'text-slate-500 dark:text-slate-400': tokenFeedback.kind === 'cleared',
                          'text-rose-600 dark:text-rose-400': tokenFeedback.kind === 'error',
                        }"
                      >
                        <span v-if="tokenFeedback.kind === 'saved'">✓</span>
                        {{ tokenFeedback.message }}
                      </span>
                    </Transition>
                  </div>

                  <div class="flex items-center gap-1.5 shrink-0">
                    <button
                      v-if="hasDiscordToken || tokenInput.length > 0"
                      type="button"
                      :disabled="isSavingToken"
                      class="h-8 rounded-lg px-2.5 text-xs font-medium text-slate-500 transition-colors hover:bg-rose-50 hover:text-rose-600 disabled:opacity-50 dark:text-slate-400 dark:hover:bg-rose-500/10 dark:hover:text-rose-400"
                      @click="handleClearToken()"
                    >
                      Clear
                    </button>
                    <button
                      type="button"
                      :disabled="isSavingToken"
                      class="h-8 rounded-lg bg-indigo-600 px-3.5 text-xs font-semibold text-white shadow-2xs transition-colors hover:bg-indigo-500 disabled:opacity-60"
                      @click="handleSaveToken()"
                    >
                      {{ isSavingToken ? 'Saving...' : 'Save Token' }}
                    </button>
                  </div>
                </div>
              </div>
            </section>

            <!-- Appearance -->
            <section aria-labelledby="settings-appearance-heading">
              <h3
                id="settings-appearance-heading"
                class="text-xs font-semibold text-slate-500 dark:text-slate-400 mb-2"
              >
                General & Appearance
              </h3>
              <div class="divide-y divide-slate-100 dark:divide-slate-800/80 rounded-xl border border-slate-200/80 dark:border-slate-800 bg-slate-50/60 dark:bg-slate-950/40 px-3.5">
                <div
                  v-for="item in appearanceSettings"
                  :key="item.key"
                  class="flex items-center justify-between gap-4 py-3"
                >
                  <div
                    class="min-w-0 flex-1 cursor-pointer"
                    @click="toggleSetting(item.key)"
                  >
                    <div
                      :id="`setting-label-${item.key}`"
                      class="text-sm font-medium text-slate-900 dark:text-slate-100"
                    >
                      {{ item.label }}
                    </div>
                    <p
                      :id="`setting-desc-${item.key}`"
                      class="text-xs text-slate-500 dark:text-slate-400 mt-0.5 leading-relaxed"
                    >
                      {{ item.description }}
                    </p>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    :aria-checked="settings[item.key]"
                    :aria-labelledby="`setting-label-${item.key}`"
                    :aria-describedby="`setting-desc-${item.key}`"
                    class="relative inline-flex h-6 w-11 shrink-0 items-center rounded-full transition-colors duration-150"
                    :class="settings[item.key] ? 'bg-indigo-600' : 'bg-slate-300 dark:bg-slate-700'"
                    @click="toggleSetting(item.key)"
                  >
                    <span
                      aria-hidden="true"
                      class="inline-block h-4.5 w-4.5 transform rounded-full bg-white shadow-xs transition-transform duration-150"
                      :class="settings[item.key] ? 'translate-x-5.5' : 'translate-x-0.75'"
                    />
                  </button>
                </div>
              </div>
            </section>

            <!-- Workflow -->
            <section aria-labelledby="settings-workflow-heading">
              <h3
                id="settings-workflow-heading"
                class="text-xs font-semibold text-slate-500 dark:text-slate-400 mb-2"
              >
                Search & Game Controls
              </h3>
              <div class="divide-y divide-slate-100 dark:divide-slate-800/80 rounded-xl border border-slate-200/80 dark:border-slate-800 bg-slate-50/60 dark:bg-slate-950/40 px-3.5">
                <div
                  v-for="item in workflowSettings"
                  :key="item.key"
                  class="flex items-center justify-between gap-4 py-3"
                >
                  <div
                    class="min-w-0 flex-1 cursor-pointer"
                    @click="toggleSetting(item.key)"
                  >
                    <div
                      :id="`setting-label-${item.key}`"
                      class="text-sm font-medium text-slate-900 dark:text-slate-100"
                    >
                      {{ item.label }}
                    </div>
                    <p
                      :id="`setting-desc-${item.key}`"
                      class="text-xs text-slate-500 dark:text-slate-400 mt-0.5 leading-relaxed"
                    >
                      {{ item.description }}
                    </p>
                  </div>
                  <button
                    type="button"
                    role="switch"
                    :aria-checked="settings[item.key]"
                    :aria-labelledby="`setting-label-${item.key}`"
                    :aria-describedby="`setting-desc-${item.key}`"
                    class="relative inline-flex h-6 w-11 shrink-0 items-center rounded-full transition-colors duration-150"
                    :class="settings[item.key] ? 'bg-indigo-600' : 'bg-slate-300 dark:bg-slate-700'"
                    @click="toggleSetting(item.key)"
                  >
                    <span
                      aria-hidden="true"
                      class="inline-block h-4.5 w-4.5 transform rounded-full bg-white shadow-xs transition-transform duration-150"
                      :class="settings[item.key] ? 'translate-x-5.5' : 'translate-x-0.75'"
                    />
                  </button>
                </div>
              </div>
            </section>
          </div>

          <!-- Footer -->
          <div class="flex items-center justify-between px-5 py-3.5 border-t border-slate-200/80 dark:border-slate-800 bg-slate-50/70 dark:bg-slate-900/80">
            <button
              type="button"
              class="h-8 rounded-lg px-2.5 text-xs font-medium text-slate-500 transition-colors hover:bg-slate-200/60 hover:text-slate-800 dark:text-slate-400 dark:hover:bg-slate-800 dark:hover:text-slate-200"
              @click="resetSettings()"
            >
              Reset defaults
            </button>
            <button
              type="button"
              class="h-9 rounded-lg bg-indigo-600 px-4 text-sm font-medium text-white shadow-2xs transition-colors hover:bg-indigo-500"
              @click="closeSettings()"
            >
              Done
            </button>
          </div>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>
