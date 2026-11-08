import { clamp } from '@/services/format'

export interface BarItem {
  label: string
  value: number // 0..100
  hint?: string
}

/** Horizontal bars, e.g. per-core CPU utilization. */
export function BarList({ items, max = 100 }: { items: BarItem[]; max?: number }) {
  if (items.length === 0) return <p className="text-sm text-subdued">No samples yet.</p>
  return (
    <ul className="flex flex-col gap-1.5">
      {items.map((item, i) => {
        const pct = clamp((item.value / max) * 100, 0, 100)
        return (
          <li key={`${item.label}-${i}`} className="flex items-center gap-2 text-xs">
            <span className="w-16 shrink-0 truncate text-right text-subdued" title={item.label}>
              {item.label}
            </span>
            <div className="h-2 flex-1 overflow-hidden rounded-full bg-edge/60">
              <div
                className={`h-full rounded-full ${pct >= 90 ? 'bg-red-500' : pct >= 75 ? 'bg-amber-500' : 'bg-brand-500'}`}
                style={{ width: `${pct}%` }}
              />
            </div>
            <span className="w-12 shrink-0 tabular-nums text-ink">
              {item.value.toFixed(1)}%{item.hint ? '' : ''}
            </span>
          </li>
        )
      })}
    </ul>
  )
}
