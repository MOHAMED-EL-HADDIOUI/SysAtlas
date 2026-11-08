import type { ReactNode } from 'react'

export function Section({
  title,
  subtitle,
  right,
  children,
  className = '',
}: {
  title: string
  subtitle?: string
  right?: ReactNode
  children: ReactNode
  className?: string
}) {
  return (
    <section
      className={`rounded-2xl border border-edge bg-panel shadow-sm ${className}`}
    >
      <header className="flex flex-wrap items-center justify-between gap-2 border-b border-edge px-5 py-3.5">
        <div className="min-w-0">
          <h2 className="text-sm font-semibold text-ink">{title}</h2>
          {subtitle ? <p className="mt-0.5 text-xs text-subdued">{subtitle}</p> : null}
        </div>
        {right}
      </header>
      <div className="p-5">{children}</div>
    </section>
  )
}
