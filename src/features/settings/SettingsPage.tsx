import { useEffect, useState } from 'react'
import { isEnabled, enable, disable } from '@tauri-apps/plugin-autostart'
import { Monitor, Moon, Sun, Globe, Thermometer, Timer, ShieldCheck, Info } from 'lucide-react'
import { Page } from '@/components/shared/Page'
import { Section } from '@/components/shared/Section'
import { ErrorState, Loading } from '@/components/shared/States'
import { KeyValueTable, type KVRow } from '@/components/shared/KeyValueTable'
import { SUPPORTED_LANGUAGES, type Language } from '@/i18n'
import { useAsync } from '@/hooks/useAsync'
import { usePreferences, type ThemeMode } from '@/hooks/usePreferences'
import { api } from '@/services/api'
import type { TempUnit } from '@/services/format'
import { defaultExportPrivacy } from '@/types'

export default function SettingsPage() {
  const { preferences, setPreferences, setExportPrivacy, refreshIntervals } = usePreferences()
  const appInfo = useAsync(() => api.appInfo())
  const [autostart, setAutostart] = useState<boolean | null>(null)

  useEffect(() => {
    let cancelled = false
    isEnabled()
      .then((v) => {
        if (!cancelled) setAutostart(v)
      })
      .catch(() => {
        if (!cancelled) setAutostart(null)
      })
    return () => {
      cancelled = true
    }
  }, [])

  const toggleAutostart = async () => {
    try {
      if (autostart) {
        await disable()
        setAutostart(false)
      } else {
        await enable()
        setAutostart(true)
      }
      setPreferences({ autostart: !autostart })
    } catch {
      // keep previous state; the OS refused the change
    }
  }

  const privacyOptions: { key: keyof ReturnType<typeof defaultExportPrivacy>; label: string }[] = [
    { key: 'includeUsername', label: 'Username' },
    { key: 'includeHostname', label: 'Hostname' },
    { key: 'includeSerialNumbers', label: 'Serial numbers' },
    { key: 'includeMacAddresses', label: 'MAC addresses' },
    { key: 'includeIpAddresses', label: 'IP addresses' },
    { key: 'includeWifiNames', label: 'Wi-Fi names' },
  ]

  return (
    <Page title="Settings" description="Appearance, monitoring, privacy and startup preferences. Stored locally only.">
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
        <Section title="Appearance" subtitle="Theme and language">
          <div className="flex flex-col gap-3">
            <div className="flex flex-wrap gap-2">
              {(
                [
                  { mode: 'light' as ThemeMode, icon: Sun, label: 'Light' },
                  { mode: 'dark' as ThemeMode, icon: Moon, label: 'Dark' },
                  { mode: 'system' as ThemeMode, icon: Monitor, label: 'System' },
                ]
              ).map(({ mode, icon: Icon, label }) => (
                <button
                  key={mode}
                  type="button"
                  onClick={() => setPreferences({ theme: mode })}
                  className={`inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-sm ${
                    preferences.theme === mode
                      ? 'border-brand-500 bg-brand-500/10 font-medium text-brand-600 dark:text-brand-300'
                      : 'border-edge bg-panel text-subdued hover:bg-panel-soft'
                  }`}
                  aria-pressed={preferences.theme === mode}
                >
                  <Icon size={14} aria-hidden /> {label}
                </button>
              ))}
            </div>
            <label className="flex items-center gap-2 text-sm text-ink">
              <Globe size={15} className="text-subdued" aria-hidden />
              Language
              <select
                value={preferences.language}
                onChange={(e) => setPreferences({ language: e.target.value as Language })}
                className="rounded-lg border border-edge bg-panel px-2 py-1.5 text-sm text-ink"
              >
                {SUPPORTED_LANGUAGES.map((l) => (
                  <option key={l.code} value={l.code}>{l.label}</option>
                ))}
              </select>
            </label>
            <label className="flex items-center gap-2 text-sm text-ink">
              <Thermometer size={15} className="text-subdued" aria-hidden />
              Temperature unit
              <select
                value={preferences.tempUnit}
                onChange={(e) => setPreferences({ tempUnit: e.target.value as TempUnit })}
                className="rounded-lg border border-edge bg-panel px-2 py-1.5 text-sm text-ink"
              >
                <option value="c">°C (Celsius)</option>
                <option value="f">°F (Fahrenheit)</option>
              </select>
            </label>
          </div>
        </Section>

        <Section title="Monitoring" subtitle="Live sampling cadence used by Overview, Monitoring and Processes">
          <div className="flex items-center gap-2">
            <Timer size={15} className="text-subdued" aria-hidden />
            <span className="text-sm text-subdued">Refresh interval</span>
            {refreshIntervals.map((ms) => (
              <button
                key={ms}
                type="button"
                onClick={() => setPreferences({ refreshIntervalMs: ms })}
                className={`rounded-lg border px-2.5 py-1 text-xs font-medium ${
                  preferences.refreshIntervalMs === ms
                    ? 'border-brand-500 bg-brand-500/10 text-brand-600 dark:text-brand-300'
                    : 'border-edge bg-panel text-subdued hover:bg-panel-soft'
                }`}
                aria-pressed={preferences.refreshIntervalMs === ms}
              >
                {ms / 1000}s
              </button>
            ))}
          </div>
          <p className="mt-2 text-xs text-subdued">
            Sampling is throttled when the window is hidden, and the sample history is capped to keep SysAtlas itself
            lightweight.
          </p>
        </Section>

        <Section title="Privacy" subtitle="Defaults applied to exports and snapshots; the live view is unaffected">
          <label className="flex items-start gap-2 text-sm text-ink">
            <input
              type="checkbox"
              checked={preferences.includeSerialNumbers}
              onChange={(e) => setPreferences({ includeSerialNumbers: e.target.checked })}
            />
            <span>
              Show serial numbers in the app (device serials, disk serials, monitor serials).
              <span className="block text-xs text-subdued">
                Off by default. Serial numbers are sensitive identifiers and are never included in exports unless
                explicitly enabled there too.
              </span>
            </span>
          </label>
          <div className="mt-3">
            <p className="mb-1.5 flex items-center gap-1.5 text-sm text-subdued">
              <ShieldCheck size={14} aria-hidden /> Export/snapshot privacy defaults (all off by default)
            </p>
            <div className="flex flex-wrap gap-2">
              {privacyOptions.map((opt) => (
                <label key={opt.key} className="flex items-center gap-1.5 rounded-md border border-edge bg-panel-soft px-2 py-1 text-xs text-ink">
                  <input
                    type="checkbox"
                    checked={preferences.exportPrivacy[opt.key]}
                    onChange={(e) => setExportPrivacy({ [opt.key]: e.target.checked })}
                  />
                  {opt.label}
                </label>
              ))}
            </div>
          </div>
        </Section>

        <Section title="Startup" subtitle="Optional; off by default. No background services are installed.">
          <label className="flex items-center gap-2 text-sm text-ink">
            <input
              type="checkbox"
              checked={autostart === true}
              disabled={autostart === null}
              onChange={() => void toggleAutostart()}
            />
            Launch SysAtlas when the system starts
          </label>
          {autostart === null ? (
            <p className="mt-1 text-xs text-subdued">Autostart status is unavailable on this platform.</p>
          ) : null}
        </Section>

        <Section title="About" subtitle="Build and data-location information">
          {appInfo.error ? (
            <ErrorState message={appInfo.error} onRetry={appInfo.refresh} />
          ) : !appInfo.data ? (
            <Loading label="Loading app info…" />
          ) : (
            <KeyValueTable
              rows={[
                { key: 'Version', value: appInfo.data.version },
                { key: 'Platform', value: `${appInfo.data.platformLabel} (${appInfo.data.os}/${appInfo.data.arch})` },
                { key: 'Snapshot schema', value: `v${appInfo.data.schemaVersion}` },
                { key: 'App data directory', value: <span className="font-mono text-xs">{appInfo.data.dataDir}</span> },
                { key: 'Snapshot store', value: <span className="font-mono text-xs">{appInfo.data.snapshotStore}</span> },
                { key: 'Network', value: 'Core functionality works fully offline. No telemetry, no accounts, no uploads.' },
              ] as KVRow[]}
            />
          )}
          <p className="mt-3 flex items-start gap-1.5 text-xs text-subdued">
            <Info size={13} className="mt-0.5 shrink-0" aria-hidden />
            SysAtlas collects system information locally on this machine. No data leaves your computer unless you
            explicitly export it to a file of your choice.
          </p>
        </Section>
      </div>
    </Page>
  )
}
