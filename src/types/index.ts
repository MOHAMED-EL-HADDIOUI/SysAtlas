/**
 * TypeScript mirror of the normalized Rust model in
 * `crates/sysatlas-core/src/models`. All types serialize camelCase on the
 * Rust side; this file is the single contract the UI codes against, so the
 * frontend never needs to know which platform API produced a value.
 */

export type TimestampMs = number

/** A value that may be available, unsupported, or blocked by permissions. */
export type Metric<T> =
  | { status: 'available'; value: T; source: string }
  | { status: 'unsupported'; reason: string; requiresPermission: boolean }

export function metricValue<T>(m: Metric<T> | null | undefined): T | undefined {
  return m && m.status === 'available' ? m.value : undefined
}

export type CapabilityStatus = 'supported' | 'partial' | 'unsupported' | 'permissionRestricted'

export interface Capability {
  id: string
  label: string
  status: CapabilityStatus
  detail: string
  source: string
}

export interface DataNotes {
  sources: string[]
  limitations: string[]
}

export type DeviceType = 'laptop' | 'desktop' | 'server' | 'tablet' | 'virtualMachine' | 'unknown'
export type PlatformFamily = 'windows' | 'macos' | 'linux' | 'unknown'

export interface SystemSnapshot {
  schemaVersion: number
  generatedAt: TimestampMs
  collectionDurationMs: number
  host: HostInfo
  cpu: CpuInfo
  memory: MemoryInfo
  gpus: GpuInfo[]
  storage: StorageInfo
  battery: BatteryInfo
  network: NetworkInfo
  motherboard: MotherboardInfo
  peripherals: PeripheralsInfo
  sensors: SensorSnapshot
  capabilities: Capability[]
  privacy: SnapshotPrivacy
}

export interface SnapshotPrivacy {
  serialNumbersIncluded: boolean
  redactionsApplied: string[]
}

export interface HostInfo {
  hostname: string | null
  deviceName: string | null
  username: string | null
  platform: PlatformFamily
  os: OsInfo
  uptimeSeconds: number
  bootTime: TimestampMs | null
  timezone: string | null
  defaultShell: string | null
  manufacturer: string | null
  model: string | null
  deviceType: DeviceType
  isVirtualMachine: boolean
  installDate: TimestampMs | null
  installDateNote: string | null
  systemUpdates: Metric<SystemUpdate[]>
  notes: DataNotes
}

export interface OsInfo {
  name: string
  edition: string | null
  version: string | null
  build: string | null
  kernelVersion: string | null
  architecture: string
  family: PlatformFamily
  source: string
}

export interface SystemUpdate {
  id: string
  description: string | null
  installedAt: string | null
}

export interface CpuInfo {
  manufacturer: string
  brand: string
  architecture: string
  physicalCores: number
  logicalCores: number
  baseFrequencyMhz: number | null
  currentFrequencyMhz: number | null
  maxFrequencyMhz: number | null
  usagePercent: number
  perCoreUsage: number[]
  temperature: Metric<number>
  caches: CacheInfo[]
  virtualization: VirtualizationInfo
  instructionSets: string[]
  socketCount: number | null
  source: string
  notes: DataNotes
}

export interface CacheInfo {
  level: number
  kind: string
  sizeBytes: number
  sharedBy: number | null
  source: string
}

export interface VirtualizationInfo {
  supported: Metric<boolean>
  enabled: Metric<boolean>
  hypervisorPresent: boolean
}

export interface MemoryInfo {
  totalBytes: number
  usedBytes: number
  availableBytes: number
  freeBytes: number
  usagePercent: number
  swapTotalBytes: number
  swapUsedBytes: number
  swapFreeBytes: number
  modules: Metric<MemoryModule[]>
  speedMhz: number | null
  memoryType: string | null
  source: string
  notes: DataNotes
}

export interface MemoryModule {
  locator: string | null
  manufacturer: string | null
  partNumber: string | null
  sizeBytes: number
  speedMhz: number | null
  memoryType: string | null
  formFactor: string | null
  source: string
}

export type GpuKind = 'integrated' | 'dedicated' | 'unknown'

export interface GpuInfo {
  id: string
  name: string
  manufacturer: string | null
  vendor: string
  kind: GpuKind
  vramBytes: number | null
  sharedMemoryBytes: number | null
  utilization: Metric<number>
  memoryUtilization: Metric<number>
  temperature: Metric<number>
  fanSpeed: Metric<number>
  coreClockMhz: Metric<number>
  memoryClockMhz: Metric<number>
  powerWatts: Metric<number>
  driverVersion: string | null
  apiSupport: string[]
  source: string
  notes: DataNotes
}

export type DiskKind = 'hdd' | 'ssd' | 'nvme' | 'unknown'
export type HealthStatus = 'good' | 'warning' | 'critical' | 'unknown'

export interface StorageInfo {
  disks: DiskInfo[]
  volumes: VolumeInfo[]
  totalBytes: number
  usedBytes: number
  freeBytes: number
  source: string
  notes: DataNotes
}

export interface DiskInfo {
  id: string
  name: string
  model: string | null
  manufacturer: string | null
  kind: DiskKind
  sizeBytes: number
  removable: boolean
  bus: string | null
  serialNumber: string | null
  smart: SmartHealth
  source: string
}

export interface SmartHealth {
  status: HealthStatus
  statusReason: string
  temperature: Metric<number>
  powerOnHours: number | null
  percentageUsed: number | null
  availableSparePercent: number | null
  dataSource: string
  requiresPermission: boolean
  note: string | null
}

export interface VolumeInfo {
  id: string
  name: string
  mountPoint: string
  device: string | null
  fileSystem: string
  kind: DiskKind
  totalBytes: number
  usedBytes: number
  availableBytes: number
  usagePercent: number
  removable: boolean
  readOnly: boolean
  source: string
}

export type BatteryState = 'charging' | 'discharging' | 'full' | 'notCharging' | 'unknown'
export type PowerSource = 'ac' | 'battery' | 'ups' | 'unknown'

export interface BatteryInfo {
  present: boolean
  state: BatteryState
  percentage: number | null
  healthPercent: Metric<number>
  designCapacityMwh: number | null
  fullChargeCapacityMwh: number | null
  currentCapacityMwh: number | null
  cycleCount: number | null
  timeRemainingSeconds: number | null
  powerSource: PowerSource
  powerProfile: string | null
  temperature: Metric<number>
  source: string
  notes: DataNotes
}

export type NetworkKind = 'ethernet' | 'wifi' | 'loopback' | 'virtual' | 'vpn' | 'bluetooth' | 'other' | 'unknown'
export type LinkStatus = 'up' | 'down' | 'unknown'

export interface NetworkInfo {
  interfaces: NetworkInterface[]
  receivedBytesTotal: number
  transmittedBytesTotal: number
  defaultGateway: string | null
  dnsServers: string[]
  source: string
  notes: DataNotes
}

export interface NetworkInterface {
  name: string
  displayName: string | null
  kind: NetworkKind
  status: LinkStatus
  isDefault: boolean
  macAddress: string | null
  ipv4Addresses: string[]
  ipv6Addresses: string[]
  speedMbps: number | null
  mtu: number | null
  receivedBytesTotal: number
  transmittedBytesTotal: number
  ssid: Metric<string>
  signalStrengthPercent: Metric<number>
  gateway: string | null
  dnsServers: string[]
  source: string
}

export interface MotherboardInfo {
  manufacturer: string | null
  productName: string | null
  boardName: string | null
  boardManufacturer: string | null
  chipset: string | null
  bios: BiosInfo
  tpm: TpmInfo
  serialNumber: string | null
  uuid: string | null
  source: string
  notes: DataNotes
}

export interface BiosInfo {
  vendor: string | null
  version: string | null
  releaseDate: string | null
  secureBoot: Metric<boolean>
  source: string
}

export interface TpmInfo {
  present: Metric<boolean>
  version: string | null
  enabled: boolean | null
  source: string
  note: string | null
}

export interface MonitorInfo {
  id: string
  name: string | null
  manufacturer: string | null
  model: string | null
  serialNumber: string | null
  resolution: string | null
  refreshRateHz: number | null
  sizeInches: number | null
  connection: string | null
  isPrimary: boolean | null
  source: string
}

export interface PeripheralDevice {
  id: string
  name: string
  manufacturer: string | null
  connection: string | null
  capabilities: string[]
  source: string
}

export interface PeripheralsInfo {
  monitors: MonitorInfo[]
  keyboards: PeripheralDevice[]
  pointingDevices: PeripheralDevice[]
  audioDevices: PeripheralDevice[]
  cameras: PeripheralDevice[]
  usbDevices: PeripheralDevice[]
  bluetoothAdapters: PeripheralDevice[]
  printers: PeripheralDevice[]
  source: string
  notes: DataNotes
}

export type SensorKind = 'temperature' | 'fan' | 'voltage' | 'power' | 'other'

export interface SensorReading {
  id: string
  label: string
  kind: SensorKind
  value: number
  unit: string
  source: string
}

export interface SensorSnapshot {
  readings: SensorReading[]
  cpuTemperature: Metric<number>
  source: string
  notes: DataNotes
}

// ---- live monitoring ----

export interface LiveMetrics {
  timestamp: TimestampMs
  intervalMs: number
  cpu: LiveCpu
  memory: LiveMemory
  gpus: GpuLive[]
  disks: DiskActivity[]
  network: LiveNetwork
  battery: BatteryLive | null
  sensors: SensorReading[]
  loadAverage: LoadAverage | null
  sampleState: string
}

export interface LiveCpu {
  usagePercent: number
  perCoreUsage: number[]
  frequencyMhz: number | null
  temperature: Metric<number>
}

export interface LiveMemory {
  totalBytes: number
  usedBytes: number
  availableBytes: number
  freeBytes: number
  usagePercent: number
  swapTotalBytes: number
  swapUsedBytes: number
}

export interface GpuLive {
  id: string
  name: string
  utilization: Metric<number>
  memoryUtilization: Metric<number>
  temperature: Metric<number>
  fanSpeed: Metric<number>
  coreClockMhz: Metric<number>
  memoryClockMhz: Metric<number>
  powerWatts: Metric<number>
  vramUsedBytes: number | null
}

export interface DiskActivity {
  id: string
  name: string
  readBytesPerSec: number
  writeBytesPerSec: number
  readBytesTotal: number
  writeBytesTotal: number
}

export interface LiveNetwork {
  receivedBytesPerSec: number
  transmittedBytesPerSec: number
  receivedBytesTotal: number
  transmittedBytesTotal: number
  interfaces: InterfaceTraffic[]
}

export interface InterfaceTraffic {
  name: string
  receivedBytesPerSec: number
  transmittedBytesPerSec: number
}

export interface BatteryLive {
  state: BatteryState
  percentage: number | null
  powerSource: PowerSource
  timeRemainingSeconds: number | null
}

export interface LoadAverage {
  one: number
  five: number
  fifteen: number
}

// ---- processes (read-only) ----

export interface ProcessInfo {
  pid: number
  name: string
  cpuPercent: number
  memoryBytes: number
  virtualMemoryBytes: number
  status: string
  owner: string | null
  executablePath: string | null
  parentPid: number | null
  startedAt: number | null
  runTimeSeconds: number
}

export interface ProcessSnapshot {
  timestamp: number
  totalProcesses: number
  processes: ProcessInfo[]
  ownerResolution: string
  pathVisibility: string
  notes: string[]
}

export type ProcessSortKey = 'cpu' | 'memory' | 'name' | 'pid'

export interface ProcessQuery {
  limit: number
  includePaths: boolean
  sortBy: ProcessSortKey
}

// ---- diagnostics / export / snapshots ----

export type DiagnosticStatus = 'ok' | 'info' | 'warning' | 'unavailable' | 'error'

export interface DiagnosticCheck {
  id: string
  title: string
  status: DiagnosticStatus
  summary: string
  explanation: string
  dataSource: string
  timestamp: TimestampMs
  remediation: string | null
}

export interface DiagnosticReport {
  generatedAt: TimestampMs
  snapshotGeneratedAt: TimestampMs
  status: DiagnosticStatus
  checks: DiagnosticCheck[]
  summary: string
  disclaimer: string
}

export interface ExportPrivacy {
  includeUsername: boolean
  includeHostname: boolean
  includeSerialNumbers: boolean
  includeMacAddresses: boolean
  includeIpAddresses: boolean
  includeWifiNames: boolean
}

export function defaultExportPrivacy(): ExportPrivacy {
  return {
    includeUsername: false,
    includeHostname: false,
    includeSerialNumbers: false,
    includeMacAddresses: false,
    includeIpAddresses: false,
    includeWifiNames: false,
  }
}

export type ExportFormat = 'json' | 'csv' | 'html'

export interface ExportRequest {
  format: ExportFormat
  privacy: ExportPrivacy
  sections?: string[]
}

export interface ExportPayload {
  filename: string
  mimeType: string
  contents: string
  redactionsApplied: string[]
  generatedAt: TimestampMs
}

export interface SaveSnapshotRequest {
  label: string
  privacy: ExportPrivacy
}

export interface SavedSnapshotMetadata {
  id: string
  label: string
  createdAt: TimestampMs
  appVersion: string
  platform: string
  hostname: string | null
  redactionsApplied: string[]
}

export interface SavedSnapshot {
  id: string
  label: string
  createdAt: TimestampMs
  appVersion: string
  snapshot: SystemSnapshot
}

export interface SnapshotDiffEntry {
  group: string
  label: string
  left: string
  right: string
  changed: boolean
}

export interface SnapshotComparison {
  left: SavedSnapshotMetadata
  right: SavedSnapshotMetadata
  generatedAt: TimestampMs
  differences: SnapshotDiffEntry[]
  changedCount: number
}

// ---- app info ----

export interface AppInfo {
  version: string
  schemaVersion: number
  platform: string
  platformLabel: string
  arch: string
  os: string
  dataDir: string
  snapshotStore: string
}
