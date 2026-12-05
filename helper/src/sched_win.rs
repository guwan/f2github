use f2gh_core::error::{CoreError, CoreResult};
use std::process::Command;

fn executable() -> CoreResult<String> {
    std::env::current_exe()
        .map(|path| path.to_string_lossy().to_string())
        .map_err(|error| CoreError::ScheduleFailed(error.to_string()))
}

fn run(args: &[&str]) -> CoreResult<()> {
    let output = Command::new("schtasks")
        .args(args)
        .output()
        .map_err(|error| CoreError::ScheduleFailed(error.to_string()))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(CoreError::ScheduleFailed(
            String::from_utf8_lossy(&output.stderr).to_string(),
        ))
    }
}

pub fn install(interval_minutes: u32, logon: bool, delay_sec: u64) -> CoreResult<()> {
    let exe = executable()?;
    // /TR 内层引号必须转义为 \"；否则路径含空格时任务创建失败。
    let update_command = format!("\"\\\"{exe}\\\" apply --quiet --mode probe\"");
    run(&[
        "/Create",
        "/F",
        "/TN",
        "f2github\\update",
        "/TR",
        &update_command,
        "/SC",
        "MINUTE",
        "/MO",
        &interval_minutes.to_string(),
        "/RL",
        "HIGHEST",
    ])?;

    if logon {
        let logon_command =
            format!("\"\\\"{exe}\\\" apply --quiet --mode probe --delay {delay_sec}\"");
        run(&[
            "/Create",
            "/F",
            "/TN",
            "f2github\\logon",
            "/TR",
            &logon_command,
            "/SC",
            "ONLOGON",
            "/RL",
            "HIGHEST",
        ])?;
    }
    Ok(())
}

pub fn remove() -> CoreResult<()> {
    for name in ["f2github\\update", "f2github\\logon"] {
        let _ = run(&["/Delete", "/F", "/TN", name]);
    }
    Ok(())
}
