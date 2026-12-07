import { spawn, spawnSync } from 'node:child_process';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const isBuild = process.argv.includes('--build');

const rustc = spawnSync('rustc', ['-vV'], { cwd: root, encoding: 'utf8' });
if (rustc.status !== 0) {
  console.error('无法运行 rustc，请确认 Rust 工具链在 PATH 中。');
  process.exit(rustc.status ?? 1);
}
const target = rustc.stdout.match(/^host:\s*(.+)$/m)?.[1]?.trim();
if (!target) {
  console.error('无法从 rustc -vV 读取 host target。');
  process.exit(1);
}

const helperScript = path.join(
  root,
  'scripts',
  process.platform === 'win32' ? 'build-helper.ps1' : 'build-helper.sh',
);
const helper = process.platform === 'win32'
  ? spawnSync(
      'powershell.exe',
      [
        '-NoProfile',
        '-ExecutionPolicy',
        'Bypass',
        '-File',
        helperScript,
        '-Target',
        target,
      ],
      { cwd: root, stdio: 'inherit' },
    )
  : spawnSync('bash', [helperScript, target], { cwd: root, stdio: 'inherit' });

if (helper.status !== 0) {
  process.exit(helper.status ?? 1);
}

const pnpm = process.platform === 'win32' ? 'pnpm.cmd' : 'pnpm';
const child = spawn(pnpm, [isBuild ? 'build' : 'dev'], {
  cwd: root,
  stdio: 'inherit',
  shell: process.platform === 'win32',
});

child.on('exit', (code, signal) => {
  if (signal) process.kill(process.pid, signal);
  else process.exit(code ?? 0);
});
