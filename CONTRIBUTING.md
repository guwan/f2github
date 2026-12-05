# 贡献指南

欢迎提交 Issue 和 PR。请先阅读 README 中的「明确不做」章节，**任何引入代理、CA 证书、内核驱动、系统代理修改或遥测的 PR 都会被拒绝**。

## 流程

1. 开 Issue 讨论较大的改动（新平台、新调度后端、新数据源）。
2. Fork 后基于 `main` 建分支，命名如 `feat/doh-retry`、`fix/hosts-bom`。
3. 保持改动边界清晰；新增行为请补测试或手动验证步骤。
4. 提交前运行：

```bash
pnpm typecheck
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo check --workspace
```

5. PR 描述里写明平台、网络环境和验证结果。

## 代码约定

- 前端与 Rust 的 IPC 字段统一 `camelCase`。
- 所有超时字段必须带 `_ms` / `_sec` / `IntervalMs` 之类单位后缀。
- Helper 只接受白名单子命令，不得新增任意路径参数。
- 不引入 UI 组件库；样式使用原生 CSS + CSS 变量。
- 依赖升级单独开 PR，并更新 `pnpm-lock.yaml` / `Cargo.lock`。

## 安全报告

请不要在公开 Issue 中披露安全问题，按 [SECURITY.md](SECURITY.md) 的方式联系维护者。
