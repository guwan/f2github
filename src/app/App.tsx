import { useEffect, useState } from 'react';
import { X } from 'lucide-react';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { listenUpdateEvents } from '../shared/ipc';
import { ERROR_HINT } from '../shared/format';
import { routes, type TabId } from './routes';
import { useAppStore } from './store';
import { StatusPage } from '../features/status/StatusPage';
import { SettingsPage } from '../features/settings/SettingsPage';
import { LogPage } from '../features/log/LogPage';
import { AboutPage } from '../features/about/AboutPage';

export default function App() {
  const [tab, setTab] = useState<TabId>('status');

  const load = useAppStore((s) => s.load);
  const error = useAppStore((s) => s.error);
  const dismissError = useAppStore((s) => s.dismissError);
  const handleStage = useAppStore((s) => s.handleStage);
  const handleRow = useAppStore((s) => s.handleRow);
  const handleLog = useAppStore((s) => s.handleLog);
  const handleDone = useAppStore((s) => s.handleDone);
  const setError = useAppStore((s) => s.setError);

  useEffect(() => {
    let cancelled = false;
    let unlisteners: UnlistenFn[] = [];

    void load();
    void listenUpdateEvents({
      onStage: handleStage,
      onRow: handleRow,
      onLog: handleLog,
      onDone: (report) => void handleDone(report),
      onError: setError,
    }).then((list) => {
      if (cancelled) list.forEach((fn) => fn());
      else unlisteners = list;
    });

    return () => {
      cancelled = true;
      unlisteners.forEach((fn) => fn());
    };
  }, [load, handleStage, handleRow, handleLog, handleDone, setError]);

  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-mark">f2</span>
          <div>
            <strong>f2github</strong>
            <small>Fast to GitHub</small>
          </div>
        </div>
        <nav className="nav">
          {routes.map(({ id, label, icon: Icon }) => (
            <button
              key={id}
              type="button"
              className={`nav-item ${tab === id ? 'active' : ''}`}
              onClick={() => setTab(id)}
            >
              <Icon size={18} strokeWidth={1.8} />
              <span>{label}</span>
            </button>
          ))}
        </nav>
        <div className="sidebar-foot">
          <span className="status-dot" />
          v1.0.0 · MIT
        </div>
      </aside>

      <main className="content">
        {tab === 'status' && <StatusPage />}
        {tab === 'settings' && <SettingsPage />}
        {tab === 'log' && <LogPage />}
        {tab === 'about' && <AboutPage />}
      </main>

      {error && (
        <div className="toast toast-error" role="alert">
          <div>
            <strong>{error.code}</strong>
            <p>{error.message}</p>
            {ERROR_HINT[error.code] && <small>{ERROR_HINT[error.code]}</small>}
            {error.detail && <pre>{error.detail}</pre>}
          </div>
          <button type="button" className="icon-button" aria-label="关闭提示" onClick={dismissError}>
            <X size={16} />
          </button>
        </div>
      )}
    </div>
  );
}
