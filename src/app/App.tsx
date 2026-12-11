import { useEffect, useRef, useState } from 'react';
import { X } from 'lucide-react';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { listenUpdateEvents } from '../shared/ipc';
import { ERROR_HINT, formatBytes } from '../shared/format';
import { routes, type TabId } from './routes';
import { useAppStore } from './store';
import { StatusPage } from '../features/status/StatusPage';
import { SettingsPage } from '../features/settings/SettingsPage';
import { LogPage } from '../features/log/LogPage';
import { AboutPage } from '../features/about/AboutPage';
import logoUrl from '../../assets/logo.svg';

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
  const state = useAppStore((s) => s.state);
  const appUpdate = useAppStore((s) => s.appUpdate);
  const updateBannerDismissed = useAppStore((s) => s.updateBannerDismissed);
  const checkForAppUpdate = useAppStore((s) => s.checkForAppUpdate);
  const installAppUpdate = useAppStore((s) => s.installAppUpdate);
  const dismissUpdateBanner = useAppStore((s) => s.dismissUpdateBanner);
  const autoCheckDone = useRef(false);

  // 自动检查更新：仅在应用启动时按配置检查一次，不做周期轮询。
  useEffect(() => {
    if (!autoCheckDone.current && state?.config.ui.autoCheckUpdate) {
      autoCheckDone.current = true;
      void checkForAppUpdate();
    }
  }, [state?.config.ui.autoCheckUpdate, checkForAppUpdate]);

  useEffect(() => {
    let cancelled = false;
    let unlisteners: UnlistenFn[] = [];

    void load();
    void Promise.all([
      listenUpdateEvents({
        onStage: handleStage,
        onRow: handleRow,
        onLog: handleLog,
        onDone: (report) => void handleDone(report),
        onError: setError,
      }),
      listen('tray://update', () => {
        void useAppStore.getState().startUpdate();
      }),
    ]).then(([updateUnlisteners, trayUnlisten]) => {
      if (cancelled) {
        updateUnlisteners.forEach((fn) => fn());
        trayUnlisten();
      } else {
        unlisteners = [...updateUnlisteners, trayUnlisten];
      }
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
          <img className="brand-logo" src={logoUrl} alt="f2github logo" />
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
          v1.0.4 · MIT
        </div>
      </aside>

      <main className="content">
        {tab === 'status' && <StatusPage />}
        {tab === 'settings' && <SettingsPage />}
        {tab === 'log' && <LogPage />}
        {tab === 'about' && <AboutPage />}
      </main>

      {appUpdate.phase === 'available' && !updateBannerDismissed && (
        <div className="toast toast-update" role="status">
          <div>
            <strong>发现新版本 v{appUpdate.newVersion}</strong>
            <p>当前版本 v{appUpdate.currentVersion}，是否下载并安装？</p>
            {appUpdate.notes && <small>{appUpdate.notes}</small>}
          </div>
          <div className="toast-actions">
            <button type="button" className="btn btn-small btn-primary" onClick={() => void installAppUpdate()}>
              更新并重启
            </button>
            <button type="button" className="btn btn-small" onClick={dismissUpdateBanner}>
              忽略
            </button>
          </div>
        </div>
      )}
      {appUpdate.phase === 'downloading' && (
        <div className="toast toast-update" role="status">
          <div>
            <strong>正在下载更新 v{appUpdate.newVersion}</strong>
            <div className="progress" style={{ marginTop: 6 }}>
              <div
                className="progress-fill"
                style={{ width: appUpdate.total ? `${Math.min(100, Math.round((appUpdate.downloaded / appUpdate.total) * 100))}%` : '25%' }}
              />
            </div>
            <small>
              {formatBytes(appUpdate.downloaded)}
              {appUpdate.total > 0 && ` / ${formatBytes(appUpdate.total)}`}
            </small>
          </div>
        </div>
      )}
      {appUpdate.phase === 'restarting' && (
        <div className="toast toast-update" role="status">
          <div>
            <strong>更新已安装</strong>
            <p>{appUpdate.message ?? '正在重启应用…'}</p>
          </div>
        </div>
      )}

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
