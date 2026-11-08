import { cleanup, fireEvent, render, screen, waitFor, within } from '@testing-library/react'
import type { ReactElement } from 'react'
import { afterEach, describe, expect, it, vi } from 'vitest'

// vitest runs with globals disabled, so register RTL cleanup explicitly.
afterEach(() => {
  cleanup()
  // Theme tests mutate <html>; reset so tests stay independent.
  document.documentElement.classList.remove('dark')
  document.documentElement.style.colorScheme = ''
  window.localStorage.clear()
  window.location.hash = ''
})

import { PreferencesProvider } from '@/hooks/usePreferences'
import { SnapshotProvider } from '@/hooks/useSnapshot'
import SystemPage from '@/features/system/SystemPage'
import CpuPage from '@/features/cpu/CpuPage'
import GpuPage from '@/features/gpu/GpuPage'
import MemoryPage from '@/features/memory/MemoryPage'
import StoragePage from '@/features/storage/StoragePage'
import BatteryPage from '@/features/battery/BatteryPage'
import MotherboardPage from '@/features/motherboard/MotherboardPage'
import PeripheralsPage from '@/features/peripherals/PeripheralsPage'
import NetworkPage from '@/features/network/NetworkPage'
import App from '@/App'
import { makeSnapshot } from './fixtures'
import type { SystemSnapshot } from '@/types'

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
      processList: vi.fn().mockResolvedValue({
        timestamp: 1_760_000_000_000,
        totalProcesses: 0,
        processes: [],
        ownerResolution: 'test',
        pathVisibility: 'hidden by default',
        notes: [],
      }),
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

function renderSnapshotPage(node: ReactElement) {
  return render(
    <PreferencesProvider>
      <SnapshotProvider>{node}</SnapshotProvider>
    </PreferencesProvider>,
  )
}

function snapshotWith(patch: (snap: SystemSnapshot) => void): SystemSnapshot {
  const snap = makeSnapshot()
  patch(snap)
  return snap
}

describe('Snapshot-driven pages render real data from the shared snapshot', () => {
  it('SystemPage shows host identity, OS build and an explicitly unsupported update source', async () => {
    renderSnapshotPage(<SystemPage />)
    expect(await screen.findByRole('heading', { name: 'Operating System' })).toBeInTheDocument()
    expect(screen.getByText('Host')).toBeInTheDocument()
    expect(screen.getByText('test-host')).toBeInTheDocument()
    expect(screen.getByText('Ubuntu')).toBeInTheDocument()
    expect(screen.getByText('7.0.0-test')).toBeInTheDocument()
    expect(screen.getByText('Installed system updates')).toBeInTheDocument()
    // systemUpdates is unsupported in the fixture: labeled, never invented.
    expect(screen.getByText('Unsupported')).toBeInTheDocument()
  })

  it('CpuPage shows processor identity, caches, instruction sets and live section', async () => {
    renderSnapshotPage(<CpuPage />)
    expect(await screen.findByRole('heading', { name: 'CPU' })).toBeInTheDocument()
    expect(await screen.findByText('Test CPU 9000')).toBeInTheDocument()
    expect(screen.getByText('GenuineIntel')).toBeInTheDocument()
    expect(screen.getByText('Processor')).toBeInTheDocument()
    expect(screen.getByText('Cache hierarchy')).toBeInTheDocument()
    expect(screen.getByText('Live utilization')).toBeInTheDocument()
    expect(screen.getByText('Virtualization & instruction sets')).toBeInTheDocument()
    expect(screen.getByText('avx512f')).toBeInTheDocument()
    // An available temperature is rendered as a real value (fixture: 45.5 °C snapshot,
    // 46 °C live sample), never hidden behind an unsupported chip.
    expect(screen.getAllByText(/°C/).length).toBeGreaterThan(0)
  })

  it('GpuPage lists detected GPUs and labels NVML live metrics as unsupported with reason', async () => {
    renderSnapshotPage(<GpuPage />)
    expect(await screen.findByRole('heading', { name: 'GPU' })).toBeInTheDocument()
    // Card title + live-metrics rows both carry the name.
    expect(screen.getAllByText('Test GPU').length).toBeGreaterThan(0)
    expect(screen.getByText('TestVendor')).toBeInTheDocument()
    expect(screen.getByText('dedicated')).toBeInTheDocument()
    expect(screen.getByText('OpenGL, Vulkan')).toBeInTheDocument()
    // All live metrics are unsupported in the fixture -> "Unsupported" chips (reason in title attr).
    expect(screen.getAllByText('Unsupported').length).toBeGreaterThan(0)
  })

  it('GpuPage shows an explicit empty state when no GPU is detected', async () => {
    mockedApi.systemSnapshot.mockResolvedValue(snapshotWith((s) => { s.gpus = [] }))
    renderSnapshotPage(<GpuPage />)
    expect(
      await screen.findByText('No graphics device was detected through the supported platform APIs.'),
    ).toBeInTheDocument()
  })

  it('MemoryPage shows totals, type, usage and the unsupported module list reason', async () => {
    renderSnapshotPage(<MemoryPage />)
    expect(await screen.findByRole('heading', { name: 'Memory' })).toBeInTheDocument()
    expect(screen.getByText('Totals')).toBeInTheDocument()
    // 'Usage' appears both as the section title and as a table row key.
    expect(screen.getAllByText('Usage').length).toBeGreaterThan(1)
    expect(screen.getByText('DDR5')).toBeInTheDocument()
    // Usage percent renders as a formatted percentage (fixture: 37.5%).
    expect(screen.getAllByText(/\d+(\.\d+)?%/).length).toBeGreaterThan(0)
    expect(screen.getByText('Memory modules')).toBeInTheDocument()
    // modules metric is unsupported('no DMI in tests')
    expect(screen.getByText('Unsupported')).toBeInTheDocument()
  })

  it('StoragePage lists disks with SMART badge and volumes with capacity', async () => {
    renderSnapshotPage(<StoragePage />)
    expect(await screen.findByRole('heading', { name: 'Storage' })).toBeInTheDocument()
    // With disks present the page renders one card per disk (header=name, subtitle=model,
    // and the model also appears in the details table).
    expect(screen.getAllByText('TEST SSD 1TB').length).toBeGreaterThan(0)
    expect(screen.getByText('TestDisk')).toBeInTheDocument()
    // SMART status 'good' renders the Good badge; the raw status reason is shown too.
    expect(screen.getByText('Good')).toBeInTheDocument()
    expect(screen.getByText('PASSED')).toBeInTheDocument()
    // 'Capacity' is both the volumes section title and a per-disk row key.
    expect(screen.getAllByText('Capacity').length).toBeGreaterThan(0)
    // Volume row: mount point + a formatted usage percent.
    expect(screen.getAllByText('/').length).toBeGreaterThan(0)
    expect(screen.getAllByText(/17(\.0)?%/).length).toBeGreaterThan(0)
  })

  it('StoragePage shows explicit empty states for no disks and no volumes', async () => {
    mockedApi.systemSnapshot.mockResolvedValue(
      snapshotWith((s) => {
        s.storage.disks = []
        s.storage.volumes = []
      }),
    )
    renderSnapshotPage(<StoragePage />)
    expect(
      await screen.findByText('No physical disk information is exposed by this platform.'),
    ).toBeInTheDocument()
    expect(screen.getByText('No mounted volumes detected.')).toBeInTheDocument()
  })

  it('BatteryPage shows the explicit no-battery empty state on desktops', async () => {
    renderSnapshotPage(<BatteryPage />)
    expect(await screen.findByRole('heading', { name: 'Battery & Power' })).toBeInTheDocument()
    expect(screen.getByText('No battery detected')).toBeInTheDocument()
    expect(
      screen.getByText('This appears to be a desktop computer without a battery.'),
    ).toBeInTheDocument()
  })

  it('MotherboardPage shows board, BIOS/UEFI and TPM, with the serial withheld by default', async () => {
    renderSnapshotPage(<MotherboardPage />)
    expect(await screen.findByRole('heading', { name: 'Motherboard' })).toBeInTheDocument()
    expect(screen.getByText('Board & system')).toBeInTheDocument()
    expect(screen.getByText('TestBoard')).toBeInTheDocument()
    expect(screen.getByText('BIOS / UEFI')).toBeInTheDocument()
    expect(screen.getByText('TestBIOS')).toBeInTheDocument()
    expect(screen.getByText('TPM')).toBeInTheDocument()
    expect(screen.getByText('2.0')).toBeInTheDocument()
    // serialNumber is null in the fixture (redaction default) -> withheld message, not a value.
    expect(screen.getByText('Hidden — enable in Settings')).toBeInTheDocument()
    expect(screen.getByText('00000000-0000-0000-0000-000000000000')).toBeInTheDocument()
  })

  it('PeripheralsPage lists monitors and shows empty states for absent device groups', async () => {
    renderSnapshotPage(<PeripheralsPage />)
    expect(await screen.findByRole('heading', { name: 'Peripherals' })).toBeInTheDocument()
    expect(screen.getByText('Monitors')).toBeInTheDocument()
    expect(screen.getByText('Test Monitor')).toBeInTheDocument()
    expect(screen.getByText('2560x1440')).toBeInTheDocument()
    expect(screen.getByText('No keyboards detected.')).toBeInTheDocument()
    expect(screen.getByText('No printers detected.')).toBeInTheDocument()
    expect(screen.getByText('No bluetooth adapters detected.')).toBeInTheDocument()
  })

  it('NetworkPage shows an explicit empty state when no interfaces are detected', async () => {
    mockedApi.systemSnapshot.mockResolvedValue(snapshotWith((s) => { s.network.interfaces = [] }))
    renderSnapshotPage(<NetworkPage />)
    expect(await screen.findByRole('heading', { name: 'Network' })).toBeInTheDocument()
    expect(screen.getByText('No network interfaces detected.')).toBeInTheDocument()
    expect(screen.getByText('0 interface(s) detected')).toBeInTheDocument()
  })
})

describe('SnapshotPage shared loading / error / retry states', () => {
  it('shows the collecting state while the snapshot is pending', async () => {
    let resolveSnapshot: (value: SystemSnapshot) => void = () => {}
    mockedApi.systemSnapshot.mockReturnValue(
      new Promise<SystemSnapshot>((resolve) => {
        resolveSnapshot = resolve
      }),
    )
    renderSnapshotPage(<SystemPage />)
    const status = await screen.findByRole('status')
    expect(status).toHaveTextContent('Collecting real system data…')
    resolveSnapshot(makeSnapshot())
    expect(await screen.findByRole('heading', { name: 'Operating System' })).toBeInTheDocument()
  })

  it('shows the error state with the backend message and Retry re-queries', async () => {
    mockedApi.systemSnapshot
      .mockRejectedValueOnce(new Error('backend exploded'))
      .mockResolvedValueOnce(makeSnapshot())
    renderSnapshotPage(<SystemPage />)
    const alert = await screen.findByRole('alert')
    expect(alert).toHaveTextContent('backend exploded')
    expect(mockedApi.systemSnapshot).toHaveBeenCalledTimes(1)

    fireEvent.click(screen.getByRole('button', { name: 'Retry' }))
    expect(await screen.findByRole('heading', { name: 'Operating System' })).toBeInTheDocument()
    expect(screen.getByText('test-host')).toBeInTheDocument()
    expect(mockedApi.systemSnapshot).toHaveBeenCalledTimes(2)
  })
})

describe('App shell — hash routing and sidebar navigation across all 15 pages', () => {
  it('renders the sidebar with all 15 navigation entries', async () => {
    window.location.hash = '#/overview'
    render(<App />)
    const nav = await screen.findByRole('navigation', { name: 'Main navigation' })
    const buttons = within(nav).getAllByRole('button')
    expect(buttons).toHaveLength(15)
    expect(await screen.findByRole('heading', { name: 'Overview' })).toBeInTheDocument()
  })

  it('navigates via sidebar buttons and updates the hash', async () => {
    window.location.hash = '#/cpu'
    render(<App />)
    expect(await screen.findByRole('heading', { name: 'CPU' })).toBeInTheDocument()
    expect(window.location.hash).toBe('#/cpu')

    fireEvent.click(screen.getByRole('button', { name: 'Memory' }))
    expect(await screen.findByRole('heading', { name: 'Memory' })).toBeInTheDocument()
    expect(window.location.hash).toBe('#/memory')

    fireEvent.click(screen.getByRole('button', { name: 'Processes' }))
    expect(await screen.findByRole('heading', { name: 'Processes' })).toBeInTheDocument()
    expect(window.location.hash).toBe('#/processes')

    // The brand button navigates back to Overview.
    fireEvent.click(screen.getByRole('button', { name: /SysAtlas/ }))
    expect(await screen.findByRole('heading', { name: 'Overview' })).toBeInTheDocument()
    expect(window.location.hash).toBe('#/overview')
  })

  it('normalizes an unknown hash to the Overview page', async () => {
    window.location.hash = '#/does-not-exist'
    render(<App />)
    expect(await screen.findByRole('heading', { name: 'Overview' })).toBeInTheDocument()
  })
})

describe('Preferences — persisted theme is restored on a fresh mount (simulated restart)', () => {
  it('applies the stored dark theme to <html> on mount', async () => {
    window.localStorage.setItem(
      'sysatlas.preferences.v1',
      JSON.stringify({ theme: 'dark' }),
    )
    window.location.hash = '#/overview'
    render(<App />)
    await screen.findByRole('heading', { name: 'Overview' })
    await waitFor(() => {
      expect(document.documentElement.classList.contains('dark')).toBe(true)
      expect(document.documentElement.style.colorScheme).toBe('dark')
    })
  })

  it('falls back to defaults without crashing when stored preferences are corrupted', async () => {
    window.localStorage.setItem('sysatlas.preferences.v1', '{not valid json')
    window.location.hash = '#/overview'
    render(<App />)
    expect(await screen.findByRole('heading', { name: 'Overview' })).toBeInTheDocument()
    // matchMedia is mocked to light -> system theme means no .dark class.
    expect(document.documentElement.classList.contains('dark')).toBe(false)
  })
})
