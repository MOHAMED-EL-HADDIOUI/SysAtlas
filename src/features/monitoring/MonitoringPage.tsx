import { Activity } from 'lucide-react'
import { AreaChart } from '@/components/charts/AreaChart'
import { BarList } from '@/components/charts/BarList'
import { DataTable, type Column } from '@/components/shared/DataTable'
import { MetricValue } from '@/components/shared/MetricValue'
import { Page } from '@/components/shared/Page'
import { Section } from '@/components/shared/Section'
import { StatusBadge } from '@/components/shared/StatusBadge'
import { useLiveMetrics } from '@/hooks/useLiveMetrics'
import { usePreferences } from '@/hooks/usePreferences'
import { formatBytesPerSec, formatPercent, formatTemperature } from '@/services/format'
import { metricValue, type SensorReading } from '@/types'

/**
 * Live monitoring page. Everything here is a *live* measurement sampled at the
 * configured interval; historical samples exist only within this session and
 * unsupported metrics are labeled via MetricValue.
 */
export default function MonitoringPage() {
  const { preferences, setPreferences, refreshIntervals } = usePreferences()
  const samples = useLiveMetrics(preferences.refreshIntervalMs, true)
  const latest = samples[samples.length - 1]

  const sensorCols: Column<SensorReading>[] = [
    { key: 'label', header: 'Sensor', render: (s) => <span className="font-medium">{s.label}</span> },
    { key: 'kind', header: 'Kind', render: (s) => <span className="text-xs text-subdued">{s.kind}</span> },
    { key: 'value', header: 'Value', render: (s) => <span className="tabular-nums">{s.value.toFixed(1)} {s.unit}</span>, className: 'text-right' },
    { key: 'source', header: 'Source', render: (s) => <span className="text-xs text-subdued">{s.source}</span> },
  ]

  return (
    <Page
      title="Monitoring"
      description="Live sampling at the configured interval. History is kept in memory for this session only; nothing is persisted or sent anywhere."
      actions={
        <span className="inline-flex items-center gap-1.5 rounded-full border border-edge bg-panel px-2.5 py-1 text-xs text-subdued">
          <Activity size={12} className={samples.length > 0 ? 'text-emerald-500' : ''} aria-hidden />
          {latest ? `Live · ${samples.length} sample(s)` : 'Starting…'}
        </span>
      }
    >
      <div className="flex flex-wrap items-center gap-2">
        <span className="text-sm text-subdued">Refresh interval</span>
        {refreshIntervals.map((ms) => (
          <button
            key={ms}
            type="button"
            onClick={() => setPreferences({ refreshIntervalMs: ms })}
            className={`rounded-lg border px-2.5 py-1 text-xs font-medium ${
              preferences.refreshIntervalMs === ms
                ? 'border-brand-500 bg-brand-500/10 text-brand-600 dark:text-brand-300'
                : 'border-edge bg-panel text-subdued hover:bg-panel-soft'
            }`}
          >
            {ms / 1000}s
          </button>
        ))}
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2 xl:grid-cols-3">
        <Section title="CPU" subtitle="Live % · historical in this session">
          <AreaChart data={samples.map((s) => s.cpu.usagePercent)} label="CPU" max={100} formatValue={formatPercent} color="var(--color-brand-500)" height={120} />
          <div className="mt-3">
            <BarList items={(latest?.cpu.perCoreUsage ?? []).map((v, i) => ({ label: `CPU ${i}`, value: v }))} />
          </div>
        </Section>
        <Section title="Memory" subtitle="Live % used">
          <AreaChart data={samples.map((s) => s.memory.usagePercent)} label="RAM" max={100} formatValue={formatPercent} color="var(--color-accent-400)" height={120} />
          {latest && latest.memory.swapTotalBytes > 0 ? (
            <div className="mt-3">
              <AreaChart
                data={samples.map((s) => (s.memory.swapTotalBytes > 0 ? (s.memory.swapUsedBytes / s.memory.swapTotalBytes) * 100 : 0))}
                label="Swap"
                max={100}
                formatValue={formatPercent}
                color="var(--color-amber-500, #f59e0b)"
                height={56}
              />
            </div>
          ) : null}
        </Section>
        <Section title="Network" subtitle="Live throughput">
          <AreaChart data={samples.map((s) => s.network.receivedBytesPerSec)} label="Download" formatValue={formatBytesPerSec} color="var(--color-emerald-500, #10b981)" height={100} />
          <div className="mt-3">
            <AreaChart data={samples.map((s) => s.network.transmittedBytesPerSec)} label="Upload" formatValue={formatBytesPerSec} color="var(--color-brand-400)" height={60} />
          </div>
        </Section>
        {latest?.gpus.map((gpu) => (
          <Section key={gpu.id} title={`GPU — ${gpu.name}`} subtitle="Live utilization">
            <AreaChart
              data={samples.map((s) => metricValue(s.gpus.find((g) => g.id === gpu.id)?.utilization) ?? 0)}
              label="GPU"
              max={100}
              formatValue={formatPercent}
              color="var(--color-brand-300)"
              height={100}
            />
            <div className="mt-3 grid grid-cols-2 gap-2 text-xs">
              <MetricValue metric={gpu.utilization} format={(v) => `Utilization ${formatPercent(v)}`} />
              <MetricValue metric={gpu.temperature} format={(v) => formatTemperature(v, preferences.tempUnit)} />
              <MetricValue metric={gpu.fanSpeed} format={(v) => `Fan ${formatPercent(v)}`} />
              <MetricValue metric={gpu.powerWatts} format={(v) => `Power ${v.toFixed(1)} W`} />
            </div>
          </Section>
        ))}
        <Section title="Disks" subtitle="Live read/write throughput">
          {latest && latest.disks.length > 0 ? (
            <ul className="flex flex-col gap-2">
              {latest.disks.map((d) => (
                <li key={d.id} className="rounded-lg border border-edge bg-panel-soft px-3 py-2 text-xs">
                  <p className="font-medium text-ink">{d.name}</p>
                  <p className="mt-0.5 tabular-nums text-subdued">
                    ↓ {formatBytesPerSec(d.readBytesPerSec)} · ↑ {formatBytesPerSec(d.writeBytesPerSec)}
                    <span className="ml-2 text-subdued/70">
                      (totals: ↓ {d.readBytesTotal.toLocaleString()} B · ↑ {d.writeBytesTotal.toLocaleString()} B)
                    </span>
                  </p>
                </li>
              ))}
            </ul>
          ) : (
            <p className="text-sm text-subdued">No disk activity sampled yet.</p>
          )}
        </Section>
        <Section title="Sensors" subtitle={latest ? `${latest.sensors.length} reading(s) · cached 5s` : 'Sampling…'}>
          {latest && latest.sensors.length > 0 ? (
            <DataTable columns={sensorCols} rows={latest.sensors} rowKey={(s) => s.id} emptyMessage="No sensors available." />
          ) : (
            <p className="text-sm text-subdued">No sensors exposed by this platform, or still sampling.</p>
          )}
          <p className="mt-3">
            <MetricValue metric={latest?.cpu.temperature} format={(v) => formatTemperature(v, preferences.tempUnit)} />
          </p>
          {latest?.loadAverage ? (
            <p className="mt-3 text-xs text-subdued">
              Load average: {latest.loadAverage.one.toFixed(2)} · {latest.loadAverage.five.toFixed(2)} · {latest.loadAverage.fifteen.toFixed(2)} (1/5/15 min)
            </p>
          ) : null}
        </Section>
      </div>

      <Section title="Capability legend" subtitle="How to read this page">
        <div className="flex flex-wrap gap-3 text-xs text-subdued">
          <span className="inline-flex items-center gap-1.5"><StatusBadge status="ok" /> Live measurement (sampled now)</span>
          <span className="inline-flex items-center gap-1.5"><StatusBadge status="partial" /> Historical (this session only)</span>
          <span className="inline-flex items-center gap-1.5"><StatusBadge status="unsupported" /> Unsupported on this platform</span>
          <span className="inline-flex items-center gap-1.5"><StatusBadge status="permissionRestricted" /> Permission-restricted</span>
        </div>
      </Section>
    </Page>
  )
}
