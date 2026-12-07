# f2github

> Fast to GitHub — 一个跨平台、可配置、按计划自动维护 GitHub 相关域名 hosts 记录的小型桌面工具。

f2github 只解决一个很窄的问题：GitHub 相关域名被解析到不可达或很慢的 IP，导致网页图裂、`git clone` 卡住、Releases 下载缓慢。它维护 hosts 文件中一段**受自己管理的记录**，把域名指向本机实测最快的可用 IP，并按设定周期自动刷新。

官网：<https://guwan.github.io/f2github-page/>

## 特性

- 默认 DoH 实时解析取 IP（可切换 GitHub520 兼容镜像），内置 9 个核心域名兜底池
- TCP → TLS → HTTP 首字节三段探测，取多次最小值，失败缓存 5 分钟
- 受控 hosts 块：幂等替换、自动备份、一键还原，不动第三方工具写入的段
- UI / Core / 特权 Helper 三层分离；WebView 无特权，不授予 shell 执行能力
- Windows 任务计划 / Linux systemd timer 定时刷新（macOS v1.0 使用授权框手动刷新）
- 系统托盘：点击显示/聚焦，右键菜单显示/隐藏、立即更新、退出；支持关闭到托盘与启动最小化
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
pnpm dev              # 前端热更新（Vite :1420）
pnpm tauri dev        # 完整桌面应用
pnpm typecheck
cargo check --workspace
```

构建 Helper sidecar 后再打包：

```bash
# Windows (PowerShell)
./scripts/build-helper.ps1 -Target x86_64-pc-windows-msvc
# macOS / Linux
./scripts/build-helper.sh aarch64-apple-darwin
pnpm tauri build
```

从 SVG 源文件重新生成 Tauri 图标：

```bash
pnpm tauri icon assets/logo.svg
cp src-tauri/icons/icon.png assets/logo.png
```

### 自签名测试包（Windows）

发布版应使用受信任的代码签名证书；本地测试可用自签名证书。生成脚本会把 PFX 放到 `certs/`（已 gitignore），并把证书导入当前用户的受信任根，使 `Set-AuthenticodeSignature` 可用：

```powershell
./scripts/create-selfsigned-cert.ps1
pnpm tauri build --target x86_64-pc-windows-msvc --bundles nsis
```

`tauri.conf.json` 的 `bundle.windows.signCommand` 会调用 `src-tauri/scripts/sign-windows.ps1` 给 sidecar、NSIS 插件和安装包签名。自签名证书只在你自己的机器上受信任，其他机器仍会看到 SmartScreen / 杀软提示，不能用于正式发布。CI 中如需同样效果，先执行证书生成脚本。

### GitHub Actions 自动发布

`.github/workflows/build.yml` 会在以下情况构建并上传安装包到 GitHub Releases：

- 向 `release/**` 分支推送，例如 `release/v1.0.1`
- 推送 `v*` 标签，例如 `v1.0.1`
- 在 Actions 页面手动运行 workflow，并选择任意分支

发布前需要在仓库 **Settings → Secrets and variables → Actions** 配置：

- `TAURI_SIGNING_PRIVATE_KEY`：更新器私钥，必须与 `tauri.conf.json` 的 `pubkey` 配对
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`：私钥密码；如果私钥没有密码，可不设置

工作流会自动创建或更新 `v<版本号>` Release，上传 Windows / macOS / Linux 安装包与 updater 所需的 `latest.json`。Windows 构建仍使用自签名测试证书；正式分发时请替换为受信任的代码签名证书。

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
