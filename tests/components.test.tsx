import { cleanup, render, screen, waitFor } from '@testing-library/react'
import { afterEach, describe, expect, it, vi } from 'vitest'

// vitest runs with globals disabled, so register RTL cleanup explicitly.
afterEach(cleanup)
import App from '@/App'
import { AreaChart } from '@/components/charts/AreaChart'
import { Donut } from '@/components/charts/Donut'
import { MetricValue } from '@/components/shared/MetricValue'
import { StatusBadge } from '@/components/shared/StatusBadge'
import { avail, makeSnapshot, unsupported } from './fixtures'

vi.mock('@/services/api', async () => {
  const { makeLive } = await import('./fixtures')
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
      systemSnapshot: vi.fn(),
      liveMetrics: vi.fn().mockResolvedValue(makeLive()),
      processList: vi.fn().mockResolvedValue({
        timestamp: 1,
        totalProcesses: 0,
        processes: [],
        ownerResolution: '',
        pathVisibility: '',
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

describe('MetricValue', () => {
  it('renders the value when available', () => {
    render(<MetricValue metric={avail(42)} format={(v) => `${v}%`} />)
    expect(screen.getByText('42%')).toBeInTheDocument()
  })

  it('renders an Unsupported chip with the reason when unavailable', () => {
    render(<MetricValue metric={unsupported('no sensor')} format={(v) => `${v}`} />)
    const chip = screen.getByText('Unsupported')
    expect(chip).toBeInTheDocument()
    expect(chip.closest('span')).toHaveAttribute('title', 'no sensor')
  })

  it('labels permission-restricted metrics distinctly', () => {
    render(
      <MetricValue
        metric={{ status: 'unsupported', reason: 'needs root', requiresPermission: true }}
        format={(v) => `${v}`}
      />,
    )
    expect(screen.getByText('Permission required')).toBeInTheDocument()
  })
})

describe('StatusBadge', () => {
  it('maps statuses to labels', () => {
    render(
      <>
        <StatusBadge status="ok" />
        <StatusBadge status="permissionRestricted" />
        <StatusBadge status="unsupported" />
      </>,
    )
    expect(screen.getByText('OK')).toBeInTheDocument()
    expect(screen.getByText('Permission restricted')).toBeInTheDocument()
    expect(screen.getByText('Unsupported')).toBeInTheDocument()
  })
})

describe('charts', () => {
  it('Donut renders the percentage', () => {
    render(<Donut percent={40} label="CPU" />)
    expect(screen.getByText('40%')).toBeInTheDocument()
    expect(screen.getByText('CPU')).toBeInTheDocument()
  })

  it('Donut handles null', () => {
    render(<Donut percent={null} label="GPU" />)
    expect(screen.getByText('—')).toBeInTheDocument()
  })

  it('AreaChart renders an svg with a path for data', () => {
    const { container } = render(<AreaChart data={[1, 5, 3, 9]} label="CPU" max={100} />)
    expect(container.querySelector('svg')).not.toBeNull()
    expect(container.querySelectorAll('path').length).toBeGreaterThanOrEqual(2)
    expect(screen.getByText('CPU')).toBeInTheDocument()
  })
})

describe('App shell + Overview dashboard', () => {
  it('shows a loading state first, then real snapshot data', async () => {
    // Deferred promise so the loading state is observable before resolution.
    let resolveSnapshot: (value: ReturnType<typeof makeSnapshot>) => void = () => undefined
    mockedApi.systemSnapshot.mockImplementation(
      () => new Promise((resolve) => { resolveSnapshot = resolve }),
    )
    render(<App />)
    // While the (lazy) page and the snapshot are pending, a status region is shown.
    expect(screen.getByRole('status')).toBeInTheDocument()

    resolveSnapshot(makeSnapshot())
    await waitFor(() => expect(screen.getByText('Test CPU 9000')).toBeInTheDocument(), {
      timeout: 15000,
    })
    expect(screen.getByRole('heading', { name: 'Overview' })).toBeInTheDocument()
    // device name appears in the sidebar footer and the stat card
    expect(screen.getAllByText('Test Machine').length).toBeGreaterThan(0)
    expect(screen.getAllByText('Ubuntu').length).toBeGreaterThan(0)
    // capability list is rendered with status badges
    expect(screen.getByText('SMART health')).toBeInTheDocument()
  })

  it('shows an error state when the backend fails', async () => {
    mockedApi.systemSnapshot.mockRejectedValue(new Error('backend exploded'))
    render(<App />)
    await waitFor(() => expect(screen.getByText('backend exploded')).toBeInTheDocument())
    expect(screen.getByRole('alert')).toBeInTheDocument()
  })
})
