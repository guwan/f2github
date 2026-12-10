use crate::error::CoreResult;
use crate::hosts;
use crate::types::{BlockPlan, ProbeRow};
use std::collections::HashMap;

/// 每个域名取延迟最低的可用候选；全部失败时返回空计划，由调用方保留现有块。
pub fn plan(
    rows: &[ProbeRow],
    existing: &str,
    timestamp: &str,
    warnings: Vec<String>,
) -> CoreResult<BlockPlan> {
    let mut best: HashMap<String, (String, f64)> = HashMap::new();
    for row in rows {
        if !row.ok {
            continue;
        }
        let (Some(ip), Some(ms)) = (&row.ip, row.ms) else {
            continue;
        };
        match best.get(&row.domain) {
            Some((_, current)) if *current <= ms => {}
            _ => {
                best.insert(row.domain.clone(), (ip.clone(), ms));
            }
        }
    }

    let mut entries: Vec<(String, String)> = best
        .into_iter()
        .map(|(domain, (ip, _))| (domain, ip))
        .collect();
    entries.sort_by(|left, right| left.0.cmp(&right.0));

    let old = hosts::parse_entries(existing);
    let successful: HashMap<String, String> = entries.iter().cloned().collect();
    for (domain, ip) in &old {
        if !successful.contains_key(domain) {
            entries.push((domain.clone(), ip.clone()));
        }
    }
    entries.sort_by(|left, right| left.0.cmp(&right.0));

    let block = hosts::build_block(&entries, timestamp);
    hosts::validate_block(&block)?;

    let new: HashMap<String, String> = entries.iter().cloned().collect();
    let added = new
        .keys()
        .filter(|domain| !old.contains_key(*domain))
        .count();
    let modified = new
        .iter()
        .filter(|(domain, ip)| {
            old.get(domain.as_str())
                .is_some_and(|old_ip| old_ip.as_str() != ip.as_str())
        })
        .count();
    let removed = old
        .keys()
        .filter(|domain| !new.contains_key(*domain))
        .count();

    Ok(BlockPlan {
        count: new.len(),
        block,
        added,
        modified,
        removed,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::ProbeRow;

    fn row(domain: &str, ip: &str, ms: Option<f64>, ok: bool) -> ProbeRow {
        ProbeRow {
            domain: domain.to_string(),
            ip: Some(ip.to_string()),
            ms,
            ok,
            reason: None,
        }
    }

    #[test]
    fn plan_keeps_previous_entry_for_failed_domain() {
        let existing = concat!(
            "# >>> f2github start · v1 · 2026-12-04 10:00 >>>\n",
            "1.2.3.4       github.com\n",
            "# <<< f2github end\n",
        );
        let rows = vec![
            row("github.com", "9.9.9.9", None, false),
            row("api.github.com", "5.6.7.8", Some(12.5), true),
        ];
        let plan = plan(&rows, existing, "2026-12-05T00:00:00Z", Vec::new()).unwrap();

        assert_eq!(plan.count, 2);
        assert!(plan.block.contains("1.2.3.4"));
        assert!(plan.block.contains("github.com"));
        assert!(plan.block.contains("5.6.7.8"));
        assert!(plan.block.contains("api.github.com"));
        assert_eq!(plan.removed, 0);
    }
}
