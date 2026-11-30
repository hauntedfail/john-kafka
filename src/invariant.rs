//! Layer 2: deterministic invariant verifier for non-streaming local rewrites.
//! Ensures numbers, URLs, file paths, git SHAs, code spans, negation polarity,
//! first-person pronouns, and hard_ban==0 all survive a rewrite without silent drift.

use crate::detector::scan_text;
use crate::models::{Registry, RewriteInvariants, RewriteVerification, Surface};
use regex::Regex;

#[derive(Debug, PartialEq, Eq)]
struct ExtractedInvariants {
    numbers: Vec<String>,
    urls: Vec<String>,
    paths: Vec<String>,
    shas: Vec<String>,
    code_spans: Vec<String>,
    has_negation: bool,
    first_person: Vec<String>,
}

fn extract_invariants(text: &str) -> ExtractedInvariants {
    let num_re = Regex::new(r"\d+(?:\.\d+)?%?").expect("valid num regex");
    let url_re = Regex::new(r"https?://[^\s\)）」]+").expect("valid url regex");
    let path_re = Regex::new(r"(?:/[A-Za-z0-9._-]+){2,}").expect("valid path regex");
    let sha_re = Regex::new(r"\b[0-9a-f]{7,40}\b").expect("valid sha regex");
    let code_re = Regex::new(r"`([^`]+)`").expect("valid code regex");
    let neg_re = Regex::new(r"(?:ない|ません|なく|できず|不可|ゼロ|0件|禁止)").expect("valid neg regex");
    let fp_re = Regex::new(r"(?:私|あたし|僕|俺)").expect("valid fp regex");

    let mut numbers: Vec<String> = num_re.find_iter(text).map(|m| m.as_str().to_string()).collect();
    numbers.sort();

    let mut urls: Vec<String> = url_re.find_iter(text).map(|m| m.as_str().to_string()).collect();
    urls.sort();

    let mut paths: Vec<String> = path_re.find_iter(text).map(|m| m.as_str().to_string()).collect();
    paths.sort();

    let mut shas: Vec<String> = sha_re.find_iter(text).map(|m| m.as_str().to_string()).collect();
    shas.sort();

    let mut code_spans: Vec<String> = code_re
        .captures_iter(text)
        .filter_map(|c| c.get(1).map(|m| m.as_str().to_string()))
        .collect();
    code_spans.sort();

    let mut first_person: Vec<String> = fp_re.find_iter(text).map(|m| m.as_str().to_string()).collect();
    first_person.sort();
    first_person.dedup();

    ExtractedInvariants {
        numbers,
        urls,
        paths,
        shas,
        code_spans,
        has_negation: neg_re.is_match(text),
        first_person,
    }
}

pub fn evaluate_rewrite(
    registry: &Registry,
    original: &str,
    candidate: &str,
) -> RewriteVerification {
    let orig = extract_invariants(original);
    let cand = extract_invariants(candidate);
    let cand_scan = scan_text(registry, candidate, "<rewrite-candidate>", None, Surface::NonStreaming);

    let invariants = RewriteInvariants {
        hard_ban_count: cand_scan.hard_hits.len(),
        numbers_ok: orig.numbers == cand.numbers,
        urls_ok: orig.urls == cand.urls,
        paths_ok: orig.paths == cand.paths,
        shas_ok: orig.shas == cand.shas,
        code_spans_ok: orig.code_spans == cand.code_spans,
        negation_ok: orig.has_negation == cand.has_negation,
        first_person_ok: orig.first_person == cand.first_person,
    };

    let admissible = invariants.hard_ban_count == 0
        && invariants.numbers_ok
        && invariants.urls_ok
        && invariants.paths_ok
        && invariants.shas_ok
        && invariants.code_spans_ok
        && invariants.negation_ok
        && invariants.first_person_ok;

    RewriteVerification {
        admissible,
        kernel_verified: false,
        invariants,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_dropped_number_and_pronoun_drift() {
        let orig = "私は /srv/app/repo の `config.yaml` で 3 件の記録が commit a1b2c3d で壊れていないことを確認した。";
        let good = "私は /srv/app/repo の `config.yaml` で 3 件の一覧が commit a1b2c3d で壊れていないことを確認した。";
        let bad_num = "私は /srv/app/repo の `config.yaml` で 5 件の一覧が commit a1b2c3d で壊れていないことを確認した。";
        let bad_fp = "僕は /srv/app/repo の `config.yaml` で 3 件の一覧が commit a1b2c3d で壊れていないことを確認した。";

        let o = extract_invariants(orig);
        assert_eq!(o, extract_invariants(good));
        assert_ne!(o.numbers, extract_invariants(bad_num).numbers);
        assert_ne!(o.first_person, extract_invariants(bad_fp).first_person);
    }
}
