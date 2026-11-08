import type { ReactNode } from 'react'

export function Stat({
  label,
  value,
  hint,
  icon,
}: {
  label: string
  value: ReactNode
  hint?: ReactNode
  icon?: ReactNode
}) {
  return (
    <div className="rounded-2xl border border-edge bg-panel p-4 shadow-sm">
      <div className="flex items-center justify-between gap-2">
        <p className="truncate text-xs font-medium uppercase tracking-wide text-subdued">{label}</p>
        {icon ? <span className="text-subdued">{icon}</span> : null}
      </div>
      <p className="mt-1.5 truncate text-lg font-semibold text-ink" title={typeof value === 'string' ? value : undefined}>
        {value}
      </p>
      {hint ? <p className="mt-0.5 truncate text-xs text-subdued">{hint}</p> : null}
    </div>
  )
}
