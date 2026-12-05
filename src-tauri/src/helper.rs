use base64::Engine;
use f2gh_core::config::data_dir;
use f2gh_core::error::{CoreError, CoreResult};
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tauri::{AppHandle, Manager};
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HelperResult {
    pub ok: bool,
    pub code: Option<String>,
    pub message: Option<String>,
    pub detail: Option<String>,
    pub backup_name: Option<String>,
    pub domains_written: Option<u32>,
    pub version: Option<String>,
}

fn from_code(code: Option<&str>, message: Option<String>, detail: Option<String>) -> CoreError {
    match code {
        Some("E1001") => CoreError::NetworkUnreachable,
        Some("E1002") => CoreError::NoUsableIp,
        Some("E1003") => CoreError::PermissionDenied,
        Some("E1004") => CoreError::HostsLocked(message.unwrap_or_default()),
        Some("E1005") => CoreError::ScheduleFailed(message.unwrap_or_default()),
        Some("E1006") => CoreError::HelperMissing,
        Some("E2001") => CoreError::ConfigCorrupt,
        Some("E2002") => CoreError::VersionMismatch,
        _ => CoreError::Internal(
            detail
                .or(message)
                .unwrap_or_else(|| "Helper 返回未知错误".to_string()),
        ),
    }
}

impl HelperResult {
    pub fn into_core(self) -> CoreResult<Self> {
        if self.ok {
            Ok(self)
        } else {
            Err(from_code(self.code.as_deref(), self.message, self.detail))
        }
    }
}

pub fn helper_path(app: &AppHandle) -> PathBuf {
    let binary = format!(
        "f2gh-helper-{}{}",
        env!("F2GH_TARGET"),
        if cfg!(windows) { ".exe" } else { "" }
    );
    if let Ok(dir) = app.path().resource_dir() {
        let path = dir.join("binaries").join(&binary);
        if path.exists() {
            return path;
        }
    }
    if cfg!(debug_assertions) {
        let dev = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/debug")
            .join(if cfg!(windows) {
                "f2gh-helper.exe"
            } else {
                "f2gh-helper"
            });
        if dev.exists() {
            return dev;
        }
    }
    PathBuf::from(if cfg!(windows) {
        "f2gh-helper.exe"
    } else {
        "f2gh-helper"
    })
}

pub fn helper_available(app: &AppHandle) -> bool {
    let path = helper_path(app);
    path.exists()
}

fn parse_output(stdout: &str) -> CoreResult<HelperResult> {
    stdout
        .lines()
        .rev()
        .find(|line| line.trim_start().starts_with('{'))
        .and_then(|line| serde_json::from_str::<HelperResult>(line).ok())
        .ok_or_else(|| CoreError::Internal(format!("Helper 未返回 JSON: {}", stdout.trim())))
}

fn read_last_run(data_dir: &Path) -> CoreResult<HelperResult> {
    let text = std::fs::read_to_string(data_dir.join("last-run.json"))
        .map_err(|error| CoreError::Internal(format!("无法读取 Helper 状态文件: {error}")))?;
    serde_json::from_str::<HelperResult>(&text)
        .map_err(|error| CoreError::Internal(format!("Helper 状态文件损坏: {error}")))
}

async fn run_direct(
    path: &Path,
    args: &[String],
    stdin_block: Option<&str>,
) -> CoreResult<HelperResult> {
    let mut command = tokio::process::Command::new(path);
    command
        .args(args)
        .stdin(if stdin_block.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = command.spawn().map_err(|_| CoreError::HelperMissing)?;
    if let (Some(block), Some(mut writer)) = (stdin_block, child.stdin.take()) {
        writer
            .write_all(block.as_bytes())
            .await
            .map_err(|error| CoreError::Internal(error.to_string()))?;
    }
    let output = child
        .wait_with_output()
        .await
        .map_err(|error| CoreError::Internal(error.to_string()))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    tracing::debug!(%stdout, "helper stdout");
    let result = parse_output(&stdout)?;
    result.into_core()
}

fn payload_arg(block: &str) -> [String; 2] {
    [
        "--payload".to_string(),
        base64::engine::general_purpose::STANDARD.encode(block.as_bytes()),
    ]
}

#[allow(dead_code)]
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(target_os = "windows")]
fn run_elevated(path: &Path, args: &[String]) -> CoreResult<()> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, WaitForSingleObject, INFINITE,
    };
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

    let verb: Vec<u16> = "runas\0".encode_utf16().collect();
    let file: Vec<u16> = path
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    let params: Vec<u16> = args
        .join(" ")
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();

    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file.as_ptr();
    info.lpParameters = params.as_ptr();
    info.nShow = SW_HIDE;

    let ok = unsafe { ShellExecuteExW(&mut info) };
    if ok == 0 {
        let error = unsafe { GetLastError() };
        if error == 1223 {
            return Err(CoreError::PermissionDenied);
        }
        return Err(CoreError::ScheduleFailed(format!(
            "ShellExecuteExW 失败: {error}"
        )));
    }

    let handle: HANDLE = info.hProcess;
    if !handle.is_null() {
        unsafe {
            WaitForSingleObject(handle, INFINITE);
            let mut code = 0u32;
            GetExitCodeProcess(handle, &mut code);
            CloseHandle(handle);
            if code != 0 {
                return Err(CoreError::Internal(format!("Helper 退出码 {code}")));
            }
        }
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
fn run_elevated(_path: &Path, _args: &[String]) -> CoreResult<()> {
    Err(CoreError::PermissionDenied)
}

#[cfg(target_os = "macos")]
fn run_privileged(
    path: &Path,
    args: &[String],
    stdin_block: Option<&str>,
) -> CoreResult<HelperResult> {
    if let Some(block) = stdin_block {
        let payload = payload_arg(block);
        let mut full = args.to_vec();
        full.extend_from_slice(&payload);
        let script = format!(
            "do shell script \"{} {} > /dev/null 2>&1\" with administrator privileges",
            shell_quote(&path.to_string_lossy()),
            full.join(" ")
        );
        let output = std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .output()
            .map_err(|error| CoreError::Internal(error.to_string()))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.contains("User canceled") {
                return Err(CoreError::PermissionDenied);
            }
            return Err(CoreError::ScheduleFailed(stderr.to_string()));
        }
    } else {
        let script = format!(
            "do shell script \"{} {} > /dev/null 2>&1\" with administrator privileges",
            shell_quote(&path.to_string_lossy()),
            args.join(" ")
        );
        let output = std::process::Command::new("osascript")
            .arg("-e")
            .arg(script)
            .output()
            .map_err(|error| CoreError::Internal(error.to_string()))?;
        if !output.status.success() {
            return Err(CoreError::PermissionDenied);
        }
    }
    read_last_run(&data_dir())
}

#[cfg(target_os = "linux")]
fn run_privileged(
    path: &Path,
    args: &[String],
    stdin_block: Option<&str>,
) -> CoreResult<HelperResult> {
    let mut command = std::process::Command::new("pkexec");
    command.arg(path).args(args);
    if stdin_block.is_some() {
        command.arg("--stdin");
    }
    let mut child = command
        .stdin(if stdin_block.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| CoreError::Internal(format!("pkexec 启动失败: {error}")))?;
    if let (Some(block), Some(mut writer)) = (stdin_block, child.stdin.take()) {
        use std::io::Write;
        writer
            .write_all(block.as_bytes())
            .map_err(|error| CoreError::Internal(error.to_string()))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| CoreError::Internal(error.to_string()))?;
    if output.status.code() == Some(126) || output.status.code() == Some(127) {
        return Err(CoreError::PermissionDenied);
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_output(&stdout)?.into_core()
}

pub async fn apply(
    app: &AppHandle,
    block: &str,
    mode: &str,
    dry_run: bool,
) -> CoreResult<HelperResult> {
    let path = helper_path(app);
    let mut args = vec![
        "apply".to_string(),
        "--mode".to_string(),
        mode.to_string(),
        "--quiet".to_string(),
    ];
    if dry_run {
        args.push("--dry-run".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        let payload = payload_arg(block);
        args.extend_from_slice(&payload);
        run_elevated(&path, &args)?;
        return read_last_run(&data_dir())?.into_core();
    }

    #[cfg(target_os = "macos")]
    {
        return run_privileged(&path, &args, Some(block));
    }

    #[cfg(target_os = "linux")]
    {
        return run_direct(&path, &args, Some(block)).await;
    }

    #[allow(unreachable_code)]
    run_direct(&path, &args, Some(block)).await
}

pub async fn restore(app: &AppHandle) -> CoreResult<HelperResult> {
    let path = helper_path(app);
    let args = vec!["restore".to_string(), "--quiet".to_string()];

    #[cfg(target_os = "windows")]
    {
        run_elevated(&path, &args)?;
        return read_last_run(&data_dir())?.into_core();
    }

    #[cfg(target_os = "macos")]
    {
        return run_privileged(&path, &args, None);
    }

    #[cfg(target_os = "linux")]
    {
        return run_direct(&path, &args, None).await;
    }

    #[allow(unreachable_code)]
    run_direct(&path, &args, None).await
}

pub async fn schedule(app: &AppHandle, args: &[String]) -> CoreResult<HelperResult> {
    let path = helper_path(app);

    #[cfg(target_os = "windows")]
    {
        run_elevated(&path, args)?;
        return read_last_run(&data_dir())?.into_core();
    }

    #[cfg(target_os = "macos")]
    {
        return run_privileged(&path, args, None);
    }

    #[cfg(target_os = "linux")]
    {
        return run_direct(&path, args, None).await;
    }

    #[allow(unreachable_code)]
    run_direct(&path, args, None).await
}

pub fn schedule_installed() -> bool {
    data_dir().join("schedule.json").exists()
}

pub fn version(app: &AppHandle) -> String {
    let path = helper_path(app);
    let output = std::process::Command::new(path).arg("version").output();
    match output {
        Ok(output) => parse_output(&String::from_utf8_lossy(&output.stdout))
            .ok()
            .and_then(|result| result.version)
            .unwrap_or_else(|| "unknown".to_string()),
        Err(_) => "unavailable".to_string(),
    }
}
