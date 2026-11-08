import { clamp } from '@/services/format'

/** Compact inline trend line (e.g. network throughput in stat cards). */
export function Sparkline({
  data,
  width = 96,
  height = 28,
  color = 'var(--color-accent-400)',
}: {
  data: number[]
  width?: number
  height?: number
  color?: string
}) {
  const max = Math.max(1, ...data.map((v) => Math.abs(v)))
  const step = data.length > 1 ? width / (data.length - 1) : 0
  const y = (v: number) => height - (clamp(v, 0, max) / max) * height
  const d = data.map((v, i) => `${i === 0 ? 'M' : 'L'}${(i * step).toFixed(2)},${y(v).toFixed(2)}`).join(' ')
  return (
    <svg width={width} height={height} viewBox={`0 0 ${width} ${height}`} aria-hidden>
      <path d={d} fill="none" stroke={color} strokeWidth={1.5} strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  )
}
