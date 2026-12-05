import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  AppErrorPayload,
  AppStateView,
  BackupInfo,
  Config,
  Diagnostics,
  LogEvent,
  OpenTarget,
  Preview,
  ProbeRow,
  RestoreResult,
  RowEvent,
  ScheduleIntent,
  StageEvent,
  UpdateOpts,
  UpdateReport,
} from './types';

export const api = {
  getState: () => invoke<AppStateView>('get_state'),
  saveConfig: (config: Config) => invoke<Config>('save_config', { config }),
  startUpdate: (opts: UpdateOpts) => invoke<void>('start_update', { opts }),
  cancelUpdate: () => invoke<boolean>('cancel_update'),
  previewBlock: (opts: UpdateOpts) => invoke<Preview>('preview_block', { opts }),
  probeDomains: (domains: string[]) => invoke<ProbeRow[]>('probe_domains', { domains }),
  applySchedule: (intent: ScheduleIntent) => invoke<void>('apply_schedule', { intent }),
  restoreBackup: () => invoke<RestoreResult>('restore_backup'),
  listBackups: () => invoke<BackupInfo[]>('list_backups'),
  openPath: (target: OpenTarget) => invoke<void>('open_path', { target }),
  getDiagnostics: () => invoke<Diagnostics>('get_diagnostics'),
};

export interface EventHandlers {
  onStage: (event: StageEvent) => void;
  onRow: (row: RowEvent) => void;
  onLog: (log: LogEvent) => void;
  onDone: (report: UpdateReport) => void;
  onError: (error: AppErrorPayload) => void;
}

export async function listenUpdateEvents(handlers: EventHandlers): Promise<UnlistenFn[]> {
  const [stage, row, log, done, error] = await Promise.all([
    listen<StageEvent>('update://stage', (event) => handlers.onStage(event.payload)),
    listen<RowEvent>('update://row', (event) => handlers.onRow(event.payload)),
    listen<LogEvent>('update://log', (event) => handlers.onLog(event.payload)),
    listen<UpdateReport>('update://done', (event) => handlers.onDone(event.payload)),
    listen<AppErrorPayload>('update://error', (event) => handlers.onError(event.payload)),
  ]);
  return [stage, row, log, done, error];
}

export function toMessage(error: unknown): AppErrorPayload {
  if (error && typeof error === 'object' && 'code' in error) {
    const value = error as Partial<AppErrorPayload>;
    return {
      code: typeof value.code === 'string' ? value.code : 'E9001',
      message: typeof value.message === 'string' ? value.message : '未知错误',
      detail: typeof value.detail === 'string' ? value.detail : null,
    };
  }
  return { code: 'E9001', message: error instanceof Error ? error.message : String(error), detail: null };
}
