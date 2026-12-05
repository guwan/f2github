use std::path::Path;
use tracing_appender::non_blocking::WorkerGuard;

/// 按天滚动，磁盘日志由维护脚本保留 7 天。
pub fn init(dir: &Path) -> WorkerGuard {
    let log_dir = dir.join("logs");
    let appender = tracing_appender::rolling::daily(&log_dir, "f2github.log");
    let (writer, guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_target(true)
        .init();
    guard
}
