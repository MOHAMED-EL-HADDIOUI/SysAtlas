import { useEffect, useMemo, useState } from 'react'
import { Search, ShieldCheck } from 'lucide-react'
import { Page } from '@/components/shared/Page'
import { DataTable, type Column } from '@/components/shared/DataTable'
import { ErrorState, Loading } from '@/components/shared/States'
import { usePreferences } from '@/hooks/usePreferences'
import { api } from '@/services/api'
import { formatBytes, formatDuration, formatPercent } from '@/services/format'
import type { ProcessInfo, ProcessQuery, ProcessSnapshot, ProcessSortKey } from '@/types'

const LIMITS = [100, 200, 500, 1000]

/**
 * Read-only process viewer. SysAtlas cannot terminate or modify processes;
 * this page only samples metadata from the OS and re-samples on the
 * configured monitoring interval.
 */
export default function ProcessesPage() {
  const { preferences } = usePreferences()
  const [query, setQuery] = useState<ProcessQuery>({ limit: 200, includePaths: false, sortBy: 'cpu' })
  const [search, setSearch] = useState('')
  const [data, setData] = useState<ProcessSnapshot | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [loading, setLoading] = useState(true)
  const [tick, setTick] = useState(0)

  useEffect(() => {
    let cancelled = false
    setLoading(true)
    api
      .processList(query)
      .then((value) => {
        if (cancelled) return
        setData(value)
        setError(null)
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
  }, [query, tick])

  // Periodic re-sampling at the configured monitoring interval.
  useEffect(() => {
    const timer = window.setInterval(() => {
      if (!document.hidden) setTick((t) => t + 1)
    }, Math.max(1000, preferences.refreshIntervalMs))
    return () => window.clearInterval(timer)
  }, [preferences.refreshIntervalMs])

  const rows = useMemo(() => {
    if (!data) return []
    const q = search.trim().toLowerCase()
    if (!q) return data.processes
    return data.processes.filter(
      (p) => p.name.toLowerCase().includes(q) || String(p.pid).includes(q),
    )
  }, [data, search])

  const cols: Column<ProcessInfo>[] = [
    { key: 'pid', header: 'PID', render: (p) => <span className="font-mono text-xs">{p.pid}</span>, className: 'text-right' },
    { key: 'name', header: 'Name', render: (p) => <span className="font-medium">{p.name}</span> },
    { key: 'cpu', header: 'CPU', render: (p) => formatPercent(p.cpuPercent), className: 'text-right tabular-nums' },
    { key: 'mem', header: 'Memory', render: (p) => formatBytes(p.memoryBytes), className: 'text-right tabular-nums' },
    { key: 'vmem', header: 'Virtual', render: (p) => formatBytes(p.virtualMemoryBytes), className: 'text-right tabular-nums' },
    { key: 'status', header: 'Status', render: (p) => <span className="text-xs text-subdued">{p.status}</span> },
    { key: 'owner', header: 'Owner', render: (p) => p.owner ?? '—' },
    { key: 'path', header: 'Executable path', render: (p) => <span className="font-mono text-[11px] text-subdued">{p.executablePath ?? 'hidden'}</span> },
    { key: 'runtime', header: 'Run time', render: (p) => formatDuration(p.runTimeSeconds), className: 'text-right text-xs text-subdued' },
  ]

  return (
    <Page
      title="Processes"
      description="Read-only process viewer. SysAtlas never terminates or modifies processes."
      actions={
        <span className="inline-flex items-center gap-1.5 rounded-full border border-emerald-500/30 bg-emerald-500/10 px-2.5 py-1 text-xs font-medium text-emerald-500">
          <ShieldCheck size={12} aria-hidden /> Read-only
        </span>
      }
    >
      <div className="flex flex-wrap items-center gap-2">
        <div className="relative">
          <Search size={14} className="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2 text-subdued" aria-hidden />
          <input
            type="search"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder="Filter by name or PID…"
            className="w-64 rounded-lg border border-edge bg-panel py-1.5 pl-8 pr-3 text-sm text-ink placeholder:text-subdued"
            aria-label="Filter processes"
          />
        </div>
        <label className="flex items-center gap-1.5 text-sm text-subdued">
          Sort
          <select
            value={query.sortBy}
            onChange={(e) => setQuery((q) => ({ ...q, sortBy: e.target.value as ProcessSortKey }))}
            className="rounded-lg border border-edge bg-panel px-2 py-1.5 text-sm text-ink"
          >
            <option value="cpu">CPU</option>
            <option value="memory">Memory</option>
            <option value="name">Name</option>
            <option value="pid">PID</option>
          </select>
        </label>
        <label className="flex items-center gap-1.5 text-sm text-subdued">
          Show
          <select
            value={query.limit}
            onChange={(e) => setQuery((q) => ({ ...q, limit: Number(e.target.value) }))}
            className="rounded-lg border border-edge bg-panel px-2 py-1.5 text-sm text-ink"
          >
            {LIMITS.map((l) => (
              <option key={l} value={l}>{l}</option>
            ))}
          </select>
        </label>
        <label className="flex items-center gap-1.5 text-sm text-subdued">
          <input
            type="checkbox"
            checked={query.includePaths}
            onChange={(e) => setQuery((q) => ({ ...q, includePaths: e.target.checked }))}
          />
          Include executable paths
        </label>
      </div>

      {error ? (
        <ErrorState message={error} onRetry={() => setTick((t) => t + 1)} />
      ) : loading && !data ? (
        <Loading label="Sampling processes…" />
      ) : (
        <>
          <p className="text-xs text-subdued">
            Showing {rows.length} of {data?.totalProcesses ?? 0} processes · sampled{' '}
            {data ? new Date(data.timestamp).toLocaleTimeString() : '—'}
            {data?.ownerResolution ? ` · owner resolution: ${data.ownerResolution}` : ''}
            {data?.pathVisibility ? ` · path visibility: ${data.pathVisibility}` : ''}
          </p>
          <div className="rounded-2xl border border-edge bg-panel shadow-sm">
            <DataTable columns={cols} rows={rows} rowKey={(p) => String(p.pid)} emptyMessage="No processes match the filter." />
          </div>
          {data && data.notes.length > 0 ? (
            <ul className="list-disc pl-5 text-xs text-subdued">
              {data.notes.map((n, i) => (
                <li key={i}>{n}</li>
              ))}
            </ul>
          ) : null}
        </>
      )}
    </Page>
  )
}
