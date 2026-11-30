//! Layer 4 (orchestration): falsification evaluation gate (`eval-rules`).
//! Verifies 0 false positives on every rule's `examples_pass` and the full corpus `pass` set,
//! plus 100% detection on rule `examples_fail`, cross-checked against Lean 4 `john-kafka-kernel`.

use crate::detector::{matches_hard_ban_rule, scan_text};
use crate::kernel::kernel_admit_promotion;
use crate::models::{Corpus, EvalReport, Registry, Surface};
use crate::normalizer::mask_inline_exclusions;
use std::path::Path;

pub fn run_eval_rules(
    registry: &Registry,
    corpus: &Corpus,
    kernel_bin: Option<&Path>,
) -> Result<EvalReport, String> {
    let mut failures = Vec::new();
    let mut rule_fixture_pass_fp = 0usize;
    let mut rule_fixture_fail_fn = 0usize;

    for rule in &registry.hard_ban {
        if rule.examples_pass.is_empty() || rule.examples_fail.is_empty() {
            failures.push(format!(
                "rule {} must ship with both examples_pass and examples_fail",
                rule.id
            ));
        }
        for sample in &rule.examples_pass {
            let masked = mask_inline_exclusions(sample);
            if matches_hard_ban_rule(rule, &masked) {
                rule_fixture_pass_fp += 1;
                failures.push(format!(
                    "rule {} false-positive on own examples_pass: {}",
                    rule.id, sample
                ));
            }
        }
        for sample in &rule.examples_fail {
            let masked = mask_inline_exclusions(sample);
            if !matches_hard_ban_rule(rule, &masked) {
                rule_fixture_fail_fn += 1;
                failures.push(format!(
                    "rule {} missed own examples_fail: {}",
                    rule.id, sample
                ));
            }
        }
    }

    let mut corpus_pass_total = 0usize;
    let mut corpus_pass_fp = 0usize;
    let mut corpus_hard_fail_total = 0usize;
    let mut corpus_hard_fail_tp = 0usize;
    let mut corpus_prefilter_total_fail = 0usize;
    let mut corpus_prefilter_tp = 0usize;

    for item in &corpus.items {
        let rep = scan_text(registry, &item.text, &item.id, None, Surface::Edit);
        if item.label == "pass" {
            corpus_pass_total += 1;
            if !rep.hard_hits.is_empty() {
                corpus_pass_fp += 1;
                failures.push(format!(
                    "corpus pass item {} ({}) false-positive hard_ban: {:?}",
                    item.id,
                    item.category,
                    rep.hard_hits.iter().map(|h| h.rule_id.as_str()).collect::<Vec<_>>()
                ));
            }
        } else if item.label == "fail" {
            corpus_prefilter_total_fail += 1;
            if rep.prefilter_escalate {
                corpus_prefilter_tp += 1;
            } else {
                failures.push(format!(
                    "corpus fail item {} ({}) missed by Stage-1 prefilter",
                    item.id, item.category
                ));
            }
            if item.category == "fail_hard_ban" {
                corpus_hard_fail_total += 1;
                if !rep.hard_hits.is_empty() {
                    corpus_hard_fail_tp += 1;
                } else {
                    failures.push(format!(
                        "corpus fail_hard_ban item {} missed by hard_ban rules",
                        item.id
                    ));
                }
            }
        }
    }

    let total_fp = rule_fixture_pass_fp + corpus_pass_fp;
    let mut kernel_verified = false;
    let kernel_ok = if let Some(kbin) = kernel_bin {
        let admitted = kernel_admit_promotion(
            kbin,
            total_fp,
            corpus_hard_fail_tp,
            corpus_pass_total,
            corpus_hard_fail_total,
        )?;
        kernel_verified = true;
        admitted
    } else {
        total_fp == 0 && corpus_hard_fail_tp > 0 && corpus_pass_total > 0
    };

    let passed = failures.is_empty() && kernel_ok;

    Ok(EvalReport {
        passed,
        kernel_verified,
        rule_fixture_pass_fp,
        rule_fixture_fail_fn,
        corpus_pass_total,
        corpus_pass_fp,
        corpus_hard_fail_total,
        corpus_hard_fail_tp,
        corpus_prefilter_total_fail,
        corpus_prefilter_tp,
        failures,
    })
}
