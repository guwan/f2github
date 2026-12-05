use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleIntent {
    pub enabled: bool,
    pub interval_minutes: u32,
    pub run_at_logon: bool,
}

/// 主进程只构造意图，真正的系统改动全部交给特权 Helper。
pub fn helper_args(intent: &ScheduleIntent) -> Vec<String> {
    if !intent.enabled {
        return vec!["schedule-remove".to_string()];
    }
    let mut args = vec![
        "schedule-install".to_string(),
        "--interval".to_string(),
        intent.interval_minutes.to_string(),
    ];
    if intent.run_at_logon {
        args.push("--logon".to_string());
    }
    args
}
