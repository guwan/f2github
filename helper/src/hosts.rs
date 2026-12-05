use f2gh_core::config::{backup_dir, Config};
use f2gh_core::error::{CoreError, CoreResult};
use f2gh_core::hosts as block;
use std::fs;
use std::path::{Path, PathBuf};

pub struct WriteOutcome {
    pub backup_name: Option<String>,
    pub warnings: Vec<String>,
}

/// 目标路径硬编码；Helper 不接受任何来自命令行的文件路径。
pub fn hosts_path() -> PathBuf {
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

fn timestamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

fn backup(original: &str, data_dir: &Path, keep: u32) -> CoreResult<String> {
    let dir = backup_dir(data_dir);
    fs::create_dir_all(&dir).map_err(|error| CoreError::HostsLocked(error.to_string()))?;
    let name = format!("hosts.{}", timestamp());
    fs::write(dir.join(&name), original)
        .map_err(|error| CoreError::HostsLocked(error.to_string()))?;
    fs::write(dir.join("hosts.last"), original)
        .map_err(|error| CoreError::HostsLocked(error.to_string()))?;

    let mut others: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|error| CoreError::HostsLocked(error.to_string()))?
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with("hosts.") && name != "hosts.last" {
                Some(entry.path())
            } else {
                None
            }
        })
        .collect();
    others.sort_by(|left, right| right.cmp(left));
    for stale in others.into_iter().skip(keep.max(1) as usize) {
        let _ = fs::remove_file(stale);
    }
    Ok(name)
}

/// 备份 -> 临时文件 -> fsync -> rename -> 校验；锁文件时退化为复制并记 warning。
fn write_atomic(path: &Path, content: &str) -> CoreResult<Vec<String>> {
    let mut warnings = Vec::new();
    let tmp = path.with_extension("f2gh.tmp");
    fs::write(&tmp, content).map_err(|error| CoreError::HostsLocked(error.to_string()))?;
    fs::File::open(&tmp)
        .and_then(|file| file.sync_all())
        .map_err(|error| CoreError::HostsLocked(error.to_string()))?;

    if fs::rename(&tmp, path).is_err() {
        warnings.push("rename 失败，已退化为复制写入（hosts 可能被其他程序占用）".to_string());
        fs::copy(&tmp, path).map_err(|error| CoreError::HostsLocked(error.to_string()))?;
        fs::File::open(path)
            .and_then(|file| file.set_len(content.len() as u64))
            .map_err(|error| CoreError::HostsLocked(error.to_string()))?;
        let _ = fs::remove_file(&tmp);
    }

    let written = fs::read(path).map_err(|error| CoreError::HostsLocked(error.to_string()))?;
    if written.len() != content.len() {
        return Err(CoreError::HostsLocked("写入后文件大小校验失败".to_string()));
    }
    if !String::from_utf8_lossy(&written).contains(block::START_PREFIX) {
        return Err(CoreError::HostsLocked(
            "写入后未找到 f2github 块".to_string(),
        ));
    }
    Ok(warnings)
}

fn flush_dns() -> Vec<String> {
    let mut warnings = Vec::new();
    let commands: Vec<(&str, Vec<&str>)> = if cfg!(target_os = "windows") {
        vec![("ipconfig", vec!["/flushdns"])]
    } else if cfg!(target_os = "macos") {
        vec![
            ("dscacheutil", vec!["-flushcache"]),
            ("killall", vec!["-HUP", "mDNSResponder"]),
        ]
    } else {
        vec![
            ("resolvectl", vec!["flush-caches"]),
            ("nscd", vec!["-R"]),
            ("systemctl", vec!["restart", "systemd-resolved"]),
        ]
    };
    for (program, args) in commands {
        if std::process::Command::new(program)
            .args(args)
            .status()
            .is_ok()
        {
            return warnings;
        }
    }
    warnings.push("DNS 缓存刷新命令均失败，请手动刷新或重启网络服务".to_string());
    warnings
}

pub fn apply(
    block_text: &str,
    config: &Config,
    data_dir: &Path,
    dry_run: bool,
) -> CoreResult<(WriteOutcome, usize)> {
    let path = hosts_path();
    let original =
        fs::read_to_string(&path).map_err(|error| CoreError::HostsLocked(error.to_string()))?;
    let content = block::apply_block(&original, block_text, config.hosts.cleanup_foreign)?;
    let count = block::parse_entries(&content).len();

    if dry_run {
        return Ok((
            WriteOutcome {
                backup_name: None,
                warnings: vec!["dry-run：未写入文件".to_string()],
            },
            count,
        ));
    }

    let backup_name = backup(&original, data_dir, config.hosts.backup_keep)?;
    let mut warnings = write_atomic(&path, &content)?;
    warnings.extend(flush_dns());
    Ok((
        WriteOutcome {
            backup_name: Some(backup_name),
            warnings,
        },
        count,
    ))
}

pub fn restore(data_dir: &Path) -> CoreResult<String> {
    let last = backup_dir(data_dir).join("hosts.last");
    let content = fs::read_to_string(&last)
        .map_err(|_| CoreError::HostsLocked("无备份：hosts.last 不存在".to_string()))?;
    write_atomic(&hosts_path(), &content)?;
    flush_dns();
    Ok("已恢复最近备份".to_string())
}
