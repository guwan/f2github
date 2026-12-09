mod hosts;

#[cfg(target_os = "linux")]
mod sched_linux;
#[cfg(target_os = "macos")]
mod sched_mac;
#[cfg(target_os = "windows")]
mod sched_win;

use base64::Engine;
use chrono::Utc;
use f2gh_core::config::{data_dir, load, SUPPORTED_SCHEMA};
use f2gh_core::error::{CoreError, CoreResult};
use f2gh_core::prober::{probe_all, Cache};
use f2gh_core::{planner, resolver, VERSION};
use serde::Serialize;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::sync::OnceLock;

const USAGE: &str = "usage: f2gh-helper apply [--mode mirror|probe] [--quiet] [--dry-run] [--stdin|--payload <base64>] [--delay <sec>] [--result <path>]\n\
       f2gh-helper restore [--quiet]\n\
       f2gh-helper status\n\
       f2gh-helper schedule-install --interval <min> [--logon] [--delay <sec>]\n\
       f2gh-helper schedule-remove\n\
       f2gh-helper version";

static RESULT_PATH: OnceLock<PathBuf> = OnceLock::new();

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Output {
    ok: bool,
    code: Option<String>,
    message: Option<String>,
    detail: Option<String>,
    backup_name: Option<String>,
    domains_written: Option<u32>,
    block: Option<String>,
    warnings: Vec<String>,
    version: Option<String>,
    schedule_installed: Option<bool>,
}

impl Output {
    fn success() -> Self {
        Self {
            ok: true,
            code: None,
            message: None,
            detail: None,
            backup_name: None,
            domains_written: None,
            block: None,
            warnings: Vec::new(),
            version: None,
            schedule_installed: None,
        }
    }
}

fn finish(output: Output, exit_code: i32) -> ! {
    let json = serde_json::to_string(&output).unwrap_or_else(|_| "{\"ok\":false}".to_string());
    println!("{json}");
    let path = RESULT_PATH
        .get()
        .cloned()
        .unwrap_or_else(|| data_dir().join("last-run.json"));
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = fs::create_dir_all(parent);
        }
    }
    let _ = fs::write(path, &json);
    std::process::exit(exit_code);
}

#[tokio::main]
async fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(index) = args.iter().position(|arg| arg == "--result") {
        match args.get(index + 1) {
            Some(path) => {
                let _ = RESULT_PATH.set(PathBuf::from(path));
                args.drain(index..=index + 1);
            }
            None => {
                eprintln!("--result 缺少参数");
                std::process::exit(2);
            }
        }
    }
    match dispatch(&args).await {
        Ok(output) => finish(output, 0),
        Err(error) => {
            let detail = match &error {
                CoreError::HostsLocked(detail)
                | CoreError::ScheduleFailed(detail)
                | CoreError::Internal(detail) => Some(detail.clone()),
                _ => None,
            };
            finish(
                Output {
                    ok: false,
                    code: Some(error.code().to_string()),
                    message: Some(error.to_string()),
                    detail,
                    ..Output::success()
                },
                1,
            );
        }
    }
}

async fn dispatch(args: &[String]) -> CoreResult<Output> {
    match args.first().map(String::as_str) {
        Some("apply") => apply(args).await,
        Some("restore") => restore(args),
        Some("status") => status(),
        Some("schedule-install") => schedule_install(args),
        Some("schedule-remove") => schedule_remove(args),
        Some("version") => {
            let mut output = Output::success();
            output.version = Some(VERSION.to_string());
            Ok(output)
        }
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}

struct ApplyOpts {
    mode: String,
    dry_run: bool,
    stdin: bool,
    payload: Option<String>,
    delay_sec: u64,
    block: Option<String>,
}

fn parse_apply(args: &[String]) -> Result<ApplyOpts, String> {
    let mut opts = ApplyOpts {
        mode: "mirror".to_string(),
        dry_run: false,
        stdin: false,
        payload: None,
        delay_sec: 0,
        block: None,
    };
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--mode" => {
                index += 1;
                opts.mode = args.get(index).cloned().ok_or("--mode 缺少参数")?;
            }
            "--quiet" => {}
            "--dry-run" => opts.dry_run = true,
            "--stdin" => opts.stdin = true,
            "--delay" => {
                index += 1;
                opts.delay_sec = args
                    .get(index)
                    .and_then(|value| value.parse().ok())
                    .ok_or("--delay 需要非负整数")?;
            }
            "--payload" => {
                index += 1;
                opts.payload = Some(args.get(index).cloned().ok_or("--payload 缺少参数")?);
            }
            "--block" => {
                index += 1;
                opts.block = Some(args.get(index).cloned().ok_or("--block 缺少参数")?);
            }
            other => return Err(format!("未知参数: {other}")),
        }
        index += 1;
    }
    if !matches!(opts.mode.as_str(), "mirror" | "probe") {
        return Err("--mode 只接受 mirror 或 probe".to_string());
    }
    Ok(opts)
}

fn valid_config() -> CoreResult<f2gh_core::config::Config> {
    let loaded = load(&data_dir());
    for warning in loaded.warnings {
        eprintln!("{warning}");
    }
    if loaded.config.schema_version > SUPPORTED_SCHEMA {
        return Err(CoreError::VersionMismatch);
    }
    Ok(loaded.config)
}

async fn apply(args: &[String]) -> CoreResult<Output> {
    let opts = parse_apply(args).map_err(CoreError::Internal)?;
    if opts.delay_sec > 0 {
        tokio::time::sleep(std::time::Duration::from_secs(opts.delay_sec)).await;
    }

    let config = valid_config()?;
    let data = data_dir();
    let mut block_text = if let Some(payload) = &opts.payload {
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(payload)
            .map_err(|error| CoreError::Internal(format!("payload 解码失败: {error}")))?;
        String::from_utf8(bytes).map_err(|error| CoreError::Internal(error.to_string()))?
    } else if let Some(block) = &opts.block {
        block.clone()
    } else if opts.stdin {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|error| CoreError::Internal(error.to_string()))?;
        text
    } else {
        String::new()
    };

    // 定时路径不经过 UI：Helper 独立完成取 IP -> 探测 -> 生成块。
    if block_text.trim().is_empty() {
        let domains = resolver::domain_list(&config);
        let fetched = resolver::fetch_candidates(&domains, &config).await;
        if fetched.ok_sources == 0 {
            return Err(CoreError::NetworkUnreachable);
        }
        let rows = probe_all(fetched.candidates, &config.probe, &Cache::default()).await;
        if !rows.iter().any(|row| row.ok) {
            return Err(CoreError::NoUsableIp);
        }
        let existing = fs::read_to_string(hosts::hosts_path()).unwrap_or_default();
        let plan = planner::plan(&rows, &existing, &Utc::now().to_rfc3339(), fetched.warnings)?;
        block_text = plan.block;
    }

    let (outcome, count) = hosts::apply(&block_text, &config, &data, opts.dry_run)?;
    let mut output = Output::success();
    output.version = Some(VERSION.to_string());
    output.backup_name = outcome.backup_name;
    output.domains_written = Some(count as u32);
    output.warnings = outcome.warnings;
    if opts.dry_run {
        output.block = Some(block_text);
    }
    Ok(output)
}

fn restore(args: &[String]) -> CoreResult<Output> {
    for arg in args.iter().skip(1) {
        if arg != "--quiet" {
            return Err(CoreError::Internal(format!("未知参数: {arg}")));
        }
    }
    let message = hosts::restore(&data_dir())?;
    let mut output = Output::success();
    output.message = Some(message);
    output.version = Some(VERSION.to_string());
    Ok(output)
}

fn status() -> CoreResult<Output> {
    let text = fs::read(hosts::hosts_path())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .unwrap_or_default();
    let mut output = Output::success();
    output.version = Some(VERSION.to_string());
    output.schedule_installed = Some(data_dir().join("schedule.json").exists());
    output.message = Some(format!(
        "f2github 块: {}；条目数: {}",
        if f2gh_core::hosts::current_block(&text).is_some() {
            "存在"
        } else {
            "不存在"
        },
        f2gh_core::hosts::parse_entries(&text).len()
    ));
    Ok(output)
}

fn schedule_install(args: &[String]) -> CoreResult<Output> {
    let mut interval = 60u32;
    let mut logon = false;
    let mut delay = 60u64;
    let mut index = 1;
    while index < args.len() {
        match args[index].as_str() {
            "--interval" => {
                index += 1;
                interval = args
                    .get(index)
                    .and_then(|value| value.parse().ok())
                    .ok_or_else(|| {
                        CoreError::ScheduleFailed("--interval 需要 5-1440 的整数".to_string())
                    })?;
            }
            "--logon" => logon = true,
            "--delay" => {
                index += 1;
                delay = args
                    .get(index)
                    .and_then(|value| value.parse().ok())
                    .ok_or_else(|| CoreError::ScheduleFailed("--delay 需要非负整数".to_string()))?;
            }
            other => return Err(CoreError::Internal(format!("未知参数: {other}"))),
        }
        index += 1;
    }
    if !(5..=1440).contains(&interval) {
        return Err(CoreError::ScheduleFailed(
            "interval 超出 [5,1440]".to_string(),
        ));
    }

    #[cfg(target_os = "windows")]
    sched_win::install(interval, logon, delay)?;
    #[cfg(target_os = "macos")]
    sched_mac::install(interval, logon, delay)?;
    #[cfg(target_os = "linux")]
    sched_linux::install(interval, logon, delay)?;

    let mut output = Output::success();
    output.schedule_installed = Some(true);
    output.version = Some(VERSION.to_string());
    Ok(output)
}

fn schedule_remove(args: &[String]) -> CoreResult<Output> {
    if let Some(arg) = args.get(1) {
        return Err(CoreError::Internal(format!("未知参数: {arg}")));
    }
    #[cfg(target_os = "windows")]
    sched_win::remove()?;
    #[cfg(target_os = "macos")]
    sched_mac::remove()?;
    #[cfg(target_os = "linux")]
    sched_linux::remove()?;

    let mut output = Output::success();
    output.schedule_installed = Some(false);
    output.version = Some(VERSION.to_string());
    Ok(output)
}
