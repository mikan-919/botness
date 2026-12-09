# ゲームスタジオ

ブラウザで遊べるミニゲーム集を、計画役の `lead` と、ゲームを作るワーカーグループ `arcade` で作る構成です。botness の次の機能をまとめて使います。

| 機能 | この構成での使い方 |
| --- | --- |
| harness | `lead` は `acp:claude`（コンテナ内の Claude Code）、`arcade` は `builtin`（botness 自前のハーネス）で、モデルは config.toml の `[defaults]` |
| MCP ブリッジ | `lead`（ACP）が `create_shared_task` や `finish_task` を使って、ワーカーに仕事を渡す |
| ワーカーグループと自動での増減 | `arcade` は 1 台から始まり、ゲームのタスクがたまると 3 台まで増え、暇になると休止する |
| 共有の記憶 | `arcade` のメンバーは `MEMORY.md` を共有し、作りながら分かったことを次のゲームに引き継ぐ |
| shared task と人の承認 | ゲームごとのタスク → `lead` の組み立て → 人が遊んで承認、の順に `depends_on` でつなぐ |
| 自己修復 | コンテナが落ちても daemon が作り直し、取っていたタスクを続ける |

## 入れ方

```sh
examples/game-studio/install.sh
```

`lead` の Claude Code には、長期間使えるトークンを渡します。ホストで `claude setup-token` を実行し、最後に出るトークンを `botness ctl secret lead CLAUDE_CODE_OAUTH_TOKEN` で入れます（貼った値は画面に出ません。デスクトップアプリの lead の設定の「秘密の値」からも入れられます）。入れた値は、保存する前に lead のコンテナで Claude Code を 1 回呼んで確かめます（`lead/bot.toml` の `[secret_checks]`）。途中でブラウザに出る認証コードを取り違えると、401 の理由を返して保存しません。ホストの `~/.claude` はマウントしません。ホスト用の CLAUDE.md や履歴を Bot に読ませないためです。

## 使い方

```sh
botness ctl send lead "パズルとアクションを混ぜて、ミニゲームを 4 本作って"
```

`lead` が計画を立ててタスクを積み、`arcade` のワーカーが並行してゲームを作ります。全部そろうと `lead` が表紙のページを作り、最後に受信箱へ承認の項目が届きます。できたものはホストの `~/.botness/shared/arcade/index.html` をブラウザで開くと遊べます。
