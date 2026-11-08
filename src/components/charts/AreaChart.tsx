import { useId } from 'react'
import { clamp } from '@/services/format'

interface AreaChartProps {
  data: number[]
  height?: number
  max?: number
  color?: string
  fillOpacity?: number
  label?: string
  formatValue?: (v: number) => string
}

/** Live area chart. Pure SVG, scales to its container, theme-aware via CSS vars. */
export function AreaChart({
  data,
  height = 120,
  max,
  color = 'var(--color-brand-500)',
  fillOpacity = 0.18,
  label,
  formatValue,
}: AreaChartProps) {
  const gradientId = useId()
  const W = 100
  const H = 40
  const top = max ?? Math.max(100, ...data.map((v) => Math.abs(v)))
  const points = data.length > 0 ? data : [0]
  const step = points.length > 1 ? W / (points.length - 1) : 0
  const y = (v: number) => H - (clamp(v, 0, top) / top) * H
  const line = points.map((v, i) => `${i === 0 ? 'M' : 'L'}${(i * step).toFixed(2)},${y(v).toFixed(2)}`).join(' ')
  const area = `${line} L${W},${H} L0,${H} Z`
  const last = points[points.length - 1] ?? 0

  return (
    <div className="w-full">
      {label || formatValue ? (
        <div className="mb-1 flex items-baseline justify-between">
          <span className="text-xs font-medium uppercase tracking-wide text-subdued">{label}</span>
          {formatValue ? (
            <span className="text-sm font-semibold tabular-nums text-ink">{formatValue(last)}</span>
          ) : null}
        </div>
      ) : null}
      <svg
        viewBox={`0 0 ${W} ${H}`}
        preserveAspectRatio="none"
        style={{ width: '100%', height }}
        role="img"
        aria-label={label ? `${label} chart` : 'chart'}
      >
        <defs>
          <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor={color} stopOpacity={fillOpacity} />
            <stop offset="100%" stopColor={color} stopOpacity={0.01} />
          </linearGradient>
        </defs>
        <path d={area} fill={`url(#${gradientId})`} stroke="none" />
        <path
          d={line}
          fill="none"
          stroke={color}
          strokeWidth={1.5}
          vectorEffect="non-scaling-stroke"
          strokeLinejoin="round"
          strokeLinecap="round"
        />
      </svg>
    </div>
  )
}
