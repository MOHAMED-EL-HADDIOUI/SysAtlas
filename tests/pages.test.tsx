import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'

// vitest runs with globals disabled, so register RTL cleanup explicitly.
afterEach(cleanup)

import { SnapshotProvider } from '@/hooks/useSnapshot'
import { PreferencesProvider } from '@/hooks/usePreferences'
import ProcessesPage from '@/features/processes/ProcessesPage'
import ReportsPage from '@/features/reports/ReportsPage'

function withProviders(node: React.ReactNode) {
  return <PreferencesProvider><SnapshotProvider>{node}</SnapshotProvider></PreferencesProvider>
}

vi.mock('@/services/api', async () => {
  const { makeSnapshot } = await import('./fixtures')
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
      liveMetrics: vi.fn(),
      processList: vi.fn().mockResolvedValue({
        timestamp: 1,
        totalProcesses: 1,
        processes: [
          {
            pid: 42,
            name: 'test-proc',
            cpuPercent: 3.5,
            memoryBytes: 1_000_000,
            virtualMemoryBytes: 2_000_000,
            status: 'running',
            owner: 'tester',
            executablePath: null,
            parentPid: 1,
            startedAt: 1_760_000_000_000,
            runTimeSeconds: 60,
          },
        ],
        ownerResolution: 'test',
        pathVisibility: 'hidden by default',
        notes: [],
      }),
      runDiagnostics: vi.fn(),
      exportReport: vi.fn().mockResolvedValue({
        filename: 'sysatlas-report.json',
        contents: '{"ok":true}',
        redactionsApplied: ['hostname', 'username', 'ipAddresses', 'macAddresses', 'serialNumbers'],
      }),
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

describe('ReportsPage', () => {
  it('renders the export section with all formats and redaction on by default', async () => {
    render(withProviders(<ReportsPage />))
    expect(await screen.findByRole('heading', { name: 'Reports' })).toBeInTheDocument()
    expect(screen.getByText('Export system report')).toBeInTheDocument()
    for (const f of ['json', 'csv', 'html']) {
      expect(screen.getByRole('button', { name: f })).toBeInTheDocument()
    }
    // Every privacy toggle starts unchecked (redaction is the default).
    const checkboxes = screen.getAllByRole('checkbox')
    expect(checkboxes.length).toBeGreaterThan(0)
    for (const box of checkboxes) {
      expect(box).not.toBeChecked()
    }
  })

  it('exports with the default privacy profile (everything redacted)', async () => {
    render(withProviders(<ReportsPage />))
    const button = await screen.findByRole('button', { name: 'Export report' })
    fireEvent.click(button)
    await waitFor(() => expect(mockedApi.exportReport).toHaveBeenCalledTimes(1))
    const request = mockedApi.exportReport.mock.calls[0]![0]
    expect(request.format).toBe('json')
    expect(request.privacy).toEqual({
      includeUsername: false,
      includeHostname: false,
      includeSerialNumbers: false,
      includeMacAddresses: false,
      includeIpAddresses: false,
      includeWifiNames: false,
    })
  })
})

describe('ProcessesPage', () => {
  it('queries the backend with the default safe limit and renders rows', async () => {
    render(withProviders(<ProcessesPage />))
    expect(await screen.findByRole('heading', { name: 'Processes' })).toBeInTheDocument()
    await waitFor(() => expect(mockedApi.processList).toHaveBeenCalled())
    const query = mockedApi.processList.mock.calls[0]![0]
    expect(query).toEqual({ limit: 200, includePaths: false, sortBy: 'cpu' })
    expect(await screen.findByText('test-proc')).toBeInTheDocument()
    expect(screen.getByText(/Showing 1 of 1 processes/)).toBeInTheDocument()
  })
})
