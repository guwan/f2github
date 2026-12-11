use crate::error::{CoreError, CoreResult};
use crate::types::Mode;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub const SUPPORTED_SCHEMA: i32 = 1;

fn dc() -> usize {
    8
}
fn pdc() -> usize {
    6
}
fn tcp() -> u64 {
    2000
}
fn tls() -> u64 {
    2500
}
fn http() -> u64 {
    1500
}
fn attempts() -> u32 {
    2
}
fn sweep() -> u64 {
    60
}
fn ttl() -> u64 {
    300
}
fn mirror() -> String {
    "https://raw.hellogithub.com/hosts".to_string()
}
fn doh() -> Vec<String> {
    vec![
        "https://doh.pub/dns-query".to_string(),
        "https://dns.alidns.com/resolve".to_string(),
        "https://doh.360.cn/resolve".to_string(),
    ]
}
fn interval() -> u32 {
    720
}
fn delay() -> u64 {
    60
}
fn keep() -> u32 {
    10
}
fn locale() -> String {
    "zh-CN".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeSettings {
    #[serde(default = "dc", alias = "domain_concurrency")]
    pub domain_concurrency: usize,
    #[serde(default = "pdc", alias = "per_domain_concurrency")]
    pub per_domain_concurrency: usize,
    #[serde(default = "tcp", alias = "tcp_timeout_ms")]
    pub tcp_timeout_ms: u64,
    #[serde(default = "tls", alias = "tls_timeout_ms")]
    pub tls_timeout_ms: u64,
    #[serde(default = "http", alias = "http_timeout_ms")]
    pub http_timeout_ms: u64,
    #[serde(default = "attempts")]
    pub attempts: u32,
    #[serde(default = "sweep", alias = "sweep_throttle_sec")]
    pub sweep_throttle_sec: u64,
    #[serde(default = "ttl", alias = "failure_ttl_sec")]
    pub failure_ttl_sec: u64,
    #[serde(default = "doh", alias = "doh_providers")]
    pub doh_providers: Vec<String>,
}

impl Default for ProbeSettings {
    fn default() -> Self {
        Self {
            domain_concurrency: dc(),
            per_domain_concurrency: pdc(),
            tcp_timeout_ms: tcp(),
            tls_timeout_ms: tls(),
            http_timeout_ms: http(),
            attempts: attempts(),
            sweep_throttle_sec: sweep(),
            failure_ttl_sec: ttl(),
            doh_providers: doh(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainsConfig {
    #[serde(default)]
    pub extra: Vec<String>,
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "interval", alias = "interval_minutes")]
    pub interval_minutes: u32,
    #[serde(default, alias = "run_at_logon")]
    pub run_at_logon: bool,
    #[serde(default = "delay", alias = "logon_delay_sec")]
    pub logon_delay_sec: u64,
}

impl Default for ScheduleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            interval_minutes: interval(),
            run_at_logon: true,
            logon_delay_sec: delay(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostsConfig {
    #[serde(default, alias = "cleanup_foreign")]
    pub cleanup_foreign: bool,
    #[serde(default = "keep", alias = "backup_keep")]
    pub backup_keep: u32,
}

impl Default for HostsConfig {
    fn default() -> Self {
        Self {
            cleanup_foreign: false,
            backup_keep: keep(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiConfig {
    #[serde(default, alias = "start_minimized")]
    pub start_minimized: bool,
    #[serde(default = "default_true", alias = "close_to_tray")]
    pub close_to_tray: bool,
    #[serde(default, alias = "autostart")]
    pub autostart: bool,
    #[serde(default, alias = "auto_check_update")]
    pub auto_check_update: bool,
    #[serde(default = "locale")]
    pub locale: String,
}

fn default_true() -> bool {
    true
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            start_minimized: false,
            close_to_tray: true,
            autostart: false,
            auto_check_update: false,
            locale: locale(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    #[serde(default = "schema", alias = "schema_version")]
    pub schema_version: i32,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default = "mirror", alias = "mirror_url")]
    pub mirror_url: String,
    #[serde(default)]
    pub probe: ProbeSettings,
    #[serde(default)]
    pub domains: DomainsConfig,
    #[serde(default)]
    pub schedule: ScheduleConfig,
    #[serde(default)]
    pub hosts: HostsConfig,
    #[serde(default)]
    pub ui: UiConfig,
    /// 未知字段原样保留，方便降级兼容。
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

fn schema() -> i32 {
    SUPPORTED_SCHEMA
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: SUPPORTED_SCHEMA,
            mode: Mode::Probe,
            mirror_url: mirror(),
            probe: ProbeSettings::default(),
            domains: DomainsConfig::default(),
            schedule: ScheduleConfig::default(),
            hosts: HostsConfig::default(),
            ui: UiConfig::default(),
            extra: HashMap::new(),
        }
    }
}

impl Config {
    /// 越界字段回落默认值，返回规范化结果与提示。
    pub fn sanitized(mut self) -> (Self, Vec<String>) {
        let mut warnings = Vec::new();
        let clamp =
            |value: &mut u64, min: u64, max: u64, name: &str, warnings: &mut Vec<String>| {
                if *value < min || *value > max {
                    warnings.push(format!("{name} 超出范围，已回落为 {min}"));
                    *value = min;
                }
            };

        if !(5..=1440).contains(&self.schedule.interval_minutes) {
            warnings.push("intervalMinutes 超出 [5,1440]，已回落为 60".to_string());
            self.schedule.interval_minutes = 60;
        }
        if !(1..=3).contains(&self.probe.attempts) {
            warnings.push("attempts 超出 [1,3]，已回落为 2".to_string());
            self.probe.attempts = 2;
        }
        if self.probe.domain_concurrency == 0 || self.probe.domain_concurrency > 32 {
            self.probe.domain_concurrency = dc();
        }
        if self.probe.per_domain_concurrency == 0 || self.probe.per_domain_concurrency > 16 {
            self.probe.per_domain_concurrency = pdc();
        }
        clamp(
            &mut self.probe.tcp_timeout_ms,
            100,
            30_000,
            "tcpTimeoutMs",
            &mut warnings,
        );
        clamp(
            &mut self.probe.tls_timeout_ms,
            100,
            30_000,
            "tlsTimeoutMs",
            &mut warnings,
        );
        clamp(
            &mut self.probe.http_timeout_ms,
            100,
            30_000,
            "httpTimeoutMs",
            &mut warnings,
        );
        if self.probe.sweep_throttle_sec < sweep() {
            self.probe.sweep_throttle_sec = sweep();
        }
        if self.probe.failure_ttl_sec == 0 {
            self.probe.failure_ttl_sec = ttl();
        }
        if self.hosts.backup_keep == 0 || self.hosts.backup_keep > 50 {
            self.hosts.backup_keep = keep();
        }
        if !matches!(self.ui.locale.as_str(), "zh-CN" | "en-US") {
            self.ui.locale = locale();
        }
        (self, warnings)
    }
}

#[derive(Debug, Clone)]
pub struct LoadedConfig {
    pub config: Config,
    pub warnings: Vec<String>,
    pub read_only: bool,
}

pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .or_else(|| env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn data_dir() -> PathBuf {
    if cfg!(target_os = "windows") {
        env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join("AppData").join("Roaming"))
            .join("f2github")
    } else if cfg!(target_os = "macos") {
        home_dir()
            .join("Library")
            .join("Application Support")
            .join("f2github")
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home_dir().join(".config"))
            .join("f2github")
    }
}

pub fn backup_dir(dir: &Path) -> PathBuf {
    dir.join("backup")
}

pub fn load(dir: &Path) -> LoadedConfig {
    let path = dir.join("config.json");
    if !path.exists() {
        let config = Config::default();
        if save(dir, &config).is_err() {
            return LoadedConfig {
                config,
                warnings: vec!["无法创建默认配置文件".to_string()],
                read_only: true,
            };
        }
        return LoadedConfig {
            config,
            warnings: Vec::new(),
            read_only: false,
        };
    }

    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(_) => {
            return LoadedConfig {
                config: Config::default(),
                warnings: vec!["配置文件无法读取，已使用默认配置".to_string()],
                read_only: true,
            }
        }
    };

    match serde_json::from_str::<Config>(&text) {
        Ok(config) => {
            let read_only = config.schema_version > SUPPORTED_SCHEMA;
            let (config, mut warnings) = config.sanitized();
            if read_only {
                warnings.push("E2002: 配置版本高于程序支持，当前只读".to_string());
            }
            LoadedConfig {
                config,
                warnings,
                read_only,
            }
        }
        Err(error) => {
            let bak = dir.join("config.json.bak");
            let _ = fs::rename(&path, &bak);
            let config = Config::default();
            let _ = save(dir, &config);
            LoadedConfig {
                config,
                warnings: vec![format!(
                    "E2001: 配置解析失败，已备份为 config.json.bak ({error})"
                )],
                read_only: false,
            }
        }
    }
}

pub fn save(dir: &Path, config: &Config) -> CoreResult<Config> {
    fs::create_dir_all(dir).map_err(|error| CoreError::Internal(error.to_string()))?;
    let path = dir.join("config.json");
    let tmp = dir.join("config.json.tmp");
    let (normalized, _) = config.clone().sanitized();
    let json = serde_json::to_string_pretty(&normalized)
        .map_err(|error| CoreError::Internal(error.to_string()))?;
    fs::write(&tmp, json).map_err(|error| CoreError::Internal(error.to_string()))?;
    if fs::rename(&tmp, &path).is_err() {
        // Windows 上 rename 无法覆盖已存在的目标，退化为复制。
        fs::copy(&tmp, &path).map_err(|error| CoreError::Internal(error.to_string()))?;
        let _ = fs::remove_file(&tmp);
    }
    Ok(normalized)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_snake_case_is_accepted() {
        let json = r#"{"schema_version":1,"mirror_url":"https://example.test/hosts","schedule":{"interval_minutes":120}}"#;
        let config: Config = serde_json::from_str(json).unwrap();
        assert_eq!(config.mirror_url, "https://example.test/hosts");
        assert_eq!(config.schedule.interval_minutes, 120);
    }

    #[test]
    fn out_of_range_values_fall_back() {
        let mut config = Config::default();
        config.schedule.interval_minutes = 1;
        config.probe.attempts = 9;
        let (normalized, warnings) = config.sanitized();
        assert_eq!(normalized.schedule.interval_minutes, 60);
        assert_eq!(normalized.probe.attempts, 2);
        assert_eq!(warnings.len(), 2);
    }
}
