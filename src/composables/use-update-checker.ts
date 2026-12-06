import { ref } from 'vue';
import { createSharedComposable, tryOnMounted } from '@vueuse/core';
import { invoke } from '@tauri-apps/api/core';
import { getVersion } from '@tauri-apps/api/app';
import { openUrl } from '@tauri-apps/plugin-opener';
import packageJson from '../../package.json';
import type { UpdateCheckInfo } from '@/types/types';

const GITHUB_LATEST_RELEASE_API =
  'https://api.github.com/repos/mrchanchanppth-pixel/Discord-Qs/releases/latest';
const LATEST_RELEASE_PAGE_URL =
  'https://github.com/mrchanchanppth-pixel/Discord-Qs/releases/latest';

function isTauriEnvironment(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export function parseSemverTuple(raw: string): [number, number, number] | null {
  const cleaned = raw.trim().replace(/^[vV]/, '').split(/[-+]/)[0]?.trim() ?? '';
  if (!cleaned) return null;
  const parts = cleaned.split('.');
  if (parts.length > 3) return null;
  const nums = [parts[0] ?? '0', parts[1] ?? '0', parts[2] ?? '0'].map((p) =>
    /^\d+$/.test(p) ? Number(p) : NaN
  );
  if (nums.some((n) => Number.isNaN(n))) return null;
  return [nums[0], nums[1], nums[2]];
}

export function isRemoteVersionNewer(currentVersion: string, remoteTag: string): boolean {
  const localTuple = parseSemverTuple(currentVersion);
  const remoteTuple = parseSemverTuple(remoteTag);
  if (!localTuple || !remoteTuple) return false;
  for (let i = 0; i < 3; i++) {
    if (remoteTuple[i] > localTuple[i]) return true;
    if (remoteTuple[i] < localTuple[i]) return false;
  }
  return false;
}

function createUpdateChecker() {
  const updateInfo = ref<UpdateCheckInfo>({
    update_available: false,
    current_version: packageJson.version,
    latest_tag: null,
    latest_version: null,
    release_name: null,
    release_notes: null,
    release_url: LATEST_RELEASE_PAGE_URL,
    published_at: null,
  });

  const isUpdateModalOpen = ref(false);
  const hasCheckedOnce = ref(false);

  async function checkForUpdates(): Promise<void> {
    if (import.meta.env.DEV && typeof window !== 'undefined') {
      const params = new URLSearchParams(window.location.search);
      if (params.get('previewUpdate') === '1') {
        updateInfo.value = {
          update_available: true,
          current_version: packageJson.version,
          latest_tag: 'v1.0.2',
          latest_version: '1.0.2',
          release_name: 'Discord Quest & PS5 Presence Manager v1.0.2',
          release_notes:
            "### What's Fixed & Improved\n- **PS5 Spoof Fix:** Resolved camelCase `appId` and `gameName` command parameters.\n- **Smart Update Checker:** Silent startup check with formatted release notes and one-click `.zip` download.",
          release_url: LATEST_RELEASE_PAGE_URL,
          published_at: new Date().toISOString(),
        };
        hasCheckedOnce.value = true;
        return;
      }
    }

    if (isTauriEnvironment()) {
      try {
        const result = await invoke<UpdateCheckInfo>('check_for_app_update');
        updateInfo.value = result;
        hasCheckedOnce.value = true;
        return;
      } catch {
        // Silent failure if offline or command unavailable
      }
    }

    // Fallback check using getVersion() / package.json + fetch when outside Tauri runtime
    let localVersion = packageJson.version;
    if (isTauriEnvironment()) {
      try {
        localVersion = await getVersion();
      } catch {
        localVersion = packageJson.version;
      }
    }

    try {
      const controller = new AbortController();
      const timeoutId = setTimeout(() => controller.abort(), 8000);
      const res = await fetch(GITHUB_LATEST_RELEASE_API, {
        headers: { Accept: 'application/vnd.github+json' },
        signal: controller.signal,
      });
      clearTimeout(timeoutId);

      if (!res.ok) return;
      const data = await res.json();
      if (!data || data.draft || data.prerelease || typeof data.tag_name !== 'string') {
        return;
      }

      if (!isRemoteVersionNewer(localVersion, data.tag_name)) {
        updateInfo.value = {
          ...updateInfo.value,
          update_available: false,
          current_version: localVersion,
        };
        return;
      }

      const cleanVer = data.tag_name.trim().replace(/^[vV]/, '');
      updateInfo.value = {
        update_available: true,
        current_version: localVersion,
        latest_tag: `v${cleanVer}`,
        latest_version: cleanVer,
        release_name: typeof data.name === 'string' && data.name.trim() ? data.name : null,
        release_notes: typeof data.body === 'string' && data.body.trim() ? data.body : null,
        release_url: LATEST_RELEASE_PAGE_URL,
        published_at: typeof data.published_at === 'string' ? data.published_at : null,
      };
    } catch {
      // Remain completely silent when offline or rate-limited
    } finally {
      hasCheckedOnce.value = true;
    }
  }

  function openUpdateModal() {
    isUpdateModalOpen.value = true;
  }

  function closeUpdateModal() {
    isUpdateModalOpen.value = false;
  }

  async function openLatestReleasePage() {
    const targetUrl = updateInfo.value.release_url || LATEST_RELEASE_PAGE_URL;
    if (isTauriEnvironment()) {
      try {
        await openUrl(targetUrl);
        return;
      } catch {
        // Fallback to window.open if opener plugin fails
      }
    }
    if (typeof window !== 'undefined') {
      window.open(targetUrl, '_blank', 'noopener,noreferrer');
    }
  }

  tryOnMounted(() => {
    if (!hasCheckedOnce.value) {
      void checkForUpdates();
    }
  });

  return {
    updateInfo,
    isUpdateModalOpen,
    checkForUpdates,
    openUpdateModal,
    closeUpdateModal,
    openLatestReleasePage,
  };
}

export const useUpdateChecker = createSharedComposable(createUpdateChecker);
