import { SnapshotPage } from '../SnapshotPage'
import { Sparkline } from '@/components/charts/Sparkline'
import { DataTable, type Column } from '@/components/shared/DataTable'
import { KeyValueTable, type KVRow } from '@/components/shared/KeyValueTable'
import { MetricValue } from '@/components/shared/MetricValue'
import { Section } from '@/components/shared/Section'
import { NotesList } from '@/components/shared/Notes'
import { StatusBadge } from '@/components/shared/StatusBadge'
import { useLiveMetrics } from '@/hooks/useLiveMetrics'
import { usePreferences } from '@/hooks/usePreferences'
import { formatBytes, formatBytesPerSec } from '@/services/format'
import type { NetworkInterface } from '@/types'

const KIND_LABEL: Record<string, string> = {
  ethernet: 'Ethernet',
  wifi: 'Wi-Fi',
  loopback: 'Loopback',
  virtual: 'Virtual',
  vpn: 'VPN',
  bluetooth: 'Bluetooth PAN',
  other: 'Other',
  unknown: 'Unknown',
}

export default function NetworkPage() {
  const { preferences } = usePreferences()
  const samples = useLiveMetrics(preferences.refreshIntervalMs, true)

  return (
    <SnapshotPage
      title="Network"
      description="Interfaces, addressing and live throughput. Network details are sensitive: they stay on this machine and are excluded from exports unless you opt in."
    >
      {(snap) => {
        const net = snap.network
        const latest = samples[samples.length - 1]
        const rows: KVRow[] = [
          { key: 'Default gateway', value: net.defaultGateway ?? '—' },
          { key: 'DNS servers', value: net.dnsServers.length > 0 ? net.dnsServers.join(', ') : '—' },
          { key: 'Received (total)', value: formatBytes(latest?.network.receivedBytesTotal ?? net.receivedBytesTotal) },
          { key: 'Transmitted (total)', value: formatBytes(latest?.network.transmittedBytesTotal ?? net.transmittedBytesTotal) },
          { key: 'Download now', value: latest ? formatBytesPerSec(latest.network.receivedBytesPerSec) : '—' },
          { key: 'Upload now', value: latest ? formatBytesPerSec(latest.network.transmittedBytesPerSec) : '—' },
          { key: 'Data source', value: net.source },
        ]
        const cols: Column<NetworkInterface>[] = [
          { key: 'name', header: 'Interface', render: (i) => (
            <span className="font-medium">{i.displayName ?? i.name}{i.isDefault ? <span className="ml-2 rounded bg-brand-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-brand-600 dark:text-brand-300">default</span> : null}</span>
          ) },
          { key: 'kind', header: 'Type', render: (i) => KIND_LABEL[i.kind] ?? i.kind },
          { key: 'status', header: 'Link', render: (i) => <StatusBadge status={i.status === 'up' ? 'ok' : i.status === 'down' ? 'error' : 'unknown'} /> },
          { key: 'mac', header: 'MAC', render: (i) => <span className="font-mono text-xs">{i.macAddress ?? '—'}</span> },
          { key: 'ip', header: 'Addresses', render: (i) => (
            <span className="font-mono text-xs text-subdued">{[...i.ipv4Addresses, ...i.ipv6Addresses].join(', ') || '—'}</span>
          ) },
          { key: 'speed', header: 'Speed', render: (i) => (i.speedMbps !== null ? `${i.speedMbps} Mb/s` : '—'), className: 'text-right' },
          { key: 'ssid', header: 'Wi-Fi', render: (i) => (
            <span className="text-xs"><MetricValue metric={i.ssid} format={(v) => v} />{i.signalStrengthPercent.status === 'available' ? <span className="ml-1 text-subdued">({i.signalStrengthPercent.value.toFixed(0)}%)</span> : null}</span>
          ) },
          { key: 'traffic', header: 'Live traffic', render: (i) => {
            const live = latest?.network.interfaces.find((t) => t.name === i.name)
            if (!live) return <span className="text-xs text-subdued">—</span>
            return (
              <span className="flex items-center gap-2 text-xs text-subdued">
                <Sparkline data={samples.map((s) => s.network.interfaces.find((t) => t.name === i.name)?.receivedBytesPerSec ?? 0)} />
                ↓{formatBytesPerSec(live.receivedBytesPerSec)} ↑{formatBytesPerSec(live.transmittedBytesPerSec)}
              </span>
            )
          } },
        ]
        return (
          <>
            <div className="grid grid-cols-1 gap-4 xl:grid-cols-3">
              <Section title="Summary" className="xl:col-span-1">
                <KeyValueTable rows={rows} />
                <NotesList notes={net.notes} />
              </Section>
              <Section title="Live throughput" className="xl:col-span-2" subtitle="Session history">
                <div className="grid grid-cols-2 gap-4">
                  <div>
                    <p className="mb-1 text-xs font-medium uppercase tracking-wide text-subdued">Download</p>
                    <Sparkline data={samples.map((s) => s.network.receivedBytesPerSec)} width={260} height={48} color="var(--color-emerald-500, #10b981)" />
                    <p className="mt-1 text-sm font-semibold tabular-nums text-ink">{latest ? formatBytesPerSec(latest.network.receivedBytesPerSec) : '—'}</p>
                  </div>
                  <div>
                    <p className="mb-1 text-xs font-medium uppercase tracking-wide text-subdued">Upload</p>
                    <Sparkline data={samples.map((s) => s.network.transmittedBytesPerSec)} width={260} height={48} color="var(--color-brand-400)" />
                    <p className="mt-1 text-sm font-semibold tabular-nums text-ink">{latest ? formatBytesPerSec(latest.network.transmittedBytesPerSec) : '—'}</p>
                  </div>
                </div>
              </Section>
            </div>
            <Section title="Interfaces" subtitle={`${net.interfaces.length} interface(s) detected`}>
              <DataTable columns={cols} rows={net.interfaces} rowKey={(i) => i.name} emptyMessage="No network interfaces detected." />
            </Section>
          </>
        )
      }}
    </SnapshotPage>
  )
}
