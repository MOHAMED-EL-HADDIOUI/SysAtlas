import type { ReactNode } from 'react'
import { SnapshotPage } from '../SnapshotPage'
import { KeyValueTable, type KVRow } from '@/components/shared/KeyValueTable'
import { DataTable, type Column } from '@/components/shared/DataTable'
import { MetricValue } from '@/components/shared/MetricValue'
import { Section } from '@/components/shared/Section'
import { NotesList } from '@/components/shared/Notes'
import { ProgressBar, toneForPercent } from '@/components/shared/ProgressBar'
import { StatusBadge } from '@/components/shared/StatusBadge'
import { formatBytes, formatPercent, formatTemperature } from '@/services/format'
import { usePreferences } from '@/hooks/usePreferences'
import type { DiskInfo, VolumeInfo } from '@/types'

export default function StoragePage() {
  const { preferences } = usePreferences()
  return (
    <SnapshotPage
      title="Storage"
      description="Physical disks, partitions/volumes, capacity usage and SMART/NVMe health where supported. Basic disk info never requires elevated permissions."
    >
      {(snap) => {
        const storage = snap.storage
        const volumeCols: Column<VolumeInfo>[] = [
          { key: 'name', header: 'Volume', render: (v) => <span className="font-medium">{v.name}</span> },
          { key: 'mount', header: 'Mount point', render: (v) => <span className="font-mono text-xs">{v.mountPoint}</span> },
          { key: 'fs', header: 'Filesystem', render: (v) => v.fileSystem },
          { key: 'kind', header: 'Type', render: (v) => v.kind.toUpperCase() },
          { key: 'usage', header: 'Usage', render: (v) => (
            <span className="block w-40"><ProgressBar value={v.usagePercent} tone={toneForPercent(v.usagePercent)} label={formatPercent(v.usagePercent, 0)} /></span>
          ) },
          { key: 'used', header: 'Used', render: (v) => formatBytes(v.usedBytes), className: 'text-right' },
          { key: 'total', header: 'Total', render: (v) => formatBytes(v.totalBytes), className: 'text-right' },
          { key: 'flags', header: 'Flags', render: (v) => [v.removable ? 'removable' : null, v.readOnly ? 'read-only' : null].filter(Boolean).join(', ') || '—' },
        ]
        return (
          <>
            <Section
              title="Capacity"
              subtitle={`${formatBytes(storage.usedBytes)} of ${formatBytes(storage.totalBytes)} used across all volumes`}
            >
              <ProgressBar value={storage.totalBytes > 0 ? (storage.usedBytes / storage.totalBytes) * 100 : 0} tone={toneForPercent(storage.totalBytes > 0 ? (storage.usedBytes / storage.totalBytes) * 100 : 0)} label={formatPercent(storage.totalBytes > 0 ? (storage.usedBytes / storage.totalBytes) * 100 : 0, 1)} />
              <div className="mt-3">
                <DataTable columns={volumeCols} rows={storage.volumes} rowKey={(v) => v.id} emptyMessage="No mounted volumes detected." />
              </div>
              <NotesList notes={storage.notes} source={storage.source} />
            </Section>
            <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
              {storage.disks.length === 0 ? (
                <Section title="Physical disks">
                  <p className="text-sm text-subdued">No physical disk information is exposed by this platform.</p>
                </Section>
              ) : (
                storage.disks.map((disk) => <DiskCard key={disk.id} disk={disk} tempUnit={preferences.tempUnit} />)
              )}
            </div>
          </>
        )
      }}
    </SnapshotPage>
  )
}

function DiskCard({ disk, tempUnit }: { disk: DiskInfo; tempUnit: 'c' | 'f' }) {
  const smart = disk.smart
  const rows: KVRow[] = [
    { key: 'Model', value: disk.model ?? disk.name },
    { key: 'Manufacturer', value: disk.manufacturer ?? '—' },
    { key: 'Type', value: disk.kind.toUpperCase() },
    { key: 'Capacity', value: formatBytes(disk.sizeBytes) },
    { key: 'Bus', value: disk.bus ?? '—' },
    { key: 'Removable', value: disk.removable ? 'Yes' : 'No' },
    { key: 'Serial number', value: disk.serialNumber ?? 'Hidden — enable serial numbers in Settings to view' },
    { key: 'Data source', value: disk.source },
  ]
  return (
    <Section
      title={disk.name}
      subtitle={disk.model ?? undefined}
      right={<StatusBadge status={smart.status} />}
    >
      <KeyValueTable rows={rows} />
      <div className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-3">
        <MetricTile label="SMART status" value={<span className="text-sm font-semibold">{smart.statusReason}</span>} />
        <MetricTile
          label="Temperature"
          value={<MetricValue metric={smart.temperature} format={(v) => formatTemperature(v, tempUnit)} />}
        />
        <MetricTile label="Power-on hours" value={smart.powerOnHours !== null ? smart.powerOnHours.toLocaleString() : '—'} />
        <MetricTile label="Percentage used" value={smart.percentageUsed !== null ? formatPercent(smart.percentageUsed) : '—'} />
        <MetricTile label="Available spare" value={smart.availableSparePercent !== null ? formatPercent(smart.availableSparePercent) : '—'} />
        <MetricTile label="Health source" value={<span className="text-xs text-subdued">{smart.dataSource}{smart.requiresPermission ? ' — requires elevated permissions' : ''}</span>} />
      </div>
      {smart.note ? <p className="mt-3 text-xs text-subdued">{smart.note}</p> : null}
    </Section>
  )
}

function MetricTile({ label, value }: { label: string; value: ReactNode }) {
  return (
    <div className="rounded-xl border border-edge bg-panel-soft px-3 py-2">
      <p className="text-[11px] font-medium uppercase tracking-wide text-subdued">{label}</p>
      <p className="mt-1 truncate text-sm text-ink">{value}</p>
    </div>
  )
}
