import type { ReactNode } from 'react'

export interface Column<T> {
  key: string
  header: string
  render?: (row: T) => ReactNode
  className?: string
}

/** Generic, accessible table used by processes, peripherals, network, … */
export function DataTable<T>({
  columns,
  rows,
  rowKey,
  emptyMessage = 'No entries.',
}: {
  columns: Column<T>[]
  rows: T[]
  rowKey: (row: T) => string
  emptyMessage?: string
}) {
  return (
    <div className="overflow-x-auto">
      <table className="w-full border-collapse text-sm">
        <thead>
          <tr className="border-b border-edge text-left text-xs uppercase tracking-wide text-subdued">
            {columns.map((col) => (
              <th key={col.key} scope="col" className={`px-3 py-2 font-medium ${col.className ?? ''}`}>
                {col.header}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.length === 0 ? (
            <tr>
              <td colSpan={columns.length} className="px-3 py-8 text-center text-subdued">
                {emptyMessage}
              </td>
            </tr>
          ) : (
            rows.map((row) => (
              <tr key={rowKey(row)} className="border-b border-edge/60 last:border-0 hover:bg-panel-soft">
                {columns.map((col) => (
                  <td key={col.key} className={`px-3 py-2 align-top text-ink ${col.className ?? ''}`}>
                    {col.render ? col.render(row) : (row as Record<string, ReactNode>)[col.key]}
                  </td>
                ))}
              </tr>
            ))
          )}
        </tbody>
      </table>
    </div>
  )
}
