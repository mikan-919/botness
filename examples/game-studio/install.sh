#!/usr/bin/env bash
# ゲームスタジオ（lead 1 体 + ワーカーグループ arcade）を BOTNESS_HOME（既定 ~/.botness）に入れ、起動中の botnessd に登録する。
# 既にあるものは上書きしない（--force で bot.toml / AGENTS.md / SOUL.md を置き換える。MEMORY.md と secrets.env は残す）。
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
home="${BOTNESS_HOME:-$HOME/.botness}"
force=0
[ "${1:-}" = "--force" ] && force=1

# コンテナ内の実行ユーザーはホストのグループで書き込むので、group 書込 + setgid にする
mkdir -p "$home/shared/arcade"
chmod 2775 "$home/shared/arcade"

put() { # <src dir> <dst dir>
  if [ -e "$2/bot.toml" ] && [ "$force" -eq 0 ]; then
    echo "skip $2 (exists; use --force to overwrite)"
    return 1
  fi
  mkdir -p "$2"
  cp "$1/bot.toml" "$1/SOUL.md" "$2/"
  cp "$here/AGENTS.md" "$2/"
  [ -e "$2/MEMORY.md" ] || : > "$2/MEMORY.md"
  echo "installed $2"
}

put "$here/lead" "$home/bots/lead" && lead_new=1 || lead_new=0
put "$here/arcade" "$home/bots/arcade" && arcade_new=1 || arcade_new=0

if [ ! -s "$home/bots/lead/secrets.env" ] || ! grep -q '^CLAUDE_CODE_OAUTH_TOKEN=' "$home/bots/lead/secrets.env"; then
  echo "lead needs a Claude token: run \`claude setup-token\`, then \`botness ctl secret lead CLAUDE_CODE_OAUTH_TOKEN\` and paste the token (it is checked in lead's container before saving)"
fi
if command -v botness >/dev/null; then
  [ "$lead_new" -eq 1 ] && { botness ctl reload lead >/dev/null 2>&1 && echo "registered lead" || echo "could not register lead (is botnessd running?)"; }
  [ "$arcade_new" -eq 1 ] && { botness ctl reload arcade >/dev/null 2>&1 && echo "registered arcade" || echo "could not register arcade (is botnessd running?)"; }
fi
