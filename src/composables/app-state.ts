import type { TokenStatus } from '@/types/types'
import { invoke } from '@tauri-apps/api/core'
import { createGlobalState, useStorage } from '@vueuse/core'
import { computed, type ComputedRef, type Ref, type ShallowRef, shallowRef, triggerRef, watch } from 'vue'

export const Pages = {
  HOME: 'home',
  PLAYSTATION: 'playstation',
  PLAYGROUND: 'playground',
  BUSY_GAME: 'busy_game',
} as const

export type Pages = (typeof Pages)[keyof typeof Pages]

export interface AppLogObject {
  type: 'info' | 'error' | 'warning' | 'debug'
  message: string
  timestamp: Date
}

export interface AppSettings {
  darkMode: boolean
  win32Only: boolean
  autoSelectOnAdd: boolean
  persistGames: boolean
  showExperimentalTools: boolean
}

export interface UseGlobalStateReturn {
  page: ShallowRef<Pages>
  count: ShallowRef<number>
  doubleCount: ComputedRef<number>
  setPage: (newPage: Pages) => void
  increment: () => void
  logs: ShallowRef<AppLogObject[]>
  addLog: {
    (type: 'info' | 'error' | 'warning' | 'debug', newLog: string): void
    (newLog: string): void
  }
  clearLogs: () => void
  settings: Ref<AppSettings>
  isSettingsOpen: ShallowRef<boolean>
  openSettings: () => void
  closeSettings: () => void
  resetSettings: () => void
  hasDiscordToken: ShallowRef<boolean>
  maskedTokenPreview: ShallowRef<string>
  refreshTokenStatus: () => Promise<void>
  loadDiscordToken: () => Promise<string>
  saveDiscordToken: (token: string) => Promise<TokenStatus>
}

const FALLBACK_TOKEN_KEY = 'dqc-discord-token-v1'

function isTauriEnvironment(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

function maskClientSideToken(raw: string): string {
  const clean = raw.trim().replace(/^["']+|["']+$/g, '').trim()
  if (!clean) return ''
  if (clean.length <= 10) return '••••••••'
  return `${clean.slice(0, 4)}••••••••${clean.slice(-4)}`
}

export function createDefaultSettings(): AppSettings {
  return {
    darkMode: true,
    win32Only: false,
    autoSelectOnAdd: true,
    persistGames: true,
    showExperimentalTools: true,
  }
}

export const useGlobalState = createGlobalState(() => {
  const page = shallowRef<Pages>(Pages.HOME)
  const logs = shallowRef<AppLogObject[]>([])
  const count = shallowRef(0)
  const isSettingsOpen = shallowRef(false)
  const hasDiscordToken = shallowRef(false)
  const maskedTokenPreview = shallowRef('')

  const settings = useStorage<AppSettings>(
    'dqc-settings-v1',
    createDefaultSettings(),
    undefined,
    { mergeDefaults: true }
  )

  watch(
    () => settings.value.darkMode,
    (isDark) => {
      if (typeof document !== 'undefined') {
        document.documentElement.classList.toggle('dark', isDark)
        document.documentElement.style.colorScheme = isDark ? 'dark' : 'light'
      }
    },
    { immediate: true }
  )

  watch(
    () => settings.value.showExperimentalTools,
    (enabled) => {
      if (!enabled && page.value === Pages.PLAYGROUND) {
        page.value = Pages.HOME
      }
    }
  )

  const doubleCount = computed(() => count.value * 2)

  function increment() {
    count.value++
  }

  function setPage(newPage: Pages) {
    page.value = newPage
  }

  function openSettings() {
    isSettingsOpen.value = true
  }

  function closeSettings() {
    isSettingsOpen.value = false
  }

  function resetSettings() {
    settings.value = createDefaultSettings()
  }

  async function refreshTokenStatus() {
    if (isTauriEnvironment()) {
      try {
        const status = await invoke<TokenStatus>('get_discord_token_status')
        hasDiscordToken.value = status.has_token
        maskedTokenPreview.value = status.masked_preview
        return
      } catch {
        // Fallback below if command unavailable
      }
    }
    if (typeof localStorage !== 'undefined') {
      const stored = localStorage.getItem(FALLBACK_TOKEN_KEY) || ''
      hasDiscordToken.value = stored.trim().length > 0
      maskedTokenPreview.value = maskClientSideToken(stored)
    }
  }

  async function loadDiscordToken(): Promise<string> {
    if (isTauriEnvironment()) {
      try {
        return await invoke<string>('get_discord_token')
      } catch {
        return ''
      }
    }
    if (typeof localStorage !== 'undefined') {
      return localStorage.getItem(FALLBACK_TOKEN_KEY) || ''
    }
    return ''
  }

  async function saveDiscordToken(token: string): Promise<TokenStatus> {
    const clean = token.trim().replace(/^["']+|["']+$/g, '').trim()
    if (isTauriEnvironment()) {
      const status = await invoke<TokenStatus>('save_discord_token', { token: clean })
      hasDiscordToken.value = status.has_token
      maskedTokenPreview.value = status.masked_preview
      return status
    }

    if (typeof localStorage !== 'undefined') {
      if (clean) {
        localStorage.setItem(FALLBACK_TOKEN_KEY, clean)
      } else {
        localStorage.removeItem(FALLBACK_TOKEN_KEY)
      }
    }
    const status: TokenStatus = {
      has_token: clean.length > 0,
      masked_preview: maskClientSideToken(clean),
    }
    hasDiscordToken.value = status.has_token
    maskedTokenPreview.value = status.masked_preview
    return status
  }

  void refreshTokenStatus()

  function addLog(type: string | 'info' | 'error' | 'warning' | 'debug', newLog?: string) {
    if (!newLog) {
      newLog = type
      type = 'info'
    }
    const formattedLog = `${newLog}`
    logs.value.push({
      type: type as 'info' | 'error' | 'warning' | 'debug',
      message: formattedLog,
      timestamp: new Date(),
    })
    triggerRef(logs)
  }

  function clearLogs() {
    logs.value = []
  }

  return {
    page,
    count,
    doubleCount,
    setPage,
    increment,
    logs,
    addLog,
    clearLogs,
    settings,
    isSettingsOpen,
    openSettings,
    closeSettings,
    resetSettings,
    hasDiscordToken,
    maskedTokenPreview,
    refreshTokenStatus,
    loadDiscordToken,
    saveDiscordToken,
  } as UseGlobalStateReturn
})
