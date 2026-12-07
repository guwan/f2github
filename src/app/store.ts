import { create } from 'zustand';
import { api, toMessage } from '../shared/ipc';
import type {
  AppErrorPayload,
  AppStateView,
  BackupInfo,
  Config,
  Diagnostics,
  LogEvent,
  LogLine,
  Preview,
  ProbeRow,
  RestoreResult,
  RowEvent,
  ScheduleIntent,
  StageEvent,
  UpdateOpts,
  UpdateReport,
} from '../shared/types';

const MAX_LOGS = 5000;
let logId = 0;

interface AppStore {
  loading: boolean;
  state: AppStateView | null;
  error: AppErrorPayload | null;
  running: boolean;
  stage: StageEvent | null;
  rows: ProbeRow[];
  logs: LogLine[];
  preview: Preview | null;
  diagnostics: Diagnostics | null;
  backups: BackupInfo[];

  load: () => Promise<void>;
  dismissError: () => void;
  setError: (error: AppErrorPayload) => void;
  handleStage: (event: StageEvent) => void;
  handleRow: (row: RowEvent) => void;
  handleLog: (log: LogEvent) => void;
  handleDone: (report: UpdateReport) => void;

  startUpdate: (opts?: UpdateOpts) => Promise<void>;
  cancelUpdate: () => Promise<void>;
  saveConfig: (config: Config) => Promise<boolean>;
  previewBlock: (opts?: UpdateOpts) => Promise<void>;
  closePreview: () => void;
  applySchedule: (intent: ScheduleIntent) => Promise<boolean>;
  probeDomains: (domains: string[]) => Promise<ProbeRow[]>;
  restoreBackup: () => Promise<RestoreResult | null>;
  refreshBackups: () => Promise<void>;
  refreshDiagnostics: () => Promise<void>;
  openPath: (target: 'logDir' | 'configDir' | 'hostsDir' | 'appDir') => Promise<void>;
}

export const useAppStore = create<AppStore>((set, get) => ({
  loading: false,
  state: null,
  error: null,
  running: false,
  stage: null,
  rows: [],
  logs: [],
  preview: null,
  diagnostics: null,
  backups: [],

  load: async () => {
    set({ loading: true });
    try {
      const state = await api.getState();
      set({ state, running: state.running, error: state.readOnly ? { code: 'E2002', message: '配置版本过高，当前只读。' } : null });
    } catch (error) {
      set({ error: toMessage(error) });
    } finally {
      set({ loading: false });
    }
  },

  dismissError: () => set({ error: null }),
  setError: (error) => set({ error }),

  handleStage: (event) => set({ stage: event, running: event.stage !== 'done' }),

  handleRow: (row) =>
    set((prev) => {
      const index = prev.rows.findIndex((item) => item.domain === row.domain && item.ip === row.ip);
      const next = index >= 0 ? prev.rows.map((item, i) => (i === index ? row : item)) : [...prev.rows, row];
      return { rows: next.slice(-4000) };
    }),

  handleLog: (log) =>
    set((prev) => ({ logs: [...prev.logs, { ...log, id: ++logId }].slice(-MAX_LOGS) })),

  handleDone: async (report) => {
    set({ running: false, stage: { stage: 'done', total: 1, done: 1 } });
    await get().load();
    void report;
  },

  startUpdate: async (opts = {}) => {
    set({ running: true, error: null, stage: { stage: 'fetch', total: 0, done: 0 }, rows: [] });
    try {
      await api.startUpdate(opts);
    } catch (error) {
      set({ running: false, error: toMessage(error) });
    }
  },

  cancelUpdate: async () => {
    try {
      const cancelled = await api.cancelUpdate();
      if (cancelled) {
        set({ running: false, stage: { stage: 'done', total: 1, done: 1 }, error: null });
      } else {
        await get().load();
      }
    } catch (error) {
      set({ error: toMessage(error) });
    }
  },

  saveConfig: async (config) => {
    try {
      const normalized = await api.saveConfig(config);
      await get().load();
      return Boolean(normalized);
    } catch (error) {
      set({ error: toMessage(error) });
      return false;
    }
  },

  previewBlock: async (opts = {}) => {
    try {
      set({ preview: await api.previewBlock(opts) });
    } catch (error) {
      set({ error: toMessage(error) });
    }
  },

  closePreview: () => set({ preview: null }),

  applySchedule: async (intent) => {
    try {
      await api.applySchedule(intent);
      await get().load();
      return true;
    } catch (error) {
      set({ error: toMessage(error) });
      return false;
    }
  },

  probeDomains: async (domains) => {
    try {
      return await api.probeDomains(domains);
    } catch (error) {
      set({ error: toMessage(error) });
      return [];
    }
  },

  restoreBackup: async () => {
    try {
      const result = await api.restoreBackup();
      set({ error: result.ok ? null : { code: 'E1004', message: result.message } });
      return result;
    } catch (error) {
      set({ error: toMessage(error) });
      return null;
    }
  },

  refreshBackups: async () => {
    try {
      set({ backups: await api.listBackups() });
    } catch (error) {
      set({ error: toMessage(error) });
    }
  },

  refreshDiagnostics: async () => {
    try {
      set({ diagnostics: await api.getDiagnostics() });
    } catch (error) {
      set({ error: toMessage(error) });
    }
  },

  openPath: async (target) => {
    try {
      await api.openPath(target);
    } catch (error) {
      set({ error: toMessage(error) });
    }
  },
}));
