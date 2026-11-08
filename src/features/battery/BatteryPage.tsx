import { BatteryCharging, Info, PlugZap } from 'lucide-react'
import { SnapshotPage } from '../SnapshotPage'
import { Donut } from '@/components/charts/Donut'
import { KeyValueTable, type KVRow } from '@/components/shared/KeyValueTable'
import { MetricValue } from '@/components/shared/MetricValue'
import { Section } from '@/components/shared/Section'
import { NotesList } from '@/components/shared/Notes'
import { useLiveMetrics } from '@/hooks/useLiveMetrics'
import { usePreferences } from '@/hooks/usePreferences'
import { formatDuration, formatPercent, formatTemperature } from '@/services/format'

const STATE_LABEL: Record<string, string> = {
  charging: 'Charging',
  discharging: 'Discharging',
  full: 'Full',
  notCharging: 'Not charging',
  unknown: 'Unknown',
}

const SOURCE_LABEL: Record<string, string> = {
  ac: 'AC power',
  battery: 'Battery',
  ups: 'UPS',
  unknown: 'Unknown',
}

export default function BatteryPage() {
  const { preferences } = usePreferences()
  const samples = useLiveMetrics(preferences.refreshIntervalMs, true)

  return (
    <SnapshotPage
      title="Battery & Power"
      description="Battery state, health and power profile when the device has a battery."
    >
      {(snap) => {
        const battery = snap.battery
        if (!battery.present) {
          return (
            <Section title="No battery detected" subtitle={battery.source}>
              <div className="flex items-start gap-3 rounded-xl border border-edge bg-panel-soft px-4 py-4">
                <PlugZap size={20} className="mt-0.5 shrink-0 text-brand-500" aria-hidden />
                <div>
                  <p className="text-sm font-medium text-ink">This appears to be a desktop computer without a battery.</p>
                  <p className="mt-1 text-sm text-subdued">
                    Power source: {SOURCE_LABEL[battery.powerSource] ?? battery.powerSource}. Battery metrics are not
                    applicable on this device.
                  </p>
                  {battery.powerProfile ? (
                    <p className="mt-1 text-sm text-subdued">Power profile: {battery.powerProfile}</p>
                  ) : null}
                </div>
              </div>
              <NotesList notes={battery.notes} />
            </Section>
          )
        }
        const live = samples[samples.length - 1]?.battery
        const pct = live?.percentage ?? battery.percentage
        const rows: KVRow[] = [
          { key: 'Charge', value: pct !== null && pct !== undefined ? formatPercent(pct, 0) : '—' },
          { key: 'State', value: STATE_LABEL[live?.state ?? battery.state] ?? battery.state },
          { key: 'Power source', value: SOURCE_LABEL[live?.powerSource ?? battery.powerSource] ?? battery.powerSource },
          { key: 'Time remaining', value: (live?.timeRemainingSeconds ?? battery.timeRemainingSeconds) !== null ? formatDuration((live?.timeRemainingSeconds ?? battery.timeRemainingSeconds)!) : '—' },
          {
            key: 'Health',
            value: <MetricValue metric={battery.healthPercent} format={(v) => formatPercent(v, 0)} />,
          },
          { key: 'Design capacity', value: battery.designCapacityMwh !== null ? `${battery.designCapacityMwh} mWh` : '—' },
          { key: 'Full-charge capacity', value: battery.fullChargeCapacityMwh !== null ? `${battery.fullChargeCapacityMwh} mWh` : '—' },
          { key: 'Current capacity', value: battery.currentCapacityMwh !== null ? `${battery.currentCapacityMwh} mWh` : '—' },
          { key: 'Cycle count', value: battery.cycleCount !== null ? String(battery.cycleCount) : '—' },
          { key: 'Power profile', value: battery.powerProfile ?? '—' },
          {
            key: 'Temperature',
            value: <MetricValue metric={battery.temperature} format={(v) => formatTemperature(v, preferences.tempUnit)} />,
          },
          { key: 'Data source', value: battery.source },
        ]
        return (
          <div className="grid grid-cols-1 gap-4 xl:grid-cols-3">
            <Section title="Charge">
              <div className="flex items-center gap-5">
                <Donut
                  percent={pct ?? null}
                  label="Battery"
                  size={140}
                  color={battery.state === 'charging' ? 'var(--color-accent-400)' : 'var(--color-brand-500)'}
                />
                <div className="text-sm text-subdued">
                  <p className="flex items-center gap-1.5 text-ink"><BatteryCharging size={14} aria-hidden /> {STATE_LABEL[battery.state] ?? battery.state}</p>
                  <p className="mt-1 flex items-center gap-1.5"><Info size={14} aria-hidden /> {SOURCE_LABEL[battery.powerSource] ?? battery.powerSource}</p>
                </div>
              </div>
            </Section>
            <Section title="Details" className="xl:col-span-2">
              <KeyValueTable rows={rows} />
              <NotesList notes={battery.notes} />
            </Section>
          </div>
        )
      }}
    </SnapshotPage>
  )
}
