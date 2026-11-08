import { AlertTriangle, Inbox, Loader2 } from 'lucide-react'
import type { ReactNode } from 'react'

export function Loading({ label = 'Loading…' }: { label?: string }) {
  return (
    <div className="flex flex-col items-center justify-center gap-3 py-16 text-subdued" role="status">
      <Loader2 size={22} className="animate-spin" aria-hidden />
      <p className="text-sm">{label}</p>
    </div>
  )
}

export function ErrorState({ message, onRetry }: { message: string; onRetry?: () => void }) {
  return (
    <div className="flex flex-col items-center justify-center gap-3 rounded-2xl border border-red-500/30 bg-red-500/10 px-6 py-12 text-center" role="alert">
      <AlertTriangle size={22} className="text-red-500" aria-hidden />
      <p className="max-w-md text-sm text-ink">{message}</p>
      {onRetry ? (
        <button
          type="button"
          onClick={onRetry}
          className="rounded-lg border border-edge bg-panel px-3 py-1.5 text-sm font-medium text-ink hover:bg-panel-soft"
        >
          Retry
        </button>
      ) : null}
    </div>
  )
}

export function EmptyState({ message, icon }: { message: string; icon?: ReactNode }) {
  return (
    <div className="flex flex-col items-center justify-center gap-2 py-10 text-center text-subdued">
      {icon ?? <Inbox size={22} aria-hidden />}
      <p className="text-sm">{message}</p>
    </div>
  )
}
