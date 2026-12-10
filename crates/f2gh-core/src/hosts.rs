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

fn display_timestamp(timestamp: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(timestamp)
        .map(|value| {
            value
                .with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|_| timestamp.to_string())
}

pub fn build_block(entries: &[(String, String)], timestamp: &str) -> String {
    let shown = display_timestamp(timestamp);
    let mut block = format!("{START_PREFIX} · v1 · {shown} >>>\n");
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

fn newline_bytes(text: &[u8]) -> &'static [u8] {
    if text.windows(2).any(|window| window == b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    }
}

fn trim_newlines(text: &[u8]) -> &[u8] {
    let mut end = text.len();
    while end > 0 && matches!(text[end - 1], b'\r' | b'\n') {
        end -= 1;
    }
    &text[..end]
}

fn is_fastgithub_comment(line: &[u8]) -> bool {
    line.starts_with(b"# ")
        && line
            .windows(b"fastgithub".len())
            .any(|window| window.eq_ignore_ascii_case(b"fastgithub"))
}

fn count_occurrences(haystack: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() {
        return 0;
    }
    let mut count = 0;
    let mut index = 0;
    while index + needle.len() <= haystack.len() {
        if &haystack[index..index + needle.len()] == needle {
            count += 1;
            index += needle.len();
        } else {
            index += 1;
        }
    }
    count
}

/// 字节级清理 f2github 块；保留原始编码、BOM 和逐行换行符。
pub fn strip_blocks_bytes(text: &[u8], cleanup_foreign: bool) -> Vec<u8> {
    const BOM: &[u8] = b"\xEF\xBB\xBF";
    let has_bom = text.starts_with(BOM);
    let body = if has_bom { &text[BOM.len()..] } else { text };
    let mut output = Vec::with_capacity(text.len());
    if has_bom {
        output.extend_from_slice(BOM);
    }
    let mut in_ours = false;
    let mut in_foreign = false;
    let mut start = 0;
    while start < body.len() {
        let end = body[start..]
            .iter()
            .position(|byte| *byte == b'\n')
            .map(|offset| start + offset + 1)
            .unwrap_or(body.len());
        let line = &body[start..end];
        let content = line.strip_suffix(b"\n").unwrap_or(line);
        let content = content.strip_suffix(b"\r").unwrap_or(content);

        if content.starts_with(START_PREFIX.as_bytes()) {
            in_ours = true;
        } else if in_ours {
            if content.starts_with(END_LINE.as_bytes()) {
                in_ours = false;
            }
        } else if cleanup_foreign && content.starts_with(FOREIGN_START.as_bytes()) {
            in_foreign = true;
        } else if in_foreign {
            if content.starts_with(FOREIGN_END.as_bytes()) {
                in_foreign = false;
            }
        } else if cleanup_foreign && is_fastgithub_comment(content) {
            // 跳过 FastGithub 写入的注释行。
        } else {
            output.extend_from_slice(line);
        }
        start = end;
    }
    output
}

/// 字节级生成最终内容：保留原始非 UTF-8 字节，只移除旧块并追加新块。
pub fn apply_block_bytes(
    original: &[u8],
    block: &str,
    cleanup_foreign: bool,
) -> CoreResult<Vec<u8>> {
    validate_block(block)?;
    let nl = newline_bytes(original);
    let stripped = strip_blocks_bytes(original, cleanup_foreign);
    let base = trim_newlines(&stripped);
    let mut result = Vec::with_capacity(base.len() + block.len() + nl.len() * 2 + 1);
    result.extend_from_slice(base);
    result.extend_from_slice(nl);
    result.extend_from_slice(nl);
    result.extend_from_slice(block.as_bytes());
    result.extend_from_slice(nl);

    if count_occurrences(&result, START_PREFIX.as_bytes()) != 1
        || count_occurrences(&result, END_LINE.as_bytes()) != 1
    {
        return Err(CoreError::Internal(
            "写入后 f2github 块边界不唯一".to_string(),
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
    fn block_timestamp_is_human_readable() {
        let timestamp = "2026-12-05T00:00:00.123456789+00:00";
        let block = build_block(
            &[("github.com".to_string(), "20.205.243.166".to_string())],
            timestamp,
        );
        let header = block.lines().next().unwrap();
        let expected = chrono::DateTime::parse_from_rfc3339(timestamp)
            .unwrap()
            .with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M")
            .to_string();
        assert_eq!(header, format!("{START_PREFIX} · v1 · {expected} >>>"));
        assert!(!header.contains('T'));
        assert!(!header.contains('+'));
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

    #[test]
    fn byte_apply_preserves_non_utf8_bytes() {
        let mut original = b"127.0.0.1 localhost\r\n# ".to_vec();
        original.extend_from_slice(&[0xB2, 0xE2, 0xCA, 0xD4]);
        original.extend_from_slice(b"\r\n");
        let once = apply_block_bytes(&original, &sample_block(), false).unwrap();
        assert!(once
            .windows(4)
            .any(|window| window == [0xB2, 0xE2, 0xCA, 0xD4].as_slice()));
        assert_eq!(count_occurrences(&once, START_PREFIX.as_bytes()), 1);
        let twice = apply_block_bytes(&once, &sample_block(), false).unwrap();
        assert_eq!(once, twice);
    }

    #[test]
    fn byte_apply_matches_text_apply_for_utf8() {
        let original = "# comment\r\n127.0.0.1 localhost\r\n";
        let text = apply_block(original, &sample_block(), false).unwrap();
        let bytes = apply_block_bytes(original.as_bytes(), &sample_block(), false).unwrap();
        assert_eq!(bytes, text.as_bytes());
    }

    #[test]
    fn byte_strip_removes_all_blocks() {
        let original = "127.0.0.1 localhost\n";
        let once = apply_block_bytes(original.as_bytes(), &sample_block(), false).unwrap();
        let restored = strip_blocks_bytes(&once, false);
        assert!(!String::from_utf8_lossy(&restored).contains(START_PREFIX));
        assert!(String::from_utf8_lossy(&restored).contains("127.0.0.1 localhost"));
    }

    #[test]
    fn byte_apply_respects_foreign_cleanup_flag() {
        let original = b"# GitHub520 Host Start\n1.2.3.4 github.com\n# GitHub520 Host End\n";
        let kept = apply_block_bytes(original, &sample_block(), false).unwrap();
        assert!(String::from_utf8_lossy(&kept).contains(FOREIGN_START));
        let cleaned = apply_block_bytes(original, &sample_block(), true).unwrap();
        assert!(!String::from_utf8_lossy(&cleaned).contains(FOREIGN_START));
    }
}
