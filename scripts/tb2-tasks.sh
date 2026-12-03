#!/usr/bin/env bash
# Terminal-Bench 2.0 のタスク（https://github.com/harbor-framework/terminal-bench-2）を
# `botness run --headless --ephemeral --as-root --bench-jsonl` の 1 行 1 タスクの形に変換して標準出力に出す。
#   scripts/tb2-tasks.sh <terminal-bench-2 のディレクトリ> [タスク名 ...]  > tasks.jsonl
# タスク名を省くと、ビルド済みイメージがあり、難しさが easy / medium で、Agent の制限時間が 900 秒以下のものを全部出す。
# 採点は TB と同じく、終了後に tests/ を /tests に入れて test.sh を作業ディレクトリで動かし、reward.txt が 1 なら合格。
set -euo pipefail
root="${1:?usage: $0 <terminal-bench-2 dir> [task ...]}"
shift
# [section] の key の値（引用符を外す）
toml() { awk -v sec="[$2]" -v key="$3" '/^\[/{on=($0==sec)} on && $1==key {sub(/^[^=]*= */,""); gsub(/^"|"$/,""); print; exit}' "$1"; }

if [ $# -eq 0 ]; then
  set --
  for d in "$root"/*/; do
    t="$d/task.toml"
    [ -f "$t" ] || continue
    img="$(toml "$t" environment docker_image)"
    diff="$(toml "$t" metadata difficulty)"
    secs="$(toml "$t" agent timeout_sec)"
    [ -n "$img" ] && { [ "$diff" = easy ] || [ "$diff" = medium ]; } && awk -v s="${secs:-99999}" 'BEGIN{exit !(s<=900)}' || continue
    set -- "$@" "$(basename "$d")"
  done
fi

for id in "$@"; do
  d="$root/$id"
  t="$d/task.toml"
  img="$(toml "$t" environment docker_image)"
  [ -n "$img" ] || { echo "skip $id: no prebuilt docker_image" >&2; continue; }
  wd="$(awk 'toupper($1)=="WORKDIR"{w=$2} END{print w}' "$d/environment/Dockerfile" 2>/dev/null)"
  wd="${wd:-/app}"
  # 先頭の HTML コメント（canary）を除く
  instr="$(perl -0pe 's/\A(\s*<!--.*?-->)+\s*//s' "$d/instruction.md")"
  prompt="$instr

(Your working directory for this task is $wd. Do the work there, not in /workspace. Commands run as root. When you are done, reply with a short summary and no tool calls.)"
  check="mkdir -p /logs/verifier && cd $wd && bash /tests/test.sh; test \"\$(cat /logs/verifier/reward.txt 2>/dev/null)\" = 1"
  jq -cn --arg id "$id" --arg prompt "$prompt" --arg image "$img" --arg check "$check" --arg files "$(cd "$d/tests" && pwd)" \
    --arg at "$(toml "$t" agent timeout_sec)" --arg vt "$(toml "$t" verifier timeout_sec)" \
    '{id: $id, prompt: $prompt, image: $image, check: $check, check_files: $files,
      timeout_sec: ($at | tonumber? // 900), check_timeout_sec: ($vt | tonumber? // 900)}'
done
