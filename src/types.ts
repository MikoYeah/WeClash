export type PageKey = "dash" | "proxy" | "profile" | "conn" | "rules" | "ipcheck" | "logs" | "settings";
export type ProxyMode = "rule" | "global" | "direct";
export type TunStack = "Mixed" | "gVisor" | "System";
export type LogLevel = "all" | "info" | "warn" | "error" | "debug";
export type AccentTheme = "aurora" | "midnight" | "emerald" | "sunset" | "rose";
export type BgEffect = "none" | "snow" | "aurora" | "stars";
export type AppLanguage = "en" | "zh-CN" | "zh-TW" | "ja";
export type NavLayout = "dock" | "top";

export interface TunSettings {
  enable: boolean;
  stack: TunStack;
  device: string;
  autoRoute: boolean;
  strictRoute: boolean;
  dnsHijack: boolean;
  autoDetectInterface: boolean;
  mtu: number;
  endpointIndependentNat: boolean;
  routeExcludeAddress: string;
}

export interface DnsSettings {
  enable: boolean;
  enhancedMode: "fake-ip" | "redir-host";
  upstream: string;
}

export interface ChainedProxyConfig {
  id: string;
  name: string;
  protocol: "http" | "socks5";
  server: string;
  port: number;
  username: string;
  password: string;
  dialerProxy: string;
  enabled: boolean;
}

export interface BrowserRoute {
  id: string;
  name: string;
  processName: string;
  bundlePath?: string;
  enabled: boolean;
  targetProxy: string;
}

export interface InstalledApp {
  name: string;
  processName: string;
  bundlePath: string;
}

export interface AppSettings {
  mode: ProxyMode;
  mixedPort: number;
  allowLan: boolean;
  ipv6: boolean;
  sysproxy: boolean;
  bypass: string;
  autoLaunch: boolean;
  silentStart: boolean;
  showSpeedInTray: boolean;
  theme: "dark" | "light" | "system";
  accentTheme: AccentTheme;
  bgEffect: BgEffect;
  language: AppLanguage;
  navLayout: NavLayout;
  autoUpdateSubHours: number;
  appIcon: "auto" | "paper" | "obsidian" | "aurora" | "cobalt";
  demoMode: boolean;
  controllerPort: number;
  controllerSecret: string;
  tun: TunSettings;
  dns: DnsSettings;
  chainedProxies: ChainedProxyConfig[];
  browserRoutes: BrowserRoute[];
  selectedProxies?: Record<string, string>;
  networkGuardEnabled?: boolean;
  networkLockEnabled?: boolean;
  configLocked?: boolean;
  activeSavedNetworkId?: string | null;
  cnDirectFirst?: boolean;
  disabledProxies?: string[];
  webdavUrl?: string;
  webdavUser?: string;
  webdavPassword?: string;
  autoCheckUpdate?: boolean;
  showIpCheckTab?: boolean;
}

export interface UpdateInfo {
  current: string;
  latest: string;
  hasUpdate: boolean;
  notes: string;
  assetName: string;
  downloadUrl: string;
  checksumUrl?: string | null;
}

export interface ProfileItem {
  id: string;
  name: string;
  url: string;
  filePath: string;
  local: boolean;
  usedGb: number;
  totalGb: number;
  expire: string;
  updatedAt: string;
  nodesCount: number;
  active: boolean;
  updateIntervalHours?: number;
}

export interface ProfileNodeSummary {
  name: string;
  protocol: string;
  server: string;
  port: number;
}

export interface OverrideItem {
  id: string;
  name: string;
  kind: string;
  enabled: boolean;
  description: string;
}

export interface CoreStatus {
  running: boolean;
  adopted: boolean;
  binaryFound: boolean;
  binaryPath: string | null;
  version: string;
  controllerUrl: string;
  controllerSecret: string;
  tunHelperInstalled: boolean;
  tunHelperNeedsUpdate?: boolean;
  geoUpdatedAt: string;
  platform: string;
  arch: string;
}

export interface AppStateSnapshot {
  settings: AppSettings;
  core: CoreStatus;
  profiles: ProfileItem[];
  overrides: OverrideItem[];
  activeGroups: ProxyGroup[];
  activeNodes: ProxyNode[];
  activeRules: RuleItem[];
  savedNetwork?: SavedNetworkProfile | null;
  savedNetworks?: SavedNetworkProfile[];
  lockHealCount?: number;
}

export interface ProxyNode {
  name: string;
  type: string;
  delay: number; // 0 = timeout / untested
  udp: boolean;
}

export interface ProxyGroup {
  name: string;
  type: string;
  now: string;
  all: string[];
}

export interface ConnectionItem {
  id: string;
  net: "TUN" | "HTTP" | "SOCKS";
  host: string;
  process: string;
  rule: string;
  chain: string;
  downloadSpeed: number;
  uploadSpeed: number;
  downloadTotal?: number;
  uploadTotal?: number;
  elapsedSec: number;
  closedAt?: string;
}

export interface RuleItem {
  type: string;
  payload: string;
  proxy: string;
}

export interface LogEntry {
  id: number;
  time: string;
  level: Exclude<LogLevel, "all">;
  message: string;
}

export interface SiteLatency {
  name: string;
  url: string;
  delayMs: number | null;
  status?: "unlocked" | "restricted" | "ok" | "timeout" | string;
  note?: string;
}

export interface DiagnosticItem {
  level: "ok" | "warn" | "error" | string;
  title: string;
  detail: string;
  suggestion: string;
}

export interface IpHealthReport {
  proxyIp: string;
  country: string;
  countryCode: string;
  city: string;
  isp: string;
  asn: string;
  isHosting: boolean;
  isProxy: boolean;
  ipTypeLabel: string;
  claudeScore: number;
  claudeVerdict: string;
  directIp: string;
  directLocation: string;
  services: SiteLatency[];
  diagnostics?: DiagnosticItem[];
}

export interface RepairNetworkResult {
  snapshot: AppStateSnapshot;
  coreRestarted: boolean;
  proxyPortListening: boolean;
  sysproxyVerified: boolean;
  configuredServices: string[];
  dnsFlushed: boolean;
  summary: string;
}

export interface SavedOsProxy {
  httpEnabled: boolean;
  httpHost: string;
  httpPort: number;
  httpsEnabled: boolean;
  httpsHost: string;
  httpsPort: number;
  socksEnabled: boolean;
  socksHost: string;
  socksPort: number;
}

export interface SavedNetworkProfile {
  id: string;
  name: string;
  savedAt: string;
  summary: string;
  mode: ProxyMode | string;
  mixedPort: number;
  sysproxy: boolean;
  bypass: string;
  tun: TunSettings;
  dns: DnsSettings;
  chainedProxies: ChainedProxyConfig[];
  browserRoutes: BrowserRoute[];
  selectedProxies: Record<string, string>;
  osProxy: SavedOsProxy;
}

export type GuardStage = "idle" | "checking" | "cleaning" | "restoring" | "verifying" | "done";

export interface NetworkGuardResult {
  snapshot: AppStateSnapshot;
  networkWasHealthy: boolean;
  restored: boolean;
  verified: boolean;
  steps: string[];
  summary: string;
}

export interface NetworkLockEvent {
  reason: string;
  healedAt: string;
  healCount: number;
}

export interface ProviderInfo {
  name: string;
  kind: "proxy" | "rule";
  vehicleType: string;
  count: number;
  updatedAt: string;
}

export interface ExitIpCard {
  ip: string;
  country: string;
  countryCode: string;
  region: string;
  city: string;
  isp: string;
  ok: boolean;
  note: string;
}

export interface IpSecuritySignals {
  vpn: boolean;
  proxy: boolean;
  tor: boolean;
  crawler: boolean;
  abuser: boolean;
  datacenter: boolean;
  riskScore: number;
}

export interface ServiceProbe {
  name: string;
  host: string;
  delayMs: number | null;
  status: "fast" | "good" | "slow" | "restricted" | "timeout" | string;
  note: string;
}

export interface DnsLeakResult {
  status: "safe" | "warn" | "unknown" | string;
  label: string;
  dnsIp: string;
  dnsGeo: string;
  dnsCountryCode: string;
  dnsIsp: string;
  note: string;
}

export interface OfficialServiceStatus {
  name: string;
  ok: boolean;
  label: string;
}

export interface FullIpAuditReport {
  checkedAt: string;
  domestic: ExitIpCard;
  cloudflare: ExitIpCard;
  claude: ExitIpCard;
  trustScore: number;
  trustLabel: string;
  trustDesc: string;
  claudeSupported: boolean;
  openaiSupported: boolean;
  geminiSupported: boolean;
  ipTypeLabel: string;
  ipTypeTag: "residential" | "mobile" | "business" | "datacenter" | "proxy" | string;
  asn: string;
  isp: string;
  org: string;
  timezone: string;
  security: IpSecuritySignals;
  services: ServiceProbe[];
  officialStatuses: OfficialServiceStatus[];
  dnsLeak: DnsLeakResult;
}
