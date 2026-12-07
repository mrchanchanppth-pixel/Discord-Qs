import { computed, ref, shallowRef } from 'vue';
import { createSharedComposable, tryOnMounted, useIntervalFn } from '@vueuse/core';
import { invoke } from '@tauri-apps/api/core';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';

export type UpdatePhase = 'idle' | 'downloading' | 'ready' | 'installing';

function isTauriEnvironment(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

function createUpdateChecker() {
  const pendingUpdate = shallowRef<Update | null>(null);
  const isUpdateAvailable = ref(false);
  const availableVersion = ref<string | null>(null);
  const updatePhase = ref<UpdatePhase>('idle');
  const downloadProgress = ref(0);
  const hasCheckedOnce = ref(false);
  const autoInstallQueued = ref(false);

  let activeDownloadPromise: Promise<boolean> | null = null;

  const isDownloadingUpdate = computed(() => updatePhase.value === 'downloading');
  const isReadyToInstall = computed(() => updatePhase.value === 'ready');
  const isInstallingUpdate = computed(
    () =>
      updatePhase.value === 'installing' ||
      (updatePhase.value === 'downloading' && autoInstallQueued.value)
  );

  async function gracefulShutdownBeforeInstall(): Promise<void> {
    if (!isTauriEnvironment()) return;
    await Promise.allSettled([
      invoke('stop_badge_leveling'),
      invoke('stop_ps5_spoof'),
    ]);
  }

  async function startBackgroundDownload(update: Update): Promise<boolean> {
    if (updatePhase.value === 'ready') return true;
    if (activeDownloadPromise) return activeDownloadPromise;

    updatePhase.value = 'downloading';
    downloadProgress.value = 0;

    let downloadedBytes = 0;
    let totalBytes = 0;

    activeDownloadPromise = (async () => {
      try {
        await update.download((event) => {
          if (event.event === 'Started') {
            totalBytes = event.data.contentLength ?? 0;
            downloadedBytes = 0;
            downloadProgress.value = 2;
          } else if (event.event === 'Progress') {
            downloadedBytes += event.data.chunkLength;
            if (totalBytes > 0) {
              downloadProgress.value = Math.min(
                99,
                Math.max(2, Math.round((downloadedBytes / totalBytes) * 100))
              );
            } else {
              downloadProgress.value = Math.min(95, downloadProgress.value + 5);
            }
          } else if (event.event === 'Finished') {
            downloadProgress.value = 100;
          }
        });

        downloadProgress.value = 100;
        updatePhase.value = 'ready';
        return true;
      } catch (error) {
        console.error('Background update download failed:', error);
        updatePhase.value = 'idle';
        downloadProgress.value = 0;
        autoInstallQueued.value = false;
        return false;
      } finally {
        activeDownloadPromise = null;
      }
    })();

    return activeDownloadPromise;
  }

  async function applyDownloadedUpdate(update: Update): Promise<void> {
    updatePhase.value = 'installing';
    downloadProgress.value = 100;
    try {
      await gracefulShutdownBeforeInstall();
      // On Windows NSIS (`installMode: "passive"`), `install({ restartAfterInstall: true })`
      // automatically closes DC Quest, displays the native Windows passive progress bar,
      // and relaunches the updated app upon completion.
      await update.install({ restartAfterInstall: true });
      await relaunch();
    } catch (error) {
      console.error('Failed to install update:', error);
      updatePhase.value = 'ready';
      autoInstallQueued.value = false;
    }
  }

  async function checkForUpdates(): Promise<void> {
    if (
      updatePhase.value === 'downloading' ||
      updatePhase.value === 'ready' ||
      updatePhase.value === 'installing'
    ) {
      return;
    }

    if (import.meta.env.DEV && typeof window !== 'undefined') {
      const params = new URLSearchParams(window.location.search);
      if (params.get('previewUpdate') === '1') {
        isUpdateAvailable.value = true;
        availableVersion.value = '2.0.2';
        updatePhase.value = 'ready';
        downloadProgress.value = 100;
        hasCheckedOnce.value = true;
        return;
      }
    }

    if (!isTauriEnvironment()) {
      hasCheckedOnce.value = true;
      return;
    }

    try {
      const update = await check({ timeout: 10000 });
      if (update) {
        pendingUpdate.value = update;
        isUpdateAvailable.value = true;
        availableVersion.value = update.version;
        // Silently pre-download the update package in the background with live progress
        void startBackgroundDownload(update).then((ok) => {
          if (ok && autoInstallQueued.value && pendingUpdate.value) {
            void applyDownloadedUpdate(pendingUpdate.value);
          }
        });
      } else {
        pendingUpdate.value = null;
        isUpdateAvailable.value = false;
        availableVersion.value = null;
        updatePhase.value = 'idle';
      }
    } catch {
      // Remain completely silent when offline or when latest.json is not yet published
      pendingUpdate.value = null;
      isUpdateAvailable.value = false;
      availableVersion.value = null;
      updatePhase.value = 'idle';
    } finally {
      hasCheckedOnce.value = true;
    }
  }

  async function installUpdateAndRestart(): Promise<void> {
    if (updatePhase.value === 'installing') return;

    if (import.meta.env.DEV && !pendingUpdate.value && isUpdateAvailable.value) {
      updatePhase.value = 'installing';
      downloadProgress.value = 100;
      return;
    }

    const update = pendingUpdate.value;
    if (!update) return;

    if (updatePhase.value === 'ready') {
      await applyDownloadedUpdate(update);
      return;
    }

    // Queue immediate passive install & relaunch as soon as download completes
    autoInstallQueued.value = true;
    const ok = await startBackgroundDownload(update);
    if (ok && pendingUpdate.value) {
      await applyDownloadedUpdate(pendingUpdate.value);
    }
  }

  tryOnMounted(() => {
    if (!hasCheckedOnce.value) {
      void checkForUpdates();
    }
  });

  // Periodic silent background check every 30 minutes
  useIntervalFn(() => {
    if (isTauriEnvironment() && !isUpdateAvailable.value) {
      void checkForUpdates();
    }
  }, 30 * 60 * 1000);

  return {
    isUpdateAvailable,
    availableVersion,
    updatePhase,
    isDownloadingUpdate,
    isReadyToInstall,
    isInstallingUpdate,
    downloadProgress,
    checkForUpdates,
    installUpdateAndRestart,
  };
}

export const useUpdateChecker = createSharedComposable(createUpdateChecker);
