import type { ReactNode } from 'react'

export interface KVRow {
  key: string
  value: ReactNode
}

/** Two-column definition table used across all detail pages. */
export function KeyValueTable({ rows }: { rows: KVRow[] }) {
  const visible = rows.filter((r) => r.value !== null && r.value !== undefined && r.value !== '')
  if (visible.length === 0) {
    return <p className="text-sm text-subdued">No data available.</p>
  }
  return (
    <dl className="grid grid-cols-1 gap-x-8 gap-y-2.5 sm:grid-cols-2 xl:grid-cols-3">
      {visible.map((row) => (
        <div key={row.key} className="flex min-w-0 items-baseline justify-between gap-3">
          <dt className="shrink-0 text-xs font-medium uppercase tracking-wide text-subdued">
            {row.key}
          </dt>
          <dd className="min-w-0 truncate text-right text-sm text-ink" title={typeof row.value === 'string' ? row.value : undefined}>
            {row.value}
          </dd>
        </div>
      ))}
    </dl>
  )
}
