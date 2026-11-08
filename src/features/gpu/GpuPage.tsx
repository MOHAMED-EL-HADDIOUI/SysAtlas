import { SnapshotPage } from '../SnapshotPage'
import { KeyValueTable, type KVRow } from '@/components/shared/KeyValueTable'
import { MetricValue } from '@/components/shared/MetricValue'
import { Section } from '@/components/shared/Section'
import { NotesList } from '@/components/shared/Notes'
import { useLiveMetrics } from '@/hooks/useLiveMetrics'
import { usePreferences } from '@/hooks/usePreferences'
import { formatBytes, formatMhz, formatPercent, formatTemperature } from '@/services/format'
import type { GpuInfo, Metric } from '@/types'

export default function GpuPage() {
  const { preferences } = usePreferences()
  const samples = useLiveMetrics(preferences.refreshIntervalMs, true)

  return (
    <SnapshotPage
      title="GPU"
      description="All detected graphics devices. Live metrics come from vendor APIs (e.g. NVML); unavailable values are labeled, never invented."
    >
      {(snap) => {
        if (snap.gpus.length === 0) {
          return (
            <Section title="Graphics devices">
              <p className="text-sm text-subdued">
                No graphics device was detected through the supported platform APIs.
              </p>
            </Section>
          )
        }
        return (
          <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
            {snap.gpus.map((gpu) => (
              <GpuCard key={gpu.id} gpu={gpu} samples={samples} tempUnit={preferences.tempUnit} />
            ))}
          </div>
        )
      }}
    </SnapshotPage>
  )
}

function GpuCard({
  gpu,
  samples,
  tempUnit,
}: {
  gpu: GpuInfo
  samples: ReturnType<typeof useLiveMetrics>
  tempUnit: 'c' | 'f'
}) {
  const live = samples[samples.length - 1]?.gpus.find((g) => g.id === gpu.id)
  const rows: KVRow[] = [
    { key: 'Name', value: gpu.name },
    { key: 'Manufacturer', value: gpu.manufacturer ?? gpu.vendor },
    { key: 'Classification', value: gpu.kind },
    { key: 'Dedicated VRAM', value: gpu.vramBytes !== null ? formatBytes(gpu.vramBytes) : '—' },
    { key: 'Shared memory', value: gpu.sharedMemoryBytes !== null ? formatBytes(gpu.sharedMemoryBytes) : '—' },
    { key: 'Driver', value: gpu.driverVersion ?? '—' },
    { key: 'API support', value: gpu.apiSupport.length > 0 ? gpu.apiSupport.join(', ') : '—' },
    { key: 'Data source', value: gpu.source },
  ]
  const metrics: { label: string; metric: Metric<number>; kind: 'percent' | 'temp' | 'clock' | 'power' }[] = [
    { label: 'Utilization', metric: (live?.utilization ?? gpu.utilization) as Metric<number>, kind: 'percent' },
    { label: 'Memory utilization', metric: (live?.memoryUtilization ?? gpu.memoryUtilization) as Metric<number>, kind: 'percent' },
    { label: 'Temperature', metric: (live?.temperature ?? gpu.temperature) as Metric<number>, kind: 'temp' },
    { label: 'Fan speed', metric: (live?.fanSpeed ?? gpu.fanSpeed) as Metric<number>, kind: 'percent' },
    { label: 'Core clock', metric: (live?.coreClockMhz ?? gpu.coreClockMhz) as Metric<number>, kind: 'clock' },
    { label: 'Memory clock', metric: (live?.memoryClockMhz ?? gpu.memoryClockMhz) as Metric<number>, kind: 'clock' },
    { label: 'Power', metric: (live?.powerWatts ?? gpu.powerWatts) as Metric<number>, kind: 'power' },
  ]
  return (
    <Section title={gpu.name} subtitle={`${gpu.kind} GPU`} right={live ? <span className="rounded-full bg-emerald-500/15 px-2 py-0.5 text-xs font-medium text-emerald-500">Live</span> : undefined}>
      <KeyValueTable rows={rows} />
      <div className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-3">
        {metrics.map((m) => (
          <div key={m.label} className="rounded-xl border border-edge bg-panel-soft px-3 py-2">
            <p className="text-[11px] font-medium uppercase tracking-wide text-subdued">{m.label}</p>
            <p className="mt-1 text-sm font-semibold text-ink">
              <MetricValue
                metric={m.metric}
                format={(v) =>
                  m.kind === 'temp'
                    ? formatTemperature(v, tempUnit)
                    : m.kind === 'percent'
                      ? formatPercent(v)
                      : m.kind === 'power'
                        ? `${v.toFixed(1)} W`
                        : formatMhz(v)
                }
              />
            </p>
          </div>
        ))}
      </div>
      {live?.vramUsedBytes !== null && live?.vramUsedBytes !== undefined ? (
        <p className="mt-3 text-xs text-subdued">VRAM in use: {formatBytes(live.vramUsedBytes)}</p>
      ) : null}
      <NotesList notes={gpu.notes} />
    </Section>
  )
}
