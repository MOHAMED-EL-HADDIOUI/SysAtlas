import { AppShell } from '@/app/AppShell'
import { PreferencesProvider } from '@/hooks/usePreferences'
import { SnapshotProvider } from '@/hooks/useSnapshot'
import { useTheme } from '@/hooks/useTheme'

function ThemeGate() {
  useTheme()
  return <AppShell />
}

export default function App() {
  return (
    <PreferencesProvider>
      <SnapshotProvider>
        <ThemeGate />
      </SnapshotProvider>
    </PreferencesProvider>
  )
}
