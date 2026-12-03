#!/usr/bin/env bash
# ソフトウェアファクトリーの Bot 7 体を BOTNESS_HOME（既定 ~/.botness）に入れ、起動中の botnessd に登録する。
# 既にある Bot は上書きしない（--force で bot.toml / AGENTS.md / SOUL.md / skills / routines を置き換える。MEMORY.md は残す）。
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
home="${BOTNESS_HOME:-$HOME/.botness}"
force=0
[ "${1:-}" = "--force" ] && force=1

mkdir -p "$home/bots" "$home/shared"
# コンテナ内の実行ユーザーはホストのグループで書き込むので、group 書込 + setgid にする
for d in "$home/shared/repos" "$home/shared/specs"; do
  mkdir -p "$d"
  chmod 2775 "$d"
done

installed=()
for src in "$here"/bots/*/; do
  id="$(basename "$src")"
  dst="$home/bots/$id"
  if [ -e "$dst" ] && [ "$force" -eq 0 ]; then
    echo "skip $id (exists; use --force to overwrite)"
    continue
  fi
  mkdir -p "$dst/skills" "$dst/routines"
  cp "$src/bot.toml" "$src/SOUL.md" "$dst/"
  cp "$here/common/AGENTS.md" "$dst/"
  cp "$here"/common/skills/*.md "$dst/skills/"
  cp "$src"/skills/*.md "$dst/skills/" 2>/dev/null || true
  cp "$here"/common/routines/*.md "$dst/routines/"
  cp "$src"/routines/*.md "$dst/routines/" 2>/dev/null || true
  [ -e "$dst/MEMORY.md" ] || : > "$dst/MEMORY.md"
  installed+=("$id")
  echo "installed $id"
done

# 起動中の daemon があれば登録して起動する（reload は未登録の Bot を登録する）
if [ "${#installed[@]}" -gt 0 ] && command -v botness >/dev/null; then
  for id in "${installed[@]}"; do
    botness ctl reload "$id" >/dev/null 2>&1 && echo "registered $id" || echo "could not register $id (is botnessd running?)"
  done
fi
