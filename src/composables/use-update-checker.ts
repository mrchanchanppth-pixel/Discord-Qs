import { ref, shallowRef } from 'vue';
import { createSharedComposable, tryOnMounted } from '@vueuse/core';
import { check, type Update } from '@tauri-apps/plugin-updater';
import { relaunch } from '@tauri-apps/plugin-process';

function isTauriEnvironment(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

function createUpdateChecker() {
  const pendingUpdate = shallowRef<Update | null>(null);
  const isUpdateAvailable = ref(false);
  const availableVersion = ref<string | null>(null);
  const isInstallingUpdate = ref(false);
  const downloadProgress = ref(0);
  const hasCheckedOnce = ref(false);

  async function checkForUpdates(): Promise<void> {
    if (import.meta.env.DEV && typeof window !== 'undefined') {
      const params = new URLSearchParams(window.location.search);
      if (params.get('previewUpdate') === '1') {
        isUpdateAvailable.value = true;
        availableVersion.value = '1.0.7';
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
      } else {
        pendingUpdate.value = null;
        isUpdateAvailable.value = false;
        availableVersion.value = null;
      }
    } catch {
      // Remain completely silent when offline or when latest.json is not yet published
      pendingUpdate.value = null;
      isUpdateAvailable.value = false;
      availableVersion.value = null;
    } finally {
      hasCheckedOnce.value = true;
    }
  }

  async function installUpdateAndRestart(): Promise<void> {
    if (isInstallingUpdate.value) return;

    if (import.meta.env.DEV && !pendingUpdate.value && isUpdateAvailable.value) {
      isInstallingUpdate.value = true;
      downloadProgress.value = 42;
      return;
    }

    const update = pendingUpdate.value;
    if (!update) return;

    isInstallingUpdate.value = true;
    downloadProgress.value = 0;

    let downloadedBytes = 0;
    let totalBytes = 0;

    try {
      await update.downloadAndInstall(
        (event) => {
          if (event.event === 'Started') {
            totalBytes = event.data.contentLength ?? 0;
            downloadedBytes = 0;
          } else if (event.event === 'Progress') {
            downloadedBytes += event.data.chunkLength;
            if (totalBytes > 0) {
              downloadProgress.value = Math.min(
                99,
                Math.round((downloadedBytes / totalBytes) * 100)
              );
            }
          } else if (event.event === 'Finished') {
            downloadProgress.value = 100;
          }
        },
        { restartAfterInstall: true }
      );

      await relaunch();
    } catch (error) {
      console.error('Failed to install update:', error);
      isInstallingUpdate.value = false;
      downloadProgress.value = 0;
    }
  }

  tryOnMounted(() => {
    if (!hasCheckedOnce.value) {
      void checkForUpdates();
    }
  });

  return {
    isUpdateAvailable,
    availableVersion,
    isInstallingUpdate,
    downloadProgress,
    checkForUpdates,
    installUpdateAndRestart,
  };
}

export const useUpdateChecker = createSharedComposable(createUpdateChecker);
