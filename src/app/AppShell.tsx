import { Suspense, useMemo } from 'react'
import { Globe2, RefreshCw } from 'lucide-react'
import { useHashRoute } from '@/hooks/useHashRoute'
import { useI18n } from '@/i18n'
import { usePreferences } from '@/hooks/usePreferences'
import { useSnapshot } from '@/hooks/useSnapshot'
import { Loading } from '@/components/shared/States'
import { ROUTES } from './routes'

function normalizeRoute(route: string): string {
  const found = ROUTES.some((r) => r.path === route)
  return found ? route : '/overview'
}

export function AppShell() {
  const [route, navigate] = useHashRoute()
  const { preferences } = usePreferences()
  const { dict } = useI18n(preferences.language)
  const { refresh, loading, snapshot } = useSnapshot()

  const active = normalizeRoute(route)
  const ActiveComponent = useMemo(
    () => ROUTES.find((r) => r.path === active)!.component,
    [active],
  )

  return (
    <div className="flex h-full overflow-hidden">
      {/* Sidebar */}
      <aside className="flex w-60 shrink-0 flex-col border-r border-edge bg-panel">
        <button
          type="button"
          onClick={() => navigate('/overview')}
          className="flex items-center gap-2.5 border-b border-edge px-5 py-4 text-left"
        >
          <span className="flex size-9 items-center justify-center rounded-xl bg-gradient-to-br from-brand-500 to-brand-800 text-white shadow-md shadow-brand-500/25">
            <Globe2 size={18} aria-hidden />
          </span>
          <span className="min-w-0">
            <span className="block truncate text-sm font-bold tracking-tight text-ink">SysAtlas</span>
            <span className="block truncate text-[11px] text-subdued">{dict.appTagline}</span>
          </span>
        </button>
        <nav className="flex-1 overflow-y-auto p-3" aria-label="Main navigation">
          <ul className="flex flex-col gap-0.5">
            {ROUTES.map((r) => {
              const Icon = r.icon
              const isActive = r.path === active
              const label = dict.nav[r.path.split('/')[1] as keyof typeof dict.nav] ?? r.label
              return (
                <li key={r.path}>
                  <button
                    type="button"
                    onClick={() => navigate(r.path)}
                    aria-current={isActive ? 'page' : undefined}
                    className={`flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-sm transition-colors ${
                      isActive
                        ? 'bg-brand-500/10 font-medium text-brand-600 dark:text-brand-300'
                        : 'text-subdued hover:bg-panel-soft hover:text-ink'
                    }`}
                  >
                    <Icon size={16} aria-hidden />
                    <span className="truncate">{label}</span>
                  </button>
                </li>
              )
            })}
          </ul>
        </nav>
        <div className="border-t border-edge px-4 py-3 text-[11px] leading-relaxed text-subdued">
          {snapshot ? (
            <>
              <p className="truncate font-medium text-ink">{snapshot.host.deviceName ?? snapshot.host.hostname ?? 'This computer'}</p>
              <p className="truncate">{snapshot.host.os.name} · {snapshot.host.os.architecture}</p>
            </>
          ) : (
            <p>Local-first · no telemetry</p>
          )}
        </div>
      </aside>

      {/* Main column */}
      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex items-center justify-between gap-3 border-b border-edge bg-panel px-6 py-3">
          <p className="truncate text-sm text-subdued">
            {snapshot
              ? `${snapshot.host.hostname ?? 'localhost'} · collected ${new Date(snapshot.generatedAt).toLocaleTimeString()} (${snapshot.collectionDurationMs} ms)`
              : 'Collecting system information…'}
          </p>
          <button
            type="button"
            onClick={refresh}
            disabled={loading}
            className="inline-flex items-center gap-1.5 rounded-lg border border-edge bg-panel px-2.5 py-1.5 text-xs font-medium text-ink hover:bg-panel-soft disabled:opacity-50"
          >
            <RefreshCw size={13} className={loading ? 'animate-spin' : ''} aria-hidden />
            Refresh
          </button>
        </header>
        <main className="flex min-h-0 flex-1 flex-col">
          <Suspense fallback={<Loading />}>
            <ActiveComponent />
          </Suspense>
        </main>
      </div>
    </div>
  )
}
