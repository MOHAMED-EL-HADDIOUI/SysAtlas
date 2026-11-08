import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react'
import type { Language } from '@/i18n'
import type { TempUnit } from '@/services/format'
import type { ExportPrivacy } from '@/types'
import { defaultExportPrivacy } from '@/types'

export type ThemeMode = 'light' | 'dark' | 'system'

export interface Preferences {
  theme: ThemeMode
  language: Language
  tempUnit: TempUnit
  refreshIntervalMs: number
  includeSerialNumbers: boolean
  exportPrivacy: ExportPrivacy
  autostart: boolean
}

const DEFAULTS: Preferences = {
  theme: 'system',
  language: 'en',
  tempUnit: 'c',
  refreshIntervalMs: 2000,
  includeSerialNumbers: false,
  exportPrivacy: defaultExportPrivacy(),
  autostart: false,
}

const STORAGE_KEY = 'sysatlas.preferences.v1'

const REFRESH_INTERVALS = [1000, 2000, 5000, 10000] as const

function load(): Preferences {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY)
    if (!raw) return DEFAULTS
    const parsed = JSON.parse(raw) as Partial<Preferences>
    return {
      ...DEFAULTS,
      ...parsed,
      exportPrivacy: { ...DEFAULTS.exportPrivacy, ...parsed.exportPrivacy },
    }
  } catch {
    return DEFAULTS
  }
}

interface PreferencesContextValue {
  preferences: Preferences
  setPreferences: (patch: Partial<Preferences>) => void
  setExportPrivacy: (patch: Partial<ExportPrivacy>) => void
  refreshIntervals: readonly number[]
}

const PreferencesContext = createContext<PreferencesContextValue | null>(null)

export function PreferencesProvider({ children }: { children: ReactNode }) {
  const [preferences, setPreferencesState] = useState<Preferences>(load)

  useEffect(() => {
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(preferences))
    } catch {
      // storage may be unavailable (private mode); preferences stay in memory
    }
  }, [preferences])

  const setPreferences = useCallback((patch: Partial<Preferences>) => {
    setPreferencesState((prev) => ({ ...prev, ...patch }))
  }, [])

  const setExportPrivacy = useCallback((patch: Partial<ExportPrivacy>) => {
    setPreferencesState((prev) => ({
      ...prev,
      exportPrivacy: { ...prev.exportPrivacy, ...patch },
    }))
  }, [])

  const value = useMemo<PreferencesContextValue>(
    () => ({ preferences, setPreferences, setExportPrivacy, refreshIntervals: REFRESH_INTERVALS }),
    [preferences, setPreferences, setExportPrivacy],
  )

  return <PreferencesContext.Provider value={value}>{children}</PreferencesContext.Provider>
}

export function usePreferences(): PreferencesContextValue {
  const ctx = useContext(PreferencesContext)
  if (!ctx) throw new Error('usePreferences must be used inside PreferencesProvider')
  return ctx
}
