#!/usr/bin/env bash
# Terminal-Bench 4.x のタスク 1 件を、4 体の Bot のチーム（examples/tb-team）で DeLM を使って解かせ、採点する。
#   [TB_TEAM=solo] scripts/tb4-team.sh <タスクのディレクトリ> <clm|compact> <出力ディレクトリ> [制限時間（秒、既定 7200）]
# TB_TEAM=solo なら Bot 1 体（examples/tb-team/solo.md）で解く。
# 使い捨ての BOTNESS_HOME で botnessd を立て、lead に指示を送り、全員が止まるか制限時間で打ち切る。
# 解けなかった（docker-compose のタスク、イメージを作れない、Bot が起動しない）ときも、passed: false の result.json を書く。
# 採点は Harbor の separate verifier と同じく、tests/Dockerfile から作った新しいコンテナに task.toml の artifacts だけを
# 移して /tests/test.sh を動かし、/logs/verifier/reward.txt を読む。
# 出力: result.json、traces.jsonl（全 Bot の LLM 呼び出し）、botness.db、daemon.log、verifier.log
# 前提: nix develop の中で、target/debug/botnessd と botness、musl の botness-runner がビルド済み。
set -uo pipefail
task="$(cd "${1:?usage: $0 <task dir> <clm|compact> <out dir> [budget secs]}" && pwd)"
arm="${2:?}"
out="${3:?}"
budget="${4:-7200}"
[ "$arm" = clm ] || [ "$arm" = compact ] || { echo "arm must be clm or compact" >&2; exit 2; }
repo="$(cd "$(dirname "$0")/.." && pwd)"
id="$(basename "$task")"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
team="${TB_TEAM:-team}"
if [ "$team" = solo ]; then bots=(lead); else bots=(lead researcher engineer verifier); fi
log() { echo "$(date +%T) [$id $arm $team] $*" | tee -a "$out/run.log" >&2; }
# 解けずに終わるとき。採点では不合格として数える
give_up() {
  log "$1"
  jq -cn --arg id "$id" --arg arm "$arm" --arg team "$team" --arg why "$1" \
    '{id: $id, arm: $arm, team: $team, reward: 0, passed: false, seconds: 0, timed_out: false, skipped: $why}' | tee "$out/result.json"
  exit "$2"
}

[ -f "$task/environment/docker-compose.yaml" ] && give_up "docker-compose task (not supported)" 3
toml() { awk -v sec="[$2]" -v key="$3" '/^\[/{on=($0==sec)} on && $1==key {sub(/^[^=]*= */,""); gsub(/^"|"$/,""); print; exit}' "$1"; }

# イメージ（タスク名ごとに作り、2 回目からはキャッシュ）
img="botness-tb4/$id:agent"
vimg="botness-tb4/$id:verifier"
log "building images"
docker build -q -t "$img" "$task/environment" >> "$out/build.log" 2>&1 || give_up "agent image build failed" 4
docker build -q -t "$vimg" "$task/tests" >> "$out/build.log" 2>&1 || give_up "verifier image build failed" 4
wd="$(awk 'toupper($1)=="WORKDIR"{w=$2} END{print w}' "$task/environment/Dockerfile")"
wd="${wd:-/app}"

# 使い捨ての BOTNESS_HOME（UNIX ソケットのパス長の制限があるので短い場所に作る）
home="$(mktemp -d /tmp/bt-XXXXXX)"
log "home $home"
src="${BOTNESS_HOME:-$HOME/.botness}"
[ -f "$src/.env" ] && ln -s "$src/.env" "$home/.env"
{
  echo "[defaults]"
  grep -E '^(model_provider|model_id) *=' <(awk '/^\[/{on=($0=="[defaults]")} on' "$src/config.toml")
  echo "docker_image = \"$img\""
  echo "context_window = 32000"
  echo "max_steps_per_wake = 150"
  echo "run_as_root = true"
  echo "unattended = true"
  echo "condense = $([ "$arm" = clm ] && echo true || echo false)"
  echo
  # [providers.*] を写す。requests_per_minute は外す（ベンチでは上限で待たせない）
  awk '/^\[providers\./{on=1} /^\[/ && !/^\[providers\./{on=0} on' "$src/config.toml" | grep -v '^requests_per_minute'
} > "$home/config.toml"
for b in "${bots[@]}"; do
  mkdir -p "$home/bots/$b"
  { echo "name = \"$b\""; [ "$b" = lead ] || echo 'container = "lead"'; } > "$home/bots/$b/bot.toml"
  if [ "$team" = solo ]; then
    cp "$repo/examples/tb-team/solo.md" "$home/bots/$b/SOUL.md"
  else
    cp "$repo/examples/tb-team/AGENTS.md" "$home/bots/$b/AGENTS.md"
    cp "$repo/examples/tb-team/$b.md" "$home/bots/$b/SOUL.md"
  fi
done

export BOTNESS_HOME="$home"
"$repo/target/debug/botnessd" > "$out/daemon.log" 2>&1 &
daemon=$!
for _ in $(seq 60); do [ -S "$home/daemon.sock" ] && break; sleep 1; done
ctl() { "$repo/target/debug/botness" ctl "$@"; }
# 全員の起動（コンテナの作成）を待つ
for _ in $(seq 120); do [ "$(ctl status 2>/dev/null | grep -cE '^  [a-z]+ +idle ')" -ge "${#bots[@]}" ] && break; sleep 2; done
if [ "$(ctl status 2>/dev/null | grep -cE '^  [a-z]+ +idle ')" -lt "${#bots[@]}" ]; then
  ctl status >> "$out/run.log" 2>&1
  kill "$daemon"; give_up "not all bots started" 6
fi

instr="$(perl -0pe 's/\A(\s*<!--.*?-->)+\s*//s' "$task/instruction.md")"
prompt="$instr

(Terminal-Bench task \`$id\`. The working directory is $wd. You have about $((budget / 60)) minutes in total$([ "$team" = solo ] || echo " for the whole team"). The output files that will be graded are: $(perl -0ne 'print join(", ", $1 =~ /"([^"]+)"/g) if /^artifacts\s*=\s*\[(.*?)\]/ms' "$task/task.toml").)"
start=$(date +%s)
ctl send lead "$prompt" || { kill "$daemon"; give_up "send failed" 5; }
log "sent the task to lead"

# 全員が running でなく、open / claimed の shared task が無い状態が 2 回続いたら終わり。
# error の Bot は daemon が間を空けてやり直すので作業中とみなすが、error だけの状態が 20 分続いたら諦める
timed_out=false
quiet=0
stuck=0
sleep 60
while :; do
  st="$(ctl status 2>/dev/null)"
  running=$(grep -cE '^  [a-z]+ +running ' <<<"$st")
  errored=$(grep -cE '^  [a-z]+ +error ' <<<"$st")
  open=$(awk '/^SHARED TASKS/{on=1; next} on' <<<"$st" | grep -cE ' (open|claimed) ')
  if [ "$running" -eq 0 ] && [ "$errored" -eq 0 ] && [ "$open" -eq 0 ]; then quiet=$((quiet + 1)); else quiet=0; fi
  if [ "$running" -eq 0 ] && [ "$errored" -gt 0 ]; then stuck=$((stuck + 1)); else stuck=0; fi
  [ "$quiet" -ge 2 ] && break
  [ "$stuck" -ge 40 ] && { log "bots stuck in error for 20 minutes"; break; }
  if [ $(( $(date +%s) - start )) -ge "$budget" ]; then
    timed_out=true
    log "budget reached; cancelling"
    for b in "${bots[@]}"; do ctl cancel "$b" >/dev/null 2>&1; done
    sleep 15
    break
  fi
  sleep 30
done
secs=$(( $(date +%s) - start ))
ctl status > "$out/status.txt" 2>&1
log "agents stopped after ${secs}s (timed_out=$timed_out)"

# 採点: artifacts を新しい検証用コンテナへ移して test.sh を動かす
agent="$(docker ps --format '{{.Names}}' | grep -E -- '-lead$' | while read -r n; do docker inspect -f '{{range .Mounts}}{{.Source}} {{end}}' "$n" | grep -q "$home" && echo "$n"; done | head -1)"
ver="tb4v-$(basename "$home")"
docker run -d --name "$ver" --entrypoint sleep "$vimg" infinity > /dev/null
stage="$home/artifacts-out"
mkdir -p "$stage"
for p in $(perl -0ne 'print join("\n", $1 =~ /"([^"]+)"/g) if /^artifacts\s*=\s*\[(.*?)\]/ms' "$task/task.toml"); do
  docker exec "$ver" mkdir -p "$(dirname "$p")"
  mkdir -p "$stage$(dirname "$p")"
  if docker cp "$agent:$p" "$stage$(dirname "$p")/" 2>> "$out/verifier.log"; then
    docker cp "$stage$p" "$ver:$(dirname "$p")/" 2>> "$out/verifier.log"
  fi
done
vt="$(toml "$task/task.toml" verifier timeout_sec)"
timeout "${vt%.*}" docker exec "$ver" bash -c "mkdir -p /logs/verifier && cd $wd 2>/dev/null; bash /tests/test.sh" >> "$out/verifier.log" 2>&1
reward="$(docker exec "$ver" cat /logs/verifier/reward.txt 2>/dev/null | tr -d '[:space:]')"
# RewardKit の検証は reward.json だけを書くことがある（reward の値、無ければ最初の数値）
[ -n "$reward" ] || reward="$(docker exec "$ver" cat /logs/verifier/reward.json 2>/dev/null | jq -r 'if has("reward") then .reward else ([.[] | numbers] | first) end // empty' 2>/dev/null)"
log "reward=${reward:-none}"

kill "$daemon" 2>/dev/null
wait "$daemon" 2>/dev/null
cp "$home/traces/botnessd.jsonl" "$out/traces.jsonl" 2>/dev/null
cp "$home/botness.db" "$out/botness.db" 2>/dev/null
docker rm -f "$ver" ${agent:+"$agent"} > /dev/null 2>&1
jq -cn --arg id "$id" --arg arm "$arm" --arg team "$team" --arg reward "${reward:-}" --argjson secs "$secs" --argjson timed_out "$timed_out" \
  '{id: $id, arm: $arm, team: $team, reward: ($reward | tonumber? // 0), passed: (($reward | tonumber? // 0) >= 1), seconds: $secs, timed_out: $timed_out}' \
  | tee "$out/result.json"
