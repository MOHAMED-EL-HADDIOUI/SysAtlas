/** Formatting helpers shared by every page. Pure and unit-tested. */

export type TempUnit = 'c' | 'f'

const bytesFormatter = new Intl.NumberFormat('en-US', {
  maximumFractionDigits: 1,
})

const intFormatter = new Intl.NumberFormat('en-US')

export function formatBytes(bytes: number, opts: { binary?: boolean } = {}): string {
  if (!Number.isFinite(bytes) || bytes < 0) return '—'
  // Binary (IEC) units are the default, matching the Rust core's formatter.
  const binary = opts.binary ?? true
  const base = binary ? 1024 : 1000
  const units = binary
    ? ['B', 'KiB', 'MiB', 'GiB', 'TiB', 'PiB']
    : ['B', 'kB', 'MB', 'GB', 'TB', 'PB']
  let value = bytes
  let unit = 0
  while (value >= base && unit < units.length - 1) {
    value /= base
    unit += 1
  }
  if (unit === 0) return `${intFormatter.format(Math.round(value))} ${units[unit]}`
  return `${bytesFormatter.format(value)} ${units[unit]}`
}

export function formatBytesPerSec(bytesPerSec: number): string {
  return `${formatBytes(bytesPerSec)}/s`
}

export function formatPercent(value: number, digits = 1): string {
  if (!Number.isFinite(value)) return '—'
  return `${value.toFixed(digits)}%`
}

export function formatNumber(value: number | null | undefined, digits = 0): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '—'
  return value.toLocaleString('en-US', {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
  })
}

export function formatMhz(mhz: number | null | undefined): string {
  if (mhz === null || mhz === undefined) return '—'
  if (mhz >= 1000) return `${(mhz / 1000).toFixed(2)} GHz`
  return `${formatNumber(mhz)} MHz`
}

export function formatTemperature(celsius: number | null | undefined, unit: TempUnit = 'c'): string {
  if (celsius === null || celsius === undefined || !Number.isFinite(celsius)) return '—'
  if (unit === 'f') return `${((celsius * 9) / 5 + 32).toFixed(1)} °F`
  return `${celsius.toFixed(1)} °C`
}

export function formatDuration(totalSeconds: number): string {
  if (!Number.isFinite(totalSeconds) || totalSeconds < 0) return '—'
  const s = Math.floor(totalSeconds)
  const days = Math.floor(s / 86400)
  const hours = Math.floor((s % 86400) / 3600)
  const minutes = Math.floor((s % 3600) / 60)
  const seconds = s % 60
  const parts: string[] = []
  if (days > 0) parts.push(`${days}d`)
  if (hours > 0 || days > 0) parts.push(`${hours}h`)
  if (minutes > 0 || hours > 0 || days > 0) parts.push(`${minutes}m`)
  parts.push(`${seconds}s`)
  return parts.join(' ')
}

export function formatEpochMs(ms: number | null | undefined): string {
  if (ms === null || ms === undefined || ms <= 0) return '—'
  return new Date(ms).toLocaleString()
}

export function formatClock(ms: number): string {
  return new Date(ms).toLocaleTimeString()
}

export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value))
}

export function round1(value: number): number {
  return Math.round(value * 10) / 10
}

/** Human label for the normalized platform family. */
export function platformLabel(family: string): string {
  switch (family) {
    case 'windows':
      return 'Windows'
    case 'macos':
      return 'macOS'
    case 'linux':
      return 'Linux'
    default:
      return 'Unknown'
  }
}
