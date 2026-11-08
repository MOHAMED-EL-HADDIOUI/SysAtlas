import { cleanup, fireEvent, render, screen, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

afterEach(() => {
  cleanup()
  window.localStorage.clear()
})

// Tauri plugins used by the export flow are mocked: the dialog save() and fs write.
vi.mock('@tauri-apps/plugin-dialog', () => ({
  save: vi.fn().mockResolvedValue('/tmp/sysatlas-test/report.json'),
}))
vi.mock('@tauri-apps/plugin-fs', () => ({
  writeTextFile: vi.fn().mockResolvedValue(undefined),
}))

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
      exportReport: vi.fn().mockResolvedValue({
        filename: 'sysatlas-report.json',
        contents: '{"ok":true}',
        redactionsApplied: ['hostname', 'username', 'ipAddresses', 'macAddresses', 'serialNumbers'],
      }),
      saveSnapshot: vi.fn(),
      listSnapshots: vi.fn().mockResolvedValue([]),
      loadSnapshot: vi.fn(),
      deleteSnapshot: vi.fn().mockResolvedValue(true),
      compareSnapshots: vi.fn(),
    },
  }
})

import { api } from '@/services/api'
import { save } from '@tauri-apps/plugin-dialog'
import { writeTextFile } from '@tauri-apps/plugin-fs'
import { PreferencesProvider } from '@/hooks/usePreferences'
import { SnapshotProvider } from '@/hooks/useSnapshot'
import ReportsPage from '@/features/reports/ReportsPage'
import { makeSnapshot } from './fixtures'
import type { SavedSnapshotMetadata, SnapshotComparison } from '@/types'

const mockedApi = vi.mocked(api)
const mockedSave = vi.mocked(save)
const mockedWrite = vi.mocked(writeTextFile)

beforeEach(() => {
  // Reset per-test mock behavior so rejections don't leak between tests.
  mockedApi.exportReport.mockReset()
  mockedApi.exportReport.mockResolvedValue({
    filename: 'sysatlas-report.json',
    mimeType: 'application/json',
    contents: '{"ok":true}',
    redactionsApplied: ['hostname', 'username', 'ipAddresses', 'macAddresses', 'serialNumbers'],
    generatedAt: 1_760_000_000_000,
  })
  mockedSave.mockReset()
  mockedSave.mockResolvedValue('/tmp/sysatlas-test/report.json')
  mockedWrite.mockReset()
  mockedWrite.mockResolvedValue(undefined)
})

function renderPage() {
  return render(
    <PreferencesProvider>
      <SnapshotProvider>
        <ReportsPage />
      </SnapshotProvider>
    </PreferencesProvider>,
  )
}

function meta(id: string, label: string): SavedSnapshotMetadata {
  return {
    id,
    label,
    createdAt: 1_760_000_000_000,
    appVersion: '1.0.0',
    platform: 'Linux',
    hostname: null,
    redactionsApplied: ['hostname', 'username'],
  }
}

describe('ReportsPage — save / list / view / delete / compare snapshot flows', () => {
  it('saves a snapshot with the typed label and the default (fully redacted) privacy profile', async () => {
    mockedApi.saveSnapshot.mockResolvedValue(meta('snap-1', 'baseline'))
    renderPage()
    await screen.findByRole('heading', { name: 'Reports' })

    fireEvent.change(screen.getByLabelText('Snapshot label'), { target: { value: 'baseline' } })
    fireEvent.click(screen.getByRole('button', { name: 'Save snapshot' }))

    await waitFor(() => expect(mockedApi.saveSnapshot).toHaveBeenCalledTimes(1))
    expect(mockedApi.saveSnapshot).toHaveBeenCalledWith({
      label: 'baseline',
      privacy: {
        includeUsername: false,
        includeHostname: false,
        includeSerialNumbers: false,
        includeMacAddresses: false,
        includeIpAddresses: false,
        includeWifiNames: false,
      },
    })
    // Confirmation message + list refresh + label cleared.
    expect(await screen.findByRole('status')).toHaveTextContent('Snapshot saved: baseline (snap-1)')
    expect(mockedApi.listSnapshots.mock.calls.length).toBeGreaterThanOrEqual(2)
    expect(screen.getByLabelText('Snapshot label')).toHaveValue('')
  })

  it('shows the backend error when saving a snapshot fails', async () => {
    mockedApi.saveSnapshot.mockRejectedValue(new Error('disk full'))
    renderPage()
    await screen.findByRole('heading', { name: 'Reports' })
    fireEvent.click(screen.getByRole('button', { name: 'Save snapshot' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('disk full')
  })

  it('lists saved snapshots, views one on click and deletes via the row action', async () => {
    mockedApi.listSnapshots.mockResolvedValue([meta('snap-1', 'baseline'), meta('snap-2', 'later')])
    mockedApi.loadSnapshot.mockResolvedValue({
      id: 'snap-1',
      label: 'baseline',
      createdAt: 1_760_000_000_000,
      appVersion: '1.0.0',
      snapshot: makeSnapshot(),
    })
    renderPage()
    expect(await screen.findByText('baseline')).toBeInTheDocument()
    expect(screen.getByText('later')).toBeInTheDocument()
    expect(screen.getByText('Saved snapshots (2)')).toBeInTheDocument()

    fireEvent.click(screen.getByRole('button', { name: 'baseline' }))
    await waitFor(() => expect(mockedApi.loadSnapshot).toHaveBeenCalledWith('snap-1'))
    expect(await screen.findByText('Snapshot: baseline')).toBeInTheDocument()

    fireEvent.click(screen.getAllByRole('button', { name: /Delete/ })[0]!)
    await waitFor(() => expect(mockedApi.deleteSnapshot).toHaveBeenCalledWith('snap-1'))
  })

  it('requires exactly two selected snapshots before comparing, then calls compare with both ids', async () => {
    const comparison: SnapshotComparison = {
      left: meta('snap-1', 'baseline'),
      right: meta('snap-2', 'later'),
      generatedAt: 1_760_000_000_000,
      changedCount: 1,
      differences: [
        { group: 'memory', label: 'Usage', left: '37.5%', right: '40.0%', changed: true },
      ],
    }
    mockedApi.listSnapshots.mockResolvedValue([meta('snap-1', 'baseline'), meta('snap-2', 'later')])
    mockedApi.compareSnapshots.mockResolvedValue(comparison)
    renderPage()
    await screen.findByText('baseline')

    const compareBtn = screen.getByRole('button', { name: 'Compare selected' })
    expect(compareBtn).toBeDisabled()

    fireEvent.click(screen.getByLabelText('Select baseline'))
    expect(compareBtn).toBeDisabled()
    fireEvent.click(screen.getByLabelText('Select later'))
    expect(compareBtn).toBeEnabled()

    fireEvent.click(compareBtn)
    await waitFor(() => expect(mockedApi.compareSnapshots).toHaveBeenCalledWith('snap-1', 'snap-2'))
    expect(await screen.findByText('Comparison — 1 difference(s)')).toBeInTheDocument()
    expect(screen.getByText('37.5%')).toBeInTheDocument()
    expect(screen.getByText('40.0%')).toBeInTheDocument()
  })

  it('keeps at most two selections (third click rotates the pair)', async () => {
    mockedApi.listSnapshots.mockResolvedValue([
      meta('snap-1', 'a'),
      meta('snap-2', 'b'),
      meta('snap-3', 'c'),
    ])
    renderPage()
    await screen.findByText('a')
    fireEvent.click(screen.getByLabelText('Select a'))
    fireEvent.click(screen.getByLabelText('Select b'))
    fireEvent.click(screen.getByLabelText('Select c'))
    // Pair rotated to (b, c): a is deselected, compare is enabled with b+c.
    expect(screen.getByLabelText('Select a')).not.toBeChecked()
    expect(screen.getByLabelText('Select b')).toBeChecked()
    expect(screen.getByLabelText('Select c')).toBeChecked()
    expect(screen.getByRole('button', { name: 'Compare selected' })).toBeEnabled()
  })
})

describe('ReportsPage — export failure and cancellation handling', () => {
  it('shows the backend error when the export command fails', async () => {
    mockedApi.exportReport.mockRejectedValue(new Error('serialization failed'))
    renderPage()
    fireEvent.click(await screen.findByRole('button', { name: 'Export report' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('serialization failed')
    expect(mockedSave).not.toHaveBeenCalled()
  })

  it('writes the file only when the user picks a location; cancellation writes nothing', async () => {
    mockedSave.mockResolvedValueOnce(null)
    renderPage()
    fireEvent.click(await screen.findByRole('button', { name: 'Export report' }))
    await waitFor(() => expect(mockedApi.exportReport).toHaveBeenCalledTimes(1))
    expect(await screen.findByRole('status')).toHaveTextContent('Export cancelled — no file was written.')
    expect(mockedWrite).not.toHaveBeenCalled()
  })

  it('writes the exported contents to the chosen path and reports applied redactions', async () => {
    renderPage()
    fireEvent.click(await screen.findByRole('button', { name: 'Export report' }))
    await waitFor(() => expect(mockedWrite).toHaveBeenCalledTimes(1))
    expect(mockedWrite).toHaveBeenCalledWith('/tmp/sysatlas-test/report.json', '{"ok":true}')
    expect(await screen.findByRole('status')).toHaveTextContent(/redacted: hostname/)
  })

  it('sends the csv section selection only for csv format', async () => {
    renderPage()
    fireEvent.click(await screen.findByRole('button', { name: 'Export report' }))
    await waitFor(() => expect(mockedApi.exportReport).toHaveBeenCalledTimes(1))
    expect(mockedApi.exportReport.mock.calls[0]![0].sections).toBeUndefined()

    fireEvent.click(screen.getByRole('button', { name: 'csv' }))
    fireEvent.click(screen.getByRole('button', { name: 'Export report' }))
    await waitFor(() => expect(mockedApi.exportReport).toHaveBeenCalledTimes(2))
    const req = mockedApi.exportReport.mock.calls[1]![0]
    expect(req.format).toBe('csv')
    expect(Array.isArray(req.sections)).toBe(true)
    expect(req.sections).toContain('cpu')
  })
})
