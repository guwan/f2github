export function formatTime(iso: string | null | undefined): string {
  if (!iso) return '—';
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString('zh-CN', { hour12: false });
}

export function formatDuration(ms: number | null | undefined): string {
  if (ms === null || ms === undefined) return '—';
  if (ms < 1000) return `${Math.round(ms)} ms`;
  return `${(ms / 1000).toFixed(2)} s`;
}

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

export const STAGE_LABEL: Record<string, string> = {
  fetch: '获取候选 IP',
  probe: '探测可用性',
  plan: '生成 hosts 块',
  write: '写入 hosts',
  done: '完成',
};

export const ERROR_HINT: Record<string, string> = {
  E1001: '镜像与 DoH 均不可达，请检查网络；可切到纯 DNS 模式或稍后重试。',
  E1002: '没有可用 IP：所有候选都未通过 TCP/TLS/HTTP 探测，本次未改动 hosts；可在域名明细查看每条原因。',
  E1003: '已取消授权，原有 hosts 记录保持不变。',
  E1004: 'hosts 无法写入。请确认应用以管理员身份运行，或关闭占用/拦截 hosts 的安全软件后重试。',
  E1005: '计划任务注册失败，请查看原文或使用手动命令。',
  E1006: 'Helper 缺失或不可执行，请重新安装应用。',
  E2001: '配置文件损坏，已备份并重建默认配置。',
  E2002: '配置版本高于程序支持，当前为只读模式。',
  E9001: '内部错误，请在关于页导出诊断包。',
};
