import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'

// vitest runs with globals disabled, so register RTL cleanup explicitly.
afterEach(() => {
  cleanup()
  // Theme tests mutate <html>; reset so tests stay independent.
  document.documentElement.classList.remove('dark')
  document.documentElement.style.colorScheme = ''
  window.localStorage.clear()
})

import { PreferencesProvider } from '@/hooks/usePreferences'
import { SnapshotProvider } from '@/hooks/useSnapshot'
import { useTheme } from '@/hooks/useTheme'
import SettingsPage from '@/features/settings/SettingsPage'
import ProcessesPage from '@/features/processes/ProcessesPage'
import MonitoringPage from '@/features/monitoring/MonitoringPage'
import DiagnosticsPage from '@/features/diagnostics/DiagnosticsPage'
import NetworkPage from '@/features/network/NetworkPage'
import type { DiagnosticReport, ProcessInfo, ProcessSnapshot } from '@/types'

vi.mock('@/services/api', async () => {
  const { makeSnapshot, makeLive } = await import('./fixtures')
  return {
    isTauriRuntime: () => true,
    api: {
      appInfo: vi.fn().mockResolvedValue({
        version: '1.0.0',
        schemaVersion: 1,
        platform: 'linux',
        platformLabel: 'Linux',
        arch: 'x86_64',
        os: 'linux',
        dataDir: '/tmp/sysatlas-test',
        snapshotStore: '/tmp/sysatlas-test/snapshots',
      }),
      systemSnapshot: vi.fn().mockResolvedValue(makeSnapshot()),
      liveMetrics: vi.fn().mockResolvedValue(makeLive()),
      processList: vi.fn(),
      runDiagnostics: vi.fn(),
      exportReport: vi.fn(),
      saveSnapshot: vi.fn(),
      listSnapshots: vi.fn().mockResolvedValue([]),
      loadSnapshot: vi.fn(),
      deleteSnapshot: vi.fn(),
      compareSnapshots: vi.fn(),
    },
  }
})

import { api } from '@/services/api'
const mockedApi = vi.mocked(api)

function proc(pid: number, name: string, cpuPercent: number): ProcessInfo {
  return {
    pid,
    name,
    cpuPercent,
    memoryBytes: 1_000_000,
    virtualMemoryBytes: 2_000_000,
    status: 'running',
    owner: 'tester',
    executablePath: null,
    parentPid: 1,
    startedAt: 1_760_000_000_000,
    runTimeSeconds: 60,
  }
}

const TWO_PROCS: ProcessSnapshot = {
  timestamp: 1_760_000_000_000,
  totalProcesses: 2,
  processes: [proc(1, 'alpha-proc', 5), proc(2, 'beta-proc', 50)],
  ownerResolution: 'test',
  pathVisibility: 'hidden by default',
  notes: [],
}

const DIAG_REPORT: DiagnosticReport = {
  generatedAt: 1_760_000_000_000,
  snapshotGeneratedAt: 1_760_000_000_000,
  status: 'warning',
  summary: 'Most checks passed; one check needs attention.',
  disclaimer: 'Diagnostics are read-only and never claim hardware is defective from incomplete data.',
  checks: [
    {
      id: 'c1',
      title: 'Memory available',
      status: 'ok',
      summary: '5.0 GB available of 8.0 GB',
      explanation: 'Plenty of free memory for normal operation.',
      dataSource: '/proc/meminfo',
      timestamp: 1_760_000_000_000,
      remediation: null,
    },
    {
      id: 'c2',
      title: 'Disk SMART health',
      status: 'unavailable',
      summary: 'Not readable without elevated permissions',
      explanation: 'The disk device requires read permission for SMART data.',
      dataSource: 'sysfs',
      timestamp: 1_760_000_000_000,
      remediation: 'Grant read access to the disk device to enable SMART checks.',
    },
  ],
}

function storedPreferences(): Record<string, unknown> {
  const raw = window.localStorage.getItem('sysatlas.preferences.v1')
  expect(raw).not.toBeNull()
  return JSON.parse(raw!) as Record<string, unknown>
}

/** Applies the configured theme to <html> exactly like the real App does. */
function ThemeShell() {
  useTheme()
  return <SettingsPage />
}

describe('SettingsPage — theme switching and persisted preferences', () => {
  it('switches light/dark/system and applies the theme to <html> + localStorage', async () => {
    render(
      <PreferencesProvider>
        <ThemeShell />
      </PreferencesProvider>,
    )
    expect(await screen.findByRole('heading', { name: 'Settings' })).toBeInTheDocument()

    // Default is "system"; the mocked matchMedia reports light, so no .dark class.
    const systemBtn = screen.getByRole('button', { name: 'System' })
    expect(systemBtn).toHaveAttribute('aria-pressed', 'true')
    expect(document.documentElement.classList.contains('dark')).toBe(false)

    fireEvent.click(screen.getByRole('button', { name: 'Dark' }))
    expect(screen.getByRole('button', { name: 'Dark' })).toHaveAttribute('aria-pressed', 'true')
    expect(document.documentElement.classList.contains('dark')).toBe(true)
    expect(document.documentElement.style.colorScheme).toBe('dark')
    expect(storedPreferences().theme).toBe('dark')

    fireEvent.click(screen.getByRole('button', { name: 'Light' }))
    expect(document.documentElement.classList.contains('dark')).toBe(false)
    expect(document.documentElement.style.colorScheme).toBe('light')
    expect(storedPreferences().theme).toBe('light')
  })

  it('persists refresh interval and temperature unit choices', async () => {
    render(
      <PreferencesProvider>
        <ThemeShell />
      </PreferencesProvider>,
    )
    await screen.findByRole('heading', { name: 'Settings' })

    const fiveSec = screen.getByRole('button', { name: '5s' })
    expect(screen.getByRole('button', { name: '2s' })).toHaveAttribute('aria-pressed', 'true')
    fireEvent.click(fiveSec)
    expect(fiveSec).toHaveAttribute('aria-pressed', 'true')
    expect(storedPreferences().refreshIntervalMs).toBe(5000)

    fireEvent.change(screen.getByLabelText('Temperature unit'), { target: { value: 'f' } })
    expect(storedPreferences().tempUnit).toBe('f')
  })

  it('keeps every export-privacy toggle off by default', async () => {
    render(
      <PreferencesProvider>
        <ThemeShell />
      </PreferencesProvider>,
    )
    await screen.findByRole('heading', { name: 'Settings' })
    const privacy = storedPreferences().exportPrivacy as Record<string, unknown>
    for (const value of Object.values(privacy)) expect(value).toBe(false)
  })
})

describe('ProcessesPage — search, sort and query controls', () => {
  it('filters rows by name and reports the filtered count', async () => {
    mockedApi.processList.mockResolvedValue(TWO_PROCS)
    render(
      <PreferencesProvider>
        <ProcessesPage />
      </PreferencesProvider>,
    )
    expect(await screen.findByText('alpha-proc')).toBeInTheDocument()
    expect(screen.getByText('beta-proc')).toBeInTheDocument()
    expect(screen.getByText(/Showing 2 of 2 processes/)).toBeInTheDocument()

    fireEvent.change(screen.getByLabelText('Filter processes'), { target: { value: 'alpha' } })
    expect(screen.getByText('alpha-proc')).toBeInTheDocument()
    expect(screen.queryByText('beta-proc')).not.toBeInTheDocument()
    expect(screen.getByText(/Showing 1 of 2 processes/)).toBeInTheDocument()
  })

  it('filters by PID as well', async () => {
    mockedApi.processList.mockResolvedValue(TWO_PROCS)
    render(
      <PreferencesProvider>
        <ProcessesPage />
      </PreferencesProvider>,
    )
    await screen.findByText('alpha-proc')
    fireEvent.change(screen.getByLabelText('Filter processes'), { target: { value: '2' } })
    expect(screen.queryByText('alpha-proc')).not.toBeInTheDocument()
    expect(screen.getByText('beta-proc')).toBeInTheDocument()
  })

  it('re-queries the backend when sort, limit or path visibility change', async () => {
    mockedApi.processList.mockResolvedValue(TWO_PROCS)
    render(
      <PreferencesProvider>
        <ProcessesPage />
      </PreferencesProvider>,
    )
    await screen.findByText('alpha-proc')
    expect(mockedApi.processList).toHaveBeenLastCalledWith({ limit: 200, includePaths: false, sortBy: 'cpu' })

    fireEvent.change(screen.getByLabelText('Sort'), { target: { value: 'memory' } })
    await waitFor(() =>
      expect(mockedApi.processList).toHaveBeenLastCalledWith({ limit: 200, includePaths: false, sortBy: 'memory' }),
    )

    fireEvent.change(screen.getByLabelText('Show'), { target: { value: '1000' } })
    await waitFor(() =>
      expect(mockedApi.processList).toHaveBeenLastCalledWith({ limit: 1000, includePaths: false, sortBy: 'memory' }),
    )

    fireEvent.click(screen.getByLabelText('Include executable paths'))
    await waitFor(() =>
      expect(mockedApi.processList).toHaveBeenLastCalledWith({ limit: 1000, includePaths: true, sortBy: 'memory' }),
    )
  })
})

describe('MonitoringPage — live sampling', () => {
  it('polls live metrics, renders the latest sample and the interval control', async () => {
    render(
      <PreferencesProvider>
        <MonitoringPage />
      </PreferencesProvider>,
    )
    expect(await screen.findByRole('heading', { name: 'Monitoring' })).toBeInTheDocument()
    // First sample arrives from the immediate poll.
    expect(await screen.findByText(/Live · \d+ sample\(s\)/)).toBeInTheDocument()
    expect(mockedApi.liveMetrics).toHaveBeenCalled()
    // Latest sample drives the sensor table and disk list.
    expect(await screen.findByText('CPU temp')).toBeInTheDocument()
    expect(screen.getByText('TestDisk')).toBeInTheDocument()
    expect(screen.getByText(/Load average:/)).toBeInTheDocument()

    const tenSec = screen.getByRole('button', { name: '10s' })
    fireEvent.click(tenSec)
    // The active interval button gets the brand styling and the choice persists.
    expect(tenSec.className).toContain('border-brand-500')
    expect(storedPreferences().refreshIntervalMs).toBe(10000)
  })
})

describe('DiagnosticsPage — read-only checks', () => {
  it('runs checks on demand and renders status, explanation, source and timestamp per check', async () => {
    mockedApi.runDiagnostics.mockResolvedValue(DIAG_REPORT)
    render(
      <PreferencesProvider>
        <DiagnosticsPage />
      </PreferencesProvider>,
    )
    expect(await screen.findByRole('heading', { name: 'Diagnostics' })).toBeInTheDocument()
    // Nothing runs until the user asks.
    expect(mockedApi.runDiagnostics).not.toHaveBeenCalled()

    fireEvent.click(screen.getByRole('button', { name: 'Run checks' }))
    expect(await screen.findByText('Memory available')).toBeInTheDocument()
    expect(mockedApi.runDiagnostics).toHaveBeenCalledTimes(1)
    expect(screen.getByText('Disk SMART health')).toBeInTheDocument()
    expect(screen.getByText('OK')).toBeInTheDocument()
    expect(screen.getByText('Unavailable')).toBeInTheDocument()
    expect(screen.getByText('/proc/meminfo')).toBeInTheDocument()
    expect(screen.getByText(/never claim hardware is defective/)).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Checks (2)' })).toBeInTheDocument()
    expect(screen.getByText('Grant read access to the disk device to enable SMART checks.')).toBeInTheDocument()
  })

  it('shows an error state when diagnostics fail', async () => {
    mockedApi.runDiagnostics.mockRejectedValue(new Error('collection failed'))
    render(
      <PreferencesProvider>
        <DiagnosticsPage />
      </PreferencesProvider>,
    )
    fireEvent.click(await screen.findByRole('button', { name: 'Run checks' }))
    expect(await screen.findByText('collection failed')).toBeInTheDocument()
  })
})

describe('NetworkPage — sensitive data stays local and is labeled', () => {
  it('renders interfaces with MAC/IP in-app and marks the page as sensitive', async () => {
    render(
      <PreferencesProvider>
        <SnapshotProvider>
          <NetworkPage />
        </SnapshotProvider>
      </PreferencesProvider>,
    )
    expect(await screen.findByRole('heading', { name: 'Network' })).toBeInTheDocument()
    // In-app view shows real local addressing (nothing leaves the machine)…
    expect(await screen.findByText('eth0')).toBeInTheDocument()
    expect(screen.getByText('aa:bb:cc:dd:ee:ff')).toBeInTheDocument()
    expect(screen.getByText(/10\.0\.0\.2/)).toBeInTheDocument()
    // …and the page states the sensitivity policy.
    expect(screen.getByText(/sensitive: they stay on this machine/)).toBeInTheDocument()
    // Wi-Fi SSID is unsupported for ethernet and labeled as such, not invented.
    expect(screen.getAllByText('Unsupported').length).toBeGreaterThan(0)
  })
})
