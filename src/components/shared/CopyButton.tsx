import { Check, Copy } from 'lucide-react'
import { useCallback, useRef, useState } from 'react'

/** Copies text locally (clipboard API with an execCommand fallback). */
export function CopyButton({ text, label = 'Copy' }: { text: string; label?: string }) {
  const [copied, setCopied] = useState(false)
  const timer = useRef<number | null>(null)

  const copy = useCallback(async () => {
    let ok = false
    try {
      await navigator.clipboard.writeText(text)
      ok = true
    } catch {
      // Fallback for webviews without the async clipboard permission.
      const area = document.createElement('textarea')
      area.value = text
      area.style.position = 'fixed'
      area.style.opacity = '0'
      document.body.appendChild(area)
      area.select()
      try {
        ok = document.execCommand('copy')
      } catch {
        ok = false
      }
      document.body.removeChild(area)
    }
    if (ok) {
      setCopied(true)
      if (timer.current !== null) window.clearTimeout(timer.current)
      timer.current = window.setTimeout(() => setCopied(false), 1500)
    }
  }, [text])

  return (
    <button
      type="button"
      onClick={copy}
      className="inline-flex items-center gap-1.5 rounded-lg border border-edge bg-panel px-2 py-1 text-xs font-medium text-subdued hover:bg-panel-soft hover:text-ink"
      title={text}
    >
      {copied ? <Check size={12} className="text-emerald-500" aria-hidden /> : <Copy size={12} aria-hidden />}
      {copied ? 'Copied' : label}
    </button>
  )
}
