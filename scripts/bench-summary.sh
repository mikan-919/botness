#!/usr/bin/env bash
# --bench-jsonl の結果とトレースを 1 行に集計する。A/B で同じタスクを回したものを並べて比べる。
#   scripts/bench-summary.sh <結果.jsonl> <トレース.jsonl> [ラベル]
set -euo pipefail
res="${1:?usage: $0 <results.jsonl> <trace.jsonl> [label]}"
trace="${2:?}"
label="${3:-$(basename "$res" .jsonl)}"
jq -rs --arg label "$label" --slurpfile t "$trace" '
  (map(select(.passed != null))) as $r
  | ($t | map(.input_tokens) | add // 0) as $in
  | ($t | map(.cache_read_tokens) | add // 0) as $cr
  | [ $label,
      "passed \($r | map(select(.passed)) | length)/\($r | length)",
      "llm_calls \($t | length)",
      "input_tokens \($in)",
      "cache_read \(if $in > 0 then ($cr * 100 / $in | floor) else 0 end)%",
      "output_tokens \($t | map(.output_tokens) | add // 0)",
      "condense \($t | map(.tools[]? | select(.name == "condense")) | length)",
      "minutes \((map(.seconds // 0) | add) / 60 | floor)"
    ] | join("  ")' "$res"
