import {
  Activity,
  AppWindow,
  BatteryCharging,
  Boxes,
  Cpu,
  Database,
  Globe2,
  HardDrive,
  Info,
  ListTree,
  MemoryStick,
  MonitorDot,
  Network,
  Package,
  Puzzle,
  Rocket,
  ScanLine,
  Settings,
  type LucideIcon,
} from 'lucide-react'
import { lazy, type ComponentType } from 'react'

export interface RouteDef {
  path: string
  label: string
  icon: LucideIcon
  component: ComponentType
}

const OverviewPage = lazy(() => import('@/features/overview/OverviewPage'))
const SystemPage = lazy(() => import('@/features/system/SystemPage'))
const CpuPage = lazy(() => import('@/features/cpu/CpuPage'))
const GpuPage = lazy(() => import('@/features/gpu/GpuPage'))
const MemoryPage = lazy(() => import('@/features/memory/MemoryPage'))
const StoragePage = lazy(() => import('@/features/storage/StoragePage'))
const BatteryPage = lazy(() => import('@/features/battery/BatteryPage'))
const NetworkPage = lazy(() => import('@/features/network/NetworkPage'))
const MotherboardPage = lazy(() => import('@/features/motherboard/MotherboardPage'))
const PeripheralsPage = lazy(() => import('@/features/peripherals/PeripheralsPage'))
const ProcessesPage = lazy(() => import('@/features/processes/ProcessesPage'))
const MonitoringPage = lazy(() => import('@/features/monitoring/MonitoringPage'))
const DiagnosticsPage = lazy(() => import('@/features/diagnostics/DiagnosticsPage'))
const ReportsPage = lazy(() => import('@/features/reports/ReportsPage'))
const SettingsPage = lazy(() => import('@/features/settings/SettingsPage'))

export const ROUTES: RouteDef[] = [
  { path: '/overview', label: 'Overview', icon: AppWindow, component: OverviewPage },
  { path: '/system', label: 'Operating System', icon: Info, component: SystemPage },
  { path: '/cpu', label: 'CPU', icon: Cpu, component: CpuPage },
  { path: '/gpu', label: 'GPU', icon: MonitorDot, component: GpuPage },
  { path: '/memory', label: 'Memory', icon: MemoryStick, component: MemoryPage },
  { path: '/storage', label: 'Storage', icon: HardDrive, component: StoragePage },
  { path: '/battery', label: 'Battery & Power', icon: BatteryCharging, component: BatteryPage },
  { path: '/network', label: 'Network', icon: Network, component: NetworkPage },
  { path: '/motherboard', label: 'Motherboard', icon: Cpu, component: MotherboardPage },
  { path: '/peripherals', label: 'Peripherals', icon: Puzzle, component: PeripheralsPage },
  { path: '/processes', label: 'Processes', icon: ListTree, component: ProcessesPage },
  { path: '/monitoring', label: 'Monitoring', icon: Activity, component: MonitoringPage },
  { path: '/diagnostics', label: 'Diagnostics', icon: ScanLine, component: DiagnosticsPage },
  { path: '/reports', label: 'Reports', icon: Package, component: ReportsPage },
  { path: '/settings', label: 'Settings', icon: Settings, component: SettingsPage },
]

// Additional icons used by pages (kept here so lucide stays in one place).
export const Icons = {
  Boxes,
  Database,
  Globe2,
  Rocket,
  Cpu,
  Activity,
}
