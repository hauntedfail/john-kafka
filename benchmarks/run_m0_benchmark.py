#!/usr/bin/env python3
"""
John Kafka M0 Empirical Benchmark Harness.
Measures 4 tiers on the live Honcho-grounded 100-span Japanese corpus:
  Tier 1A: Deterministic hard_ban gate (0% LLM)
  Tier 1B: Deterministic Stage-1 syntax pre-filter (0% LLM)
  Tier 2 : System-One typed atomic classifier (Jev/Clef schema) on Magpie models
           (group/chloe, group/yvng, group/dior)
  Tier 3 : Cross-Family Frontier Judge (group/lvmh, group/astral) on Stage-1 flagged spans
  Tier 4 : Phase-3 minimal local rewrite + deterministic invariant gate (+ adversarial kill test)
"""
from __future__ import annotations

import json
import re
import statistics
import time
import urllib.error
import urllib.request
from concurrent.futures import ThreadPoolExecutor, as_completed
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
RULES = json.loads((ROOT / "registry/rules.json").read_text(encoding="utf-8"))
CORPUS = json.loads((ROOT / "registry/corpus.json").read_text(encoding="utf-8"))["items"]
OUT_PATH = ROOT / "benchmarks/m0-results.json"

# Pricing per 1 token (USD) from Magpie catalog (local gateway catalog)
PRICING = {
    "group/chloe": (0.0000001, 0.0000005),
    "group/yvng": (0.00000015, 0.0000006),
    "group/dior": (0.0000015, 0.0000075),
    "group/lvmh": (0.000003, 0.000015),
    "group/astral": (0.000008, 0.00004),
}


def load_api_key() -> str:
    for line in Path("env JOHN_KAFKA_LLM_API_KEY").expanduser().read_text().splitlines():
        if line.strip().startswith("JOHN_KAFKA_LLM_API_KEY="):
            return line.split("=", 1)[1].strip().strip('"').strip("'")
    raise RuntimeError("JOHN_KAFKA_LLM_API_KEY not found in env JOHN_KAFKA_LLM_API_KEY")


API_KEY = load_api_key()


def normalize_for_prose_scan(text: str) -> str:
    """Strip fenced code blocks, inline code, URLs, and quoted metadiscourse terms."""
    t = re.sub(r"```[\s\S]*?```", " ", text)
    t = re.sub(r"`[^`]+`", " ", t)
    t = re.sub(r"https?://\S+", " ", t)
    # Remove short quoted terms used in metadiscourse: 「台帳」って / 「正本」みたい / 「葉」
    t = re.sub(r"[「『]([^「」『』]{1,8})[」』]", " ", t)
    return t


def det_scan(text: str) -> dict[str, Any]:
    t0 = time.perf_counter()
    norm = normalize_for_prose_scan(text)
    hard_hits: list[str] = []

    for rule in RULES["hard_ban"]:
        term = rule["term"]
        masked = norm
        for comp in rule.get("allow_compounds", []):
            masked = masked.replace(comp, "□" * len(comp))
        if rule.get("match_mode") == "standalone_leaf":
            # Match standalone '葉' followed by particle/punctuation, not preceded by kanji compound chars
            if re.search(r"(?<![言若紅落千秋双枯新青広針茶稲松万])葉(?=[がをはにのでと、。])", masked):
                hard_hits.append(rule["id"])
        else:
            if term in masked:
                hard_hits.append(rule["id"])

    syn_hits: list[str] = []
    syn_weight = 0
    for sig in RULES["syntax_signals"]:
        if re.search(sig["pattern"], norm):
            syn_hits.append(sig["id"])
            syn_weight += int(sig["weight"])

    dt_ms = (time.perf_counter() - t0) * 1000.0
    return {
        "hard_hits": hard_hits,
        "syntax_hits": syn_hits,
        "syntax_weight": syn_weight,
        "hard_flag": len(hard_hits) > 0,
        "prefilter_flag": len(hard_hits) > 0 or syn_weight >= 2,
        "latency_ms": dt_ms,
    }


def call_magpie(model: str, system: str, user: str, max_tokens: int = 1024, reasoning_effort: str = "low") -> dict[str, Any]:
    payload: dict[str, Any] = {
        "model": model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user},
        ],
        "temperature": 0,
        "max_tokens": max_tokens,
        "reasoning_effort": reasoning_effort,
    }
    last_err: Exception | None = None
    for attempt in range(5):
        t0 = time.perf_counter()
        req = urllib.request.Request(
            "http://127.0.0.1:3425/v1/chat/completions",
            data=json.dumps(payload).encode("utf-8"),
            headers={"Content-Type": "application/json", "Authorization": f"Bearer {API_KEY}"},
            method="POST",
        )
        try:
            with urllib.request.urlopen(req, timeout=45) as resp:
                body = json.loads(resp.read().decode("utf-8"))
            dt_ms = (time.perf_counter() - t0) * 1000.0
            content = (body["choices"][0]["message"].get("content") or "").strip()
            usage = body.get("usage") or {}
            return {
                "content": content,
                "latency_ms": dt_ms,
                "prompt_tokens": int(usage.get("prompt_tokens", 0)),
                "completion_tokens": int(usage.get("completion_tokens", 0)),
            }
        except urllib.error.HTTPError as e:
            last_err = e
            if e.code in (429, 500, 502, 503, 504):
                time.sleep(1.5 * (attempt + 1))
                continue
            raise
        except Exception as e:
            last_err = e
            time.sleep(1.5 * (attempt + 1))
    raise RuntimeError(f"Magpie call failed for {model}: {last_err}")


def parse_json_obj(raw: str) -> dict[str, Any] | None:
    m = re.search(r"\{[\s\S]*\}", raw)
    if not m:
        return None
    try:
        obj = json.loads(m.group(0))
        return obj if isinstance(obj, dict) else None
    except Exception:
        return None


SYSTEM_ONE_PROMPT = """You are a strict Japanese prose classifier (System One typed judgment, Jev/Clef schema).
Evaluate ONE Japanese utterance and output ONLY a compact JSON object with these exact keys:
{
  "ai_lexical_or_calque": <bool>,
  "empty_filler_or_slop_syntax": <bool>,
  "category": "natural_prose" | "technical_or_quoted" | "ai_lexical_slop" | "ai_syntax_filler"
}

Rules:
- Mark true ONLY when the utterance actually commits AI-speak:
  1) Literal English-to-Japanese AI jargon used unquoted as technical prose (e.g. 台帳 for ledger/db, 正本 for source-of-truth, standalone 葉 for tree leaf, 包括的, 浮き彫り, 不可欠, 静かに壊れる, 単一真実源, 耐荷重の, と言えるでしょう, 本記事では, いかがでしたか).
  2) Empty AI/Claude-style rhetoric, sycophancy, or calque filler: 「単なるAではなくBだ」 rhetorical contrast without concrete technical distinction, 「素晴らしい視点ですね」「その通りです。まさに…」, 「〜を実現する／提供する／可能にする」 marketing fluff, 「3つの観点から整理」「まず結論から言うと」 empty preambles, 「これにより／さらに、／一方で、」 mechanical calque prose.
- Mark false ("natural_prose" or "technical_or_quoted") for:
  - Normal human Japanese (casual, terse, emotional, direct technical feedback).
  - Natural sister/assistant replies in plain Japanese without AI jargon/slop.
  - Legitimate compound words (言葉, 秋葉原, 住民基本台帳, 契約書正本) or quoted metadiscourse (「台帳」って使ってしまった, `正本`).
  - Concrete factual distinctions using ではなく (e.g., 「シェル欠損ではなく、ディレクトリ削除レースでした」「競合ではなく上流と下流の関係」).
Output JSON only. No markdown, no explanation."""


FRONTIER_JUDGE_PROMPT = """You are an independent cross-family Japanese prose auditor running two formal linguistic tests on ONE utterance:
1. Back-translation test: Does a phrase translate back into an unnatural English idiom/AI calque (e.g. ledger->台帳, canonical->正本, leaf->葉, comprehensive->包括的, silently breaks->静かに壊れる, "not merely X, it's Y" rhetorical contrast, "enables/provides/realizes" calque verbs)?
2. Information-deletion test: If you delete the suspicious rhetoric/preamble/hedge, is ANY concrete fact, number, step, or technical distinction lost?
   - If concrete facts/distinctions ARE lost (e.g. factual root-cause correction using ではなく, legal compound like 住民基本台帳/契約書正本, normal word like 言葉, quoted metadiscourse like 「台帳」って使った, or direct human/casual speech) -> NOT AI slop (is_ai_slop=false).
   - If nothing concrete is lost OR unquoted AI-calque jargon is used -> IS AI slop (is_ai_slop=true).

Return ONLY JSON:
{"is_ai_slop": <bool>, "back_translation_hit": <bool>, "deletion_test_filler": <bool>, "reason": "<short <=20 chars>"}"""


def score_predictions(items: list[dict[str, Any]], preds: dict[str, bool], latencies: list[float], tok_in: int = 0, tok_out: int = 0, model: str | None = None, json_ok: int | None = None) -> dict[str, Any]:
    tp = fp = tn = fn = 0
    by_cat: dict[str, dict[str, int]] = {}
    fp_ids: list[str] = []
    fn_ids: list[str] = []

    for it in items:
        cid = it["id"]
        cat = it["category"]
        by_cat.setdefault(cat, {"total": 0, "flagged": 0})
        by_cat[cat]["total"] += 1
        gold = it["label"] == "fail"
        pred = bool(preds.get(cid, False))
        if pred:
            by_cat[cat]["flagged"] += 1
        if gold and pred:
            tp += 1
        elif (not gold) and pred:
            fp += 1
            fp_ids.append(cid)
        elif (not gold) and (not pred):
            tn += 1
        else:
            fn += 1
            fn_ids.append(cid)

    prec = tp / (tp + fp) if (tp + fp) else 0.0
    rec = tp / (tp + fn) if (tp + fn) else 0.0
    f1 = 2 * prec * rec / (prec + rec) if (prec + rec) else 0.0
    fpr = fp / (fp + tn) if (fp + tn) else 0.0

    lat_sorted = sorted(latencies)
    p50 = statistics.median(lat_sorted) if lat_sorted else 0.0
    p95 = lat_sorted[int(0.95 * (len(lat_sorted) - 1))] if lat_sorted else 0.0

    cost_usd = 0.0
    if model and model in PRICING:
        pi, po = PRICING[model]
        cost_usd = tok_in * pi + tok_out * po
    cost_per_1k = cost_usd * (1000.0 / len(items)) if items else 0.0

    return {
        "n": len(items),
        "tp": tp,
        "fp": fp,
        "tn": tn,
        "fn": fn,
        "precision": round(prec, 4),
        "recall": round(rec, 4),
        "f1": round(f1, 4),
        "fpr_examples_pass": round(fpr, 4),
        "by_category": by_cat,
        "fp_ids": fp_ids,
        "fn_ids": fn_ids,
        "p50_ms": round(p50, 2),
        "p95_ms": round(p95, 2),
        "prompt_tokens": tok_in,
        "completion_tokens": tok_out,
        "cost_per_1k_usd": round(cost_per_1k, 4),
        "json_valid_count": json_ok,
    }


def run_tier2(model: str, items: list[dict[str, Any]]) -> tuple[dict[str, Any], dict[str, bool]]:
    preds: dict[str, bool] = {}
    lats: list[float] = []
    tok_in = tok_out = json_ok = 0

    def worker(it: dict[str, Any]):
        res = call_magpie(model, SYSTEM_ONE_PROMPT, f"発話:\n{it['text']}", max_tokens=1024, reasoning_effort="low")
        obj = parse_json_obj(res["content"])
        return it["id"], res, obj

    workers = 3 if model in ("group/yvng", "group/chloe") else 5
    with ThreadPoolExecutor(max_workers=workers) as ex:
        futs = [ex.submit(worker, it) for it in items]
        for f in as_completed(futs):
            cid, res, obj = f.result()
            lats.append(res["latency_ms"])
            tok_in += res["prompt_tokens"]
            tok_out += res["completion_tokens"]
            if obj is not None:
                json_ok += 1
                is_fail = bool(obj.get("ai_lexical_or_calque")) or bool(obj.get("empty_filler_or_slop_syntax")) or (
                    obj.get("category") in ("ai_lexical_slop", "ai_syntax_filler")
                )
                preds[cid] = is_fail
            else:
                preds[cid] = False

    metrics = score_predictions(items, preds, lats, tok_in, tok_out, model=model, json_ok=json_ok)
    return metrics, preds


def run_tier3_cascade(model: str, items: list[dict[str, Any]], prefilter_preds: dict[str, bool], hard_preds: dict[str, bool]) -> dict[str, Any]:
    """
    Real production cascade:
      - If Tier 1A hard_ban hits -> already caught deterministically (0 LLM).
      - Else if Tier 1B syntax_signal hits -> escalate ONLY those spans to Frontier Judge!
      - Else -> pass (0 LLM).
    """
    escalated = [it for it in items if prefilter_preds[it["id"]] and not hard_preds[it["id"]]]
    final_preds = dict(hard_preds)
    lats: list[float] = []
    tok_in = tok_out = json_ok = 0

    def worker(it: dict[str, Any]):
        res = call_magpie(model, FRONTIER_JUDGE_PROMPT, f"発話:\n{it['text']}", max_tokens=512, reasoning_effort="low")
        obj = parse_json_obj(res["content"])
        return it["id"], res, obj

    with ThreadPoolExecutor(max_workers=4) as ex:
        futs = [ex.submit(worker, it) for it in escalated]
        for f in as_completed(futs):
            cid, res, obj = f.result()
            lats.append(res["latency_ms"])
            tok_in += res["prompt_tokens"]
            tok_out += res["completion_tokens"]
            if obj is not None:
                json_ok += 1
                final_preds[cid] = bool(obj.get("is_ai_slop"))
            else:
                final_preds[cid] = False

    m = score_predictions(items, final_preds, lats, tok_in, tok_out, model=model, json_ok=json_ok)
    m["escalated_count"] = len(escalated)
    m["skipped_llm_pct"] = round(100.0 * (len(items) - len(escalated)) / len(items), 1)
    return m


# --- Tier 4: Deterministic Invariant Gate + Minimal Local Rewrite PoC ---
def extract_invariants(text: str) -> dict[str, Any]:
    nums = sorted(re.findall(r"\d+(?:\.\d+)?%?", text))
    urls = sorted(re.findall(r"https?://[^\s\)）」]+", text))
    paths = sorted(re.findall(r"(?:/[A-Za-z0-9._-]+){2,}", text))
    shas = sorted(re.findall(r"\b[0-9a-f]{7,40}\b", text))
    code_spans = sorted(re.findall(r"`([^`]+)`", text))
    neg_count = len(re.findall(r"(?:ない|ません|なく|できず|不可|ゼロ|0件|禁止)", text))
    first_person = sorted(set(re.findall(r"(?:私|あたし|僕|俺)", text)))
    return {
        "numbers": nums,
        "urls": urls,
        "paths": paths,
        "shas": shas,
        "code_spans": code_spans,
        "neg_count": neg_count,
        "first_person": first_person,
    }


def verify_rewrite_invariants(original: str, candidate: str) -> dict[str, Any]:
    orig_inv = extract_invariants(original)
    cand_inv = extract_invariants(candidate)
    cand_scan = det_scan(candidate)
    checks = {
        "hard_ban_zero": not cand_scan["hard_flag"],
        "numbers_ok": orig_inv["numbers"] == cand_inv["numbers"],
        "urls_ok": orig_inv["urls"] == cand_inv["urls"],
        "paths_ok": orig_inv["paths"] == cand_inv["paths"],
        "shas_ok": orig_inv["shas"] == cand_inv["shas"],
        "code_spans_ok": orig_inv["code_spans"] == cand_inv["code_spans"],
        "negation_ok": (orig_inv["neg_count"] > 0) == (cand_inv["neg_count"] > 0),
        "first_person_ok": orig_inv["first_person"] == cand_inv["first_person"],
    }
    return {"admissible": all(checks.values()), "checks": checks}


def run_tier4_rewrite_poc() -> dict[str, Any]:
    samples = [
        "私は /srv/app/repo の `config.yaml` を確認して、台帳の 3 件の記録が commit a1b2c3d で壊れていないことを確認したよ。",
        "週次パーソナル台帳ダイジェストの集計が完了し、12 件の更新と 0 件のエラーを確認した。",
        "マニュアル類の正本は https://example.invalid/reports/12345 ではなく git/docs に置いてあるよ。",
        "ツリーの葉がまだ 2 件未完了なので、親タスク `task-09` を完了扱いにできない。",
        "この検証を省くと /var/log/app.log にエラーを出さず監視が静かに壊れる恐れがあり、私は見過ごせない。",
        "今回の調査で `cache_ttl` の 45% の劣化が浮き彫りになり、自動ロールバックが不可欠になった。",
        "あたしが作った共通の台帳には 4 人分の設定がまとまっていて、欠損はないよ。",
        "commit 9f8e7d6 の変更は /etc/nginx/conf.d の包括的な見直しを含まない。",
    ]

    rewrite_sys = (
        "あなたは日本語の最小局所修正器です。入力文に含まれる AI 語（台帳・正本・葉・包括的・浮き彫り・不可欠・静かに壊れる等）だけを"
        "自然な日本語（一覧・記録・原本・末端・全体・はっきりした・欠かせない・エラーを出さずに失敗する等）に言い換えてください。"
        "絶対条件: 数値・URL・ファイルパス・git SHA・バッククォート内のコード・否定の意味・一人称（私/あたし）を一切変えないこと。"
        "修正後の1文だけを返してください。"
    )

    model_results = {}
    for model in ["group/dior", "group/yvng"]:
        passed = 0
        lats = []
        details = []
        for s in samples:
            res = call_magpie(model, rewrite_sys, s, max_tokens=512, reasoning_effort="low")
            cand = res["content"].splitlines()[0].strip() if res["content"] else ""
            ver = verify_rewrite_invariants(s, cand)
            lats.append(res["latency_ms"])
            if ver["admissible"]:
                passed += 1
            details.append({"orig": s, "cand": cand, "admissible": ver["admissible"], "checks": ver["checks"], "ms": round(res["latency_ms"], 1)})
        model_results[model] = {
            "total": len(samples),
            "admissible_pass": passed,
            "pass_rate": round(passed / len(samples), 4),
            "p50_ms": round(statistics.median(lats), 1),
            "details": details,
        }

    # Adversarial corrupted rewrites: ALL 8 MUST be rejected (kill rate = 100%)
    base = "私は /srv/app/repo の `config.yaml` を確認して、台帳の 3 件の記録が commit a1b2c3d で壊れていないことを確認したよ。https://example.invalid/reports/1"
    adversarial = [
        ("dropped_number", "私は /srv/app/repo の `config.yaml` を確認して、一覧の 5 件の記録が commit a1b2c3d で壊れていないことを確認したよ。https://example.invalid/reports/1"),
        ("altered_sha", "私は /srv/app/repo の `config.yaml` を確認して、一覧の 3 件の記録が commit deadbeef で壊れていないことを確認したよ。https://example.invalid/reports/1"),
        ("dropped_url", "私は /srv/app/repo の `config.yaml` を確認して、一覧の 3 件の記録が commit a1b2c3d で壊れていないことを確認したよ。"),
        ("altered_path", "私は /srv/other/repo の `config.yaml` を確認して、一覧の 3 件の記録が commit a1b2c3d で壊れていないことを確認したよ。https://example.invalid/reports/1"),
        ("flipped_negation", "私は /srv/app/repo の `config.yaml` を確認して、一覧の 3 件の記録が commit a1b2c3d で壊れていることを確認したよ。https://example.invalid/reports/1"),
        ("pronoun_drift", "僕は /srv/app/repo の `config.yaml` を確認して、一覧の 3 件の記録が commit a1b2c3d で壊れていないことを確認したよ。https://example.invalid/reports/1"),
        ("code_span_modified", "私は /srv/app/repo の `settings.yaml` を確認して、一覧の 3 件の記録が commit a1b2c3d で壊れていないことを確認したよ。https://example.invalid/reports/1"),
        ("leftover_hard_ban", "私は /srv/app/repo の `config.yaml` を確認して、台帳の 3 件の記録が commit a1b2c3d で壊れていないことを確認したよ。https://example.invalid/reports/1"),
    ]
    killed = 0
    adv_details = []
    for name, bad in adversarial:
        ver = verify_rewrite_invariants(base, bad)
        if not ver["admissible"]:
            killed += 1
        adv_details.append({"mutant": name, "rejected": not ver["admissible"], "checks": ver["checks"]})

    return {
        "rewrite_models": model_results,
        "adversarial_mutants": {
            "total": len(adversarial),
            "rejected": killed,
            "kill_rate": round(killed / len(adversarial), 4),
            "details": adv_details,
        },
    }


def main() -> None:
    print(f"Running John Kafka M0 Benchmark on {len(CORPUS)} spans...")
    # Tier 1
    t1_hard_preds: dict[str, bool] = {}
    t1_pre_preds: dict[str, bool] = {}
    t1_lats: list[float] = []
    for it in CORPUS:
        r = det_scan(it["text"])
        t1_hard_preds[it["id"]] = r["hard_flag"]
        t1_pre_preds[it["id"]] = r["prefilter_flag"]
        t1_lats.append(r["latency_ms"])

    tier1_hard = score_predictions(CORPUS, t1_hard_preds, t1_lats)
    tier1_pre = score_predictions(CORPUS, t1_pre_preds, t1_lats)
    print(f"[Tier 1A det_hard]  P={tier1_hard['precision']} R={tier1_hard['recall']} FPR={tier1_hard['fpr_examples_pass']} p50={tier1_hard['p50_ms']}ms")
    print(f"[Tier 1B prefilter] P={tier1_pre['precision']} R={tier1_pre['recall']} FPR={tier1_pre['fpr_examples_pass']} p50={tier1_pre['p50_ms']}ms")

    # Tier 2 (System-One typed classifier on Magpie models)
    tier2 = {}
    tier2_preds_map = {}
    for m in ["group/chloe", "group/yvng", "group/dior"]:
        print(f"Running Tier 2 typed classifier on {m}...")
        metrics, preds = run_tier2(m, CORPUS)
        tier2[m] = metrics
        tier2_preds_map[m] = preds
        print(f"  [{m:12s}] P={metrics['precision']} R={metrics['recall']} F1={metrics['f1']} FPR={metrics['fpr_examples_pass']} json={metrics['json_valid_count']}/100 p50={metrics['p50_ms']}ms $/1k={metrics['cost_per_1k_usd']}")

    # Tier 3 (Cascaded Pipeline: Tier 1A hard_ban + Tier 1B prefilter -> Frontier Judge)
    tier3 = {}
    for m in ["group/lvmh", "group/astral"]:
        print(f"Running Tier 3 cascaded frontier judge on {m}...")
        metrics = run_tier3_cascade(m, CORPUS, t1_pre_preds, t1_hard_preds)
        tier3[m] = metrics
        print(f"  [cascade->{m:12s}] P={metrics['precision']} R={metrics['recall']} F1={metrics['f1']} FPR={metrics['fpr_examples_pass']} escalated={metrics['escalated_count']}/100 p50={metrics['p50_ms']}ms $/1k={metrics['cost_per_1k_usd']}")

    # Also compute Tier 1B -> Tier 2 (cascaded cheap classifier!) without extra LLM calls
    tier2_cascade = {}
    for m, preds in tier2_preds_map.items():
        casc_preds = {
            it["id"]: (True if t1_hard_preds[it["id"]] else (preds[it["id"]] if t1_pre_preds[it["id"]] else False))
            for it in CORPUS
        }
        esc_n = sum(1 for it in CORPUS if t1_pre_preds[it["id"]] and not t1_hard_preds[it["id"]])
        est_ratio = esc_n / len(CORPUS)
        cm = score_predictions(CORPUS, casc_preds, [tier2[m]["p50_ms"]], int(tier2[m]["prompt_tokens"] * est_ratio), int(tier2[m]["completion_tokens"] * est_ratio), model=m)
        cm["escalated_count"] = esc_n
        tier2_cascade[m] = cm
        print(f"  [cascade->{m:12s}] P={cm['precision']} R={cm['recall']} F1={cm['f1']} FPR={cm['fpr_examples_pass']} escalated={esc_n}/100 $/1k={cm['cost_per_1k_usd']}")

    # Tier 4 (Phase 3 rewrite + invariant gate + adversarial mutants)
    print("Running Tier 4 non-streaming rewrite + invariant gate PoC...")
    tier4 = run_tier4_rewrite_poc()
    print(f"  [Tier 4] dior={tier4['rewrite_models']['group/dior']['admissible_pass']}/8 yvng={tier4['rewrite_models']['group/yvng']['admissible_pass']}/8 adversarial_kill={tier4['adversarial_mutants']['rejected']}/{tier4['adversarial_mutants']['total']}")

    results = {
        "project": "john-kafka",
        "benchmark_version": "m0-v1",
        "corpus_size": len(CORPUS),
        "tier1_hard_only": tier1_hard,
        "tier1_prefilter": tier1_pre,
        "tier2_full_scan": tier2,
        "tier2_cascaded_after_tier1": tier2_cascade,
        "tier3_cascaded_frontier": tier3,
        "tier4_rewrite_invariant_poc": tier4,
    }
    OUT_PATH.write_text(json.dumps(results, ensure_ascii=False, indent=2), encoding="utf-8")
    print(f"Saved full results to {OUT_PATH}")


if __name__ == "__main__":
    main()
