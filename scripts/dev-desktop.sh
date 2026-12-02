#!/usr/bin/env bash
# 開発中の botness-desktop.exe（Windows 版）を、ソースを保存するたびにビルドし直して起動し直す。
# GPUI にはホットリロードが無いので、プロセスごと入れ替える。WSL から実行する:
#   nix develop .#windows -c scripts/dev-desktop.sh
set -u
cd "$(dirname "$0")/.."
win=/mnt/c/Windows/System32
local_app=$(wslpath "$("$win/cmd.exe" /c 'echo %LOCALAPPDATA%' 2>/dev/null | tr -d '\r')")
# インストール済みの exe は起動中だと上書きできないので、別の場所に置く
export DEST="$local_app/botness-dev"
mkdir -p "$DEST"
export XWIN_ACCEPT_LICENSE=1 WIN="$win"
exec watchexec --shell=none --restart --debounce 500ms --exts rs,toml \
  --watch crates/botness-desktop --watch crates/botness-client --watch crates/botness-protocol \
  -- bash -c '
    cargo xwin build --release -p botness-desktop --target x86_64-pc-windows-msvc || exit 1
    "$WIN/taskkill.exe" /IM botness-desktop.exe /F >/dev/null 2>&1
    sleep 0.5
    cp target/x86_64-pc-windows-msvc/release/botness-desktop.exe "$DEST/" && cd "$DEST" && exec ./botness-desktop.exe
  '
