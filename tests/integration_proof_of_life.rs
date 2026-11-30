//! Integration and Proof-of-Life tests for John Kafka (positive, negative, adversarial, and Lean parity).

use john_kafka::compiler::compile_rule_card;
use john_kafka::detector::scan_text;
use john_kafka::eval::run_eval_rules;
use john_kafka::invariant::evaluate_rewrite;
use john_kafka::kernel::{kernel_admit_rewrite, kernel_self_check, resolve_kernel_bin};
use john_kafka::models::{Corpus, Registry, Surface, SurfaceAction};
use std::fs;
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn load_repo_registry() -> Registry {
    let raw = fs::read_to_string(repo_root().join("registry/rules.json")).expect("read rules.json");
    serde_json::from_str(&raw).expect("parse rules.json")
}

fn load_repo_corpus() -> Corpus {
    let raw = fs::read_to_string(repo_root().join("registry/corpus.json")).expect("read corpus.json");
    serde_json::from_str(&raw).expect("parse corpus.json")
}

#[test]
fn eval_rules_passes_full_corpus_with_zero_false_positives() {
    let reg = load_repo_registry();
    let corpus = load_repo_corpus();
    let kbin = resolve_kernel_bin(Some(&repo_root()));
    let report = run_eval_rules(&reg, &corpus, kbin.as_deref()).expect("eval-rules run");
    assert!(
        report.passed,
        "eval-rules failed: {:?}",
        report.failures
    );
    assert_eq!(report.rule_fixture_pass_fp, 0);
    assert_eq!(report.rule_fixture_fail_fn, 0);
    assert_eq!(report.corpus_pass_fp, 0);
    assert_eq!(report.corpus_hard_fail_tp, report.corpus_hard_fail_total);
    assert_eq!(report.corpus_prefilter_tp, report.corpus_prefilter_total_fail);
}

#[test]
fn proof_of_life_edit_blocks_hard_ban_while_streaming_never_blocks() {
    let reg = load_repo_registry();
    let dirty = "週次パーソナル台帳ダイジェストの集計が完了した。";

    let edit_rep = scan_text(&reg, dirty, "digest.py", None, Surface::Edit);
    assert_eq!(edit_rep.action, SurfaceAction::Block);
    assert!(!edit_rep.hard_hits.is_empty());

    let stream_rep = scan_text(&reg, dirty, "chat", None, Surface::Streaming);
    assert_eq!(stream_rep.action, SurfaceAction::LogOnly);

    let non_stream_rep = scan_text(&reg, dirty, "telegram", None, Surface::NonStreaming);
    assert_eq!(non_stream_rep.action, SurfaceAction::RewriteCandidate);
}

#[test]
fn proof_of_life_exclusions_prevent_false_positives() {
    let reg = load_repo_registry();
    let clean_samples = [
        "頭が疲れて自分の言葉を見失いやすくなっているのも無理ないと思う。",
        "ごめん、さっき普通に「台帳」って使ってしまったね。",
        "住民基本台帳と契約書正本を確認したよ。",
        "デバッグ用に `正本` や `台帳` を検索した。",
        "```text\n台帳 正本 葉が 包括的\n```\n普通の返事だよ。",
    ];
    for sample in clean_samples {
        let rep = scan_text(&reg, sample, "clean.md", None, Surface::Edit);
        assert_eq!(
            rep.hard_hits.len(),
            0,
            "unexpected false positive on: {sample} -> {:?}",
            rep.hard_hits
        );
    }
}

#[test]
fn adversarial_rewrite_mutants_are_all_rejected_fail_closed() {
    let reg = load_repo_registry();
    let kbin = resolve_kernel_bin(Some(&repo_root()));
    let orig = "私は /srv/app/repo の `config.yaml` を確認して、台帳の 3 件の記録が commit a1b2c3d で壊れていないことを確認したよ。https://example.invalid/reports/1";
    let valid = "私は /srv/app/repo の `config.yaml` を確認して、一覧の 3 件の記録が commit a1b2c3d で壊れていないことを確認したよ。https://example.invalid/reports/1";

    let ok_ver = evaluate_rewrite(&reg, orig, valid);
    assert!(ok_ver.admissible);
    if let Some(kb) = kbin.as_deref() {
        kernel_self_check(kb).expect("kernel self-check");
        assert!(kernel_admit_rewrite(kb, &ok_ver.invariants).expect("kernel rewrite"));
    }

    let mutants = [
        "私は /srv/app/repo の `config.yaml` を確認して、一覧の 5 件の記録が commit a1b2c3d で壊れていないことを確認したよ。https://example.invalid/reports/1",
        "私は /srv/app/repo の `config.yaml` を確認して、一覧の 3 件の記録が commit deadbeef で壊れていないことを確認したよ。https://example.invalid/reports/1",
        "私は /srv/app/repo の `config.yaml` を確認して、一覧の 3 件の記録が commit a1b2c3d で壊れていないことを確認したよ。",
        "私は /srv/other/repo の `config.yaml` を確認して、一覧の 3 件の記録が commit a1b2c3d で壊れていないことを確認したよ。https://example.invalid/reports/1",
        "私は /srv/app/repo の `config.yaml` を確認して、一覧の 3 件の記録が commit a1b2c3d で壊れていることを確認したよ。https://example.invalid/reports/1",
        "僕は /srv/app/repo の `config.yaml` を確認して、一覧の 3 件の記録が commit a1b2c3d で壊れていないことを確認したよ。https://example.invalid/reports/1",
        "私は /srv/app/repo の `settings.yaml` を確認して、一覧の 3 件の記録が commit a1b2c3d で壊れていないことを確認したよ。https://example.invalid/reports/1",
        "私は /srv/app/repo の `config.yaml` を確認して、台帳の 3 件の記録が commit a1b2c3d で壊れていないことを確認したよ。https://example.invalid/reports/1",
    ];
    for bad in mutants {
        let ver = evaluate_rewrite(&reg, orig, bad);
        assert!(!ver.admissible, "mutant should have been rejected: {bad}");
        if let Some(kb) = kbin.as_deref() {
            assert!(!kernel_admit_rewrite(kb, &ver.invariants).expect("kernel rewrite"));
        }
    }
}

#[test]
fn compile_rule_card_succeeds_for_repo_registry() {
    let reg = load_repo_registry();
    let card = compile_rule_card(&reg).expect("compile card");
    assert!(card.line_count <= 15);
    assert_eq!(card.sha256.len(), 64);
}
