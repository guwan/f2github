use f2gh_core::config::data_dir;
use f2gh_core::error::{CoreError, CoreResult};
use std::fs;

/// macOS v1.0 使用 osascript 授权框，不安装 LaunchDaemon（需开发者账号与 SMAppService）。
/// 这里把 v1.1 所需的 plist 模板写到数据目录，供高级用户手动安装。
pub fn install(_interval_minutes: u32, _logon: bool, _delay_sec: u64) -> CoreResult<()> {
    let plist = include_str!("../../packaging/macos/io.f2github.update.plist");
    let path = data_dir().join("io.f2github.update.plist");
    fs::write(&path, plist).map_err(|error| CoreError::ScheduleFailed(error.to_string()))?;
    Err(CoreError::ScheduleFailed(format!(
        "macOS v1.0 不支持自动安装调度；模板已写入 {}。v1.1 将使用 SMAppService + LaunchDaemon。",
        path.display()
    )))
}

pub fn remove() -> CoreResult<()> {
    Err(CoreError::ScheduleFailed(
        "macOS v1.0 未安装系统级计划任务，无需移除".to_string(),
    ))
}
