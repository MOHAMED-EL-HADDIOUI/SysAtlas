import { SnapshotPage } from '../SnapshotPage'
import { AreaChart } from '@/components/charts/AreaChart'
import { BarList } from '@/components/charts/BarList'
import { KeyValueTable, type KVRow } from '@/components/shared/KeyValueTable'
import { DataTable, type Column } from '@/components/shared/DataTable'
import { MetricValue } from '@/components/shared/MetricValue'
import { Section } from '@/components/shared/Section'
import { NotesList } from '@/components/shared/Notes'
import { useLiveMetrics } from '@/hooks/useLiveMetrics'
import { usePreferences } from '@/hooks/usePreferences'
import { formatBytes, formatMhz, formatPercent, formatTemperature } from '@/services/format'
import type { CacheInfo } from '@/types'

export default function CpuPage() {
  const { preferences } = usePreferences()
  const samples = useLiveMetrics(preferences.refreshIntervalMs, true)

  return (
    <SnapshotPage
      title="CPU"
      description="Processor identity, frequencies, caches, virtualization and live per-core utilization."
    >
      {(snap) => {
        const latest = samples[samples.length - 1]
        const rows: KVRow[] = [
          { key: 'Manufacturer', value: snap.cpu.manufacturer },
          { key: 'Model', value: snap.cpu.brand },
          { key: 'Architecture', value: snap.cpu.architecture },
          { key: 'Physical cores', value: String(snap.cpu.physicalCores) },
          { key: 'Logical threads', value: String(snap.cpu.logicalCores) },
          { key: 'Sockets', value: snap.cpu.socketCount !== null ? String(snap.cpu.socketCount) : '—' },
          { key: 'Base frequency', value: formatMhz(snap.cpu.baseFrequencyMhz) },
          { key: 'Current frequency', value: formatMhz(latest?.cpu.frequencyMhz ?? snap.cpu.currentFrequencyMhz) },
          { key: 'Max frequency', value: formatMhz(snap.cpu.maxFrequencyMhz) },
          {
            key: 'Temperature',
            value: (
              <MetricValue
                metric={latest?.cpu.temperature ?? snap.cpu.temperature}
                format={(v) => formatTemperature(v, preferences.tempUnit)}
              />
            ),
          },
          { key: 'Data source', value: snap.cpu.source },
        ]
        const virt = snap.cpu.virtualization
        const cacheCols: Column<CacheInfo>[] = [
          { key: 'level', header: 'Level', render: (c) => `L${c.level} ${c.kind}` },
          { key: 'size', header: 'Size', render: (c) => formatBytes(c.sizeBytes), className: 'text-right' },
          { key: 'shared', header: 'Shared by', render: (c) => (c.sharedBy !== null ? `${c.sharedBy} threads` : '—'), className: 'text-right' },
          { key: 'source', header: 'Source', render: (c) => <span className="text-xs text-subdued">{c.source}</span> },
        ]
        return (
          <>
            <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
              <Section title="Processor">
                <KeyValueTable rows={rows} />
                <NotesList notes={snap.cpu.notes} />
              </Section>
              <Section title="Virtualization & instruction sets">
                <KeyValueTable
                  rows={[
                    { key: 'Hypervisor present', value: virt.hypervisorPresent ? 'Yes' : 'No' },
                    {
                      key: 'Supported',
                      value: <MetricValue metric={virt.supported} format={(v) => (v ? 'Yes' : 'No')} />,
                    },
                    {
                      key: 'Enabled in firmware',
                      value: <MetricValue metric={virt.enabled} format={(v) => (v ? 'Yes' : 'No')} />,
                    },
                  ]}
                />
                {snap.cpu.instructionSets.length > 0 ? (
                  <div className="mt-4 flex flex-wrap gap-1.5">
                    {snap.cpu.instructionSets.map((iset) => (
                      <span key={iset} className="rounded-md border border-edge bg-panel-soft px-1.5 py-0.5 font-mono text-[11px] text-subdued">
                        {iset}
                      </span>
                    ))}
                  </div>
                ) : (
                  <p className="mt-4 text-sm text-subdued">No instruction-set flags exposed by this platform.</p>
                )}
              </Section>
            </div>
            <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
              <Section title="Live utilization" subtitle="Whole CPU and per-core">
                <AreaChart
                  data={samples.map((s) => s.cpu.usagePercent)}
                  label="CPU"
                  max={100}
                  formatValue={(v) => formatPercent(v)}
                  color="var(--color-brand-500)"
                  height={130}
                />
                <div className="mt-4">
                  <BarList
                    items={(latest?.cpu.perCoreUsage ?? snap.cpu.perCoreUsage).map((v, i) => ({
                      label: `CPU ${i}`,
                      value: v,
                    }))}
                  />
                </div>
              </Section>
              <Section title="Cache hierarchy" subtitle="As reported by firmware/OS">
                {snap.cpu.caches.length > 0 ? (
                  <DataTable columns={cacheCols} rows={snap.cpu.caches} rowKey={(c) => `${c.level}-${c.kind}-${c.sizeBytes}`} />
                ) : (
                  <p className="text-sm text-subdued">No cache information exposed by this platform.</p>
                )}
              </Section>
            </div>
          </>
        )
      }}
    </SnapshotPage>
  )
}
