import { SnapshotPage } from '../SnapshotPage'
import { KeyValueTable, type KVRow } from '@/components/shared/KeyValueTable'
import { MetricValue } from '@/components/shared/MetricValue'
import { Section } from '@/components/shared/Section'
import { NotesList } from '@/components/shared/Notes'
import { formatDuration, formatEpochMs, platformLabel } from '@/services/format'

export default function SystemPage() {
  return (
    <SnapshotPage
      title="Operating System"
      description="Host identity, OS build, boot and update information — all read from local OS APIs."
    >
      {(snap) => {
        const host = snap.host
        const rows: KVRow[] = [
          { key: 'Hostname', value: host.hostname ?? '—' },
          { key: 'Device name', value: host.deviceName ?? '—' },
          { key: 'Username (local only)', value: host.username ?? '—' },
          { key: 'Manufacturer', value: host.manufacturer ?? '—' },
          { key: 'Model', value: host.model ?? '—' },
          { key: 'Device type', value: host.deviceType },
          { key: 'Virtual machine', value: host.isVirtualMachine ? 'Yes' : 'No' },
          { key: 'Uptime', value: formatDuration(host.uptimeSeconds) },
          { key: 'Boot time', value: formatEpochMs(host.bootTime) },
          { key: 'Install date', value: host.installDate ? formatEpochMs(host.installDate) : host.installDateNote ?? '—' },
          { key: 'Time zone', value: host.timezone ?? '—' },
          { key: 'Default shell', value: host.defaultShell ?? '—' },
          { key: 'Platform', value: platformLabel(host.platform) },
        ]
        const osRows: KVRow[] = [
          { key: 'Name', value: host.os.name },
          { key: 'Edition', value: host.os.edition ?? '—' },
          { key: 'Version', value: host.os.version ?? '—' },
          { key: 'Build', value: host.os.build ?? '—' },
          { key: 'Kernel', value: host.os.kernelVersion ?? '—' },
          { key: 'Architecture', value: host.os.architecture },
          { key: 'Data source', value: host.os.source },
        ]
        return (
          <>
            <Section title="Host">
              <KeyValueTable rows={rows} />
              <NotesList notes={host.notes} />
            </Section>
            <Section title="Operating system">
              <KeyValueTable rows={osRows} />
            </Section>
            <Section
              title="Installed system updates"
              subtitle="Only shown when a supported, free local source exists (e.g. package-manager history)."
            >
              <MetricValue
                metric={host.systemUpdates}
                format={(updates) => `${updates.length} update(s) on record`}
              />
              {host.systemUpdates.status === 'available' && host.systemUpdates.value.length > 0 ? (
                <ul className="mt-3 flex flex-col gap-1.5">
                  {host.systemUpdates.value.slice(0, 50).map((u) => (
                    <li key={u.id} className="flex items-baseline justify-between gap-3 rounded-lg border border-edge bg-panel-soft px-3 py-1.5 text-sm">
                      <span className="min-w-0 truncate text-ink">{u.description ?? u.id}</span>
                      <span className="shrink-0 text-xs text-subdued">{u.installedAt ?? ''}</span>
                    </li>
                  ))}
                </ul>
              ) : host.systemUpdates.status === 'available' ? (
                <p className="mt-2 text-sm text-subdued">No installed updates found in the local history.</p>
              ) : null}
            </Section>
          </>
        )
      }}
    </SnapshotPage>
  )
}
