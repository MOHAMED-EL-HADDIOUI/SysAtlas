import { useState } from 'react'
import { Play, ShieldCheck } from 'lucide-react'
import { Page } from '@/components/shared/Page'
import { DataTable, type Column } from '@/components/shared/DataTable'
import { ErrorState, Loading } from '@/components/shared/States'
import { Section } from '@/components/shared/Section'
import { StatusBadge } from '@/components/shared/StatusBadge'
import { api } from '@/services/api'
import { formatEpochMs } from '@/services/format'
import type { DiagnosticCheck, DiagnosticReport } from '@/types'

/**
 * Safe, read-only diagnostics. Checks never mutate the system and never claim
 * a component is defective from incomplete data.
 */
export default function DiagnosticsPage() {
  const [report, setReport] = useState<DiagnosticReport | null>(null)
  const [loading, setLoading] = useState(false)
  const [error, setError] = useState<string | null>(null)

  const run = () => {
    setLoading(true)
    setError(null)
    api
      .runDiagnostics()
      .then((r) => {
        setReport(r)
        setLoading(false)
      })
      .catch((err: unknown) => {
        setError(err instanceof Error ? err.message : String(err))
        setLoading(false)
      })
  }

  const cols: Column<DiagnosticCheck>[] = [
    { key: 'title', header: 'Check', render: (c) => <span className="font-medium">{c.title}</span> },
    { key: 'status', header: 'Status', render: (c) => <StatusBadge status={c.status} /> },
    { key: 'summary', header: 'Result', render: (c) => <span className="text-sm">{c.summary}</span> },
    { key: 'explanation', header: 'Explanation', render: (c) => <span className="max-w-md text-xs text-subdued">{c.explanation}</span> },
    { key: 'source', header: 'Data source', render: (c) => <span className="text-xs text-subdued">{c.dataSource}</span> },
    { key: 'time', header: 'Timestamp', render: (c) => <span className="text-xs tabular-nums text-subdued">{formatEpochMs(c.timestamp)}</span> },
    { key: 'remediation', header: 'Remediation', render: (c) => (c.remediation ? <span className="text-xs">{c.remediation}</span> : '—') },
  ]

  return (
    <Page
      title="Diagnostics"
      description="Safe, read-only checks derived from a fresh system snapshot. No stress tests, no firmware or driver changes."
      actions={
        <button
          type="button"
          onClick={run}
          disabled={loading}
          className="inline-flex items-center gap-1.5 rounded-lg bg-brand-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-brand-500 disabled:opacity-50"
        >
          <Play size={14} aria-hidden /> {loading ? 'Running…' : 'Run checks'}
        </button>
      }
    >
      <p className="flex items-center gap-1.5 text-xs text-subdued">
        <ShieldCheck size={13} className="text-emerald-500" aria-hidden />
        Diagnostics are read-only and never state that hardware is defective based on incomplete information.
      </p>
      {error ? <ErrorState message={error} onRetry={run} /> : null}
      {loading && !report ? <Loading label="Running safe read-only checks…" /> : null}
      {report ? (
        <>
          <Section
            title="Report"
            subtitle={`Generated ${formatEpochMs(report.generatedAt)} from a snapshot taken ${formatEpochMs(report.snapshotGeneratedAt)}`}
            right={<StatusBadge status={report.status} />}
          >
            <p className="text-sm text-ink">{report.summary}</p>
            <p className="mt-2 text-xs text-subdued">{report.disclaimer}</p>
          </Section>
          <Section title={`Checks (${report.checks.length})`}>
            <DataTable columns={cols} rows={report.checks} rowKey={(c) => c.id} />
          </Section>
        </>
      ) : null}
    </Page>
  )
}
