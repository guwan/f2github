use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Mirror,
    #[default]
    Probe,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProbeRow {
    pub domain: String,
    pub ip: Option<String>,
    pub ms: Option<f64>,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub domain: String,
    pub ip: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateReport {
    pub started_at: String,
    pub finished_at: String,
    pub mode: Mode,
    pub domains_total: u32,
    pub domains_written: u32,
    pub candidates_probed: u32,
    pub usable: u32,
    pub duration_ms: u64,
    pub backup_name: Option<String>,
    pub warnings: Vec<String>,
    pub timed_out: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BlockPlan {
    pub block: String,
    pub count: usize,
    pub added: usize,
    pub modified: usize,
    pub removed: usize,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FetchResult {
    pub candidates: Vec<Candidate>,
    pub warnings: Vec<String>,
    pub ok_sources: usize,
}
