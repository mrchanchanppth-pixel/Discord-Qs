import type { TokenStatus } from '@/types/types'
import { invoke } from '@tauri-apps/api/core'
import { createGlobalState, useStorage } from '@vueuse/core'
import { type Ref, type ShallowRef, shallowRef, triggerRef, watch } from 'vue'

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
  setPage: (newPage: Pages) => void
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
  saveDiscordToken: (token: string) => Promise<TokenStatus>
}

const LEGACY_BROWSER_TOKEN_KEY = 'dqc-discord-token-v1'
const DISCORD_TOKEN_LOG_PATTERN =
  /\b(?:mfa\.[A-Za-z0-9_-]{20,}|[A-Za-z0-9_-]{18,}\.[A-Za-z0-9_-]{4,12}\.[A-Za-z0-9_-]{20,})\b/g

function isTauriEnvironment(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

export function redactSensitiveTokens(text: string): string {
  return text.replace(DISCORD_TOKEN_LOG_PATTERN, '[REDACTED_TOKEN]')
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
  const isSettingsOpen = shallowRef(false)
  const hasDiscordToken = shallowRef(false)
  const maskedTokenPreview = shallowRef('')

  // Purge any legacy browser-stored token on startup; tokens live exclusively in Rust's encrypted vault
  if (typeof localStorage !== 'undefined') {
    try {
      localStorage.removeItem(LEGACY_BROWSER_TOKEN_KEY)
    } catch {
      // Ignore restricted storage contexts
    }
  }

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
    if (!isTauriEnvironment()) {
      hasDiscordToken.value = false
      maskedTokenPreview.value = ''
      return
    }
    try {
      const status = await invoke<TokenStatus>('get_discord_token_status')
      hasDiscordToken.value = status.has_token
      maskedTokenPreview.value = status.masked_preview
    } catch {
      hasDiscordToken.value = false
      maskedTokenPreview.value = ''
    }
  }

  async function saveDiscordToken(token: string): Promise<TokenStatus> {
    if (!isTauriEnvironment()) {
      throw new Error('Encrypted token storage requires the DC Quest desktop application.')
    }
    const clean = token.trim().replace(/^["']+|["']+$/g, '').trim()
    const status = await invoke<TokenStatus>('save_discord_token', { token: clean })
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
    const formattedLog = redactSensitiveTokens(`${newLog}`)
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
    setPage,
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
    saveDiscordToken,
  } as UseGlobalStateReturn
})
