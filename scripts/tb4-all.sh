#!/usr/bin/env bash
# Terminal-Bench 4.x の全タスクを tb4-team.sh で回す。先に solo（Bot 1 体）を全部、次に team（4 体）を全部。
#   scripts/tb4-all.sh <tasks ディレクトリ> <出力ディレクトリ> [並列数（既定 4）] [制限時間（秒、既定 28800）] [solo team]
# 結果は <出力>/<solo|team>/<タスク>/result.json。もう一度実行すると、result.json があるタスクは飛ばす。
# 集計: scripts/tb4-all.sh の出力ディレクトリに対して
#   jq -s 'group_by(.team) | map({team: .[0].team, n: length, passed: map(select(.passed)) | length, mean_reward: (map(.reward) | add / length)})' <出力>/*/*/result.json
set -uo pipefail
tasks="$(cd "${1:?usage: $0 <tasks dir> <out dir> [parallel] [budget secs] [modes...]}" && pwd)"
out="${2:?}"
par="${3:-4}"
budget="${4:-28800}"
shift $(( $# < 4 ? $# : 4 ))
if [ $# -gt 0 ]; then modes=("$@"); else modes=(solo team); fi
repo="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$out"
for m in "${modes[@]}"; do
  for d in "$tasks"/*/; do
    [ -f "$d/task.toml" ] || continue
    id="$(basename "$d")"
    [ -f "$out/$m/$id/result.json" ] && continue
    printf '%s\t%s\n' "$m" "$id"
  done
done | xargs -P "$par" -L 1 bash -c '
  m="$0"; id="$1"
  echo "$(date +%T) start $m $id" >> "'"$out"'/progress.log"
  TB_TEAM="$m" "'"$repo"'/scripts/tb4-team.sh" "'"$tasks"'/$id" clm "'"$out"'/$m/$id" "'"$budget"'" > /dev/null 2>&1 < /dev/null
  echo "$(date +%T) done  $m $id $(jq -c "{reward, passed, seconds, timed_out, skipped}" "'"$out"'/$m/$id/result.json" 2>/dev/null)" >> "'"$out"'/progress.log"
'
echo "$(date +%T) all done" >> "$out/progress.log"
