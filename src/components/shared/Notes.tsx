import { Info } from 'lucide-react'
import type { DataNotes } from '@/types'

/** Renders provenance sources and known limitations of a data section. */
export function NotesList({ notes, source }: { notes?: DataNotes; source?: string }) {
  const sources = [...(notes?.sources ?? []), ...(source ? [source] : [])]
  const limitations = notes?.limitations ?? []
  if (sources.length === 0 && limitations.length === 0) return null
  return (
    <div className="mt-4 flex flex-col gap-1.5 border-t border-edge pt-3 text-xs text-subdued">
      {sources.map((s, i) => (
        <p key={`s-${i}`} className="flex items-center gap-1.5">
          <Info size={12} className="shrink-0" aria-hidden /> <span className="truncate">Source: {s}</span>
        </p>
      ))}
      {limitations.map((l, i) => (
        <p key={`l-${i}`} className="flex items-center gap-1.5">
          <Info size={12} className="shrink-0" aria-hidden /> <span>{l}</span>
        </p>
      ))}
    </div>
  )
}
