import { useEffect } from 'react';
import { ExternalLink, FolderOpen, RefreshCw } from 'lucide-react';
import { useAppStore } from '../../app/store';
import logoUrl from '../../../assets/logo.svg';

export function AboutPage() {
  const diagnostics = useAppStore((s) => s.diagnostics);
  const state = useAppStore((s) => s.state);
  const refreshDiagnostics = useAppStore((s) => s.refreshDiagnostics);
  const openPath = useAppStore((s) => s.openPath);

  useEffect(() => {
    void refreshDiagnostics();
  }, [refreshDiagnostics]);

  const rows: Array<[string, string]> = [
    ['应用版本', diagnostics?.appVersion ?? '—'],
    ['Core 版本', diagnostics?.coreVersion ?? '—'],
    ['Helper 版本', diagnostics?.helperVersion ?? '—'],
    ['平台 / 架构', `${diagnostics?.platform ?? '—'} / ${diagnostics?.arch ?? '—'}`],
    ['WebView 版本', diagnostics?.webviewVersion ?? '—'],
    ['计划任务', diagnostics?.scheduleInstalled ? '已安装' : state?.scheduleInstalled ? '已安装' : '未安装'],
    ['Helper 状态', diagnostics?.helperAvailable ? '可用' : '缺失，请重装'],
    ['数据目录', state?.dataDir ?? '—'],
    ['日志目录', diagnostics?.logDir ?? '—'],
    ['配置目录', diagnostics?.configDir ?? '—'],
  ];

  return (
    <section className="page">
      <header className="page-head">
        <div>
          <h1>关于</h1>
          <p>版本三元组、平台信息与本地文件入口。</p>
        </div>
        <button type="button" className="btn" onClick={() => void refreshDiagnostics()}>
          <RefreshCw size={15} /> 刷新
        </button>
      </header>

      <div className="card">
        <div className="card-title"><h2>诊断信息</h2><span className="muted">仅保存在本地</span></div>
        <div className="kv-list">
          {rows.map(([key, value]) => (
            <div key={key} className="kv-row">
              <span>{key}</span>
              <span className="mono">{value}</span>
            </div>
          ))}
        </div>
        <div className="row-actions">
          <button type="button" className="btn btn-small" onClick={() => void openPath('configDir')}>
            <FolderOpen size={14} /> 打开数据目录
          </button>
          <button type="button" className="btn btn-small" onClick={() => void openPath('logDir')}>
            <FolderOpen size={14} /> 打开日志目录
          </button>
        </div>
      </div>

      <div className="card">
        <div className="about-brand">
          <img src={logoUrl} alt="f2github logo" />
          <div>
            <h2>f2github</h2>
            <span className="muted">Fast to GitHub</span>
          </div>
        </div>
        <p>跨平台、可配置、按计划自动维护 GitHub 相关域名 hosts 记录的桌面工具。</p>
        <p className="muted">仅修改由 f2github 管理的 hosts 块，不使用代理、不安装证书、不上传任何数据。</p>
        <ul className="link-list">
          <li><a href="https://guwan.github.io/f2github-page/" target="_blank" rel="noreferrer">官方网站 <ExternalLink size={13} /></a></li>
          <li><a href="https://github.com/guwan/f2github" target="_blank" rel="noreferrer">源码仓库 <ExternalLink size={13} /></a></li>
          <li><a href="https://github.com/guwan/f2github/releases" target="_blank" rel="noreferrer">下载更新 <ExternalLink size={13} /></a></li>
        </ul>
        <p className="muted">许可证：MIT — 允许复制、修改与分发。</p>
      </div>
    </section>
  );
}
