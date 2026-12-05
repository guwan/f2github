# 架构说明

## 三层边界

| 层 | 进程 | 权限 | 职责 |
| --- | --- | --- | --- |
| WebView | React 18 + TS | 无 | 展示状态、配置表单、日志、手动触发 |
| Core | Tauri 主进程（Rust） | 无 | 配置、取 IP、探测、规划、编排、日志 |
| Helper | 独立 Rust 二进制 | 唯一特权 | 写 hosts、备份、刷新 DNS、安装/移除调度 |

JS 只能通过 Tauri IPC 调用 `commands.rs` 中显式声明的命令；能力集不包含 `shell:allow-execute`，因此 WebView 永远不能执行外部程序。Helper 调用只发生在 Rust 侧。

## 数据流

```text
start_update (UI)
  -> fetch: mirror 文本 / DoH JSON / 内置候选池 -> 去重（每域名 <= 8）
  -> probe: TCP -> TLS -> HTTP 首字节，2 次取最小值
  -> plan: 每域名选最低延迟 IP，生成受控 hosts 块
  -> write: helper apply（stdin 传块）-> 备份 -> fsync -> rename -> flush DNS
  -> update://done + last-run.json
```

定时模式由 Helper 独立完成同一条链路（直接 `f2gh-helper apply --quiet`），不启动 UI、不弹窗口。

## 关键不变量

1. Helper 只接受 `apply / restore / status / schedule-install / schedule-remove / version` 六个子命令；未知参数退出码 2。
2. Helper 目标路径硬编码，不接受任意路径；块内容经 stdin 传入。
3. hosts 块以 `# >>> f2github start` / `# <<< f2github end` 为界，解析不依赖行序；更新幂等，始终只有一个块。
4. 全部候选失败时保留现有块，不清空记录。
5. 相邻两次全量探测间隔不得小于 60 秒；单轮预算 45 秒。
6. 网络请求不读取系统代理（避免代理环境下行为不一致），探测发生在用户网络里。

## 错误码

`E1001` 网络不可达 · `E1002` 无可用 IP · `E1003` 用户取消提权 · `E1004` hosts 被占用 · `E1005` 调度注册失败 · `E1006` helper 缺失 · `E2001` 配置损坏 · `E2002` 版本过高（只读） · `E9001` 内部错误。
