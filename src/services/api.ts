/**
 * Thin, typed wrappers around the Tauri commands in `src-tauri/src/commands.rs`.
 * All inputs are validated here as well (the Rust side re-validates — defense
 * in depth). Nothing in this module ever transmits data anywhere; the only
 * network-free guarantee the app needs is that these calls stay inside the
 * local webview IPC channel.
 */

import { invoke } from '@tauri-apps/api/core'
import type {
  AppInfo,
  DiagnosticReport,
  ExportPayload,
  ExportRequest,
  LiveMetrics,
  ProcessQuery,
  ProcessSnapshot,
  SavedSnapshot,
  SavedSnapshotMetadata,
  SaveSnapshotRequest,
  SnapshotComparison,
  SystemSnapshot,
} from '@/types'

/** True when running inside the Tauri webview (not a plain browser preview). */
export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
}

function ensureTauri(): void {
  if (!isTauriRuntime()) {
    throw new Error(
      'SysAtlas must run inside the desktop app: the system backend is unavailable in a plain browser.',
    )
  }
}

function assertSnapshotId(id: string): void {
  if (!/^[A-Za-z0-9_-]{1,128}$/.test(id)) {
    throw new Error('Invalid snapshot id.')
  }
}

function assertLabel(label: string): void {
  const trimmed = label.trim()
  if (trimmed.length > 80) throw new Error('Snapshot label must be at most 80 characters.')
  if (/[\p{C}]/u.test(trimmed)) throw new Error('Snapshot label contains control characters.')
}

const PROCESS_LIMIT_MAX = 5000

export const api = {
  appInfo: (): Promise<AppInfo> => {
    ensureTauri()
    return invoke<AppInfo>('app_info')
  },

  systemSnapshot: (includeSerialNumbers: boolean): Promise<SystemSnapshot> => {
    ensureTauri()
    return invoke<SystemSnapshot>('system_snapshot', {
      includeSerialNumbers: Boolean(includeSerialNumbers),
    })
  },

  liveMetrics: (): Promise<LiveMetrics> => {
    ensureTauri()
    return invoke<LiveMetrics>('live_metrics')
  },

  processList: (query: ProcessQuery): Promise<ProcessSnapshot> => {
    ensureTauri()
    return invoke<ProcessSnapshot>('process_list', {
      query: {
        limit: Math.min(Math.max(1, Math.floor(query.limit)), PROCESS_LIMIT_MAX),
        includePaths: Boolean(query.includePaths),
        sortBy: query.sortBy,
      },
    })
  },

  runDiagnostics: (): Promise<DiagnosticReport> => {
    ensureTauri()
    return invoke<DiagnosticReport>('run_diagnostics')
  },

  exportReport: (request: ExportRequest): Promise<ExportPayload> => {
    ensureTauri()
    return invoke<ExportPayload>('export_report', { request })
  },

  saveSnapshot: (request: SaveSnapshotRequest): Promise<SavedSnapshotMetadata> => {
    ensureTauri()
    assertLabel(request.label)
    return invoke<SavedSnapshotMetadata>('save_snapshot', { request })
  },

  listSnapshots: (): Promise<SavedSnapshotMetadata[]> => {
    ensureTauri()
    return invoke<SavedSnapshotMetadata[]>('list_snapshots')
  },

  loadSnapshot: (id: string): Promise<SavedSnapshot> => {
    ensureTauri()
    assertSnapshotId(id)
    return invoke<SavedSnapshot>('load_snapshot', { id })
  },

  deleteSnapshot: (id: string): Promise<boolean> => {
    ensureTauri()
    assertSnapshotId(id)
    return invoke<boolean>('delete_snapshot', { id })
  },

  compareSnapshots: (leftId: string, rightId: string): Promise<SnapshotComparison> => {
    ensureTauri()
    assertSnapshotId(leftId)
    assertSnapshotId(rightId)
    return invoke<SnapshotComparison>('compare_snapshots', { leftId, rightId })
  },
}
