use crate::config::Config;
use crate::types::{Candidate, FetchResult};
use reqwest::Client;
use std::collections::{HashMap, HashSet};
use std::net::IpAddr;
use std::time::Duration;
use tracing::warn;

/// 内置候选池只覆盖核心域名；所有候选（含内置）仍必须经过三段探测。
pub const CORE_DOMAINS: [&str; 10] = [
    "github.com",
    "api.github.com",
    "gist.github.com",
    "codeload.github.com",
    "raw.githubusercontent.com",
    "avatars.githubusercontent.com",
    "camo.githubusercontent.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "github.githubassets.com",
];

const MAX_CANDIDATES_PER_DOMAIN: usize = 12;

const BUILTIN: [(&str, &[&str]); 10] = [
    (
        "github.com",
        &[
            "140.82.114.4",
            "140.82.112.3",
            "140.82.113.4",
            "20.205.243.166",
            "20.27.177.113",
        ],
    ),
    (
        "api.github.com",
        &[
            "20.205.243.168",
            "20.200.245.247",
            "140.82.112.5",
            "140.82.113.6",
        ],
    ),
    (
        "gist.github.com",
        &[
            "203.98.7.65",
            "140.82.112.4",
            "140.82.113.4",
            "20.205.243.165",
        ],
    ),
    (
        "codeload.github.com",
        &[
            "20.6.7.16",
            "140.82.112.10",
            "140.82.114.10",
            "20.205.243.165",
        ],
    ),
    (
        "raw.githubusercontent.com",
        &[
            "185.199.108.133",
            "185.199.109.133",
            "185.199.110.133",
            "185.199.111.133",
        ],
    ),
    (
        "avatars.githubusercontent.com",
        &[
            "185.199.108.133",
            "185.199.109.133",
            "185.199.110.133",
            "185.199.111.133",
        ],
    ),
    (
        "camo.githubusercontent.com",
        &[
            "185.199.108.133",
            "185.199.109.133",
            "185.199.110.133",
            "185.199.111.133",
        ],
    ),
    (
        "objects.githubusercontent.com",
        &[
            "185.199.108.133",
            "185.199.109.133",
            "185.199.110.133",
            "185.199.111.133",
        ],
    ),
    (
        "release-assets.githubusercontent.com",
        &[
            "185.199.108.133",
            "185.199.109.133",
            "185.199.110.133",
            "185.199.111.133",
        ],
    ),
    (
        "github.githubassets.com",
        &[
            "185.199.108.215",
            "185.199.109.215",
            "185.199.110.215",
            "185.199.111.215",
        ],
    ),
];

pub fn domain_list(config: &Config) -> Vec<String> {
    let mut domains: Vec<String> = CORE_DOMAINS.iter().map(|item| item.to_string()).collect();
    domains.extend(config.domains.extra.iter().cloned());
    domains.retain(|domain| !config.domains.exclude.iter().any(|item| item == domain));
    let mut seen = HashSet::new();
    domains.retain(|domain| seen.insert(domain.clone()));
    domains
}

/// 网络请求不读取系统代理：探测必须发生在用户自己的网络里。
pub fn client() -> Client {
    Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(12))
        .build()
        .expect("reqwest client")
}

pub async fn fetch_candidates(domains: &[String], config: &Config) -> FetchResult {
    let http = client();
    let mut warnings = Vec::new();
    let mut ok_sources = 0usize;

    let mut collector = Collector::new();
    match fetch_mirror(&http, &config.mirror_url, domains).await {
        Ok(candidates) => {
            ok_sources += 1;
            tracing::info!(count = candidates.len(), "mirror candidates fetched");
            collector.extend(candidates);
        }
        Err(error) => {
            let message = format!("镜像源拉取失败: {error}");
            warn!("{message}");
            warnings.push(message);
        }
    }

    for provider in &config.probe.doh_providers {
        match fetch_doh(&http, provider, domains).await {
            Ok(candidates) => {
                ok_sources += 1;
                collector.extend(candidates);
            }
            Err(error) => {
                let message = format!("DoH 源 {provider} 失败: {error}");
                warn!("{message}");
                warnings.push(message);
            }
        }
    }

    for (domain, ips) in BUILTIN {
        if domains.iter().any(|item| item == domain) {
            for ip in ips {
                collector.push(Candidate {
                    domain: domain.to_string(),
                    ip: (*ip).to_string(),
                    source: "builtin".to_string(),
                });
            }
        }
    }

    for domain in domains {
        if let Ok(addresses) = tokio::net::lookup_host((domain.as_str(), 443)).await {
            for address in addresses {
                collector.push(Candidate {
                    domain: domain.clone(),
                    ip: address.ip().to_string(),
                    source: "system-dns".to_string(),
                });
            }
        }
    }

    FetchResult {
        candidates: collector.finish(domains),
        warnings,
        ok_sources,
    }
}

struct Collector {
    grouped: HashMap<String, Vec<Candidate>>,
}

impl Collector {
    fn new() -> Self {
        Self {
            grouped: HashMap::new(),
        }
    }

    fn push(&mut self, candidate: Candidate) {
        self.grouped
            .entry(candidate.domain.clone())
            .or_default()
            .push(candidate);
    }

    fn extend(&mut self, candidates: Vec<Candidate>) {
        for candidate in candidates {
            self.push(candidate);
        }
    }

    fn finish(self, domains: &[String]) -> Vec<Candidate> {
        let mut result = Vec::new();
        for domain in domains {
            let mut seen = HashSet::new();
            if let Some(list) = self.grouped.get(domain) {
                for candidate in list {
                    if seen.insert(candidate.ip.clone()) {
                        result.push(candidate.clone());
                    }
                    if seen.len() >= MAX_CANDIDATES_PER_DOMAIN {
                        break;
                    }
                }
            }
        }
        result
    }
}

async fn fetch_mirror(
    http: &Client,
    url: &str,
    domains: &[String],
) -> Result<Vec<Candidate>, String> {
    let text = http
        .get(url)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?
        .text()
        .await
        .map_err(|error| error.to_string())?;

    let mut result = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let ip = match parts.next().and_then(|value| value.parse::<IpAddr>().ok()) {
            Some(ip) => ip.to_string(),
            None => continue,
        };
        for domain in parts {
            if domains.iter().any(|wanted| wanted == domain) {
                result.push(Candidate {
                    domain: domain.to_string(),
                    ip: ip.clone(),
                    source: "mirror".to_string(),
                });
            }
        }
    }
    Ok(result)
}

async fn fetch_doh(
    http: &Client,
    provider: &str,
    domains: &[String],
) -> Result<Vec<Candidate>, String> {
    let mut result = Vec::new();
    for domain in domains {
        let url = format!("{provider}?name={domain}&type=A");
        let value: serde_json::Value = http
            .get(&url)
            .header("accept", "application/dns-json")
            .send()
            .await
            .map_err(|error| error.to_string())?
            .error_for_status()
            .map_err(|error| error.to_string())?
            .json()
            .await
            .map_err(|error| error.to_string())?;

        if let Some(answers) = value.get("Answer").and_then(|item| item.as_array()) {
            for answer in answers {
                let record_type = answer
                    .get("type")
                    .and_then(|item| item.as_u64())
                    .unwrap_or(0);
                if record_type != 1 {
                    continue;
                }
                if let Some(data) = answer.get("data").and_then(|item| item.as_str()) {
                    if data.parse::<IpAddr>().is_ok() {
                        result.push(Candidate {
                            domain: domain.clone(),
                            ip: data.to_string(),
                            source: "doh".to_string(),
                        });
                    }
                }
            }
        }
    }
    Ok(result)
}
