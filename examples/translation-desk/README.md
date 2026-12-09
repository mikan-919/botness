# 翻訳デスク

日本語の技術文書を章ごとに英訳する構成です。計画と用語集を受け持つ `editor`、章を訳すワーカーグループ `translators`、用語をそろえて 1 本にまとめる `reviewer` の 3 役で、全員 `builtin`（botness 自前のハーネス）とモデルは config.toml の `[defaults]` を使います。

| 機能 | この構成での使い方 |
| --- | --- |
| mounts | 訳す文書のディレクトリを全員のコンテナに `/src` として読み取り専用でマウントする |
| 人への質問 | `editor` が訳語の決まらない用語を `ask_user` で選択肢つきで人に聞く |
| ワーカーグループと自動での増減 | `translators` は 1 台から始まり、章のタスクがたまると 3 台まで増え、暇になると休止する |
| 共有の記憶 | `translators` のメンバーは `MEMORY.md` を共有し、文書の文体や訳しにくい語を次の章に引き継ぐ |
| shared task と人の承認 | 章ごとのタスク → `reviewer` の見直しと結合 → 人が読んで承認、の順に `depends_on` でつなぐ |

## 入れ方

```sh
examples/translation-desk/install.sh            # このリポジトリの docs/ を訳す
examples/translation-desk/install.sh ~/my-docs  # 別のディレクトリを訳す
```

マウントはコンテナを作るときに効くので、訳す場所を変えたら `--force` を付けて入れ直し、Bot を作り直します。

## 使い方

```sh
botness ctl send editor "/src/design-spec-v4.md を英訳して。名前は design-spec"
```

`editor` が章に分けて用語集を作り、必要なら受信箱に用語の質問が届きます。答えると章のタスクが積まれ、`translators` が並行して訳します。全章がそろうと `reviewer` が見直して `~/.botness/shared/translation/design-spec.en.md` にまとめ、最後に受信箱へ承認の項目が届きます。
