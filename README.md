# f2github

> Fast to GitHub — 一个跨平台、可配置、按计划自动维护 GitHub 相关域名 hosts 记录的小型桌面工具。

f2github 只解决一个很窄的问题：GitHub 相关域名被解析到不可达或很慢的 IP，导致网页图裂、`git clone` 卡住、Releases 下载缓慢。它维护 hosts 文件中一段**受自己管理的记录**，把域名指向本机实测最快的可用 IP，并按设定周期自动刷新。

官网：<https://guwan.github.io/f2github-page/>

## 特性

- 默认 DoH 实时解析取 IP（可切换 GitHub520 兼容镜像），内置 10 个核心域名兜底池
- TCP → TLS → HTTP 首字节三段探测，取多次最小值，失败缓存 5 分钟
- 受控 hosts 块：幂等替换、自动备份、一键还原，不动第三方工具写入的段
- UI / Core / 特权 Helper 三层分离；WebView 无特权，不授予 shell 执行能力
- Windows 任务计划 / Linux systemd timer 定时刷新（macOS v1.0 使用授权框手动刷新）
- 系统托盘：点击显示/聚焦，右键菜单显示/隐藏、立即更新、退出；支持关闭到托盘与启动最小化
- 应用内更新：手动检查 GitHub 最新版本并一键安装（更新器签名校验）；启动时可自动检查，默认关闭且每次启动只检查一次
- 零遥测：不上传域名、IP、指纹或任何使用数据

## 明确不做

f2github 是**解析层**工具，不是网络代理：

- 不做 TLS 中间人，不生成/安装 CA 证书
- 不加载内核驱动，不抓包改包
- 不改系统代理、不写 `ProxyOverride`、不注入 PAC
- 不监听端口、不代理或转发任何流量
- 默认不清理其他工具写入的 hosts 段

## 支持的平台

| 平台 | 最低版本 | 提权方式 | 调度 |
| --- | --- | --- | --- |
| Windows | 10 1809+ / 11 | UAC（`runas`） | 任务计划程序 |
| macOS | 11.0+ | `osascript` 授权框 | v1.1 起支持 LaunchDaemon |
| Linux | Ubuntu 20.04+ / Debian 11+ / Fedora 36+ | `pkexec` | systemd timer |

## 快速开始

从 [Releases](https://github.com/guwan/f2github/releases) 下载对应平台安装包。首次点击「立即更新」会弹出一次系统授权，用于写入 hosts。

macOS 未签名构建首次打开可能需要：

```bash
xattr -d com.apple.quarantine /Applications/f2github.app
```

## 开发

前置条件：Node 22+、pnpm 9+、Rust stable 1.77+、Tauri 2 系统依赖。

```bash
pnpm install
pnpm dev              # 仅前端热更新（Vite :1420）
pnpm tauri dev        # 自动重建 Helper 后启动完整桌面应用
pnpm typecheck
cargo check --workspace
```

`pnpm tauri dev` 和 `pnpm tauri build` 会先按当前 Rust host target 重建 Helper sidecar，避免用到旧二进制导致 `未知参数: --result` 之类错误。如需单独构建 Helper：

```bash
# Windows (PowerShell)
./scripts/build-helper.ps1 -Target x86_64-pc-windows-msvc
# macOS / Linux
./scripts/build-helper.sh aarch64-apple-darwin
```

从 SVG 源文件重新生成 Tauri 图标：

```bash
pnpm tauri icon assets/logo.svg
cp src-tauri/icons/icon.png assets/logo.png
```

### Windows 代码签名

默认构建和 GitHub Actions 都**不做代码签名**，避免 CI 依赖证书或卡在证书导入步骤。未签名安装包首次运行可能触发 SmartScreen 提示。

如需本地测试自签名，可手动执行：

```powershell
./scripts/create-selfsigned-cert.ps1
```

该脚本只生成本地测试 PFX 并导入当前用户证书存储。脚本 `src-tauri/scripts/sign-windows.ps1` 保留给临时测试：需要时自行在 `tauri.conf.json` 的 `bundle.windows` 下添加 `signCommand` 指向它。自签名证书不能用于正式发布。

### GitHub Actions 自动发布

`.github/workflows/build.yml` 会在以下情况构建并上传安装包到 GitHub Releases：

- 向 `release/**` 分支推送，例如 `release/v1.0.1`
- 推送 `v*` 标签，例如 `v1.0.1`
- 在 Actions 页面手动运行 workflow，并选择任意分支

发布前需要在仓库 **Settings → Secrets and variables → Actions** 配置：

- `TAURI_SIGNING_PRIVATE_KEY`：更新器私钥，必须与 `tauri.conf.json` 的 `pubkey` 配对
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`：私钥密码；如果私钥没有密码，可不设置

工作流会自动创建或更新 `v<版本号>` Release，上传 Windows / macOS / Linux 安装包与 updater 所需的 `latest.json`。Windows 构建默认不签名；正式分发时请配置受信任的代码签名证书。

## 架构

```text
WebView (React + TS) ──IPC──> Core (Rust/Tauri) ──Command──> f2gh-helper (特权)
       无特权                     无特权                      唯一可写 hosts
```

共享逻辑（取 IP、探测、块生成、hosts 幂等写入）位于 `crates/f2gh-core`，Core 与 Helper 都依赖它，保证手动更新和定时更新行为一致。详见 [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)。

## 配置

配置文件位于：

- Windows：`%APPDATA%\f2github\config.json`
- macOS：`~/Library/Application Support/f2github/config.json`
- Linux：`~/.config/f2github/config.json`

字段与前端类型一一对应，均使用 `camelCase`（旧版 `snake_case` 字段仍可读取）。计划任务间隔限制在 30–1440 分钟，避免频繁探测触发阻断。

## 许可

[MIT](LICENSE) — 允许复制、修改、分发、商用，只需保留版权声明。
