use f2gh_core::config::Config;
use f2gh_core::prober::Cache;
use f2gh_core::types::UpdateReport;
use parking_lot::RwLock;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;
use tracing_appender::non_blocking::WorkerGuard;

/// 可在异步任务间克隆的共享数据（不含窗口句柄与日志 guard）。
#[derive(Clone)]
pub struct SharedState {
    pub config: Arc<RwLock<Config>>,
    pub last_report: Arc<RwLock<Option<UpdateReport>>>,
    pub cache: Cache,
    pub data_dir: PathBuf,
}

pub struct AppState {
    pub shared: SharedState,
    pub running: Arc<Mutex<Option<JoinHandle<()>>>>,
    pub _log_guard: Option<WorkerGuard>,
}
