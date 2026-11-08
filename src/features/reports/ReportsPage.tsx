import { useCallback, useEffect, useState } from 'react'
import { save } from '@tauri-apps/plugin-dialog'
import { writeTextFile } from '@tauri-apps/plugin-fs'
import { Download, Save, Trash2, GitCompareArrows, FileText } from 'lucide-react'
import { Page } from '@/components/shared/Page'
import { DataTable, type Column } from '@/components/shared/DataTable'
import { ErrorState, Loading } from '@/components/shared/States'
import { Section } from '@/components/shared/Section'
import { KeyValueTable, type KVRow } from '@/components/shared/KeyValueTable'
import { usePreferences } from '@/hooks/usePreferences'
import { api } from '@/services/api'
import { formatBytes, formatEpochMs } from '@/services/format'
import {
  defaultExportPrivacy,
  type ExportFormat,
  type ExportPayload,
  type SavedSnapshot,
  type SavedSnapshotMetadata,
  type SnapshotComparison,
  type SnapshotDiffEntry,
} from '@/types'

const EXPORT_SECTIONS = [
  'system',
  'cpu',
  'gpu',
  'memory',
  'storage',
  'battery',
  'network',
  'motherboard',
  'peripherals',
  'sensors',
] as const

const PRIVACY_OPTIONS: { key: keyof ReturnType<typeof defaultExportPrivacy>; label: string }[] = [
  { key: 'includeUsername', label: 'Username' },
  { key: 'includeHostname', label: 'Hostname' },
  { key: 'includeSerialNumbers', label: 'Serial numbers' },
  { key: 'includeMacAddresses', label: 'MAC addresses' },
  { key: 'includeIpAddresses', label: 'IP addresses' },
  { key: 'includeWifiNames', label: 'Wi-Fi names (SSID)' },
]

export default function ReportsPage() {
  const { preferences, setExportPrivacy } = usePreferences()
  const [format, setFormat] = useState<ExportFormat>('json')
  const [sections, setSections] = useState<string[]>([...EXPORT_SECTIONS])
  const [busy, setBusy] = useState(false)
  const [message, setMessage] = useState<string | null>(null)
  const [error, setError] = useState<string | null>(null)

  // snapshots
  const [snapshots, setSnapshots] = useState<SavedSnapshotMetadata[]>([])
  const [snapLoading, setSnapLoading] = useState(true)
  const [label, setLabel] = useState('')
  const [selected, setSelected] = useState<string[]>([])
  const [viewed, setViewed] = useState<SavedSnapshot | null>(null)
  const [comparison, setComparison] = useState<SnapshotComparison | null>(null)

  const refreshSnapshots = useCallback(() => {
    setSnapLoading(true)
    api
      .listSnapshots()
      .then((list) => {
        setSnapshots(list)
        setSnapLoading(false)
      })
      .catch((err: unknown) => {
        setError(err instanceof Error ? err.message : String(err))
        setSnapLoading(false)
      })
  }, [])

  useEffect(() => {
    refreshSnapshots()
  }, [refreshSnapshots])

  const toggleSection = (section: string) => {
    setSections((prev) =>
      prev.includes(section) ? prev.filter((s) => s !== section) : [...prev, section],
    )
  }

  const toggleSelect = (id: string) => {
    setSelected((prev) => {
      if (prev.includes(id)) return prev.filter((s) => s !== id)
      if (prev.length >= 2) return [prev[1]!, id]
      return [...prev, id]
    })
  }

  const doExport = async () => {
    setBusy(true)
    setMessage(null)
    setError(null)
    try {
      const payload: ExportPayload = await api.exportReport({
        format,
        privacy: preferences.exportPrivacy,
        sections: format === 'csv' ? sections : undefined,
      })
      const path = await save({
        defaultPath: payload.filename,
        filters: [{ name: format.toUpperCase(), extensions: [format] }],
      })
      if (path) {
        await writeTextFile(path, payload.contents)
        setMessage(
          `Saved ${payload.filename} (${formatBytes(new Blob([payload.contents]).size)})${
            payload.redactionsApplied.length > 0
              ? ` · redacted: ${payload.redactionsApplied.join(', ')}`
              : ' · no redactions (all privacy options enabled)'
          }`,
        )
      } else {
        setMessage('Export cancelled — no file was written.')
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  const doSaveSnapshot = async () => {
    setBusy(true)
    setMessage(null)
    setError(null)
    try {
      const meta = await api.saveSnapshot({ label, privacy: preferences.exportPrivacy })
      setLabel('')
      setMessage(`Snapshot saved: ${meta.label} (${meta.id})`)
      refreshSnapshots()
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  const doDelete = async (id: string) => {
    try {
      await api.deleteSnapshot(id)
      setSelected((prev) => prev.filter((s) => s !== id))
      refreshSnapshots()
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    }
  }

  const doView = async (id: string) => {
    try {
      setViewed(await api.loadSnapshot(id))
      setComparison(null)
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    }
  }

  const doCompare = async () => {
    if (selected.length !== 2) return
    try {
      setComparison(await api.compareSnapshots(selected[0]!, selected[1]!))
      setViewed(null)
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    }
  }

  const snapshotCols: Column<SavedSnapshotMetadata>[] = [
    { key: 'select', header: '', render: (s) => (
      <input type="checkbox" checked={selected.includes(s.id)} onChange={() => toggleSelect(s.id)} aria-label={`Select ${s.label}`} />
    ) },
    { key: 'label', header: 'Label', render: (s) => <button type="button" className="font-medium text-brand-600 hover:underline dark:text-brand-300" onClick={() => void doView(s.id)}>{s.label}</button> },
    { key: 'created', header: 'Created', render: (s) => <span className="text-xs tabular-nums text-subdued">{formatEpochMs(s.createdAt)}</span> },
    { key: 'platform', header: 'Platform', render: (s) => <span className="text-xs text-subdued">{s.platform}</span> },
    { key: 'redactions', header: 'Redactions', render: (s) => <span className="text-xs text-subdued">{s.redactionsApplied.length > 0 ? s.redactionsApplied.join(', ') : 'none'}</span> },
    { key: 'actions', header: '', render: (s) => (
      <button type="button" onClick={() => void doDelete(s.id)} className="inline-flex items-center gap-1 rounded-md border border-edge px-1.5 py-0.5 text-xs text-subdued hover:text-red-500" title="Delete snapshot">
        <Trash2 size={12} aria-hidden /> Delete
      </button>
    ) },
  ]

  const diffCols: Column<SnapshotDiffEntry>[] = [
    { key: 'group', header: 'Group', render: (d) => <span className="text-xs text-subdued">{d.group}</span> },
    { key: 'label', header: 'Field', render: (d) => <span className="font-medium">{d.label}</span> },
    { key: 'left', header: comparison ? comparison.left.label : 'Left', render: (d) => <span className="text-xs">{d.left}</span> },
    { key: 'right', header: comparison ? comparison.right.label : 'Right', render: (d) => <span className="text-xs">{d.right}</span> },
    { key: 'changed', header: 'Changed', render: (d) => (d.changed ? <span className="text-xs font-semibold text-amber-500">Yes</span> : <span className="text-xs text-subdued">No</span>) },
  ]

  return (
    <Page
      title="Reports"
      description="User-initiated exports and locally saved snapshots. Nothing is uploaded; files are written only where you choose."
    >
      {error ? <ErrorState message={error} onRetry={() => setError(null)} /> : null}
      {message ? (
        <p className="rounded-lg border border-emerald-500/30 bg-emerald-500/10 px-3 py-2 text-sm text-emerald-600 dark:text-emerald-400" role="status">{message}</p>
      ) : null}

      <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
        <Section title="Export system report" subtitle="JSON, CSV or a formatted HTML report. Redaction is applied before serialization.">
          <div className="flex flex-col gap-3">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-sm text-subdued">Format</span>
              {(['json', 'csv', 'html'] as ExportFormat[]).map((f) => (
                <button
                  key={f}
                  type="button"
                  onClick={() => setFormat(f)}
                  className={`rounded-lg border px-2.5 py-1 text-xs font-medium uppercase ${
                    format === f ? 'border-brand-500 bg-brand-500/10 text-brand-600 dark:text-brand-300' : 'border-edge bg-panel text-subdued hover:bg-panel-soft'
                  }`}
                >
                  {f}
                </button>
              ))}
            </div>
            {format === 'csv' ? (
              <div>
                <p className="mb-1.5 text-sm text-subdued">Sections</p>
                <div className="flex flex-wrap gap-2">
                  {EXPORT_SECTIONS.map((s) => (
                    <label key={s} className="flex items-center gap-1.5 rounded-md border border-edge bg-panel-soft px-2 py-1 text-xs text-ink">
                      <input type="checkbox" checked={sections.includes(s)} onChange={() => toggleSection(s)} />
                      {s}
                    </label>
                  ))}
                </div>
              </div>
            ) : null}
            <div>
              <p className="mb-1.5 text-sm text-subdued">Include in export (all off by default)</p>
              <div className="flex flex-wrap gap-2">
                {PRIVACY_OPTIONS.map((opt) => (
                  <label key={opt.key} className="flex items-center gap-1.5 rounded-md border border-edge bg-panel-soft px-2 py-1 text-xs text-ink">
                    <input
                      type="checkbox"
                      checked={preferences.exportPrivacy[opt.key]}
                      onChange={(e) => setExportPrivacy({ [opt.key]: e.target.checked })}
                    />
                    {opt.label}
                  </label>
                ))}
              </div>
            </div>
            <div>
              <button
                type="button"
                onClick={() => void doExport()}
                disabled={busy}
                className="inline-flex items-center gap-1.5 rounded-lg bg-brand-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-brand-500 disabled:opacity-50"
              >
                <Download size={14} aria-hidden /> {busy ? 'Preparing…' : 'Export report'}
              </button>
            </div>
          </div>
        </Section>

        <Section title="Save system snapshot" subtitle="Stored locally in the app data directory with the same redaction options.">
          <div className="flex flex-col gap-2">
            <input
              type="text"
              value={label}
              onChange={(e) => setLabel(e.target.value)}
              placeholder="Snapshot label (optional, max 80 chars)"
              maxLength={120}
              className="rounded-lg border border-edge bg-panel px-3 py-1.5 text-sm text-ink placeholder:text-subdued"
              aria-label="Snapshot label"
            />
            <div>
              <button
                type="button"
                onClick={() => void doSaveSnapshot()}
                disabled={busy}
                className="inline-flex items-center gap-1.5 rounded-lg border border-edge bg-panel px-3 py-1.5 text-sm font-medium text-ink hover:bg-panel-soft disabled:opacity-50"
              >
                <Save size={14} aria-hidden /> Save snapshot
              </button>
            </div>
          </div>
        </Section>
      </div>

      <Section
        title={`Saved snapshots (${snapshots.length})`}
        subtitle="Select exactly two to compare them locally."
        right={
          <button
            type="button"
            onClick={() => void doCompare()}
            disabled={selected.length !== 2 || busy}
            className="inline-flex items-center gap-1.5 rounded-lg border border-edge bg-panel px-2.5 py-1.5 text-xs font-medium text-ink hover:bg-panel-soft disabled:opacity-50"
          >
            <GitCompareArrows size={13} aria-hidden /> Compare selected
          </button>
        }
      >
        {snapLoading ? (
          <Loading label="Loading snapshots…" />
        ) : (
          <DataTable columns={snapshotCols} rows={snapshots} rowKey={(s) => s.id} emptyMessage="No snapshots saved yet — save one above." />
        )}
      </Section>

      {viewed ? (
        <Section title={`Snapshot: ${viewed.label}`} subtitle={`Saved ${formatEpochMs(viewed.createdAt)} · SysAtlas ${viewed.appVersion}`}>
          <KeyValueTable
            rows={[
              { key: 'Host', value: viewed.snapshot.host.deviceName ?? viewed.snapshot.host.hostname ?? '—' },
              { key: 'OS', value: `${viewed.snapshot.host.os.name} ${viewed.snapshot.host.os.version ?? ''}`.trim() },
              { key: 'CPU', value: viewed.snapshot.cpu.brand },
              { key: 'Memory', value: formatBytes(viewed.snapshot.memory.totalBytes) },
              { key: 'GPU', value: viewed.snapshot.gpus.map((g) => g.name).join(', ') || '—' },
              { key: 'Storage', value: formatBytes(viewed.snapshot.storage.totalBytes) },
              { key: 'Redactions applied', value: viewed.snapshot.privacy.redactionsApplied.join(', ') || 'none' },
            ] as KVRow[]}
          />
        </Section>
      ) : null}

      {comparison ? (
        <Section title={`Comparison — ${comparison.changedCount} difference(s)`} subtitle={`${comparison.left.label} → ${comparison.right.label}`}>
          {comparison.differences.length === 0 ? (
            <p className="text-sm text-subdued">The two snapshots are identical in the compared fields.</p>
          ) : (
            <DataTable columns={diffCols} rows={comparison.differences} rowKey={(d) => `${d.group}-${d.label}`} />
          )}
        </Section>
      ) : null}

      <Section title="Privacy" subtitle="Exports are initiated by you and written only to a location you pick.">
        <p className="flex items-start gap-2 text-sm text-subdued">
          <FileText size={15} className="mt-0.5 shrink-0" aria-hidden />
          Username, hostname, serial numbers, MAC addresses, IP addresses and Wi-Fi names are excluded from every
          export unless you explicitly enable them above. The in-app view is unaffected by redaction.
        </p>
      </Section>
    </Page>
  )
}
