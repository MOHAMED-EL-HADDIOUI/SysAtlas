import { beforeEach, describe, expect, it, vi } from 'vitest'
import { invoke } from '@tauri-apps/api/core'
import { api, isTauriRuntime } from '@/services/api'
import { makeLive, makeSnapshot } from './fixtures'

const mockedInvoke = vi.mocked(invoke)

beforeEach(() => {
  mockedInvoke.mockReset()
  // Simulate running inside the Tauri webview.
  Object.defineProperty(window, '__TAURI_INTERNALS__', { value: {}, configurable: true })
})

describe('isTauriRuntime', () => {
  it('is true when the Tauri internals flag exists', () => {
    expect(isTauriRuntime()).toBe(true)
  })

  it('is false in a plain browser and commands refuse to run', async () => {
    delete (window as unknown as Record<string, unknown>)['__TAURI_INTERNALS__']
    expect(isTauriRuntime()).toBe(false)
    // ensureTauri throws synchronously, so wrap in a closure for .rejects.
    await expect(async () => api.liveMetrics()).rejects.toThrow(/desktop app/)
    expect(mockedInvoke).not.toHaveBeenCalled()
  })
})

describe('command names and argument mapping', () => {
  it('system_snapshot maps includeSerialNumbers to camelCase and returns the snapshot', async () => {
    const snapshot = makeSnapshot()
    mockedInvoke.mockResolvedValueOnce(snapshot)
    const result = await api.systemSnapshot(true)
    expect(mockedInvoke).toHaveBeenCalledWith('system_snapshot', { includeSerialNumbers: true })
    expect(result).toEqual(snapshot)
  })

  it('live_metrics invokes the live monitor', async () => {
    const live = makeLive()
    mockedInvoke.mockResolvedValueOnce(live)
    const result = await api.liveMetrics()
    expect(mockedInvoke).toHaveBeenCalledWith('live_metrics')
    expect(result.sampleState).toBe('live')
  })

  it('process_list clamps the limit and forwards the query', async () => {
    mockedInvoke.mockResolvedValue({ timestamp: 1, totalProcesses: 0, processes: [], ownerResolution: '', pathVisibility: '', notes: [] })
    await api.processList({ limit: 999_999, includePaths: true, sortBy: 'memory' })
    expect(mockedInvoke).toHaveBeenCalledWith('process_list', {
      query: { limit: 5000, includePaths: true, sortBy: 'memory' },
    })
    await api.processList({ limit: 0, includePaths: false, sortBy: 'pid' })
    expect(mockedInvoke).toHaveBeenLastCalledWith('process_list', {
      query: { limit: 1, includePaths: false, sortBy: 'pid' },
    })
  })

  it('export_report forwards format, privacy and sections', async () => {
    mockedInvoke.mockResolvedValueOnce({
      filename: 'sysatlas-x.json',
      mimeType: 'application/json',
      contents: '{}',
      redactionsApplied: ['username'],
      generatedAt: 1,
    })
    const privacy = {
      includeUsername: false,
      includeHostname: false,
      includeSerialNumbers: false,
      includeMacAddresses: false,
      includeIpAddresses: false,
      includeWifiNames: false,
    }
    await api.exportReport({ format: 'csv', privacy, sections: ['cpu', 'memory'] })
    expect(mockedInvoke).toHaveBeenCalledWith('export_report', {
      request: { format: 'csv', privacy, sections: ['cpu', 'memory'] },
    })
  })

  it('snapshot id commands validate ids before invoking', async () => {
    // Validation throws synchronously, so wrap in a closure for .rejects.
    await expect(async () => api.loadSnapshot('../etc/passwd')).rejects.toThrow(/invalid snapshot id/i)
    await expect(async () => api.deleteSnapshot('')).rejects.toThrow(/invalid snapshot id/i)
    await expect(async () => api.compareSnapshots('ok-id', 'bad id!')).rejects.toThrow(/invalid snapshot id/i)
    expect(mockedInvoke).not.toHaveBeenCalled()

    mockedInvoke.mockResolvedValueOnce({ id: 'snap-1' })
    await api.loadSnapshot('snap-1')
    expect(mockedInvoke).toHaveBeenCalledWith('load_snapshot', { id: 'snap-1' })
  })

  it('save_snapshot rejects over-long or control-character labels', async () => {
    const privacy = {
      includeUsername: false,
      includeHostname: false,
      includeSerialNumbers: false,
      includeMacAddresses: false,
      includeIpAddresses: false,
      includeWifiNames: false,
    }
    await expect(async () => api.saveSnapshot({ label: 'x'.repeat(81), privacy })).rejects.toThrow(/80 characters/)
    await expect(async () => api.saveSnapshot({ label: 'bad\nlabel', privacy })).rejects.toThrow(/control characters/)
    expect(mockedInvoke).not.toHaveBeenCalled()
  })
})

describe('error propagation', () => {
  it('surfaces backend errors to the caller', async () => {
    mockedInvoke.mockRejectedValueOnce('invalid snapshot id')
    await expect(api.loadSnapshot('snap-1')).rejects.toBe('invalid snapshot id')
  })
})
