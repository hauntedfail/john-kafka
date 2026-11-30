//! Layer 2: deterministic sub-10ms Japanese AI-ism and syntax signal detector.

use crate::constants::{
    DEFAULT_SYNTAX_PREFILTER_THRESHOLD, LEAF_FOLLOWING_PARTICLES, LEAF_PRECEDING_COMPOUND_CHARS,
};
use crate::models::{HardBanHit, HardBanRule, Registry, ScanReport, Surface, SurfaceAction, SyntaxHit};
use crate::normalizer::extract_scannable_text;
use regex::Regex;
use std::path::Path;

pub fn decide_surface_action_local(
    surface: Surface,
    hard_ban_hits: usize,
    syntax_weight: usize,
) -> SurfaceAction {
    match surface {
        Surface::Edit => {
            if hard_ban_hits > 0 {
                SurfaceAction::Block
            } else if syntax_weight >= DEFAULT_SYNTAX_PREFILTER_THRESHOLD {
                SurfaceAction::LogOnly
            } else {
                SurfaceAction::Allow
            }
        }
        Surface::Streaming => {
            if hard_ban_hits > 0 || syntax_weight >= DEFAULT_SYNTAX_PREFILTER_THRESHOLD {
                SurfaceAction::LogOnly
            } else {
                SurfaceAction::Allow
            }
        }
        Surface::NonStreaming => {
            if hard_ban_hits > 0 {
                SurfaceAction::RewriteCandidate
            } else if syntax_weight >= DEFAULT_SYNTAX_PREFILTER_THRESHOLD {
                SurfaceAction::LogOnly
            } else {
                SurfaceAction::Allow
            }
        }
    }
}

pub fn scan_text(
    registry: &Registry,
    raw_text: &str,
    target_name: &str,
    path: Option<&Path>,
    surface: Surface,
) -> ScanReport {
    let normalized = extract_scannable_text(raw_text, path);
    let mut hard_hits = Vec::new();

    for (line_idx, line) in normalized.lines().enumerate() {
        if line.is_empty() {
            continue;
        }
        for rule in &registry.hard_ban {
            if matches_hard_ban_rule(rule, line) {
                let snippet: String = line.trim().chars().take(120).collect();
                hard_hits.push(HardBanHit {
                    rule_id: rule.id.clone(),
                    term: rule.term.clone(),
                    replacement_hint: rule.replacement_hint.clone(),
                    line: line_idx + 1,
                    snippet,
                });
            }
        }
    }

    let mut syntax_hits = Vec::new();
    let mut syntax_weight = 0usize;
    for sig in &registry.syntax_signals {
        if let Ok(re) = Regex::new(&sig.pattern) {
            if re.is_match(&normalized) {
                syntax_weight += sig.weight;
                syntax_hits.push(SyntaxHit {
                    rule_id: sig.id.clone(),
                    label: sig.label.clone(),
                    weight: sig.weight,
                });
            }
        }
    }

    let action = decide_surface_action_local(surface, hard_hits.len(), syntax_weight);
    let prefilter_escalate =
        !hard_hits.is_empty() || syntax_weight >= DEFAULT_SYNTAX_PREFILTER_THRESHOLD;

    ScanReport {
        target: target_name.to_string(),
        surface,
        action,
        hard_hits,
        syntax_hits,
        syntax_weight,
        prefilter_escalate,
        kernel_verified: false,
    }
}

pub fn matches_hard_ban_rule(rule: &HardBanRule, normalized_line: &str) -> bool {
    let mut masked = normalized_line.to_string();
    for compound in &rule.allow_compounds {
        if !compound.is_empty() && masked.contains(compound.as_str()) {
            let placeholder = "□".repeat(compound.chars().count());
            masked = masked.replace(compound.as_str(), &placeholder);
        }
    }

    if rule.match_mode.as_deref() == Some("standalone_leaf") {
        return contains_standalone_leaf(&masked);
    }

    masked.contains(rule.term.as_str())
}

fn contains_standalone_leaf(text: &str) -> bool {
    let chars: Vec<char> = text.chars().collect();
    for (idx, &ch) in chars.iter().enumerate() {
        if ch != '葉' {
            continue;
        }
        let prev_ok = idx == 0 || !LEAF_PRECEDING_COMPOUND_CHARS.contains(&chars[idx - 1]);
        let next_ok = idx + 1 < chars.len() && LEAF_FOLLOWING_PARTICLES.contains(&chars[idx + 1]);
        if prev_ok && next_ok {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_leaf_allows_kotoba_and_catches_tree_leaf() {
        assert!(!contains_standalone_leaf("頭が疲れて自分の言葉を見失いやすくなっている。"));
        assert!(!contains_standalone_leaf("秋葉原でパーツを買った。"));
        assert!(contains_standalone_leaf("ツリーの葉がまだ未完了です。"));
        assert!(contains_standalone_leaf("依存グラフの葉から順番にビルドする。"));
        assert!(contains_standalone_leaf("各葉に個別設定を持たせる。"));
    }

    #[test]
    fn streaming_surface_never_blocks() {
        assert_eq!(
            decide_surface_action_local(Surface::Streaming, 3, 10),
            SurfaceAction::LogOnly
        );
        assert_eq!(
            decide_surface_action_local(Surface::Edit, 1, 0),
            SurfaceAction::Block
        );
        assert_eq!(
            decide_surface_action_local(Surface::NonStreaming, 1, 0),
            SurfaceAction::RewriteCandidate
        );
    }
}
