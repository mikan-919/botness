# ソフトウェアファクトリー

要望を受けてから、設計、実装、テスト、レビュー、統合までを 7 体の Bot で分担する構成です。Bot 同士は shared task（依存関係つきのタスクキュー）で仕事を渡し、コードは `/shared/repos/<project>.git` の共有リポジトリでやり取りします。

| Bot | 役割 | イメージ |
| --- | --- | --- |
| `pm` | 人間の要望を受け、仕様を書き、タスクを組む | buildpack-deps:bookworm |
| `architect` | 設計とリポジトリの骨組み、インターフェースを決める | buildpack-deps:bookworm |
| `backend` | サーバー側の実装 | buildpack-deps:bookworm |
| `frontend` | UI の実装 | node:22-bookworm |
| `qa` | 仕様の受け入れ条件を実際に動かして確かめ、判定（VERDICT）を書く。4 時間ごとに main を見回る | node:22-bookworm |
| `reviewer` | コードレビューをして判定を書く | buildpack-deps:bookworm |
| `release` | 承認された branch だけを main に統合し、人間に成果物として渡す | node:22-bookworm |

## 流れ

```
人間 → @pm ─┬→ architect（設計）─┬→ backend ─┬→ qa ──────┬→ release → 人間（submit_deliverable）
            │                    └→ frontend ┘  reviewer ─┘     │
            │                                                   └ CHANGES なら修正ラウンドを積み直す（最大 3 回）
```

- shared task は Bot が返答を終えると必ず done になります。そのため QA とレビューの合否は `/artifacts/<task_id>/VERDICT` の 1 行目（`APPROVE` / `CHANGES`）で伝え、`release` がそれを読んで統合するか修正ラウンドを積むかを決めます。
- `main` に書き込むのは `release` だけです。他の Bot は `<役割>/<slug>` の branch に push します。
- 統合した結果は、ホストから `git clone ~/.botness/shared/repos/<project>.git` で取り出せます。

## 入れ方

```sh
examples/software-factory/install.sh          # 既にある Bot は飛ばす
examples/software-factory/install.sh --force  # 設定と役割を上書きする（MEMORY.md は残す）
```

`botnessd` が動いていれば、そのまま登録して起動します。モデルはすべて `local` プロバイダの `inkling-2-mini` にしているので、環境に合わせて各 `bot.toml` を書き換えてください（デスクトップアプリの「Edit settings」からも変えられます）。

## 使い方

`@pm` に作りたいものを書いて送ります。

```
TODO を管理する小さな Web アプリを作って。API は JSON、画面は 1 ページでいい。
```

`pm` が仕様を書いてタスクを積み、各 Bot が順に動きます。進み具合はデスクトップアプリのサイドバーの「Shared work」で見られます。最後に `release` から成果物のレビュー依頼が届きます。

## ファイル

- `common/AGENTS.md`: 全 Bot 共通のルール（人間だけが編集する）
- `common/skills/`: 全 Bot 共通の手順（共有リポジトリの使い方、引き継ぎの書式）
- `bots/<id>/SOUL.md`: 役割
- `bots/<id>/skills/`: 役割ごとの手順（計画、テスト、レビュー、統合）
