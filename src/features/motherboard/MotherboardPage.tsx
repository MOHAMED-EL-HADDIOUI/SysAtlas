import { SnapshotPage } from '../SnapshotPage'
import { KeyValueTable, type KVRow } from '@/components/shared/KeyValueTable'
import { MetricValue } from '@/components/shared/MetricValue'
import { Section } from '@/components/shared/Section'
import { NotesList } from '@/components/shared/Notes'

export default function MotherboardPage() {
  return (
    <SnapshotPage
      title="Motherboard"
      description="Board, BIOS/UEFI, chipset, TPM and Secure Boot. Serial numbers are hidden unless you explicitly enable them in Settings."
    >
      {(snap) => {
        const mb = snap.motherboard
        const rows: KVRow[] = [
          { key: 'Manufacturer', value: mb.manufacturer ?? '—' },
          { key: 'Product', value: mb.productName ?? '—' },
          { key: 'Board', value: mb.boardName ?? '—' },
          { key: 'Board manufacturer', value: mb.boardManufacturer ?? '—' },
          { key: 'Chipset', value: mb.chipset ?? '—' },
          { key: 'Serial number', value: mb.serialNumber ?? 'Hidden — enable in Settings' },
          { key: 'System UUID', value: mb.uuid ?? '—' },
          { key: 'Data source', value: mb.source },
        ]
        const biosRows: KVRow[] = [
          { key: 'Vendor', value: mb.bios.vendor ?? '—' },
          { key: 'Version', value: mb.bios.version ?? '—' },
          { key: 'Release date', value: mb.bios.releaseDate ?? '—' },
          {
            key: 'Secure Boot',
            value: <MetricValue metric={mb.bios.secureBoot} format={(v) => (v ? 'Enabled' : 'Disabled')} />,
          },
          { key: 'BIOS source', value: mb.bios.source },
        ]
        const tpmRows: KVRow[] = [
          {
            key: 'Present',
            value: <MetricValue metric={mb.tpm.present} format={(v) => (v ? 'Yes' : 'No')} />,
          },
          { key: 'Version / spec', value: mb.tpm.version ?? '—' },
          { key: 'Enabled', value: mb.tpm.enabled !== null ? (mb.tpm.enabled ? 'Yes' : 'No') : '—' },
          { key: 'Source', value: mb.tpm.source },
        ]
        return (
          <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
            <Section title="Board & system">
              <KeyValueTable rows={rows} />
              <NotesList notes={mb.notes} />
            </Section>
            <Section title="BIOS / UEFI">
              <KeyValueTable rows={biosRows} />
            </Section>
            <Section title="TPM">
              <KeyValueTable rows={tpmRows} />
              {mb.tpm.note ? <p className="mt-3 text-xs text-subdued">{mb.tpm.note}</p> : null}
            </Section>
          </div>
        )
      }}
    </SnapshotPage>
  )
}
