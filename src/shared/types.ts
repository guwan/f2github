export type Mode = 'mirror' | 'probe';
export type Stage = 'fetch' | 'probe' | 'plan' | 'write' | 'done';
export type LogLevel = 'info' | 'warn' | 'error';

export interface ProbeRow {
  domain: string;
  ip: string | null;
  ms: number | null;
  ok: boolean;
  reason?: string | null;
}

export interface UpdateReport {
  startedAt: string;
  finishedAt: string;
  mode: Mode;
  domainsTotal: number;
  domainsWritten: number;
  candidatesProbed: number;
  usable: number;
  durationMs: number;
  backupName: string | null;
  warnings: string[];
  timedOut: boolean;
}

export interface UpdateOpts {
  mode?: Mode;
  dryRun?: boolean;
  domains?: string[];
}

export interface Preview {
  block: string;
  count: number;
  added: number;
  modified: number;
  removed: number;
  warnings: string[];
}

export interface ScheduleIntent {
  enabled: boolean;
  intervalMinutes: number;
  runAtLogon: boolean;
}

export interface ProbeConfig {
  domainConcurrency: number;
  perDomainConcurrency: number;
  tcpTimeoutMs: number;
  tlsTimeoutMs: number;
  httpTimeoutMs: number;
  attempts: number;
  sweepThrottleSec: number;
  failureTtlSec: number;
  dohProviders: string[];
}

export interface DomainsConfig {
  extra: string[];
  exclude: string[];
}

export interface ScheduleConfig {
  enabled: boolean;
  intervalMinutes: number;
  runAtLogon: boolean;
  logonDelaySec: number;
}

export interface HostsConfig {
  cleanupForeign: boolean;
  backupKeep: number;
}

export interface UiConfig {
  startMinimized: boolean;
  closeToTray: boolean;
  autostart: boolean;
  autoCheckUpdate: boolean;
  locale: 'zh-CN' | 'en-US';
}

/** 前端与 Rust 侧字段一一对应（serde rename_all = camelCase）。 */
export interface Config {
  schemaVersion: number;
  mode: Mode;
  mirrorUrl: string;
  probe: ProbeConfig;
  domains: DomainsConfig;
  schedule: ScheduleConfig;
  hosts: HostsConfig;
  ui: UiConfig;
}

export interface AppStateView {
  config: Config;
  lastReport: UpdateReport | null;
  running: boolean;
  scheduleInstalled: boolean;
  readOnly: boolean;
  dataDir: string;
}

export interface AppErrorPayload {
  code: string;
  message: string;
  detail?: string | null;
}

export interface StageEvent {
  stage: Stage;
  total: number;
  done: number;
}

export interface RowEvent extends ProbeRow {
  attempts?: number;
}

export interface LogEvent {
  level: LogLevel;
  msg: string;
  time: string;
}

export interface BackupInfo {
  name: string;
  size: number;
  modifiedAt: string;
  isLast: boolean;
}

export interface RestoreResult {
  ok: boolean;
  message: string;
}

export interface Diagnostics {
  appVersion: string;
  coreVersion: string;
  helperVersion: string;
  platform: string;
  arch: string;
  webviewVersion: string;
  scheduleInstalled: boolean;
  helperAvailable: boolean;
  logDir: string;
  configDir: string;
}

export type OpenTarget = 'logDir' | 'configDir' | 'hostsDir' | 'appDir';

export interface LogLine extends LogEvent {
  id: number;
}
