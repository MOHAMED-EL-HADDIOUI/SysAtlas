import { useCallback, useEffect, useState } from 'react'

function currentHash(): string {
  const hash = window.location.hash.replace(/^#/, '')
  return hash.startsWith('/') ? hash : `/${hash}`
}

/** Tiny hash router — no dependency, works inside the Tauri webview. */
export function useHashRoute(): [string, (path: string) => void] {
  const [route, setRoute] = useState<string>(() => currentHash())

  useEffect(() => {
    const onChange = () => setRoute(currentHash())
    window.addEventListener('hashchange', onChange)
    return () => window.removeEventListener('hashchange', onChange)
  }, [])

  const navigate = useCallback((path: string) => {
    window.location.hash = path.startsWith('/') ? path : `/${path}`
  }, [])

  return [route, navigate]
}
