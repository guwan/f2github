use crate::error::{CoreError, CoreResult};
use std::collections::{HashMap, HashSet};

pub const START_PREFIX: &str = "# >>> f2github start";
pub const END_LINE: &str = "# <<< f2github end";
const FOREIGN_START: &str = "# GitHub520 Host Start";
const FOREIGN_END: &str = "# GitHub520 Host End";

fn newline_of(text: &str) -> &'static str {
    if text.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    }
}

fn lines_of(text: &str) -> (bool, Vec<String>) {
    let bom = text.starts_with('\u{feff}');
    let body = if bom {
        &text['\u{feff}'.len_utf8()..]
    } else {
        text
    };
    let lines = body
        .lines()
        .map(|line| line.trim_end_matches('\r').to_string())
        .collect();
    (bom, lines)
}

/// 幂等删除所有 f2github 块；不依赖行序，保留原换行风格与 BOM。
pub fn strip_blocks(text: &str, cleanup_foreign: bool) -> String {
    let (bom, lines) = lines_of(text);
    let nl = newline_of(text);
    let mut result: Vec<String> = Vec::with_capacity(lines.len());
    let mut in_ours = false;
    let mut in_foreign = false;

    for line in lines {
        if line.starts_with(START_PREFIX) {
            in_ours = true;
            continue;
        }
        if in_ours {
            if line.starts_with(END_LINE) {
                in_ours = false;
            }
            continue;
        }
        if cleanup_foreign {
            if line.starts_with(FOREIGN_START) {
                in_foreign = true;
                continue;
            }
            if in_foreign {
                if line.starts_with(FOREIGN_END) {
                    in_foreign = false;
                }
                continue;
            }
            let lower = line.to_ascii_lowercase();
            if lower.starts_with("# ") && lower.contains("fastgithub") {
                continue;
            }
        }
        result.push(line);
    }

    let mut output = result.join(nl);
    if bom {
        output.insert(0, '\u{feff}');
    }
    output
}

pub fn current_block(text: &str) -> Option<String> {
    let (_, lines) = lines_of(text);
    let nl = newline_of(text);
    let mut in_block = false;
    let mut block = Vec::new();
    for line in lines {
        if line.starts_with(START_PREFIX) {
            in_block = true;
            block.push(line);
            continue;
        }
        if in_block {
            let is_end = line.starts_with(END_LINE);
            block.push(line);
            if is_end {
                return Some(block.join(nl));
            }
        }
    }
    None
}

pub fn parse_entries(text: &str) -> HashMap<String, String> {
    let (_, lines) = lines_of(text);
    let mut in_block = false;
    let mut entries = HashMap::new();
    for line in lines {
        if line.starts_with(START_PREFIX) {
            in_block = true;
            continue;
        }
        if in_block {
            if line.starts_with(END_LINE) {
                in_block = false;
                continue;
            }
            let mut parts = line.split_whitespace();
            if let (Some(ip), Some(domain)) = (parts.next(), parts.next()) {
                if ip.parse::<std::net::IpAddr>().is_ok() && !domain.starts_with('#') {
                    entries.insert(domain.to_string(), ip.to_string());
                }
            }
        }
    }
    entries
}

pub fn build_block(entries: &[(String, String)], timestamp: &str) -> String {
    let mut block = format!("{START_PREFIX} · v1 · {timestamp} >>>\n");
    for (domain, ip) in entries {
        block.push_str(&format!("{ip:<15}    {domain}\n"));
    }
    block.push_str(END_LINE);
    block
}

pub fn validate_block(block: &str) -> CoreResult<()> {
    let starts = block
        .lines()
        .filter(|line| line.starts_with(START_PREFIX))
        .count();
    let ends = block
        .lines()
        .filter(|line| line.starts_with(END_LINE))
        .count();
    if starts != 1 || ends != 1 {
        return Err(CoreError::Internal("hosts 块边界不完整".to_string()));
    }
    let mut domains = HashSet::new();
    let mut count = 0usize;
    for line in block.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        match (parts.next(), parts.next(), parts.next()) {
            (Some(ip), Some(domain), None) if ip.parse::<std::net::IpAddr>().is_ok() => {
                if !domains.insert(domain.to_string()) {
                    return Err(CoreError::Internal(format!("hosts 块内域名重复: {domain}")));
                }
                count += 1;
            }
            _ => return Err(CoreError::Internal(format!("hosts 块内非法行: {line}"))),
        }
    }
    if count == 0 {
        return Err(CoreError::Internal("hosts 块为空，拒绝写入".to_string()));
    }
    Ok(())
}

/// 生成最终文件内容：先清理旧块，再追加恰好一个新块。
pub fn apply_block(original: &str, block: &str, cleanup_foreign: bool) -> CoreResult<String> {
    validate_block(block)?;
    let nl = newline_of(original);
    let stripped = strip_blocks(original, cleanup_foreign);
    let base = stripped.trim_end_matches(['\r', '\n']);
    let result = format!("{base}{nl}{nl}{block}{nl}");

    let written = current_block(&result)
        .ok_or_else(|| CoreError::Internal("写入后未找到 hosts 块".to_string()))?;
    validate_block(&written)?;
    let expected = parse_entries(block).len();
    if parse_entries(&written).len() != expected {
        return Err(CoreError::Internal("写入后块内条目数不一致".to_string()));
    }
    if result.matches(START_PREFIX).count() != 1 {
        return Err(CoreError::Internal(
            "写入后存在多个 f2github 块".to_string(),
        ));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_block() -> String {
        build_block(
            &[("github.com".to_string(), "20.205.243.166".to_string())],
            "2026-12-05T00:00:00Z",
        )
    }

    #[test]
    fn apply_is_idempotent() {
        let original = "127.0.0.1 localhost\n";
        let once = apply_block(original, &sample_block(), false).unwrap();
        let twice = apply_block(&once, &sample_block(), false).unwrap();
        assert_eq!(once, twice);
        assert_eq!(once.matches(START_PREFIX).count(), 1);
        assert_eq!(parse_entries(&once).len(), 1);
    }

    #[test]
    fn foreign_blocks_are_untouched_by_default() {
        let original =
            "# GitHub520 Host Start\n1.2.3.4 github.com\n# GitHub520 Host End\n".to_string();
        let kept = apply_block(&original, &sample_block(), false).unwrap();
        assert!(kept.contains(FOREIGN_START));
        let cleaned = apply_block(&original, &sample_block(), true).unwrap();
        assert!(!cleaned.contains(FOREIGN_START));
    }

    #[test]
    fn invalid_block_is_rejected() {
        let invalid = format!("{START_PREFIX} >>>\nnot-an-ip github.com\n{END_LINE}");
        assert!(apply_block("127.0.0.1 localhost\n", &invalid, false).is_err());
    }
}
