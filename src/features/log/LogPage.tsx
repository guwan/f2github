import { useEffect, useMemo, useState } from 'react';
import { Download, Trash2 } from 'lucide-react';
import { useAppStore } from '../../app/store';
import { formatTime } from '../../shared/format';
import type { LogLevel } from '../../shared/types';

type Filter = 'all' | 'warn' | 'error';
const ROW_HEIGHT = 26;
const VIEWPORT = 420;

export function LogPage() {
  const logs = useAppStore((s) => s.logs);
  const state = useAppStore((s) => s.state);
  const diagnostics = useAppStore((s) => s.diagnostics);
  const refreshDiagnostics = useAppStore((s) => s.refreshDiagnostics);

  const [filter, setFilter] = useState<Filter>('all');
  const [scrollTop, setScrollTop] = useState(0);

  useEffect(() => {
    void refreshDiagnostics();
  }, [refreshDiagnostics]);

  const filtered = useMemo(() => {
    if (filter === 'all') return logs;
    if (filter === 'warn') return logs.filter((line) => line.level !== 'info');
    return logs.filter((line) => line.level === 'error');
  }, [logs, filter]);

  const start = Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - 4);
  const visibleCount = Math.ceil(VIEWPORT / ROW_HEIGHT) + 8;
  const end = Math.min(filtered.length, start + visibleCount);

  const exportDiagnostics = () => {
    const payload = {
      exportedAt: new Date().toISOString(),
      config: state?.config ?? null,
      lastReport: state?.lastReport ?? null,
      diagnostics: diagnostics ?? null,
      logs: logs.slice(-3000),
    };
    const url = URL.createObjectURL(new Blob([JSON.stringify(payload, null, 2)], { type: 'application/json' }));
    const anchor = document.createElement('a');
    anchor.href = url;
    anchor.download = `f2github-diagnostics-${new Date().toISOString().slice(0, 10)}.json`;
    anchor.click();
    URL.revokeObjectURL(url);
  };

  const levelLabel: Record<LogLevel, string> = { info: 'INFO', warn: 'WARN', error: 'ERROR' };

  return (
    <section className="page">
      <header className="page-head">
        <div>
          <h1>日志</h1>
          <p>内存最多保留 5000 行；磁盘日志按天滚动并保留 7 天。</p>
        </div>
        <div className="head-actions">
          <button type="button" className="btn" onClick={exportDiagnostics}>
            <Download size={15} /> 导出诊断包
          </button>
          <button type="button" className="btn btn-ghost" onClick={() => useAppStore.setState({ logs: [] })}>
            <Trash2 size={15} /> 清空视图
          </button>
        </div>
      </header>

      <div className="card">
        <div className="card-title">
          <h2>运行日志</h2>
          <div className="segmented">
            {(['all', 'warn', 'error'] as Filter[]).map((value) => (
              <button
                key={value}
                type="button"
                className={filter === value ? 'active' : ''}
                onClick={() => {
                  setFilter(value);
                  setScrollTop(0);
                }}
              >
                {value === 'all' ? '全部' : value === 'warn' ? '警告+' : '错误'}
              </button>
            ))}
          </div>
        </div>

        {filtered.length === 0 ? (
          <p className="empty">暂无日志。更新操作会在这里输出阶段与结果。</p>
        ) : (
          <div className="log-view" onScroll={(event) => setScrollTop(event.currentTarget.scrollTop)}>
            <div className="log-spacer" style={{ height: filtered.length * ROW_HEIGHT }}>
              {filtered.slice(start, end).map((line, index) => (
                <div
                  key={line.id}
                  className={`log-line log-${line.level}`}
                  style={{ position: 'absolute', top: (start + index) * ROW_HEIGHT, height: ROW_HEIGHT }}
                >
                  <span className="log-time">{formatTime(line.time)}</span>
                  <span className="log-level">{levelLabel[line.level]}</span>
                  <span className="log-msg">{line.msg}</span>
                </div>
              ))}
            </div>
          </div>
        )}
        <div className="progress-meta">
          <span>{filtered.length} 行</span>
          <span className="muted">磁盘目录：{diagnostics?.logDir ?? '—'}</span>
        </div>
      </div>
    </section>
  );
}
