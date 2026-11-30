//! Layer 2: text normalization and exclusion masking.
//! Strips fenced code blocks, inline code, URLs, and short quoted metadiscourse terms
//! while preserving line numbers for accurate edit-time diagnostics.

use regex::Regex;
use std::path::Path;

/// Extract scannable prose lines from a file based on its extension.
/// For source files (.py, .ts, .js, .rs, .sh), scans string literals and comments
/// containing Japanese characters so code identifiers are never flagged.
pub fn extract_scannable_text(raw: &str, path: Option<&Path>) -> String {
    let ext = path
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    match ext.as_str() {
        "py" | "ts" | "tsx" | "js" | "jsx" | "rs" | "sh" => extract_japanese_code_lines(raw),
        _ => strip_markdown_exclusions(raw),
    }
}

fn extract_japanese_code_lines(raw: &str) -> String {
    let jp_re = Regex::new(r"[\u3040-\u309f\u30a0-\u30ff\u4e00-\u9fff]").expect("valid jp regex");
    let str_re = Regex::new(r#"(?:"([^"\\]*(?:\\.[^"\\]*)*)"|'([^'\\]*(?:\\.[^'\\]*)*)'|//(.*)$|#(.*)$)"#)
        .expect("valid string/comment regex");

    raw.lines()
        .map(|line| {
            if !jp_re.is_match(line) {
                return String::new();
            }
            let mut parts = Vec::new();
            for cap in str_re.captures_iter(line) {
                for idx in 1..=4 {
                    if let Some(m) = cap.get(idx) {
                        if jp_re.is_match(m.as_str()) {
                            parts.push(mask_inline_exclusions(m.as_str()));
                        }
                    }
                }
            }
            parts.join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Mask fenced code blocks, inline code, URLs, and short metadiscourse quotes
/// while keeping line count 1:1 with the original document.
pub fn strip_markdown_exclusions(raw: &str) -> String {
    let mut in_fence = false;
    let mut out = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            in_fence = !in_fence;
            out.push(String::new());
            continue;
        }
        if in_fence || trimmed.starts_with('>') {
            out.push(String::new());
            continue;
        }
        out.push(mask_inline_exclusions(line));
    }

    out.join("\n")
}

pub fn mask_inline_exclusions(line: &str) -> String {
    let inline_code = Regex::new(r"`[^`]+`").expect("valid inline code regex");
    let url_re = Regex::new(r"https?://\S+").expect("valid url regex");
    // Short Japanese bracket quotes used in metadiscourse (e.g. 「台帳」って / 『正本』)
    let short_quote = Regex::new(r"[「『][^「」『』]{1,8}[」』]").expect("valid quote regex");

    let s1 = inline_code.replace_all(line, " ");
    let s2 = url_re.replace_all(&s1, " ");
    short_quote.replace_all(&s2, " ").into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_fenced_code_and_preserves_lines() {
        let input = "通常行\n```text\n台帳 正本\n```\n本番の台帳を確認";
        let masked = strip_markdown_exclusions(input);
        let lines: Vec<&str> = masked.lines().collect();
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[2], "");
        assert!(lines[4].contains("台帳"));
    }

    #[test]
    fn masks_inline_code_and_short_metadiscourse_quotes() {
        let line = "さっき普通に「台帳」って使ったし `正本` も出たよ。";
        let masked = mask_inline_exclusions(line);
        assert!(!masked.contains("台帳"));
        assert!(!masked.contains("正本"));
    }
}
