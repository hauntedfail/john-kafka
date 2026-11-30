# John Kafka (`john-kafka`)

Deterministic Rust engine and Lean 4 formal decision kernel (`JohnKafkaSpec`) for permanent Japanese AI-ism and AI-calque prose elimination across multi-agent harnesses (Hermes, Birkin, Sibyl Oracle, Magpie, and CLI coding agents).

## Architecture

1. **Upstream prevention (`compile-card`)**: compiles a deterministic <=15-line rule card stamped with the registry SHA-256 hash.
2. **Real-time deterministic layer (`check`, <10 ms, 0% LLM)**: masks fenced code blocks, inline code, URLs, quoted metadiscourse, and legitimate Japanese compounds, then enforces Lean-proved surface policies:
   - `edit`: blocks on `hard_ban` (exit 1).
   - `streaming`: never blocks or stalls (exit 0; logs telemetry only).
   - `non-streaming`: emits `rewrite_candidate` on `hard_ban` for single-pass local rewrite behind `verify-rewrite`.
3. **Async 3-tier Honcho auditor (`scripts/audit_honcho.py`)**: deterministic Rust pre-filter -> System-One typed classifier (`group/yvng` or `group/chloe`, or Clef/Jev) -> cross-family frontier judge (`group/lvmh` / `group/astral`), returning `nochange` when clean.
4. **Formal falsification & invariant gate (`eval-rules`, `verify-rewrite`, `prove-kernel`)**: enforces 0% false positives on real human/sister corpora (`examples_pass`) and fail-closed invariant preservation for non-streaming rewrites, cross-checked against Lean 4 `john-kafka-kernel`.

## Quick Start

```bash
cd lean && lake build && cd ..
cargo build --release
./target/release/john-kafka --require-kernel eval-rules
./target/release/john-kafka --require-kernel prove-kernel
./target/release/john-kafka compile-card
./target/release/john-kafka --require-kernel check path/to/file.md --surface edit
```

## CI & Releases

- [`.github/workflows/ci.yml`](.github/workflows/ci.yml) verifies Lean 4 proofs, `john-kafka-kernel self-check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `eval-rules`, `prove-kernel`, `compile-card`, and Python auditor syntax across Ubuntu, macOS, and Windows (mirrored by `verify.check_ci_parity: true` in [`.birkin/config.yaml`](.birkin/config.yaml)).
- [`.github/workflows/release.yml`](.github/workflows/release.yml) builds and verifies signed tag releases (`v*`) for `darwin-arm64`, `linux-amd64`, and `windows-amd64.exe` with `SHA256SUMS`.
