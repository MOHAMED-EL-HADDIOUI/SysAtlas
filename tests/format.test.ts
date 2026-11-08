import { describe, expect, it } from 'vitest'
import {
  clamp,
  formatBytes,
  formatBytesPerSec,
  formatDuration,
  formatMhz,
  formatPercent,
  formatTemperature,
  platformLabel,
  round1,
} from '@/services/format'

describe('formatBytes', () => {
  it('formats zero and small values', () => {
    expect(formatBytes(0)).toBe('0 B')
    expect(formatBytes(512)).toBe('512 B')
  })

  it('formats binary units by default (1024)', () => {
    expect(formatBytes(1024)).toBe('1 KiB')
    expect(formatBytes(8_000_000_000)).toBe('7.5 GiB')
  })

  it('formats decimal units when asked', () => {
    expect(formatBytes(1_000_000_000, { binary: false })).toBe('1 GB')
  })

  it('handles invalid input gracefully', () => {
    expect(formatBytes(-5)).toBe('—')
    expect(formatBytes(Number.NaN)).toBe('—')
  })
})

describe('formatBytesPerSec', () => {
  it('appends /s', () => {
    expect(formatBytesPerSec(2048)).toBe('2 KiB/s')
  })
})

describe('formatPercent', () => {
  it('rounds to one decimal by default', () => {
    expect(formatPercent(37.567)).toBe('37.6%')
    expect(formatPercent(40, 0)).toBe('40%')
  })

  it('handles NaN', () => {
    expect(formatPercent(Number.NaN)).toBe('—')
  })
})

describe('formatDuration', () => {
  it('formats days/hours/minutes/seconds', () => {
    expect(formatDuration(90061)).toBe('1d 1h 1m 1s')
    expect(formatDuration(59)).toBe('59s')
    expect(formatDuration(3600)).toBe('1h 0m 0s')
  })
})

describe('formatMhz', () => {
  it('uses GHz above 1000 MHz', () => {
    expect(formatMhz(3200)).toBe('3.20 GHz')
    expect(formatMhz(800)).toBe('800 MHz')
    expect(formatMhz(null)).toBe('—')
  })
})

describe('formatTemperature', () => {
  it('converts C to F', () => {
    expect(formatTemperature(0, 'c')).toBe('0.0 °C')
    expect(formatTemperature(100, 'c')).toBe('100.0 °C')
    expect(formatTemperature(100, 'f')).toBe('212.0 °F')
    expect(formatTemperature(null)).toBe('—')
  })
})

describe('misc', () => {
  it('clamp bounds values', () => {
    expect(clamp(5, 0, 10)).toBe(5)
    expect(clamp(-1, 0, 10)).toBe(0)
    expect(clamp(11, 0, 10)).toBe(10)
  })

  it('round1 rounds to one decimal', () => {
    expect(round1(1.26)).toBe(1.3)
  })

  it('platformLabel maps families', () => {
    expect(platformLabel('linux')).toBe('Linux')
    expect(platformLabel('macos')).toBe('macOS')
    expect(platformLabel('weird')).toBe('Unknown')
  })
})
