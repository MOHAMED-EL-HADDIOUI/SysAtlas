/**
 * Minimal i18n infrastructure. English is complete; additional locales can be
 * added by extending `dictionaries` — the settings page lists what exists.
 */

export type Language = 'en'

export const SUPPORTED_LANGUAGES: { code: Language; label: string }[] = [
  { code: 'en', label: 'English' },
]

const en = {
  appName: 'SysAtlas',
  appTagline: 'Know your machine. Understand everything.',
  nav: {
    overview: 'Overview',
    system: 'Operating System',
    cpu: 'CPU',
    gpu: 'GPU',
    memory: 'Memory',
    storage: 'Storage',
    battery: 'Battery & Power',
    network: 'Network',
    motherboard: 'Motherboard',
    peripherals: 'Peripherals',
    processes: 'Processes',
    monitoring: 'Monitoring',
    diagnostics: 'Diagnostics',
    reports: 'Reports',
    settings: 'Settings',
  },
  common: {
    loading: 'Loading…',
    error: 'Something went wrong',
    retry: 'Retry',
    refresh: 'Refresh',
    empty: 'No data available',
    unsupported: 'Unsupported',
    permissionRequired: 'Permission required',
    source: 'Source',
    copy: 'Copy',
    copied: 'Copied',
    close: 'Close',
    save: 'Save',
    cancel: 'Cancel',
    run: 'Run checks',
    live: 'Live',
    historical: 'Historical',
    notAvailable: 'Not available',
  },
} as const

export type Dictionary = typeof en

const dictionaries: Record<Language, Dictionary> = { en }

export function useI18n(language: Language) {
  const dict = dictionaries[language] ?? en
  const t = <K extends keyof Dictionary>(key: K): Dictionary[K] => dict[key]
  return { t, dict, language }
}
