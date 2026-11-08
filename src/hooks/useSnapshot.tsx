import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from 'react'
import { api } from '@/services/api'
import type { SystemSnapshot } from '@/types'
import { usePreferences } from './usePreferences'

interface SnapshotContextValue {
  snapshot: SystemSnapshot | null
  loading: boolean
  error: string | null
  refresh: () => void
}

const SnapshotContext = createContext<SnapshotContextValue | null>(null)

/**
 * Loads the full normalized snapshot once per app run (serial numbers only
 * when the user opted in) and shares it with every page.
 */
export function SnapshotProvider({ children }: { children: ReactNode }) {
  const { preferences } = usePreferences()
  const [snapshot, setSnapshot] = useState<SystemSnapshot | null>(null)
  const [loading, setLoading] = useState(true)
  const [error, setError] = useState<string | null>(null)
  const [tick, setTick] = useState(0)

  const includeSerials = preferences.includeSerialNumbers

  useEffect(() => {
    let cancelled = false
    setLoading(true)
    setError(null)
    api
      .systemSnapshot(includeSerials)
      .then((value) => {
        if (cancelled) return
        setSnapshot(value)
        setLoading(false)
      })
      .catch((err: unknown) => {
        if (cancelled) return
        setError(err instanceof Error ? err.message : String(err))
        setLoading(false)
      })
    return () => {
      cancelled = true
    }
  }, [includeSerials, tick])

  const refresh = useCallback(() => setTick((t) => t + 1), [])

  const value = useMemo<SnapshotContextValue>(
    () => ({ snapshot, loading, error, refresh }),
    [snapshot, loading, error, refresh],
  )

  return <SnapshotContext.Provider value={value}>{children}</SnapshotContext.Provider>
}

export function useSnapshot(): SnapshotContextValue {
  const ctx = useContext(SnapshotContext)
  if (!ctx) throw new Error('useSnapshot must be used inside SnapshotProvider')
  return ctx
}
