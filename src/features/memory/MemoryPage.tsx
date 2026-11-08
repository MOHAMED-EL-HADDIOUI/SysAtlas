import { SnapshotPage } from '../SnapshotPage'
import { AreaChart } from '@/components/charts/AreaChart'
import { Donut } from '@/components/charts/Donut'
import { KeyValueTable, type KVRow } from '@/components/shared/KeyValueTable'
import { DataTable, type Column } from '@/components/shared/DataTable'
import { MetricValue } from '@/components/shared/MetricValue'
import { Section } from '@/components/shared/Section'
import { NotesList } from '@/components/shared/Notes'
import { ProgressBar, toneForPercent } from '@/components/shared/ProgressBar'
import { useLiveMetrics } from '@/hooks/useLiveMetrics'
import { usePreferences } from '@/hooks/usePreferences'
import { formatBytes, formatMhz, formatPercent } from '@/services/format'
import type { MemoryModule } from '@/types'

export default function MemoryPage() {
  const { preferences } = usePreferences()
  const samples = useLiveMetrics(preferences.refreshIntervalMs, true)

  return (
    <SnapshotPage
      title="Memory"
      description="Physical RAM and swap, plus per-module details when the platform exposes them."
    >
      {(snap) => {
        const mem = snap.memory
        const latest = samples[samples.length - 1]
        const usedPct = latest?.memory.usagePercent ?? mem.usagePercent
        const swapPct = mem.swapTotalBytes > 0 ? (mem.swapUsedBytes / mem.swapTotalBytes) * 100 : 0
        const rows: KVRow[] = [
          { key: 'Total', value: formatBytes(mem.totalBytes) },
          { key: 'Used', value: formatBytes(latest?.memory.usedBytes ?? mem.usedBytes) },
          { key: 'Available', value: formatBytes(latest?.memory.availableBytes ?? mem.availableBytes) },
          { key: 'Free', value: formatBytes(latest?.memory.freeBytes ?? mem.freeBytes) },
          { key: 'Usage', value: formatPercent(usedPct) },
          { key: 'Type', value: mem.memoryType ?? '—' },
          { key: 'Speed', value: mem.speedMhz !== null ? formatMhz(mem.speedMhz) : '—' },
          { key: 'Swap total', value: mem.swapTotalBytes > 0 ? formatBytes(mem.swapTotalBytes) : 'None configured' },
          { key: 'Swap used', value: mem.swapTotalBytes > 0 ? `${formatBytes(mem.swapUsedBytes)} (${formatPercent(swapPct)})` : '—' },
          { key: 'Data source', value: mem.source },
        ]
        const moduleCols: Column<MemoryModule>[] = [
          { key: 'locator', header: 'Slot', render: (m) => m.locator ?? '—' },
          { key: 'manufacturer', header: 'Manufacturer', render: (m) => m.manufacturer ?? '—' },
          { key: 'part', header: 'Part number', render: (m) => <span className="font-mono text-xs">{m.partNumber ?? '—'}</span> },
          { key: 'size', header: 'Size', render: (m) => formatBytes(m.sizeBytes), className: 'text-right' },
          { key: 'speed', header: 'Speed', render: (m) => (m.speedMhz !== null ? formatMhz(m.speedMhz) : '—'), className: 'text-right' },
          { key: 'type', header: 'Type', render: (m) => m.memoryType ?? '—' },
          { key: 'form', header: 'Form factor', render: (m) => m.formFactor ?? '—' },
        ]
        return (
          <>
            <div className="grid grid-cols-1 gap-4 xl:grid-cols-3">
              <Section title="Usage">
                <div className="flex items-center gap-5">
                  <Donut percent={usedPct} label="RAM" color={toneForPercent(usedPct) === 'bg-red-500' ? 'var(--color-red-500, #ef4444)' : toneForPercent(usedPct) === 'bg-amber-500' ? 'var(--color-amber-500, #f59e0b)' : 'var(--color-brand-500)'} size={132} />
                  <div className="flex-1">
                    <ProgressBar value={usedPct} tone={toneForPercent(usedPct)} label={formatPercent(usedPct, 0)} />
                    {mem.swapTotalBytes > 0 ? (
                      <div className="mt-3">
                        <p className="mb-1 text-xs font-medium uppercase tracking-wide text-subdued">Swap</p>
                        <ProgressBar value={swapPct} tone={toneForPercent(swapPct)} label={formatPercent(swapPct, 0)} />
                      </div>
                    ) : null}
                  </div>
                </div>
              </Section>
              <Section title="Totals" className="xl:col-span-2">
                <KeyValueTable rows={rows} />
                <NotesList notes={mem.notes} />
              </Section>
            </div>
            <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
              <Section title="Live usage" subtitle="Historical samples in this session">
                <AreaChart
                  data={samples.map((s) => s.memory.usagePercent)}
                  label="RAM"
                  max={100}
                  formatValue={(v) => formatPercent(v)}
                  color="var(--color-accent-400)"
                  height={140}
                />
                {mem.swapTotalBytes > 0 ? (
                  <div className="mt-4">
                    <AreaChart
                      data={samples.map((s) => (s.memory.swapTotalBytes > 0 ? (s.memory.swapUsedBytes / s.memory.swapTotalBytes) * 100 : 0))}
                      label="Swap"
                      max={100}
                      formatValue={(v) => formatPercent(v)}
                      color="var(--color-amber-500, #f59e0b)"
                      height={72}
                    />
                  </div>
                ) : null}
              </Section>
              <Section title="Memory modules" subtitle="Requires platform support (e.g. DMI/SMBIOS); may need elevated permissions on some systems.">
                <MetricValue metric={mem.modules} format={(mods) => `${mods.length} module(s) detected`} />
                {mem.modules.status === 'available' && mem.modules.value.length > 0 ? (
                  <div className="mt-3">
                    <DataTable columns={moduleCols} rows={mem.modules.value} rowKey={(m) => `${m.locator}-${m.partNumber}-${m.sizeBytes}`} />
                  </div>
                ) : null}
              </Section>
            </div>
          </>
        )
      }}
    </SnapshotPage>
  )
}
