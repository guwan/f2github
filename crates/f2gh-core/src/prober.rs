use crate::config::ProbeSettings;
use crate::types::{Candidate, ProbeRow};
use parking_lot::{Mutex, RwLock};
use reqwest::{ClientBuilder, Method};
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;

const BUDGET: Duration = Duration::from_secs(45);

struct CacheEntry {
    ok: bool,
    ms: Option<f64>,
    expires_at: Instant,
}

/// 失败结果缓存与全量扫描节流。Arc 使 Core 与任务共享同一份状态。
#[derive(Clone, Default)]
pub struct Cache {
    inner: Arc<RwLock<HashMap<String, CacheEntry>>>,
    last_sweep: Arc<Mutex<Option<Instant>>>,
}

impl Cache {
    pub fn is_failed(&self, key: &str) -> bool {
        self.inner
            .read()
            .get(key)
            .map(|entry| !entry.ok && entry.expires_at > Instant::now())
            .unwrap_or(false)
    }

    pub fn cached_ms(&self, key: &str) -> Option<f64> {
        self.inner.read().get(key).and_then(|entry| {
            if entry.ok && entry.expires_at > Instant::now() {
                entry.ms
            } else {
                None
            }
        })
    }

    pub fn put_failure(&self, key: &str, ttl_sec: u64) {
        self.inner.write().insert(
            key.to_string(),
            CacheEntry {
                ok: false,
                ms: None,
                expires_at: Instant::now() + Duration::from_secs(ttl_sec),
            },
        );
    }

    pub fn put_success(&self, key: &str, ms: f64, ttl_sec: u64) {
        self.inner.write().insert(
            key.to_string(),
            CacheEntry {
                ok: true,
                ms: Some(ms),
                expires_at: Instant::now() + Duration::from_secs(ttl_sec),
            },
        );
    }

    /// 相邻两次全量扫描不得小于配置间隔，防止自己把自己探测到被阻断。
    pub async fn throttle(&self, min_sec: u64) {
        let wait = {
            let mut last = self.last_sweep.lock();
            match *last {
                Some(instant) if instant.elapsed() < Duration::from_secs(min_sec) => {
                    Some(Duration::from_secs(min_sec) - instant.elapsed())
                }
                _ => {
                    *last = Some(Instant::now());
                    None
                }
            }
        };
        if let Some(duration) = wait {
            tokio::time::sleep(duration).await;
            *self.last_sweep.lock() = Some(Instant::now());
        }
    }
}

/// TCP 握手 -> TLS 证书/SNI -> HTTP 首字节，三段全过才计入延迟。
async fn probe_one(candidate: &Candidate, settings: &ProbeSettings, cache: &Cache) -> ProbeRow {
    let key = format!("{}|{}", candidate.domain, candidate.ip);
    if cache.is_failed(&key) {
        return ProbeRow {
            domain: candidate.domain.clone(),
            ip: Some(candidate.ip.clone()),
            ms: None,
            ok: false,
            reason: Some("近期探测失败，TTL 内跳过".to_string()),
        };
    }

    let ip: IpAddr = match candidate.ip.parse() {
        Ok(ip) => ip,
        Err(_) => {
            return ProbeRow {
                domain: candidate.domain.clone(),
                ip: Some(candidate.ip.clone()),
                ms: None,
                ok: false,
                reason: Some("候选 IP 格式无效".to_string()),
            }
        }
    };
    let address = SocketAddr::new(ip, 443);
    let url = format!("https://{}/", candidate.domain);
    let mut best: Option<f64> = None;
    let mut reason = "TCP 443 连接失败或超时".to_string();

    for _ in 0..settings.attempts.max(1) {
        match tokio::time::timeout(
            Duration::from_millis(settings.tcp_timeout_ms),
            tokio::net::TcpStream::connect(address),
        )
        .await
        {
            Ok(Ok(stream)) => drop(stream),
            _ => {
                reason = "TCP 443 连接失败或超时".to_string();
                continue;
            }
        }

        let client = match ClientBuilder::new()
            .no_proxy()
            .resolve(&candidate.domain, address)
            .connect_timeout(Duration::from_millis(settings.tls_timeout_ms))
            .timeout(Duration::from_millis(
                settings.tls_timeout_ms + settings.http_timeout_ms,
            ))
            .build()
        {
            Ok(client) => client,
            Err(_) => {
                reason = "HTTPS 客户端创建失败".to_string();
                continue;
            }
        };

        let started = Instant::now();
        match client.request(Method::HEAD, &url).send().await {
            Ok(_) => {
                let elapsed = started.elapsed().as_secs_f64() * 1000.0;
                best = Some(best.map_or(elapsed, |value| value.min(elapsed)));
            }
            Err(_) => {
                reason = "TLS 握手或 HTTP 请求失败".to_string();
            }
        }
    }

    match best {
        Some(ms) => {
            cache.put_success(&key, ms, settings.failure_ttl_sec);
            ProbeRow {
                domain: candidate.domain.clone(),
                ip: Some(candidate.ip.clone()),
                ms: Some(ms),
                ok: true,
                reason: None,
            }
        }
        None => {
            cache.put_failure(&key, settings.failure_ttl_sec);
            ProbeRow {
                domain: candidate.domain.clone(),
                ip: Some(candidate.ip.clone()),
                ms: None,
                ok: false,
                reason: Some(reason),
            }
        }
    }
}

pub async fn probe_all(
    candidates: Vec<Candidate>,
    settings: &ProbeSettings,
    cache: &Cache,
) -> Vec<ProbeRow> {
    cache.throttle(settings.sweep_throttle_sec).await;

    let mut grouped: HashMap<String, Vec<Candidate>> = HashMap::new();
    for candidate in candidates {
        grouped
            .entry(candidate.domain.clone())
            .or_default()
            .push(candidate);
    }

    let guard = Arc::new(Semaphore::new(settings.domain_concurrency.max(1)));
    let mut tasks = JoinSet::new();

    for (_, list) in grouped {
        let guard = guard.clone();
        let settings = settings.clone();
        let cache = cache.clone();
        tasks.spawn(async move {
            let _permit = guard.acquire().await.expect("semaphore closed");
            let inner = Arc::new(Semaphore::new(settings.per_domain_concurrency.max(1)));
            let mut subtasks = JoinSet::new();
            for candidate in list {
                let inner = inner.clone();
                let settings = settings.clone();
                let cache = cache.clone();
                subtasks.spawn(async move {
                    let _permit = inner.acquire().await.expect("semaphore closed");
                    probe_one(&candidate, &settings, &cache).await
                });
            }
            let mut rows = Vec::new();
            while let Some(result) = subtasks.join_next().await {
                if let Ok(row) = result {
                    rows.push(row);
                }
            }
            rows
        });
    }

    let deadline = tokio::time::Instant::now() + BUDGET;
    let mut rows = Vec::new();
    loop {
        match tokio::time::timeout_at(deadline, tasks.join_next()).await {
            Ok(Some(Ok(domain_rows))) => rows.extend(domain_rows),
            Ok(Some(Err(error))) => tracing::warn!(%error, "probe task failed"),
            Ok(None) => break,
            Err(_) => {
                tracing::warn!("probe budget exhausted, returning partial results");
                tasks.abort_all();
                break;
            }
        }
    }
    rows
}

pub fn timed_out(rows: &[ProbeRow], expected: usize) -> bool {
    rows.len() < expected
}
