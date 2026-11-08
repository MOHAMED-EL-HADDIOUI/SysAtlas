import type { CapabilityStatus, DiagnosticStatus, HealthStatus } from '@/types'

const COLORS: Record<string, string> = {
  supported: 'bg-emerald-500/15 text-emerald-500 border-emerald-500/30',
  ok: 'bg-emerald-500/15 text-emerald-500 border-emerald-500/30',
  good: 'bg-emerald-500/15 text-emerald-500 border-emerald-500/30',
  partial: 'bg-sky-500/15 text-sky-500 border-sky-500/30',
  info: 'bg-sky-500/15 text-sky-500 border-sky-500/30',
  warning: 'bg-amber-500/15 text-amber-500 border-amber-500/30',
  permissionRestricted: 'bg-amber-500/15 text-amber-500 border-amber-500/30',
  unsupported: 'bg-slate-500/15 text-subdued border-edge',
  unavailable: 'bg-slate-500/15 text-subdued border-edge',
  unknown: 'bg-slate-500/15 text-subdued border-edge',
  error: 'bg-red-500/15 text-red-500 border-red-500/30',
  critical: 'bg-red-500/15 text-red-500 border-red-500/30',
}

const LABELS: Record<string, string> = {
  supported: 'Supported',
  ok: 'OK',
  good: 'Good',
  partial: 'Partial',
  info: 'Info',
  warning: 'Warning',
  permissionRestricted: 'Permission restricted',
  unsupported: 'Unsupported',
  unavailable: 'Unavailable',
  unknown: 'Unknown',
  error: 'Error',
  critical: 'Critical',
}

export function StatusBadge({
  status,
}: {
  status: CapabilityStatus | DiagnosticStatus | HealthStatus
}) {
  const color = COLORS[status] ?? COLORS.unknown!
  return (
    <span
      className={`inline-flex items-center gap-1.5 rounded-full border px-2 py-0.5 text-xs font-medium ${color}`}
    >
      <span className="size-1.5 rounded-full bg-current" aria-hidden />
      {LABELS[status] ?? status}
    </span>
  )
}
