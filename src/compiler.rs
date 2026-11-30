//! Layer 3 (engines): deterministic <=15-line upstream rule card compiler with SHA-256 hash stamp.

use crate::constants::MAX_CARD_LINES;
use crate::models::Registry;
use sha2::{Digest, Sha256};

#[derive(Debug, Clone)]
pub struct CompiledCard {
    pub markdown: String,
    pub sha256: String,
    pub line_count: usize,
}

pub fn compile_rule_card(registry: &Registry) -> Result<CompiledCard, String> {
    let serialized = serde_json::to_string(registry)
        .map_err(|e| format!("failed to serialize registry for hashing: {e}"))?;
    let mut hasher = Sha256::new();
    hasher.update(serialized.as_bytes());
    let digest = format!("{:x}", hasher.finalize());
    let short_hash = &digest[..12];

    let mut lines = Vec::new();
    lines.push(format!(
        "## John Kafka Prose Guard (v{} | sha:{})",
        registry.registry_version, short_hash
    ));
    for rule in &registry.card_rules {
        lines.push(format!("- {rule}"));
    }

    if lines.len() > MAX_CARD_LINES {
        return Err(format!(
            "compiled rule card exceeds {} lines (got {})",
            MAX_CARD_LINES,
            lines.len()
        ));
    }

    let line_count = lines.len();
    let markdown = format!("{}\n", lines.join("\n"));
    Ok(CompiledCard {
        markdown,
        sha256: digest,
        line_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::SpeakerAllowlist;

    #[test]
    fn compiled_card_stays_within_budget_and_is_deterministic() {
        let reg = Registry {
            schema_version: 1,
            registry_version: "0.1.0".to_string(),
            project: "john-kafka".to_string(),
            hard_ban: vec![],
            syntax_signals: vec![],
            speaker_allowlist: SpeakerAllowlist {
                sisters: vec![],
                metadiscourse_suffixes: vec![],
            },
            card_rules: vec!["rule-1".to_string(), "rule-2".to_string()],
        };
        let c1 = compile_rule_card(&reg).expect("compile ok");
        let c2 = compile_rule_card(&reg).expect("compile ok");
        assert_eq!(c1.sha256, c2.sha256);
        assert!(c1.line_count <= MAX_CARD_LINES);
        assert!(c1.markdown.contains(&c1.sha256[..12]));
    }
}
