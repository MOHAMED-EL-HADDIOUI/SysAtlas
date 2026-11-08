import { SnapshotPage } from '../SnapshotPage'
import { DataTable, type Column } from '@/components/shared/DataTable'
import { Section } from '@/components/shared/Section'
import { NotesList } from '@/components/shared/Notes'
import { EmptyState } from '@/components/shared/States'
import type { MonitorInfo, PeripheralDevice, PeripheralsInfo } from '@/types'

const deviceCols: Column<PeripheralDevice>[] = [
  { key: 'name', header: 'Device', render: (d) => <span className="font-medium">{d.name}</span> },
  { key: 'manufacturer', header: 'Manufacturer', render: (d) => d.manufacturer ?? '—' },
  { key: 'connection', header: 'Connection', render: (d) => d.connection ?? '—' },
  { key: 'capabilities', header: 'Capabilities', render: (d) => <span className="text-xs text-subdued">{d.capabilities.join(', ') || '—'}</span> },
]

const monitorCols: Column<MonitorInfo>[] = [
  { key: 'name', header: 'Display', render: (m) => (
    <span className="font-medium">{m.name ?? m.model ?? m.id}{m.isPrimary ? <span className="ml-2 rounded bg-brand-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-brand-600 dark:text-brand-300">primary</span> : null}</span>
  ) },
  { key: 'manufacturer', header: 'Manufacturer', render: (m) => m.manufacturer ?? '—' },
  { key: 'resolution', header: 'Resolution', render: (m) => m.resolution ?? '—' },
  { key: 'refresh', header: 'Refresh', render: (m) => (m.refreshRateHz !== null ? `${m.refreshRateHz} Hz` : '—'), className: 'text-right' },
  { key: 'size', header: 'Size', render: (m) => (m.sizeInches !== null ? `${m.sizeInches}"` : '—'), className: 'text-right' },
  { key: 'connection', header: 'Connection', render: (m) => m.connection ?? '—' },
]

function DeviceGroup({
  title,
  devices,
  source,
}: {
  title: string
  devices: PeripheralDevice[]
  source?: string
}) {
  return (
    <Section title={title} subtitle={source}>
      {devices.length === 0 ? (
        <EmptyState message={`No ${title.toLowerCase()} detected.`} />
      ) : (
        <DataTable columns={deviceCols} rows={devices} rowKey={(d) => d.id} />
      )}
    </Section>
  )
}

export default function PeripheralsPage() {
  return (
    <SnapshotPage
      title="Peripherals"
      description="Monitors, input devices, audio, cameras, USB, Bluetooth and printers detected on this machine."
    >
      {(snap) => {
        const p: PeripheralsInfo = snap.peripherals
        return (
          <>
            <Section title="Monitors" subtitle={p.source}>
              {p.monitors.length === 0 ? (
                <EmptyState message="No monitors detected." />
              ) : (
                <DataTable columns={monitorCols} rows={p.monitors} rowKey={(m) => m.id} />
              )}
            </Section>
            <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
              <DeviceGroup title="Keyboards" devices={p.keyboards} />
              <DeviceGroup title="Pointing devices" devices={p.pointingDevices} />
              <DeviceGroup title="Audio devices" devices={p.audioDevices} />
              <DeviceGroup title="Cameras" devices={p.cameras} />
              <DeviceGroup title="USB devices" devices={p.usbDevices} />
              <DeviceGroup title="Bluetooth adapters" devices={p.bluetoothAdapters} />
              <DeviceGroup title="Printers" devices={p.printers} />
            </div>
            <NotesList notes={p.notes} source={p.source} />
          </>
        )
      }}
    </SnapshotPage>
  )
}
