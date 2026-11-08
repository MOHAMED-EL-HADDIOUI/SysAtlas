import { Lock, Ban } from 'lucide-react'
import type { Metric } from '@/types'

/**
 * Renders a normalized `Metric<T>`: the value when available, otherwise a
 * clearly-labeled unsupported / permission-restricted chip with the reason.
 * Invented values are never shown.
 */
export function MetricValue<T>({
  metric,
  format,
  className = '',
}: {
  metric: Metric<T> | null | undefined
  format: (value: T) => string
  className?: string
}) {
  if (!metric || metric.status !== 'available') {
    const reason = metric?.status === 'unsupported' ? metric.reason : 'Not available on this system.'
    const permission = metric?.status === 'unsupported' && metric.requiresPermission
    return (
      <span
        className={`inline-flex items-center gap-1.5 rounded-full border border-edge bg-panel-soft px-2 py-0.5 text-xs text-subdued ${className}`}
        title={reason}
      >
        {permission ? <Lock size={12} aria-hidden /> : <Ban size={12} aria-hidden />}
        {permission ? 'Permission required' : 'Unsupported'}
      </span>
    )
  }
  return <span className={className} title={metric.source}>{format(metric.value)}</span>
}
