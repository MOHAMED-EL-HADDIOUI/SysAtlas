import { clamp } from '@/services/format'

export function ProgressBar({
  value,
  tone = 'bg-brand-500',
  height = 'h-2',
  label,
}: {
  value: number
  tone?: string
  height?: string
  label?: string
}) {
  const pct = clamp(value, 0, 100)
  return (
    <div className="flex items-center gap-2">
      <div className={`w-full overflow-hidden rounded-full bg-edge/60 ${height}`} role="progressbar" aria-valuenow={pct} aria-valuemin={0} aria-valuemax={100}>
        <div className={`${tone} ${height} rounded-full transition-[width] duration-500`} style={{ width: `${pct}%` }} />
      </div>
      {label ? <span className="w-12 shrink-0 text-right text-xs tabular-nums text-subdued">{label}</span> : null}
    </div>
  )
}

export function toneForPercent(pct: number): string {
  if (pct >= 90) return 'bg-red-500'
  if (pct >= 75) return 'bg-amber-500'
  return 'bg-brand-500'
}
