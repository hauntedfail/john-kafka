#!/usr/bin/env python3
"""
John Kafka Async Honcho Prose Auditor (read-only).
Cascaded pipeline:
  Stage 1 (0% LLM): invokes `john-kafka check --stdin --surface streaming --json`
  Stage 2 (optional, --cascade-model): verifies Stage-1 syntax-only escalations
  with a low-cost OpenAI-compatible typed JSON classifier to keep FPR at 0%.
Prints exact `nochange` when no new AI-ism/syntax issues are detected in the target window.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import urllib.request
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import Any

STAGE2_SYSTEM_PROMPT = """あなたは日本語テキストのAI語・不自然な翻訳調構文を判定する厳格な審査器。
入力文を評価し、JSONオブジェクト1つだけを返せ（前置きやコードフェンス禁止）。
スキーマ:
{"verdict":"pass"|"fail","ai_calque":true|false,"reason":"20字以内の短い理由"}

ルール:
- 普通の事実訂正（「AではなくBだった」等）、正当な複合語、技術説明の普通の日本語は必ず verdict="pass"。
- 英語直訳AI語、修辞的な二項対立（「単なるAではなくBだ」）、空虚な前置き・おべっか・翻訳調動詞の多用は verdict="fail"。"""


def load_honcho_key(config_path: str) -> str:
    env_key = os.environ.get("JOHN_KAFKA_HONCHO_API_KEY", "").strip()
    if env_key:
        return env_key
    return json.loads(Path(config_path).expanduser().read_text(encoding="utf-8"))["apiKey"]


def honcho_post(base_url: str, workspace: str, key: str, path: str, body: dict[str, Any] | None = None) -> dict[str, Any]:
    url = f"{base_url.rstrip('/')}/v3/workspaces/{workspace}{path}"
    req = urllib.request.Request(
        url,
        data=json.dumps(body or {}).encode("utf-8"),
        headers={"Content-Type": "application/json", "Authorization": f"Bearer {key}"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=20) as resp:
        return json.loads(resp.read().decode("utf-8"))


def run_john_kafka_check(binary: str, text: str) -> dict[str, Any]:
    proc = subprocess.run(
        [binary, "check", "--stdin", "--surface", "streaming", "--json"],
        input=text,
        text=True,
        capture_output=True,
        check=True,
    )
    return json.loads(proc.stdout)


def run_stage2_classifier(base_url: str, api_key: str, model: str, text: str) -> dict[str, Any] | None:
    payload = {
        "model": model,
        "messages": [
            {"role": "system", "content": STAGE2_SYSTEM_PROMPT},
            {"role": "user", "content": f"発話:\n{text[:1800]}"},
        ],
        "temperature": 0,
        "max_tokens": 1024,
        "reasoning_effort": "low",
    }
    req = urllib.request.Request(
        f"{base_url.rstrip('/')}/chat/completions",
        data=json.dumps(payload).encode("utf-8"),
        headers={"Content-Type": "application/json", "Authorization": f"Bearer {api_key}"},
        method="POST",
    )
    with urllib.request.urlopen(req, timeout=30) as resp:
        body = json.loads(resp.read().decode("utf-8"))
    raw = (body["choices"][0]["message"].get("content") or "").strip()
    m = re.search(r"\{[\s\S]*\}", raw)
    if not m:
        return None
    try:
        return json.loads(m.group(0))
    except Exception:
        return None


def main() -> None:
    ap = argparse.ArgumentParser(description="John Kafka async Honcho prose auditor")
    ap.add_argument("--bin", default=os.environ.get("JOHN_KAFKA_BIN", "john-kafka"), help="Path to john-kafka binary")
    ap.add_argument("--honcho-url", default=os.environ.get("JOHN_KAFKA_HONCHO_URL", "http://127.0.0.1:8000"))
    ap.add_argument("--workspace", default=os.environ.get("JOHN_KAFKA_WORKSPACE", "default"))
    ap.add_argument("--honcho-config", default=os.environ.get("JOHN_KAFKA_HONCHO_CONFIG", "~/.hermes/honcho.json"))
    ap.add_argument("--skip-peers", default=os.environ.get("JOHN_KAFKA_HUMAN_PEERS", "user,owner"))
    ap.add_argument("--skip-sessions", default=os.environ.get("JOHN_KAFKA_SKIP_SESSIONS", "geminise-main"))
    ap.add_argument("--since-hours", type=int, default=4, help="Lookback window in hours")
    ap.add_argument("--max-sessions", type=int, default=20, help="Max recent sessions to inspect")
    ap.add_argument("--cascade-model", default=os.environ.get("JOHN_KAFKA_CASCADE_MODEL", ""), help="Optional Stage-2 LLM model")
    ap.add_argument("--llm-base-url", default=os.environ.get("JOHN_KAFKA_LLM_BASE_URL", "http://127.0.0.1:3425/v1"))
    ap.add_argument("--llm-api-key-env", default=os.environ.get("JOHN_KAFKA_LLM_API_KEY_ENV", "OPENAI_API_KEY"))
    ap.add_argument("--json", action="store_true", help="Emit JSON report even when clean")
    args = ap.parse_args()

    skip_peers = {p.strip() for p in args.skip_peers.split(",") if p.strip()} | {""}
    skip_sessions = {s.strip() for s in args.skip_sessions.split(",") if s.strip()}
    llm_key = os.environ.get(args.llm_api_key_env, "").strip()

    cutoff = datetime.now(timezone.utc) - timedelta(hours=args.since_hours)
    hkey = load_honcho_key(args.honcho_config)
    s1 = honcho_post(args.honcho_url, args.workspace, hkey, "/sessions/list", {"size": 100})
    pages = s1.get("pages", 1)
    sessions = honcho_post(args.honcho_url, args.workspace, hkey, f"/sessions/list?page={pages}", {"size": 100}).get("items", [])
    sessions.sort(key=lambda x: x.get("created_at", ""), reverse=True)

    findings: list[dict[str, Any]] = []
    scanned = 0
    for s in sessions[: args.max_sessions]:
        sid = s["id"]
        if sid in skip_sessions:
            continue
        ml = honcho_post(args.honcho_url, args.workspace, hkey, f"/sessions/{sid}/messages/list", {"size": 50})
        for m in ml.get("items", []):
            peer = m.get("peer_id", "")
            if peer in skip_peers:
                continue
            ts = m.get("created_at", "")
            try:
                dt = datetime.fromisoformat(ts.replace("Z", "+00:00"))
                if dt < cutoff:
                    continue
            except Exception:
                continue
            content = m.get("content", "")
            if not re.search(r"[\u3040-\u309f\u30a0-\u30ff]", content):
                continue
            if content.startswith(("[geminise", "[IMPORTANT:", '{"output":', "Gateway message")):
                continue
            scanned += 1
            rep = run_john_kafka_check(args.bin, content)
            hard_ids = [h["rule_id"] for h in rep["hard_hits"]]
            syn_ids = [h["rule_id"] for h in rep["syntax_hits"]]
            if not hard_ids and not rep["prefilter_escalate"]:
                continue

            stage2_verdict = None
            if not hard_ids and args.cascade_model and llm_key:
                try:
                    res = run_stage2_classifier(args.llm_base_url, llm_key, args.cascade_model, content)
                    if res and res.get("verdict") == "pass":
                        continue
                    stage2_verdict = res
                except Exception:
                    pass

            findings.append(
                {
                    "session_id": sid,
                    "peer": peer,
                    "created_at": ts,
                    "hard_hits": hard_ids,
                    "syntax_weight": rep["syntax_weight"],
                    "syntax_hits": syn_ids,
                    "stage2": stage2_verdict,
                }
            )

    if not findings and not args.json:
        print("nochange")
        return

    print(
        json.dumps(
            {
                "status": "clean" if not findings else "findings",
                "since_hours": args.since_hours,
                "scanned_messages": scanned,
                "findings_count": len(findings),
                "findings": findings[:25],
            },
            ensure_ascii=False,
            indent=2,
        )
    )


if __name__ == "__main__":
    main()
