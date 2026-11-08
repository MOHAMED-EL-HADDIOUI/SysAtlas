import { act, cleanup, renderHook } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

vi.mock('@/services/api', async () => {
  const { makeLive } = await import('./fixtures')
  return {
    isTauriRuntime: () => true,
    api: {
      liveMetrics: vi.fn().mockResolvedValue(makeLive()),
    },
  }
})

import { api } from '@/services/api'
import { MAX_HISTORY, useLiveMetrics } from '@/hooks/useLiveMetrics'
import { makeLive } from './fixtures'

const mockedApi = vi.mocked(api)

let hidden = false

beforeEach(() => {
  vi.useFakeTimers()
  hidden = false
  Object.defineProperty(document, 'hidden', {
    configurable: true,
    get: () => hidden,
  })
  mockedApi.liveMetrics.mockClear()
  mockedApi.liveMetrics.mockImplementation(async () => makeLive())
})

afterEach(() => {
  cleanup()
  vi.useRealTimers()
  Object.defineProperty(document, 'hidden', {
    configurable: true,
    get: () => false,
  })
})

describe('useLiveMetrics — polling lifecycle', () => {
  it('polls immediately on mount and then once per interval', async () => {
    const { result } = renderHook(() => useLiveMetrics(1000, true))
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0)
    })
    expect(result.current).toHaveLength(1)
    expect(mockedApi.liveMetrics).toHaveBeenCalledTimes(1)

    await act(async () => {
      await vi.advanceTimersByTimeAsync(3000)
    })
    expect(mockedApi.liveMetrics).toHaveBeenCalledTimes(4)
    expect(result.current).toHaveLength(4)
  })

  it('clamps the interval to a 500 ms minimum', async () => {
    renderHook(() => useLiveMetrics(10, true))
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0)
    })
    expect(mockedApi.liveMetrics).toHaveBeenCalledTimes(1)
    await act(async () => {
      // 400 ms is below the clamp -> no tick yet; 600 ms crosses it once.
      await vi.advanceTimersByTimeAsync(400)
    })
    expect(mockedApi.liveMetrics).toHaveBeenCalledTimes(1)
    await act(async () => {
      await vi.advanceTimersByTimeAsync(200)
    })
    expect(mockedApi.liveMetrics).toHaveBeenCalledTimes(2)
  })

  it('caps the retained history at MAX_HISTORY samples', async () => {
    const { result } = renderHook(() => useLiveMetrics(1000, true))
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0)
    })
    await act(async () => {
      // 130 s at 1 s interval -> 131 polls total, but only MAX_HISTORY kept.
      await vi.advanceTimersByTimeAsync(130_000)
    })
    expect(mockedApi.liveMetrics.mock.calls.length).toBeGreaterThan(MAX_HISTORY)
    expect(result.current).toHaveLength(MAX_HISTORY)
  })

  it('skips polling while the document is hidden and resumes when visible', async () => {
    const { result } = renderHook(() => useLiveMetrics(1000, true))
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0)
    })
    expect(result.current).toHaveLength(1)

    hidden = true
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000)
    })
    expect(mockedApi.liveMetrics).toHaveBeenCalledTimes(1)
    expect(result.current).toHaveLength(1)

    hidden = false
    await act(async () => {
      await vi.advanceTimersByTimeAsync(2000)
    })
    expect(mockedApi.liveMetrics).toHaveBeenCalledTimes(3)
    expect(result.current).toHaveLength(3)
  })

  it('clears the interval on unmount so no zombie timer keeps polling', async () => {
    const { result, unmount } = renderHook(() => useLiveMetrics(1000, true))
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0)
    })
    expect(result.current).toHaveLength(1)

    unmount()
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10_000)
    })
    expect(mockedApi.liveMetrics).toHaveBeenCalledTimes(1)
  })

  it('drops a failed sample and keeps the last good one (no error storm)', async () => {
    const { result } = renderHook(() => useLiveMetrics(1000, true))
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0)
    })
    expect(result.current).toHaveLength(1)

    mockedApi.liveMetrics.mockRejectedValueOnce(new Error('monitor engine unavailable'))
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000)
    })
    expect(result.current).toHaveLength(1)
    expect(mockedApi.liveMetrics).toHaveBeenCalledTimes(2)

    // Next tick recovers.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000)
    })
    expect(result.current).toHaveLength(2)
    expect(mockedApi.liveMetrics).toHaveBeenCalledTimes(3)
  })

  it('does not poll at all when disabled, and clears samples', async () => {
    const { result, rerender } = renderHook(
      ({ enabled }) => useLiveMetrics(1000, enabled),
      { initialProps: { enabled: true } },
    )
    await act(async () => {
      await vi.advanceTimersByTimeAsync(2000)
    })
    expect(result.current.length).toBeGreaterThan(0)

    rerender({ enabled: false })
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0)
    })
    expect(result.current).toHaveLength(0)
    const calls = mockedApi.liveMetrics.mock.calls.length
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000)
    })
    expect(mockedApi.liveMetrics).toHaveBeenCalledTimes(calls)
  })
})
