import { useEffect, useState } from 'react';
import { Eye, RefreshCw, RotateCcw, Square, TriangleAlert, X } from 'lucide-react';
import { useAppStore } from '../../app/store';
import { formatDuration, formatTime, STAGE_LABEL } from '../../shared/format';

export function StatusPage() {
  const state = useAppStore((s) => s.state);
  const running = useAppStore((s) => s.running);
  const stage = useAppStore((s) => s.stage);
  const rows = useAppStore((s) => s.rows);
  const preview = useAppStore((s) => s.preview);
  const backups = useAppStore((s) => s.backups);
  const startUpdate = useAppStore((s) => s.startUpdate);
  const cancelUpdate = useAppStore((s) => s.cancelUpdate);
  const previewBlock = useAppStore((s) => s.previewBlock);
  const closePreview = useAppStore((s) => s.closePreview);
  const restoreBackup = useAppStore((s) => s.restoreBackup);
  const refreshBackups = useAppStore((s) => s.refreshBackups);
  const openPath = useAppStore((s) => s.openPath);

  const [showBackups, setShowBackups] = useState(false);

  useEffect(() => {
    if (showBackups) void refreshBackups();
  }, [showBackups, refreshBackups]);

  const report = state?.lastReport ?? null;
  const percent = stage && stage.total > 0 ? Math.min(100, Math.round((stage.done / stage.total) * 100)) : running ? 8 : 100;

  return (
    <section className="page">
      <header className="page-head">
        <div>
          <h1>运行状态</h1>
          <p>查看最近一次 hosts 更新结果，或立即触发一次刷新。</p>
        </div>
        <div className="head-actions">
          {running ? (
            <button type="button" className="btn btn-ghost" onClick={() => void cancelUpdate()}>
              <Square size={15} /> 取消
            </button>
          ) : (
            <button type="button" className="btn btn-primary" onClick={() => void startUpdate()}>
              <RefreshCw size={15} /> 立即更新
            </button>
          )}
          <button type="button" className="btn" onClick={() => void previewBlock()}>
            <Eye size={15} /> 预览
          </button>
        </div>
      </header>

      <div className="card-grid">
        <article className="card metric">
          <span>上次更新</span>
          <strong>{formatTime(report?.startedAt)}</strong>
          <small>{report?.mode === 'probe' ? '实测探测模式' : '镜像模式'}</small>
        </article>
        <article className="card metric">
          <span>写入域名</span>
          <strong>{report ? report.domainsWritten : '—'}</strong>
          <small>{report ? `共 ${report.domainsTotal} 个域名` : '尚未运行'}</small>
        </article>
        <article className="card metric">
          <span>可用 IP</span>
          <strong>{report ? report.usable : '—'}</strong>
          <small>{report ? `探测 ${report.candidatesProbed} 个候选` : '—'}</small>
        </article>
        <article className="card metric">
          <span>耗时</span>
          <strong>{formatDuration(report?.durationMs)}</strong>
          <small>{report?.timedOut ? '达到 45 s 预算，已返回部分结果' : '正常完成'}</small>
        </article>
      </div>

      <div className="card">
        <div className="card-title">
          <h2>更新进度</h2>
          <span className="muted">{running ? STAGE_LABEL[stage?.stage ?? 'fetch'] : '空闲'}</span>
        </div>
        <div className="progress" role="progressbar" aria-valuenow={percent} aria-valuemin={0} aria-valuemax={100}>
          <div className="progress-fill" style={{ width: `${percent}%` }} />
        </div>
        <div className="progress-meta">
          <span>{stage && stage.total > 0 ? `${stage.done} / ${stage.total}` : running ? '准备中…' : '00 / 00'}</span>
          <span>{percent}%</span>
        </div>
        {report && report.warnings.length > 0 && (
          <div className="warning-list">
            {report.warnings.map((warning) => (
              <p key={warning}>
                <TriangleAlert size={14} /> {warning}
              </p>
            ))}
          </div>
        )}
      </div>

      <div className="card">
        <div className="card-title">
          <h2>域名明细</h2>
          <span className="muted">{rows.length ? `${rows.length} 条探测记录` : '运行后显示逐域名结果'}</span>
        </div>
        {rows.length === 0 ? (
          <p className="empty">暂无探测记录。点击「立即更新」或「预览」开始。</p>
        ) : (
          <div className="table-wrap">
            <table className="data-table">
              <thead>
                <tr>
                  <th>域名</th>
                  <th>IP</th>
                  <th>延迟</th>
                  <th>状态</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((row, index) => (
                  <tr key={`${row.domain}-${row.ip ?? 'none'}-${index}`} className={row.ok ? '' : 'row-muted'}>
                    <td>{row.domain}</td>
                    <td className="mono">{row.ip ?? '—'}</td>
                    <td className="mono">{row.ms === null ? '—' : `${Math.round(row.ms)} ms`}</td>
                    <td>
                      <span className={`pill ${row.ok ? 'pill-ok' : 'pill-warn'}`} title={row.reason ?? undefined}>
                        {row.ok ? '可用' : '不可达'}
                      </span>
                      {!row.ok && row.reason && (
                        <div><small className="muted">{row.reason}</small></div>
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      <div className="card">
        <div className="card-title">
          <h2>备份</h2>
          <div className="row-actions">
            <button type="button" className="btn btn-small" onClick={() => void openPath('configDir')}>
              打开数据目录
            </button>
            <button type="button" className="btn btn-small" onClick={() => setShowBackups((value) => !value)}>
              {showBackups ? '收起' : '备份列表'}
            </button>
          </div>
        </div>
        <p className="muted">每次写入 hosts 前自动备份，默认保留 10 份。恢复操作会还原最近一次备份。</p>
        <button type="button" className="btn btn-small" onClick={() => void restoreBackup()} disabled={running}>
          <RotateCcw size={14} /> 恢复最近备份
        </button>
        {showBackups && (
          <div className="backup-list">
            {backups.length === 0 ? (
              <p className="empty">尚无备份。</p>
            ) : (
              backups.map((backup) => (
                <div key={backup.name} className="backup-row">
                  <span className="mono">{backup.name}</span>
                  <span className="muted">{formatTime(backup.modifiedAt)}</span>
                  {backup.isLast && <span className="pill pill-ok">最近</span>}
                </div>
              ))
            )}
          </div>
        )}
      </div>

      {preview && (
        <div className="modal-backdrop" onClick={closePreview}>
          <div className="modal" onClick={(event) => event.stopPropagation()}>
            <div className="card-title">
              <h2>hosts 块预览</h2>
              <button type="button" className="icon-button" aria-label="关闭预览" onClick={closePreview}>
                <X size={16} />
              </button>
            </div>
            <p className="muted">
              新增 {preview.added} 条 · 修改 {preview.modified} 条 · 删除 {preview.removed} 条 · 共 {preview.count} 条。预览不会写入文件。
            </p>
            {preview.warnings.length > 0 && (
              <div className="warning-list">
                {preview.warnings.map((warning) => (
                  <p key={warning}>
                    <TriangleAlert size={14} /> {warning}
                  </p>
                ))}
              </div>
            )}
            <pre className="block-preview">{preview.block}</pre>
            <div className="modal-actions">
              <button type="button" className="btn btn-primary" onClick={() => void startUpdate()}>
                应用更新
              </button>
              <button type="button" className="btn" onClick={closePreview}>
                关闭
              </button>
            </div>
          </div>
        </div>
      )}
    </section>
  );
}
