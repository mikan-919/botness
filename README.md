# botness

セルフホストのボット型エージェントハーネス。設計は [docs/design-spec-v4.md](docs/design-spec-v4.md)。

現状はヘッドレス実行のみ。使い捨ての Docker コンテナに作業ディレクトリをマウントし、OpenAI 互換 API の LLM にツール（`bash`、`fs_read`、`fs_edit`、`fs_write`）を使わせる。

```sh
nix develop
OPENAI_API_KEY=... cargo run -- run --prompt "..." --trace trace.jsonl
# ローカル LLM
cargo run -- run --base-url http://127.0.0.1:8000/v1 --model <id> --prompt "..."
# Supersede なしで比較
cargo run -- run --no-supersede --prompt "..." --trace off.jsonl
```

`--trace` にはターンごとの入出力トークン、キャッシュヒット、応答時間、Supersede で削った文字数、編集失敗数を JSONL で書く。
