//! Layer 5 (cli): clap CLI commands for John Kafka.

use crate::compiler::compile_rule_card;
use crate::constants::{EXIT_BLOCKED, EXIT_PASS, EXIT_TOOL_ERROR, PROJECT_NAME, VERSION};
use crate::detector::scan_text;
use crate::eval::run_eval_rules;
use crate::invariant::evaluate_rewrite;
use crate::kernel::{
    kernel_admit_rewrite, kernel_self_check, kernel_surface_action, resolve_kernel_bin,
};
use crate::models::{Corpus, Registry, Surface, SurfaceAction};
use clap::{Parser, Subcommand, ValueEnum};
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

#[derive(Parser, Debug)]
#[command(name = PROJECT_NAME, version = VERSION, about = "Deterministic Japanese AI-ism & prose governance engine with Lean 4 formal decision kernel.")]
pub struct Cli {
    /// Path to registry/rules.json (defaults to ./registry/rules.json or exe-relative registry).
    #[arg(long, global = true)]
    pub registry: Option<PathBuf>,

    /// Require Lean 4 john-kafka-kernel cross-check (fails closed if kernel binary missing).
    #[arg(long, global = true, default_value_t = false)]
    pub require_kernel: bool,

    #[command(subcommand)]
    pub command: Commands,
}

#[derive(ValueEnum, Clone, Copy, Debug)]
pub enum SurfaceArg {
    Edit,
    Streaming,
    NonStreaming,
}

impl From<SurfaceArg> for Surface {
    fn from(v: SurfaceArg) -> Self {
        match v {
            SurfaceArg::Edit => Surface::Edit,
            SurfaceArg::Streaming => Surface::Streaming,
            SurfaceArg::NonStreaming => Surface::NonStreaming,
        }
    }
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Check a file or stdin for hard-banned AI-isms and syntax signals.
    Check {
        /// File path to inspect (omit when using --stdin).
        path: Option<PathBuf>,
        /// Read UTF-8 text from stdin.
        #[arg(long, default_value_t = false)]
        stdin: bool,
        /// Target enforcement surface (streaming never blocks).
        #[arg(long, value_enum, default_value_t = SurfaceArg::Edit)]
        surface: SurfaceArg,
        /// Emit machine-readable JSON output.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Run falsification gate on all rule fixtures and the evaluation corpus (requires 0% FP).
    EvalRules {
        /// Path to registry/corpus.json.
        #[arg(long)]
        corpus: Option<PathBuf>,
        /// Emit machine-readable JSON output.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Verify that a non-streaming local rewrite preserves all deterministic invariants.
    VerifyRewrite {
        /// Original utterance text file.
        #[arg(long)]
        original: PathBuf,
        /// Candidate rewritten utterance text file.
        #[arg(long)]
        candidate: PathBuf,
        /// Emit machine-readable JSON output.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Compile the deterministic <=15-line upstream rule card with SHA-256 stamp.
    CompileCard {
        /// Optional output file path (prints to stdout when omitted).
        #[arg(long)]
        out: Option<PathBuf>,
        /// Emit JSON metadata alongside markdown.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    /// Verify Lean 4 john-kafka-kernel self-check and Rust-vs-Lean parity matrix.
    ProveKernel {
        /// Emit machine-readable JSON output.
        #[arg(long, default_value_t = false)]
        json: bool,
    },
}

fn resolve_default_file(explicit: Option<&Path>, rel: &str) -> Result<PathBuf, String> {
    if let Some(p) = explicit {
        return Ok(p.to_path_buf());
    }
    let cwd = PathBuf::from(rel);
    if cwd.is_file() {
        return Ok(cwd);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(root) = exe.parent().and_then(|p| p.parent()).and_then(|p| p.parent()) {
            let candidate = root.join(rel);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    let home_candidate = std::env::var("HOME")
        .map(|h| PathBuf::from(h).join("workspace/john-kafka").join(rel))
        .ok();
    if let Some(p) = home_candidate {
        if p.is_file() {
            return Ok(p);
        }
    }
    Err(format!("could not locate {rel}; pass an explicit path flag"))
}

fn load_registry(explicit: Option<&Path>) -> Result<(Registry, PathBuf), String> {
    let path = resolve_default_file(explicit, "registry/rules.json")?;
    let raw = fs::read_to_string(&path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    let reg: Registry = serde_json::from_str(&raw)
        .map_err(|e| format!("failed to parse registry {}: {e}", path.display()))?;
    Ok((reg, path))
}

fn load_corpus(explicit: Option<&Path>) -> Result<Corpus, String> {
    let path = resolve_default_file(explicit, "registry/corpus.json")?;
    let raw = fs::read_to_string(&path).map_err(|e| format!("failed to read {}: {e}", path.display()))?;
    serde_json::from_str(&raw).map_err(|e| format!("failed to parse corpus {}: {e}", path.display()))
}

pub fn run_cli(cli: Cli) -> i32 {
    match execute(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("john-kafka error: {err}");
            EXIT_TOOL_ERROR
        }
    }
}

fn execute(cli: Cli) -> Result<i32, String> {
    let (registry, reg_path) = load_registry(cli.registry.as_deref())?;
    let repo_root = reg_path.parent().and_then(|p| p.parent());
    let kernel_bin = resolve_kernel_bin(repo_root);
    if cli.require_kernel && kernel_bin.is_none() {
        return Err("Lean 4 john-kafka-kernel binary not found (--require-kernel)".to_string());
    }

    match cli.command {
        Commands::Check {
            path,
            stdin,
            surface,
            json,
        } => {
            let (raw_text, target_name, file_path) = if stdin {
                let mut buf = String::new();
                io::stdin()
                    .read_to_string(&mut buf)
                    .map_err(|e| format!("failed to read stdin: {e}"))?;
                (buf, "<stdin>".to_string(), None)
            } else if let Some(p) = path {
                let content = fs::read_to_string(&p)
                    .map_err(|e| format!("failed to read {}: {e}", p.display()))?;
                (content, p.display().to_string(), Some(p))
            } else {
                return Err("pass either a file path or --stdin".to_string());
            };

            let surf: Surface = surface.into();
            let mut report = scan_text(&registry, &raw_text, &target_name, file_path.as_deref(), surf);
            if let Some(kbin) = kernel_bin.as_deref() {
                let k_action = kernel_surface_action(
                    kbin,
                    surf,
                    report.hard_hits.len(),
                    report.syntax_weight,
                )?;
                if k_action != report.action {
                    return Err(format!(
                        "Rust/Lean parity mismatch: rust={:?} lean={:?}",
                        report.action, k_action
                    ));
                }
                report.kernel_verified = true;
            }

            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report)
                        .map_err(|e| format!("json serialize error: {e}"))?
                );
            } else {
                println!(
                    "target={} surface={:?} action={:?} hard_hits={} syntax_weight={} kernel_verified={}",
                    report.target,
                    report.surface,
                    report.action,
                    report.hard_hits.len(),
                    report.syntax_weight,
                    report.kernel_verified
                );
                for h in &report.hard_hits {
                    println!(
                        "  [{}] L{} '{}' -> {} | {}",
                        h.rule_id, h.line, h.term, h.replacement_hint, h.snippet
                    );
                }
            }

            if report.action == SurfaceAction::Block {
                Ok(EXIT_BLOCKED)
            } else {
                Ok(EXIT_PASS)
            }
        }
        Commands::EvalRules { corpus, json } => {
            let corpus_data = load_corpus(corpus.as_deref())?;
            let report = run_eval_rules(&registry, &corpus_data, kernel_bin.as_deref())?;
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&report)
                        .map_err(|e| format!("json serialize error: {e}"))?
                );
            } else {
                println!(
                    "eval-rules: passed={} kernel_verified={} pass_fp={}/{} hard_fail_tp={}/{} prefilter_tp={}/{}",
                    report.passed,
                    report.kernel_verified,
                    report.corpus_pass_fp,
                    report.corpus_pass_total,
                    report.corpus_hard_fail_tp,
                    report.corpus_hard_fail_total,
                    report.corpus_prefilter_tp,
                    report.corpus_prefilter_total_fail
                );
                for f in &report.failures {
                    println!("  FAIL: {f}");
                }
            }
            Ok(if report.passed { EXIT_PASS } else { EXIT_BLOCKED })
        }
        Commands::VerifyRewrite {
            original,
            candidate,
            json,
        } => {
            let orig_text = fs::read_to_string(&original)
                .map_err(|e| format!("failed to read {}: {e}", original.display()))?;
            let cand_text = fs::read_to_string(&candidate)
                .map_err(|e| format!("failed to read {}: {e}", candidate.display()))?;
            let mut ver = evaluate_rewrite(&registry, &orig_text, &cand_text);
            if let Some(kbin) = kernel_bin.as_deref() {
                let k_admit = kernel_admit_rewrite(kbin, &ver.invariants)?;
                if k_admit != ver.admissible {
                    return Err(format!(
                        "Rust/Lean rewrite parity mismatch: rust={} lean={}",
                        ver.admissible, k_admit
                    ));
                }
                ver.kernel_verified = true;
            }
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&ver)
                        .map_err(|e| format!("json serialize error: {e}"))?
                );
            } else {
                println!(
                    "verify-rewrite: admissible={} kernel_verified={} hard_ban={} numbers={} urls={} paths={} shas={} code={} neg={} pronoun={}",
                    ver.admissible,
                    ver.kernel_verified,
                    ver.invariants.hard_ban_count,
                    ver.invariants.numbers_ok,
                    ver.invariants.urls_ok,
                    ver.invariants.paths_ok,
                    ver.invariants.shas_ok,
                    ver.invariants.code_spans_ok,
                    ver.invariants.negation_ok,
                    ver.invariants.first_person_ok
                );
            }
            Ok(if ver.admissible { EXIT_PASS } else { EXIT_BLOCKED })
        }
        Commands::CompileCard { out, json } => {
            let card = compile_rule_card(&registry)?;
            if let Some(out_path) = out {
                fs::write(&out_path, &card.markdown)
                    .map_err(|e| format!("failed to write {}: {e}", out_path.display()))?;
            }
            if json {
                let obj = serde_json::json!({
                    "sha256": card.sha256,
                    "line_count": card.line_count,
                    "markdown": card.markdown,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&obj)
                        .map_err(|e| format!("json serialize error: {e}"))?
                );
            } else {
                print!("{}", card.markdown);
            }
            Ok(EXIT_PASS)
        }
        Commands::ProveKernel { json } => {
            let kbin = kernel_bin
                .as_deref()
                .ok_or_else(|| "john-kafka-kernel binary not found; run `cd lean && lake build`".to_string())?;
            kernel_self_check(kbin)?;
            let mut parity_cases = 0usize;
            for surf in [Surface::Edit, Surface::Streaming, Surface::NonStreaming] {
                for hb in [0usize, 1, 3] {
                    for syn in [0usize, 1, 2, 5] {
                        let rust_act = crate::detector::decide_surface_action_local(surf, hb, syn);
                        let lean_act = kernel_surface_action(kbin, surf, hb, syn)?;
                        if rust_act != lean_act {
                            return Err(format!(
                                "parity failure for {:?} hb={} syn={}: rust={:?} lean={:?}",
                                surf, hb, syn, rust_act, lean_act
                            ));
                        }
                        parity_cases += 1;
                    }
                }
            }
            if json {
                let obj = serde_json::json!({
                    "status": "PASS",
                    "kernel_bin": kbin.display().to_string(),
                    "parity_cases": parity_cases,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&obj)
                        .map_err(|e| format!("json serialize error: {e}"))?
                );
            } else {
                println!(
                    "prove-kernel: PASS kernel={} parity_cases={}",
                    kbin.display(),
                    parity_cases
                );
            }
            Ok(EXIT_PASS)
        }
    }
}
