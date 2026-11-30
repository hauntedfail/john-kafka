//! Layer 2 (utils): Lean 4 `john-kafka-kernel` Mode-A bridge.
//! Resolves the compiled Lean kernel executable and runs fail-closed decision checks.

use crate::models::{RewriteInvariants, Surface, SurfaceAction};
use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(windows)]
const KERNEL_BIN_NAME: &str = "john-kafka-kernel.exe";
#[cfg(not(windows))]
const KERNEL_BIN_NAME: &str = "john-kafka-kernel";

pub fn resolve_kernel_bin(repo_root: Option<&Path>) -> Option<PathBuf> {
    if let Ok(explicit) = env::var("JOHN_KAFKA_KERNEL") {
        let p = PathBuf::from(explicit);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(root) = repo_root {
        let candidate = root.join("lean/.lake/build/bin").join(KERNEL_BIN_NAME);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Ok(exe) = env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join(KERNEL_BIN_NAME);
            if sibling.is_file() {
                return Some(sibling);
            }
            if let Some(ancestor) = dir.parent().and_then(|p| p.parent()) {
                let candidate = ancestor.join("lean/.lake/build/bin").join(KERNEL_BIN_NAME);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    let cwd_candidate = PathBuf::from("lean/.lake/build/bin").join(KERNEL_BIN_NAME);
    if cwd_candidate.is_file() {
        return Some(cwd_candidate);
    }
    None
}

fn run_kernel(kernel_bin: &Path, args: &[String]) -> Result<String, String> {
    let output = Command::new(kernel_bin)
        .args(args)
        .output()
        .map_err(|e| format!("failed to invoke john-kafka-kernel: {e}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(format!("john-kafka-kernel exited non-zero: {stderr}"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub fn kernel_self_check(kernel_bin: &Path) -> Result<(), String> {
    let out = run_kernel(kernel_bin, &["self-check".to_string()])?;
    if out == "KERNEL_OK" {
        Ok(())
    } else {
        Err(format!("unexpected kernel self-check output: {out}"))
    }
}

pub fn kernel_surface_action(
    kernel_bin: &Path,
    surface: Surface,
    hard_hits: usize,
    syntax_weight: usize,
) -> Result<SurfaceAction, String> {
    let out = run_kernel(
        kernel_bin,
        &[
            "surface".to_string(),
            surface.as_kernel_arg().to_string(),
            hard_hits.to_string(),
            syntax_weight.to_string(),
        ],
    )?;
    match out.as_str() {
        "allow" => Ok(SurfaceAction::Allow),
        "log_only" => Ok(SurfaceAction::LogOnly),
        "block" => Ok(SurfaceAction::Block),
        "rewrite_candidate" => Ok(SurfaceAction::RewriteCandidate),
        _ => Err(format!("unknown surface action from kernel: {out}")),
    }
}

pub fn kernel_admit_rewrite(kernel_bin: &Path, inv: &RewriteInvariants) -> Result<bool, String> {
    let out = run_kernel(
        kernel_bin,
        &[
            "rewrite".to_string(),
            inv.hard_ban_count.to_string(),
            inv.numbers_ok.to_string(),
            inv.urls_ok.to_string(),
            inv.paths_ok.to_string(),
            inv.shas_ok.to_string(),
            inv.code_spans_ok.to_string(),
            inv.negation_ok.to_string(),
            inv.first_person_ok.to_string(),
        ],
    )?;
    match out.as_str() {
        "admit" => Ok(true),
        "reject" => Ok(false),
        _ => Err(format!("unknown rewrite decision from kernel: {out}")),
    }
}

pub fn kernel_admit_promotion(
    kernel_bin: &Path,
    pass_fp: usize,
    fail_tp: usize,
    pass_total: usize,
    fail_total: usize,
) -> Result<bool, String> {
    let out = run_kernel(
        kernel_bin,
        &[
            "promote".to_string(),
            pass_fp.to_string(),
            fail_tp.to_string(),
            pass_total.to_string(),
            fail_total.to_string(),
        ],
    )?;
    match out.as_str() {
        "promote" => Ok(true),
        "reject" => Ok(false),
        _ => Err(format!("unknown promotion decision from kernel: {out}")),
    }
}
