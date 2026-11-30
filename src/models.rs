//! Layer 1: domain models for John Kafka registry, corpus, scans, invariants, and kernel verdicts.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    Edit,
    Streaming,
    NonStreaming,
}

impl Surface {
    pub fn as_kernel_arg(self) -> &'static str {
        match self {
            Surface::Edit => "edit",
            Surface::Streaming => "streaming",
            Surface::NonStreaming => "non_streaming",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceAction {
    Allow,
    LogOnly,
    Block,
    RewriteCandidate,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Registry {
    pub schema_version: u32,
    pub registry_version: String,
    pub project: String,
    pub hard_ban: Vec<HardBanRule>,
    pub syntax_signals: Vec<SyntaxSignalRule>,
    pub speaker_allowlist: SpeakerAllowlist,
    pub card_rules: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HardBanRule {
    pub id: String,
    pub term: String,
    #[serde(default)]
    pub match_mode: Option<String>,
    pub severity: String,
    pub replacement_hint: String,
    #[serde(default)]
    pub allow_compounds: Vec<String>,
    pub examples_pass: Vec<String>,
    pub examples_fail: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SyntaxSignalRule {
    pub id: String,
    pub label: String,
    pub pattern: String,
    pub weight: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SpeakerAllowlist {
    pub sisters: Vec<SisterVoice>,
    #[serde(default)]
    pub metadiscourse_suffixes: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SisterVoice {
    pub peer: String,
    pub name: String,
    pub pronouns: Vec<String>,
    pub address: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Corpus {
    pub schema_version: u32,
    pub corpus_version: String,
    pub description: String,
    pub items: Vec<CorpusItem>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CorpusItem {
    pub id: String,
    pub label: String,
    pub category: String,
    pub source: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardBanHit {
    pub rule_id: String,
    pub term: String,
    pub replacement_hint: String,
    pub line: usize,
    pub snippet: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyntaxHit {
    pub rule_id: String,
    pub label: String,
    pub weight: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanReport {
    pub target: String,
    pub surface: Surface,
    pub action: SurfaceAction,
    pub hard_hits: Vec<HardBanHit>,
    pub syntax_hits: Vec<SyntaxHit>,
    pub syntax_weight: usize,
    pub prefilter_escalate: bool,
    pub kernel_verified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewriteInvariants {
    pub hard_ban_count: usize,
    pub numbers_ok: bool,
    pub urls_ok: bool,
    pub paths_ok: bool,
    pub shas_ok: bool,
    pub code_spans_ok: bool,
    pub negation_ok: bool,
    pub first_person_ok: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RewriteVerification {
    pub admissible: bool,
    pub kernel_verified: bool,
    pub invariants: RewriteInvariants,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvalReport {
    pub passed: bool,
    pub kernel_verified: bool,
    pub rule_fixture_pass_fp: usize,
    pub rule_fixture_fail_fn: usize,
    pub corpus_pass_total: usize,
    pub corpus_pass_fp: usize,
    pub corpus_hard_fail_total: usize,
    pub corpus_hard_fail_tp: usize,
    pub corpus_prefilter_total_fail: usize,
    pub corpus_prefilter_tp: usize,
    pub failures: Vec<String>,
}
