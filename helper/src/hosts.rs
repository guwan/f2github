use f2gh_core::config::{backup_dir, Config};
use f2gh_core::error::{CoreError, CoreResult};
use f2gh_core::hosts as block;
use std::fs;
use std::io::Write;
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

fn locked(error: impl std::fmt::Display, op: &str, path: &Path) -> CoreError {
    CoreError::HostsLocked(format!("{op} {}: {}", path.display(), error))
}

#[cfg(windows)]
fn clear_readonly(path: &Path) -> CoreResult<u32> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileAttributesW, SetFileAttributesW, FILE_ATTRIBUTE_READONLY,
    };

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let attrs = unsafe { GetFileAttributesW(wide.as_ptr()) };
    if attrs == u32::MAX {
        return Err(locked(
            std::io::Error::last_os_error(),
            "读取文件属性失败",
            path,
        ));
    }
    if attrs & FILE_ATTRIBUTE_READONLY != 0 {
        let cleared = attrs & !FILE_ATTRIBUTE_READONLY;
        if unsafe { SetFileAttributesW(wide.as_ptr(), cleared) } == 0 {
            return Err(locked(
                std::io::Error::last_os_error(),
                "清除只读属性失败",
                path,
            ));
        }
    }
    Ok(attrs)
}

#[cfg(windows)]
fn restore_attributes(path: &Path, attrs: u32) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::SetFileAttributesW;

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        SetFileAttributesW(wide.as_ptr(), attrs);
    }
}

#[cfg(not(windows))]
fn clear_readonly(_path: &Path) -> CoreResult<u32> {
    Ok(0)
}

#[cfg(not(windows))]
fn restore_attributes(_path: &Path, _attrs: u32) {}

fn timestamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

/// 每次写入使用唯一临时文件，避免旧临时文件被占用或并发写入互相覆盖。
fn temp_path(path: &Path) -> PathBuf {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!("{name}.f2gh.{}.{}.tmp", std::process::id(), stamp))
}

fn backup(original: &[u8], data_dir: &Path, keep: u32) -> CoreResult<String> {
    let dir = backup_dir(data_dir);
    fs::create_dir_all(&dir).map_err(|error| locked(error, "创建备份目录失败", &dir))?;
    let name = format!("hosts.{}", timestamp());
    let current = dir.join(&name);
    fs::write(&current, original).map_err(|error| locked(error, "写入备份失败", &current))?;
    let last = dir.join("hosts.last");
    fs::write(&last, original).map_err(|error| locked(error, "写入最近备份失败", &last))?;

    let mut others: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|error| locked(error, "读取备份目录失败", &dir))?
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
/// `expect_block` 仅用于更新路径；恢复路径允许写回不含 f2github 块的原始内容。
fn write_atomic(path: &Path, content: &[u8], expect_block: bool) -> CoreResult<Vec<String>> {
    let mut warnings = Vec::new();
    let tmp = temp_path(path);
    let mut temp_file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|error| locked(error, "创建临时文件失败", &tmp))?;
    temp_file
        .write_all(content)
        .map_err(|error| locked(error, "写入临时文件失败", &tmp))?;
    temp_file
        .sync_all()
        .map_err(|error| locked(error, "同步临时文件失败", &tmp))?;
    drop(temp_file);

    if fs::rename(&tmp, path).is_err() {
        warnings.push("系统不允许直接替换，已改用复制写入".to_string());
        let attrs = clear_readonly(path)?;
        let copy_result = (|| -> CoreResult<()> {
            fs::copy(&tmp, path).map_err(|error| locked(error, "写入 hosts 失败", path))?;
            let file = fs::OpenOptions::new()
                .write(true)
                .open(path)
                .map_err(|error| locked(error, "打开 hosts 失败", path))?;
            file.set_len(content.len() as u64)
                .map_err(|error| locked(error, "调整 hosts 长度失败", path))?;
            Ok(())
        })();
        restore_attributes(path, attrs);
        if copy_result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        copy_result?;
        let _ = fs::remove_file(&tmp);
    }

    let written = fs::read(path).map_err(|error| locked(error, "读取 hosts 校验失败", path))?;
    if written.as_slice() != content {
        return Err(CoreError::HostsLocked("写入后内容校验失败".to_string()));
    }
    if expect_block && !String::from_utf8_lossy(&written).contains(block::START_PREFIX) {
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
    let original = fs::read(&path).map_err(|error| locked(error, "读取 hosts 失败", &path))?;
    let content = block::apply_block_bytes(&original, block_text, config.hosts.cleanup_foreign)?;
    let count = block::parse_entries(block_text).len();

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
    let mut warnings = write_atomic(&path, &content, true)?;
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
    let content = fs::read(&last).map_err(|error| {
        locked(
            format!("{error}；请先执行一次更新生成备份"),
            "读取最近备份失败",
            &last,
        )
    })?;
    write_atomic(&hosts_path(), &content, false)?;
    flush_dns();
    Ok("已恢复最近备份".to_string())
}
