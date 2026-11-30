# AGENTS.md — John Kafka Map

Last reviewed: 2026-11-30

John Kafka (`john-kafka`) is a native Rust verification engine (sub-10ms cold start) backed by a machine-checked Lean 4 formal decision kernel (`JohnKafkaSpec`), enforcing Japanese AI-ism and AI-calque prose hygiene across multi-agent harnesses without stalling interactive streaming.

## Repository Map

- Project specification: [.birkin/config.yaml](.birkin/config.yaml)
- Overview and CLI reference: [README.md](README.md)
- Single-source prose registry: [registry/rules.json](registry/rules.json)
- Honcho-grounded evaluation corpus: [registry/corpus.json](registry/corpus.json)
- Empirical benchmark harness and results: [benchmarks/run_m0_benchmark.py](benchmarks/run_m0_benchmark.py), [benchmarks/m0-results.json](benchmarks/m0-results.json)
- Formal proof kernel: [lean/lakefile.toml](lean/lakefile.toml) (`JohnKafkaSpec` + `john-kafka-kernel`)
- Async Honcho auditor: [scripts/audit_honcho.py](scripts/audit_honcho.py)
- CI & release pipelines: [.github/workflows/ci.yml](.github/workflows/ci.yml), [.github/workflows/release.yml](.github/workflows/release.yml)

## Enforced Architecture DAG (`src/`)

Imports strictly point downward; `birkin check` and `birkin prove` enforce acyclicity and layer boundaries:

1. **core**: `src/constants.rs` (no internal imports)
2. **models**: `src/models.rs` -> `core`
3. **utils**: `src/normalizer.rs`, `src/kernel.rs` -> `core`, `models`
4. **engines**: `src/detector.rs`, `src/compiler.rs` -> `core`, `models`, `utils`
5. **orchestration**: `src/invariant.rs`, `src/eval.rs` -> `core`, `models`, `utils`, `engines`
6. **cli**: `src/cli.rs`, `src/lib.rs`, `src/main.rs` -> lower layers

## Formal Kernel (`lean/JohnKafkaSpec/`)

Zero `sorry` placeholders permitted; standard Lean axioms only:

- `Basic.lean`: `Surface`, `Action`, `SpanExclusion`, `RewriteInvariants`, `EvalStats`.
- `Policy.lean`: `exclusion_dominates_ban`, `streaming_never_blocks`, `edit_blocks_iff_hard_ban`, `non_streaming_rewrites_iff_hard_ban`, `rewrite_admissible_iff_all_invariants`, `nonzero_hard_ban_rejects_rewrite`, `broken_negation_rejects_rewrite`, `pronoun_drift_rejects_rewrite`, `promotion_requires_zero_fp`, `promotion_requires_tp`, `nonzero_fp_blocks_promotion`.
- `Kernel.lean`: `john-kafka-kernel` executable bound to Rust via differential parity (`john-kafka prove-kernel`).

## Non-Negotiable Invariants

- Streaming chat never blocks (`decideSurfaceAction .streaming h s ≠ .block`).
- Every rule in `registry/rules.json` ships with both `examples_pass` and `examples_fail` and must pass `john-kafka eval-rules` with 0 false positives.
- Non-streaming rewrites fail closed unless every deterministic invariant (numbers, URLs, paths, SHAs, code spans, negation polarity, first-person pronoun, `hard_ban == 0`) holds.
- Core Rust modules remain strictly offline (no network imports in `src/`).

## Canonical Verification Gate

```bash
cd lean && lake build && ./.lake/build/bin/john-kafka-kernel self-check && cd ..
cargo clippy --all-targets -- -D warnings
cargo test
cargo run --quiet -- --require-kernel eval-rules
cargo run --quiet -- --require-kernel prove-kernel
birkin check --run-verify
birkin prove
birkin receipt verify --require check,verify,prove
```
