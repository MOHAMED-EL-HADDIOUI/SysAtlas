import {
  BatteryCharging,
  Cpu,
  Globe2,
  HardDrive,
  Info,
  MemoryStick,
  MonitorDot,
  Timer,
} from 'lucide-react'
import { AreaChart } from '@/components/charts/AreaChart'
import { BarList } from '@/components/charts/BarList'
import { Donut } from '@/components/charts/Donut'
import { Section } from '@/components/shared/Section'
import { Stat } from '@/components/shared/Stat'
import { StatusBadge } from '@/components/shared/StatusBadge'
import { useLiveMetrics } from '@/hooks/useLiveMetrics'
import { usePreferences } from '@/hooks/usePreferences'
import { useSnapshot } from '@/hooks/useSnapshot'
import { ErrorState, Loading } from '@/components/shared/States'
import { Page } from '@/components/shared/Page'
import {
  formatBytes,
  formatBytesPerSec,
  formatDuration,
  formatPercent,
  formatTemperature,
} from '@/services/format'
import { metricValue } from '@/types'

export default function OverviewPage() {
  const { preferences } = usePreferences()
  const { snapshot, error, refresh } = useSnapshot()
  const samples = useLiveMetrics(preferences.refreshIntervalMs, Boolean(snapshot))

  if (error && !snapshot) {
    return (
      <Page title="Overview">
        <ErrorState message={error} onRetry={refresh} />
      </Page>
    )
  }
  if (!snapshot) {
    return (
      <Page title="Overview">
        <Loading label="Collecting real system data…" />
      </Page>
    )
  }

  const latest = samples[samples.length - 1]
  const cpuPct = latest?.cpu.usagePercent ?? snapshot.cpu.usagePercent
  const ramPct = latest?.memory.usagePercent ?? snapshot.memory.usagePercent
  const gpu = snapshot.gpus[0]
  const gpuLive = latest?.gpus.find((g) => g.id === gpu?.id)
  const gpuPct = gpuLive ? metricValue(gpuLive.utilization) : metricValue(gpu?.utilization)
  const storagePct = snapshot.storage.totalBytes
    ? (snapshot.storage.usedBytes / snapshot.storage.totalBytes) * 100
    : 0
  const batteryPct = latest?.battery?.percentage ?? snapshot.battery.percentage

  return (
    <Page
      title="Overview"
      description="A live summary of this machine. All values are read from the OS locally — nothing is estimated or uploaded."
    >
      {/* Stat grid */}
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <Stat
          label="Computer"
          value={snapshot.host.deviceName ?? snapshot.host.hostname ?? 'Unknown'}
          hint={`${snapshot.host.manufacturer ?? '—'} ${snapshot.host.model ?? ''}`.trim() || undefined}
          icon={<Info size={15} />}
        />
        <Stat
          label="Operating system"
          value={snapshot.host.os.name}
          hint={`${snapshot.host.os.version ?? ''} ${snapshot.host.os.build ?? ''}`.trim() || snapshot.host.os.architecture}
          icon={<Globe2 size={15} />}
        />
        <Stat
          label="CPU"
          value={snapshot.cpu.brand}
          hint={`${snapshot.cpu.physicalCores} physical · ${snapshot.cpu.logicalCores} logical cores`}
          icon={<Cpu size={15} />}
        />
        <Stat
          label="GPU"
          value={gpu?.name ?? 'None detected'}
          hint={gpu ? `${gpu.kind} · ${gpu.vramBytes ? formatBytes(gpu.vramBytes) : 'VRAM n/a'}` : undefined}
          icon={<MonitorDot size={15} />}
        />
        <Stat
          label="Memory"
          value={`${formatBytes(snapshot.memory.usedBytes)} / ${formatBytes(snapshot.memory.totalBytes)}`}
          hint={`${formatPercent(ramPct)} used`}
          icon={<MemoryStick size={15} />}
        />
        <Stat
          label="Storage"
          value={`${formatBytes(snapshot.storage.usedBytes)} / ${formatBytes(snapshot.storage.totalBytes)}`}
          hint={`${formatPercent(storagePct)} used`}
          icon={<HardDrive size={15} />}
        />
        <Stat
          label="Battery"
          value={
            snapshot.battery.present
              ? batteryPct !== null && batteryPct !== undefined
                ? formatPercent(batteryPct, 0)
                : '—'
              : 'No battery'
          }
          hint={
            snapshot.battery.present
              ? snapshot.battery.state
              : 'Desktop system — running on AC power'
          }
          icon={<BatteryCharging size={15} />}
        />
        <Stat
          label="Uptime"
          value={formatDuration(snapshot.host.uptimeSeconds)}
          hint={snapshot.host.bootTime ? `since ${new Date(snapshot.host.bootTime).toLocaleString()}` : undefined}
          icon={<Timer size={15} />}
        />
      </div>

      {/* Gauges + live charts */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-3">
        <Section title="Live gauges" subtitle={latest ? `${latest.sampleState} sample · every ${preferences.refreshIntervalMs / 1000}s` : 'Waiting for the first live sample…'}>
          <div className="flex flex-wrap items-center justify-around gap-4">
            <Donut percent={cpuPct} label="CPU" color="var(--color-brand-500)" />
            <Donut percent={ramPct} label="RAM" color="var(--color-accent-400)" />
            <Donut
              percent={gpuPct ?? null}
              label="GPU"
              color={gpuPct === undefined ? 'var(--edge)' : 'var(--color-brand-300)'}
            />
            <Donut
              percent={batteryPct ?? null}
              label="Battery"
              color={snapshot.battery.present ? 'var(--color-emerald-500, #10b981)' : 'var(--edge)'}
            />
          </div>
        </Section>

        <Section title="CPU usage" subtitle="Live, whole-socket" className="xl:col-span-1">
          <AreaChart
            data={samples.map((s) => s.cpu.usagePercent)}
            label="CPU"
            max={100}
            formatValue={(v) => formatPercent(v)}
            color="var(--color-brand-500)"
            height={140}
          />
          <div className="mt-4">
            <BarList
              items={(latest?.cpu.perCoreUsage ?? snapshot.cpu.perCoreUsage).map((v, i) => ({
                label: `CPU ${i}`,
                value: v,
              }))}
            />
          </div>
        </Section>

        <Section title="Memory & network" subtitle="Live samples">
          <AreaChart
            data={samples.map((s) => s.memory.usagePercent)}
            label="RAM"
            max={100}
            formatValue={(v) => formatPercent(v)}
            color="var(--color-accent-400)"
            height={96}
          />
          <div className="mt-4 grid grid-cols-2 gap-3">
            <AreaChart
              data={samples.map((s) => s.network.receivedBytesPerSec)}
              label="Download"
              formatValue={formatBytesPerSec}
              color="var(--color-emerald-500, #10b981)"
              height={72}
            />
            <AreaChart
              data={samples.map((s) => s.network.transmittedBytesPerSec)}
              label="Upload"
              formatValue={formatBytesPerSec}
              color="var(--color-brand-400)"
              height={72}
            />
          </div>
        </Section>
      </div>

      {/* Capabilities */}
      <Section
        title="Capability detection"
        subtitle="What this platform can actually measure — unsupported metrics are labeled, never invented."
      >
        <ul className="grid grid-cols-1 gap-2 md:grid-cols-2 xl:grid-cols-3">
          {snapshot.capabilities.map((cap) => (
            <li
              key={cap.id}
              className="flex items-start justify-between gap-3 rounded-xl border border-edge bg-panel-soft px-3.5 py-2.5"
            >
              <div className="min-w-0">
                <p className="truncate text-sm font-medium text-ink" title={cap.detail}>
                  {cap.label}
                </p>
                <p className="truncate text-xs text-subdued" title={cap.detail}>
                  {cap.detail}
                </p>
              </div>
              <StatusBadge status={cap.status} />
            </li>
          ))}
        </ul>
        {snapshot.sensors.cpuTemperature.status === 'available' ? (
          <p className="mt-3 text-xs text-subdued">
            CPU temperature: {formatTemperature(metricValue(snapshot.sensors.cpuTemperature), preferences.tempUnit)}{' '}
            <span className="text-subdued/70">({snapshot.sensors.cpuTemperature.source})</span>
          </p>
        ) : null}
      </Section>
    </Page>
  )
}
