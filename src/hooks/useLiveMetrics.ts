import { useEffect, useRef, useState } from 'react'
import { api } from '@/services/api'
import type { LiveMetrics } from '@/types'

export const MAX_HISTORY = 120

/**
 * Polls the low-cost live monitor and keeps a bounded ring of samples so
 * charts show history without unbounded memory growth. Polling stops when
 * the page is hidden.
 */
export function useLiveMetrics(intervalMs: number, enabled: boolean): LiveMetrics[] {
  const [samples, setSamples] = useState<LiveMetrics[]>([])
  const timer = useRef<number | null>(null)

  useEffect(() => {
    if (!enabled) {
      setSamples([])
      return
    }
    let cancelled = false

    const poll = async () => {
      try {
        const sample = await api.liveMetrics()
        if (cancelled) return
        setSamples((prev) => [...prev, sample].slice(-MAX_HISTORY))
      } catch {
        // A failed sample is dropped; the next tick retries. The UI keeps
        // showing the last good sample rather than an error storm.
      }
    }

    void poll()
    timer.current = window.setInterval(() => {
      if (document.hidden) return
      void poll()
    }, Math.max(500, intervalMs))

    return () => {
      cancelled = true
      if (timer.current !== null) window.clearInterval(timer.current)
    }
  }, [intervalMs, enabled])

  return samples
}
