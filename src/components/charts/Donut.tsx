import { clamp } from '@/services/format'

/** Radial percentage indicator (CPU / RAM / disk / battery gauges). */
export function Donut({
  percent,
  size = 120,
  stroke = 10,
  color = 'var(--color-brand-500)',
  trackColor = 'var(--edge)',
  label,
  sub,
}: {
  percent: number | null
  size?: number
  stroke?: number
  color?: string
  trackColor?: string
  label?: string
  sub?: string
}) {
  const r = (size - stroke) / 2
  const circumference = 2 * Math.PI * r
  const pct = percent === null ? 0 : clamp(percent, 0, 100)
  return (
    <div className="relative inline-flex items-center justify-center" style={{ width: size, height: size }}>
      <svg width={size} height={size} className="-rotate-90">
        <circle cx={size / 2} cy={size / 2} r={r} fill="none" stroke={trackColor} strokeWidth={stroke} />
        <circle
          cx={size / 2}
          cy={size / 2}
          r={r}
          fill="none"
          stroke={color}
          strokeWidth={stroke}
          strokeLinecap="round"
          strokeDasharray={circumference}
          strokeDashoffset={circumference * (1 - pct / 100)}
          style={{ transition: 'stroke-dashoffset 400ms ease' }}
        />
      </svg>
      <div className="absolute inset-0 flex flex-col items-center justify-center text-center">
        <span className="text-lg font-semibold tabular-nums text-ink">
          {percent === null ? '—' : `${pct.toFixed(0)}%`}
        </span>
        {label ? <span className="text-[11px] font-medium uppercase tracking-wide text-subdued">{label}</span> : null}
        {sub ? <span className="text-[11px] text-subdued">{sub}</span> : null}
      </div>
    </div>
  )
}
