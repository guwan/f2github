import { useEffect, useState, type ReactNode } from 'react';
import { Save, ShieldAlert } from 'lucide-react';
import { useAppStore } from '../../app/store';
import type { Config, ProbeConfig } from '../../shared/types';

const INTERVALS = [30, 60, 120, 360, 720, 1440];

function Field({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <label className="field">
      <span className="field-label">{label}</span>
      {children}
      {hint && <small className="field-hint">{hint}</small>}
    </label>
  );
}

function lines(value: string[]): string {
  return value.join('\n');
}

function splitLines(value: string): string[] {
  return value
    .split(/[\n,;]+/)
    .map((item) => item.trim())
    .filter(Boolean);
}

export function SettingsPage() {
  const config = useAppStore((s) => s.state?.config ?? null);
  const readOnly = useAppStore((s) => s.state?.readOnly ?? false);
  const saveConfig = useAppStore((s) => s.saveConfig);
  const applySchedule = useAppStore((s) => s.applySchedule);
  const [draft, setDraft] = useState<Config | null>(config);
  const [notice, setNotice] = useState('');

  useEffect(() => {
    setDraft(config);
  }, [config]);

  if (!draft || !config) {
    return (
      <section className="page">
        <p className="empty">正在加载配置…</p>
      </section>
    );
  }

  const original = config;
  const patchProbe = (key: keyof ProbeConfig, value: ProbeConfig[keyof ProbeConfig]) =>
    setDraft({ ...draft, probe: { ...draft.probe, [key]: value } });

  const onSave = async () => {
    setNotice('');
    const saved = await saveConfig(draft);
    if (!saved) return;

    if (
      draft.schedule.enabled !== original.schedule.enabled ||
      draft.schedule.intervalMinutes !== original.schedule.intervalMinutes ||
      draft.schedule.runAtLogon !== original.schedule.runAtLogon
    ) {
      const ok = await applySchedule({
        enabled: draft.schedule.enabled,
        intervalMinutes: draft.schedule.intervalMinutes,
        runAtLogon: draft.schedule.runAtLogon,
      });
      setNotice(ok ? '配置与计划任务已保存。' : '配置已保存，但计划任务注册失败，请查看错误提示。');
      return;
    }
    setNotice('配置已保存。');
  };

  return (
    <section className="page">
      <header className="page-head">
        <div>
          <h1>设置</h1>
          <p>所有时长字段均带单位；修改计划任务后会自动重新注册。</p>
        </div>
        <button type="button" className="btn btn-primary" onClick={() => void onSave()} disabled={readOnly}>
          <Save size={15} /> 保存
        </button>
      </header>

      {readOnly && <p className="warning-list">配置版本高于当前程序支持，已切换为只读模式，请勿保存。</p>}
      {notice && <p className="notice">{notice}</p>}

      <div className="card">
        <div className="card-title"><h2>取 IP 方式</h2></div>
        <p className="muted">
          IP 来源：镜像列表 + DoH 实时解析 + 系统 DNS + 内置兜底池；每次手动/定时更新都会重新解析，
          新的可解析 IP 会在下一轮更新中被发现并参与探测。
        </p>
        <div className="choice-row">
          <label className={`choice ${draft.mode === 'probe' ? 'selected' : ''}`}>
            <input
              type="radio"
              name="mode"
              checked={draft.mode === 'probe'}
              onChange={() => setDraft({ ...draft, mode: 'probe' })}
            />
            <span><strong>DoH 实时解析（推荐）</strong><small>多源解析 + 三段探测，不依赖第三方镜像服务</small></span>
          </label>
          <label className={`choice ${draft.mode === 'mirror' ? 'selected' : ''}`}>
            <input
              type="radio"
              name="mode"
              checked={draft.mode === 'mirror'}
              onChange={() => setDraft({ ...draft, mode: 'mirror' })}
            />
            <span><strong>镜像源</strong><small>读取 GitHub520 兼容列表，作为备选</small></span>
          </label>
        </div>
        <Field label="镜像地址" hint="仅镜像模式使用；GitHub520 服务到期后可换成其他兼容列表。">
          <input
            className="input"
            value={draft.mirrorUrl}
            onChange={(event) => setDraft({ ...draft, mirrorUrl: event.target.value })}
            placeholder="https://raw.hellogithub.com/hosts"
          />
        </Field>
      </div>

      <div className="card">
        <div className="card-title"><h2>域名清单</h2><span className="muted">GitHub 生态为界</span></div>
        <Field label="追加域名" hint="每行一个；追加域名仍只接受通过三段探测的 IP。">
          <textarea
            className="input mono"
            rows={3}
            value={lines(draft.domains.extra)}
            onChange={(event) => setDraft({ ...draft, domains: { ...draft.domains, extra: splitLines(event.target.value) } })}
          />
        </Field>
        <Field label="排除域名">
          <textarea
            className="input mono"
            rows={2}
            value={lines(draft.domains.exclude)}
            onChange={(event) => setDraft({ ...draft, domains: { ...draft.domains, exclude: splitLines(event.target.value) } })}
          />
        </Field>
      </div>

      <div className="card">
        <div className="card-title"><h2>计划任务</h2><span className="muted">由 Helper 安装，无需 UI 提权</span></div>
        <label className="switch-row">
          <input
            type="checkbox"
            checked={draft.schedule.enabled}
            onChange={(event) => setDraft({ ...draft, schedule: { ...draft.schedule, enabled: event.target.checked } })}
          />
          <span>启用定时更新</span>
        </label>
        <Field label="刷新间隔" hint="GitHub IP 变化不频繁，默认 12 小时足够；过短间隔只会白白消耗探测预算。">
          <select
            className="input"
            value={draft.schedule.intervalMinutes}
            onChange={(event) =>
              setDraft({ ...draft, schedule: { ...draft.schedule, intervalMinutes: Number(event.target.value) } })
            }
          >
            {INTERVALS.map((minutes) => (
              <option key={minutes} value={minutes}>{minutes} 分钟</option>
            ))}
          </select>
        </Field>
        <label className="switch-row">
          <input
            type="checkbox"
            checked={draft.schedule.runAtLogon}
            onChange={(event) => setDraft({ ...draft, schedule: { ...draft.schedule, runAtLogon: event.target.checked } })}
          />
          <span>登录时执行一次</span>
        </label>
        <Field label="登录延迟（秒）">
          <input
            className="input"
            type="number"
            min={0}
            value={draft.schedule.logonDelaySec}
            onChange={(event) =>
              setDraft({ ...draft, schedule: { ...draft.schedule, logonDelaySec: Number(event.target.value) } })
            }
          />
        </Field>
      </div>

      <details className="card details">
        <summary>网络参数（高级）</summary>
        <div className="field-grid">
          <Field label="域名并发"><input className="input" type="number" min={1} max={32} value={draft.probe.domainConcurrency} onChange={(e) => patchProbe('domainConcurrency', Number(e.target.value))} /></Field>
          <Field label="单域名候选并发"><input className="input" type="number" min={1} max={16} value={draft.probe.perDomainConcurrency} onChange={(e) => patchProbe('perDomainConcurrency', Number(e.target.value))} /></Field>
          <Field label="TCP 超时（ms）"><input className="input" type="number" min={100} value={draft.probe.tcpTimeoutMs} onChange={(e) => patchProbe('tcpTimeoutMs', Number(e.target.value))} /></Field>
          <Field label="TLS 超时（ms）"><input className="input" type="number" min={100} value={draft.probe.tlsTimeoutMs} onChange={(e) => patchProbe('tlsTimeoutMs', Number(e.target.value))} /></Field>
          <Field label="HTTP 首字节超时（ms）"><input className="input" type="number" min={100} value={draft.probe.httpTimeoutMs} onChange={(e) => patchProbe('httpTimeoutMs', Number(e.target.value))} /></Field>
          <Field label="尝试次数"><input className="input" type="number" min={1} max={3} value={draft.probe.attempts} onChange={(e) => patchProbe('attempts', Number(e.target.value))} /></Field>
          <Field label="全量扫描最小间隔（秒）"><input className="input" type="number" min={60} value={draft.probe.sweepThrottleSec} onChange={(e) => patchProbe('sweepThrottleSec', Number(e.target.value))} /></Field>
          <Field label="失败缓存（秒）"><input className="input" type="number" min={1} value={draft.probe.failureTtlSec} onChange={(e) => patchProbe('failureTtlSec', Number(e.target.value))} /></Field>
        </div>
        <Field label="DoH 服务" hint="每行一个，需支持 JSON 格式（?name=&type=A），如 https://doh.pub/dns-query、https://doh.360.cn/resolve；暂不支持纯 RFC8484 wireformat 端点。单个失败不影响其他服务。">
          <textarea
            className="input mono"
            rows={2}
            value={lines(draft.probe.dohProviders)}
            onChange={(event) => patchProbe('dohProviders', splitLines(event.target.value))}
          />
        </Field>
      </details>

      <div className="card">
        <div className="card-title"><h2>启动与托盘</h2></div>
        <label className="switch-row">
          <input
            type="checkbox"
            checked={draft.ui.autostart}
            onChange={(event) => setDraft({ ...draft, ui: { ...draft.ui, autostart: event.target.checked } })}
          />
          <span>开机自动启动（登录时启动应用）</span>
        </label>
        <label className="switch-row">
          <input
            type="checkbox"
            checked={draft.ui.autoCheckUpdate}
            onChange={(event) => setDraft({ ...draft, ui: { ...draft.ui, autoCheckUpdate: event.target.checked } })}
          />
          <span>启动时自动检查更新（仅启动时检查一次）</span>
        </label>
        <label className="switch-row">
          <input
            type="checkbox"
            checked={draft.ui.startMinimized}
            onChange={(event) => setDraft({ ...draft, ui: { ...draft.ui, startMinimized: event.target.checked } })}
          />
          <span>启动时最小化</span>
        </label>
        <label className="switch-row">
          <input
            type="checkbox"
            checked={draft.ui.closeToTray}
            onChange={(event) => setDraft({ ...draft, ui: { ...draft.ui, closeToTray: event.target.checked } })}
          />
          <span>关闭窗口时收进托盘</span>
        </label>
        <Field label="界面语言">
          <select
            className="input"
            value={draft.ui.locale}
            onChange={(event) => setDraft({ ...draft, ui: { ...draft.ui, locale: event.target.value as Config['ui']['locale'] } })}
          >
            <option value="zh-CN">简体中文</option>
            <option value="en-US">English</option>
          </select>
        </Field>
      </div>

      <div className="card">
        <div className="card-title"><h2>备份</h2></div>
        <Field label="保留份数">
          <input
            className="input"
            type="number"
            min={1}
            max={50}
            value={draft.hosts.backupKeep}
            onChange={(event) => setDraft({ ...draft, hosts: { ...draft.hosts, backupKeep: Number(event.target.value) } })}
          />
        </Field>
        <label className="switch-row danger">
          <input
            type="checkbox"
            checked={draft.hosts.cleanupForeign}
            onChange={(event) => {
              const checked = event.target.checked;
              if (
                checked &&
                !window.confirm('危险操作：这会删除 GitHub520 块与 FastGithub 注释行等由其他工具写入的 hosts 段。确定启用吗？')
              ) {
                return;
              }
              setDraft({ ...draft, hosts: { ...draft.hosts, cleanupForeign: checked } });
            }}
          />
          <span><ShieldAlert size={15} /> 清理第三方 hosts 段（默认关闭）</span>
        </label>
      </div>

      <div className="save-bar">
        <button type="button" className="btn btn-primary" onClick={() => void onSave()} disabled={readOnly}>
          <Save size={15} /> 保存设置
        </button>
      </div>
    </section>
  );
}
