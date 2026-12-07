use crate::helper::{self, HelperResult};
use crate::prober::probe_all;
use crate::resolver::{domain_list, fetch_candidates, CORE_DOMAINS};
use crate::scheduler::ScheduleIntent;
use crate::state::{AppState, SharedState};
use chrono::Utc;
use f2gh_core::config::{backup_dir, save, Config, SUPPORTED_SCHEMA};
use f2gh_core::error::{CoreError, CoreResult, ErrorPayload};
use f2gh_core::planner;
use f2gh_core::types::{BlockPlan, Mode, ProbeRow, UpdateReport};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, State};
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateOpts {
    #[serde(default)]
    pub mode: Option<Mode>,
    #[serde(default)]
    pub dry_run: bool,
    #[serde(default)]
    pub domains: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StagePayload {
    pub stage: String,
    pub total: usize,
    pub done: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateView {
    pub config: Config,
    pub last_report: Option<UpdateReport>,
    pub running: bool,
    pub schedule_installed: bool,
    pub read_only: bool,
    pub data_dir: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub block: String,
    pub count: usize,
    pub added: usize,
    pub modified: usize,
    pub removed: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub name: String,
    pub size: u64,
    pub modified_at: String,
    pub is_last: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub ok: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Diagnostics {
    pub app_version: String,
    pub core_version: String,
    pub helper_version: String,
    pub platform: String,
    pub arch: String,
    pub webview_version: String,
    pub schedule_installed: bool,
    pub helper_available: bool,
    pub log_dir: String,
    pub config_dir: String,
}

// 变体名与 IPC 枚举值一一对应（logDir/configDir/hostsDir/appDir），后缀是契约的一部分。
#[allow(clippy::enum_variant_names)]
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OpenTarget {
    LogDir,
    ConfigDir,
    HostsDir,
    AppDir,
}

fn emit<T: Serialize + Clone>(app: &AppHandle, name: &str, payload: T) {
    let _ = app.emit(name, payload);
}

fn hosts_path() -> PathBuf {
    if cfg!(target_os = "windows") {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        PathBuf::from(root)
            .join("System32")
            .join("drivers")
            .join("etc")
            .join("hosts")
    } else {
        PathBuf::from("/etc/hosts")
    }
}

fn read_hosts_or_empty() -> String {
    std::fs::read_to_string(hosts_path()).unwrap_or_default()
}

async fn compute(
    app: Option<&AppHandle>,
    shared: &SharedState,
    opts: &UpdateOpts,
) -> CoreResult<(BlockPlan, Vec<ProbeRow>, Mode, Vec<String>)> {
    let config = shared.config.read().clone();
    let mode = opts.mode.unwrap_or(config.mode);
    let mut domains = if let Some(selected) = &opts.domains {
        selected.clone()
    } else {
        domain_list(&config)
    };
    domains.retain(|domain| !config.domains.exclude.iter().any(|item| item == domain));

    if let Some(app) = app {
        emit(
            app,
            "update://stage",
            StagePayload {
                stage: "fetch".to_string(),
                total: domains.len(),
                done: 0,
            },
        );
    }

    let fetched = fetch_candidates(&domains, &config).await;
    if fetched.ok_sources == 0 {
        return Err(CoreError::NetworkUnreachable);
    }

    if let Some(app) = app {
        emit(
            app,
            "update://stage",
            StagePayload {
                stage: "fetch".to_string(),
                total: domains.len(),
                done: domains.len(),
            },
        );
        emit(
            app,
            "update://stage",
            StagePayload {
                stage: "probe".to_string(),
                total: fetched.candidates.len(),
                done: 0,
            },
        );
    }

    let rows = probe_all(fetched.candidates, &config.probe, &shared.cache).await;
    if let Some(app) = app {
        for row in &rows {
            emit(app, "update://row", row.clone());
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        emit(
            app,
            "update://stage",
            StagePayload {
                stage: "probe".to_string(),
                total: rows.len(),
                done: rows.len(),
            },
        );
    }

    if !rows.iter().any(|row| row.ok) {
        return Err(CoreError::NoUsableIp);
    }

    if let Some(app) = app {
        emit(
            app,
            "update://stage",
            StagePayload {
                stage: "plan".to_string(),
                total: 1,
                done: 0,
            },
        );
    }

    let timestamp = Utc::now().to_rfc3339();
    let plan = planner::plan(
        &rows,
        &read_hosts_or_empty(),
        &timestamp,
        fetched.warnings.clone(),
    )?;

    if let Some(app) = app {
        emit(
            app,
            "update://stage",
            StagePayload {
                stage: "plan".to_string(),
                total: 1,
                done: 1,
            },
        );
    }

    Ok((plan, rows, mode, fetched.warnings))
}

async fn run_update(
    app: AppHandle,
    shared: SharedState,
    running: Arc<Mutex<Option<JoinHandle<()>>>>,
    cancel: Arc<AtomicBool>,
    opts: UpdateOpts,
) {
    let result = execute_update(&app, &shared, &cancel, opts).await;
    if let Err(error) = result {
        emit(&app, "update://error", error.payload());
    }
    *running.lock().await = None;
}

async fn execute_update(
    app: &AppHandle,
    shared: &SharedState,
    cancel: &AtomicBool,
    opts: UpdateOpts,
) -> CoreResult<()> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(());
    }
    let started = Instant::now();
    let started_at = Utc::now().to_rfc3339();
    let (plan, rows, mode, _warnings) = compute(Some(app), shared, &opts).await?;
    if cancel.load(Ordering::Relaxed) {
        return Ok(());
    }

    if opts.dry_run {
        let report = UpdateReport {
            started_at,
            finished_at: Utc::now().to_rfc3339(),
            mode,
            domains_total: rows.len() as u32,
            domains_written: 0,
            candidates_probed: rows.len() as u32,
            usable: rows.iter().filter(|row| row.ok).count() as u32,
            duration_ms: started.elapsed().as_millis() as u64,
            backup_name: None,
            warnings: plan.warnings.clone(),
            timed_out: false,
        };
        emit(app, "update://done", &report);
        return Ok(());
    }

    emit(
        app,
        "update://stage",
        StagePayload {
            stage: "write".to_string(),
            total: 1,
            done: 0,
        },
    );

    let mode_name = match mode {
        Mode::Mirror => "mirror",
        Mode::Probe => "probe",
    };
    let applied: HelperResult = helper::apply(app, &plan.block, mode_name, false).await?;
    if cancel.load(Ordering::Relaxed) {
        return Ok(());
    }

    emit(
        app,
        "update://stage",
        StagePayload {
            stage: "write".to_string(),
            total: 1,
            done: 1,
        },
    );

    let report = UpdateReport {
        started_at,
        finished_at: Utc::now().to_rfc3339(),
        mode,
        domains_total: rows.len() as u32,
        domains_written: applied.domains_written.unwrap_or(plan.count as u32),
        candidates_probed: rows.len() as u32,
        usable: rows.iter().filter(|row| row.ok).count() as u32,
        duration_ms: started.elapsed().as_millis() as u64,
        backup_name: applied.backup_name,
        warnings: plan.warnings,
        timed_out: false,
    };
    *shared.last_report.write() = Some(report.clone());
    emit(
        app,
        "update://stage",
        StagePayload {
            stage: "done".to_string(),
            total: 1,
            done: 1,
        },
    );
    emit(app, "update://done", &report);
    Ok(())
}

#[tauri::command]
pub async fn get_state(state: State<'_, AppState>) -> Result<AppStateView, ErrorPayload> {
    let (config, last_report) = {
        let config = state.shared.config.read().clone();
        let last_report = state.shared.last_report.read().clone();
        (config, last_report)
    };
    let running = state.running.lock().await.is_some();
    Ok(AppStateView {
        read_only: config.schema_version > SUPPORTED_SCHEMA,
        config,
        last_report,
        running,
        schedule_installed: helper::schedule_installed(),
        data_dir: state.shared.data_dir.to_string_lossy().to_string(),
    })
}

#[tauri::command]
pub async fn save_config(
    app: AppHandle,
    config: Config,
    state: State<'_, AppState>,
) -> Result<Config, ErrorPayload> {
    let previous_autostart = state.shared.config.read().ui.autostart;
    let normalized = save(&state.shared.data_dir, &config).map_err(|error| error.payload())?;
    *state.shared.config.write() = normalized.clone();

    if normalized.ui.autostart != previous_autostart {
        apply_autostart(&app, normalized.ui.autostart)?;
    }
    Ok(normalized)
}

fn apply_autostart(app: &AppHandle, enabled: bool) -> Result<(), ErrorPayload> {
    use tauri_plugin_autostart::ManagerExt;

    let manager = app.autolaunch();
    let result = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    result.map_err(|error| ErrorPayload::new("E9001", format!("开机启动设置失败: {error}"), None))
}

#[tauri::command]
pub async fn start_update(
    app: AppHandle,
    state: State<'_, AppState>,
    opts: UpdateOpts,
) -> Result<(), ErrorPayload> {
    let mut running = state.running.lock().await;
    if running.is_some() {
        return Err(ErrorPayload::new("E9001", "已有更新任务正在运行", None));
    }
    state.cancel_requested.store(false, Ordering::Relaxed);
    let task = tokio::spawn(run_update(
        app,
        state.shared.clone(),
        state.running.clone(),
        state.cancel_requested.clone(),
        opts,
    ));
    *running = Some(task);
    Ok(())
}

#[tauri::command]
pub async fn cancel_update(state: State<'_, AppState>) -> Result<bool, ErrorPayload> {
    let mut running = state.running.lock().await;
    match running.take() {
        Some(task) => {
            state.cancel_requested.store(true, Ordering::Relaxed);
            task.abort();
            Ok(true)
        }
        None => Ok(false),
    }
}

#[tauri::command]
pub async fn preview_block(
    state: State<'_, AppState>,
    opts: UpdateOpts,
) -> Result<Preview, ErrorPayload> {
    let (plan, _, _, _) = compute(None, &state.shared, &opts)
        .await
        .map_err(|error| error.payload())?;
    Ok(Preview {
        block: plan.block,
        count: plan.count,
        added: plan.added,
        modified: plan.modified,
        removed: plan.removed,
        warnings: plan.warnings,
    })
}

#[tauri::command]
pub async fn probe_domains(
    state: State<'_, AppState>,
    domains: Vec<String>,
) -> Result<Vec<ProbeRow>, ErrorPayload> {
    let mut config = state.shared.config.read().clone();
    config.domains.exclude = CORE_DOMAINS.iter().map(|item| item.to_string()).collect();
    config.domains.extra = domains.clone();
    let temporary = SharedState {
        config: Arc::new(parking_lot::RwLock::new(config)),
        ..state.shared.clone()
    };
    let opts = UpdateOpts {
        mode: Some(Mode::Probe),
        ..Default::default()
    };
    let (_, rows, _, _) = compute(None, &temporary, &opts)
        .await
        .map_err(|error| error.payload())?;
    Ok(rows
        .into_iter()
        .filter(|row| domains.contains(&row.domain))
        .collect())
}

#[tauri::command]
pub async fn apply_schedule(app: AppHandle, intent: ScheduleIntent) -> Result<(), ErrorPayload> {
    let args = crate::scheduler::helper_args(&intent);
    helper::schedule(&app, &args)
        .await
        .map_err(|error| error.payload())?;
    let path = f2gh_core::config::data_dir().join("schedule.json");
    let body = serde_json::json!({ "installed": intent.enabled, "intervalMinutes": intent.interval_minutes });
    std::fs::write(path, body.to_string())
        .map_err(|error| ErrorPayload::new("E1005", error.to_string(), None))?;
    Ok(())
}

#[tauri::command]
pub async fn restore_backup(app: AppHandle) -> Result<RestoreResult, ErrorPayload> {
    let result = helper::restore(&app)
        .await
        .map_err(|error| error.payload())?;
    Ok(RestoreResult {
        ok: result.ok,
        message: result
            .message
            .unwrap_or_else(|| "已恢复最近备份".to_string()),
    })
}

#[tauri::command]
pub async fn list_backups() -> Result<Vec<BackupInfo>, ErrorPayload> {
    let dir = backup_dir(&f2gh_core::config::data_dir());
    let mut result = Vec::new();
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(_) => return Ok(result),
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("hosts.") && name != "hosts.last" {
            continue;
        }
        let metadata = match entry.metadata() {
            Ok(metadata) => metadata,
            Err(_) => continue,
        };
        let modified_at = metadata
            .modified()
            .ok()
            .map(|time| chrono::DateTime::<chrono::Utc>::from(time).to_rfc3339())
            .unwrap_or_default();
        result.push(BackupInfo {
            name,
            size: metadata.len(),
            modified_at,
            is_last: false,
        });
    }
    result.sort_by(|left, right| right.name.cmp(&left.name));
    if let Some(last) = result.iter_mut().find(|item| item.name == "hosts.last") {
        last.is_last = true;
    }
    Ok(result)
}

#[tauri::command]
pub async fn open_path(target: OpenTarget) -> Result<(), ErrorPayload> {
    let path: PathBuf = match target {
        OpenTarget::LogDir => f2gh_core::config::data_dir().join("logs"),
        OpenTarget::ConfigDir => f2gh_core::config::data_dir(),
        OpenTarget::HostsDir => hosts_path()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("/")),
        OpenTarget::AppDir => std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf))
            .unwrap_or_else(|| PathBuf::from(".")),
    };
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program)
        .arg(&path)
        .spawn()
        .map_err(|error| ErrorPayload::new("E9001", format!("无法打开目录: {error}"), None))?;
    Ok(())
}

#[tauri::command]
pub async fn get_diagnostics(app: AppHandle) -> Result<Diagnostics, ErrorPayload> {
    let data_dir = f2gh_core::config::data_dir();
    Ok(Diagnostics {
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        core_version: f2gh_core::VERSION.to_string(),
        helper_version: helper::version(&app),
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        webview_version: "system-webview".to_string(),
        schedule_installed: helper::schedule_installed(),
        helper_available: helper::helper_available(&app),
        log_dir: data_dir.join("logs").to_string_lossy().to_string(),
        config_dir: data_dir.to_string_lossy().to_string(),
    })
}
