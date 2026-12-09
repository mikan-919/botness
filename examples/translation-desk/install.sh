#!/usr/bin/env bash
# 翻訳デスク（editor、ワーカーグループ translators、reviewer）を BOTNESS_HOME（既定 ~/.botness）に入れ、起動中の botnessd に登録する。
# 引数: 訳す文書の置き場所（既定はこのリポジトリの docs/）。全員のコンテナに /src として読み取り専用でマウントする。
# 既にあるものは上書きしない（--force で bot.toml / AGENTS.md / SOUL.md を置き換える。MEMORY.md は残す）。
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
home="${BOTNESS_HOME:-$HOME/.botness}"
force=0
[ "${1:-}" = "--force" ] && { force=1; shift; }
src="$(cd "${1:-$here/../../docs}" && pwd)"

# コンテナ内の実行ユーザーはホストのグループで書き込むので、group 書込 + setgid にする
mkdir -p "$home/shared/translation/chapters"
chmod 2775 "$home/shared/translation" "$home/shared/translation/chapters"

put() { # <src dir> <dst dir>
  if [ -e "$2/bot.toml" ] && [ "$force" -eq 0 ]; then
    echo "skip $2 (exists; use --force to overwrite)"
    return 1
  fi
  mkdir -p "$2"
  cp "$1/SOUL.md" "$here/AGENTS.md" "$2/"
  { cat "$1/bot.toml"; echo "mounts = [\"$src:/src:ro\"]"; } > "$2/bot.toml"
  [ -e "$2/MEMORY.md" ] || : > "$2/MEMORY.md"
  echo "installed $2"
}

new=()
put "$here/editor" "$home/bots/editor" && new+=(editor) || true
put "$here/reviewer" "$home/bots/reviewer" && new+=(reviewer) || true
# グループは daemon が 10 秒以内に見つけて、メンバー translators-1 を作って起動する
put "$here/translators" "$home/groups/translators" || true

if command -v botness >/dev/null; then
  for b in "${new[@]}"; do
    botness ctl reload "$b" >/dev/null 2>&1 && echo "registered $b" || echo "could not register $b (is botnessd running?)"
  done
fi
