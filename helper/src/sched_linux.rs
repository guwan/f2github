use f2gh_core::error::{CoreError, CoreResult};
use std::fs;
use std::path::Path;

const SERVICE: &str = include_str!("../../packaging/linux/f2github-update.service");
const TIMER: &str = include_str!("../../packaging/linux/f2github-update.timer");

fn unit_dir() -> &'static Path {
    Path::new("/etc/systemd/system")
}

pub fn install(interval_minutes: u32, _logon: bool, _delay_sec: u64) -> CoreResult<()> {
    let exe = std::env::current_exe()
        .map(|path| path.to_string_lossy().to_string())
        .map_err(|error| CoreError::ScheduleFailed(error.to_string()))?;
    let service = SERVICE.replace("__HELPER_PATH__", &exe);
    let seconds = (interval_minutes.max(5) * 60).to_string();
    let timer = TIMER.replace("__INTERVAL_SEC__", &seconds);

    fs::write(unit_dir().join("f2github-update.service"), service)
        .map_err(|error| CoreError::ScheduleFailed(error.to_string()))?;
    fs::write(unit_dir().join("f2github-update.timer"), timer)
        .map_err(|error| CoreError::ScheduleFailed(error.to_string()))?;

    for args in [
        vec!["daemon-reload"],
        vec!["enable", "--now", "f2github-update.timer"],
    ] {
        let output = std::process::Command::new("systemctl")
            .args(&args)
            .output()
            .map_err(|error| CoreError::ScheduleFailed(error.to_string()))?;
        if !output.status.success() {
            return Err(CoreError::ScheduleFailed(
                String::from_utf8_lossy(&output.stderr).to_string(),
            ));
        }
    }
    Ok(())
}

pub fn remove() -> CoreResult<()> {
    let _ = std::process::Command::new("systemctl")
        .args(["disable", "--now", "f2github-update.timer"])
        .status();
    let _ = fs::remove_file(unit_dir().join("f2github-update.timer"));
    let _ = fs::remove_file(unit_dir().join("f2github-update.service"));
    let _ = std::process::Command::new("systemctl")
        .arg("daemon-reload")
        .status();
    Ok(())
}
