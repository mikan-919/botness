# botness

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
botness は、自分のマシンで動かす Bot 型のエージェントハーネス（LLM にツールを使わせて作業させる実行環境）です。チャットのような使い捨てのセッションを持たず、Bot ごとに 1 本の長く続くタイムラインと、専用の永続 Docker コンテナを割り当てます。ホスト側の常駐プロセス `botnessd` が LLM 呼び出し、状態の保存、MCP（Model Context Protocol、外部ツールを LLM に提供するための共通プロトコル）サーバーの実行を受け持ち、コンテナ内ではコマンド実行とファイル操作だけを行います。API キーなどの秘密情報はコンテナへ渡しません。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
設計の全体は [docs/design-spec-v4.md](docs/design-spec-v4.md) にあります。この README は、その実装の使い方を説明します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```text

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
$ botness ctl status

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
BOTS

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
  alice            idle         inkling-2-mini           blocking=0

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
  bob              idle         inkling-2-mini           blocking=0

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
OPEN ITEMS

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
  item-1a2355fa5d01adb337875e5 deliverable alice       hello

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
SHARED TASKS

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
  t-1a23559a5b66d93ea551e60 → bob        done     hello file

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## 目次

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [特徴](#特徴)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [必要なもの](#必要なもの)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [ビルド](#ビルド)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [最初の実行（ヘッドレス）](#最初の実行ヘッドレス)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [daemon と Bot の常駐運用](#daemon-と-bot-の常駐運用)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [TUI](#tui)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [デスクトップアプリ](#デスクトップアプリ)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [botness ctl](#botness-ctl)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [設定](#設定)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [ツール](#ツール)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [Bot 間の協調](#bot-間の協調)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [コンテキストの管理](#コンテキストの管理)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [承認と人間への質問](#承認と人間への質問)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [ベンチマークと計測](#ベンチマークと計測)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [ホストのリポジトリとの受け渡し](#ホストのリポジトリとの受け渡し)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [隔離の仕組み](#隔離の仕組み)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [制約と既知の問題](#制約と既知の問題)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- [開発](#開発)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## 特徴

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- **Bot 単位の永続環境:** Bot ごとに `~/.botness/workspaces/<bot_id>/` を `/workspace` にマウントした Docker コンテナを持ちます。clone したリポジトリやビルドキャッシュは次の作業でも残ります。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- **クラッシュ後の再開:** LLM 呼び出しとツール実行は SQLite に事前記録してから行います。`botnessd` が途中で落ちても、再起動後にコンテナ内で走っていたコマンドの結果を回収して続きから再開します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- **人間の判断待ちで止まる:** 承認が必要なツール呼び出しや `ask_user` は受信箱（`bot_items`）に積み、Bot はメモリを使わずに無期限に待ちます。返答すると、止まったツール呼び出しから再開します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- **古い出力をコンテキストから抜く:** 読み直したファイル、書き換えたファイルの古い内容、長いコマンド出力を 1 行のスタブに置き換え（Supersede）、元の内容は `read_history` で取り出せます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- **行ハッシュによる編集:** `fs_read` は各行に `行番号:ハッシュ` を付けて返し、`fs_edit` はそのアンカーで編集位置を指定します。内容が変わった行への誤編集はコンテナ内の runner が拒否します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- **Bot 間の協調:** 依存関係付きのタスクキュー（shared tasks）、全 Bot が見る共有ボード（shared context）、`@bot_id` メンションで、親エージェントを置かずに作業を受け渡します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- **ベンチマーク向けのヘッドレス実行:** 使い捨てコンテナでタスクを 1 件ずつ完走させ、ターンごとのトークン数、TTFT（最初のトークンが返るまでの時間）、Supersede の削減量、編集の失敗数を JSONL で記録します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## 必要なもの

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 項目 | 内容 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| OS | Linux（x86_64）。WSL2 上の NixOS で動作を確認しています |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| Docker | rootful の Docker。UID を書き換える rootless Docker、Podman、Docker Desktop for Mac は想定していません（[隔離の仕組み](#隔離の仕組み)） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| ビルド | Nix（`nix develop` で Rust と musl ターゲットが入ります）、または Rust と `x86_64-unknown-linux-musl` ターゲット |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| LLM | OpenAI 互換の Chat Completions API、Anthropic Messages API、Google Gemini API のいずれか |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| デスクトップアプリ（任意） | Vulkan が使える X11 または Wayland の環境（[デスクトップアプリ](#デスクトップアプリ)） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| MCP（任意） | stdio で起動するサーバー、または streamable HTTP のサーバー |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## ビルド

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
コンテナ内で動く `botness-runner` は musl で静的リンクする必要があります。ホスト側の `botnessd` と `botness` は通常のビルドで構いません。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```sh

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
nix develop

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
cargo build --release -p botness-runner --target x86_64-unknown-linux-musl

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
cargo build --release -p botness-daemon -p botness-tui

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
# デスクトップアプリ（任意）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
cargo build --release -p botness-desktop

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
できる実行ファイルは次の 3 つです。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| ファイル | 役割 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `target/release/botnessd` | 常駐 daemon |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `target/release/botness` | TUI、ヘッドレス実行、`ctl`、`repo` |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `target/release/botness-desktop` | デスクトップアプリ（任意） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `target/x86_64-unknown-linux-musl/release/botness-runner` | コンテナ内の runner |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
runner は次の順で探します: `config.toml` の `runner_path`、環境変数 `BOTNESS_RUNNER`、実行ファイルと同じディレクトリ、ビルドディレクトリ内の musl 版。動的リンクのバイナリ（`cargo build` で `target/debug/botness-runner` にできるもの）は自動で除外します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## 最初の実行（ヘッドレス）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
daemon を使わずに、使い捨てコンテナで 1 件のタスクを実行します。ローカルの OpenAI 互換サーバーを使う場合の例です。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
1. `~/.botness/config.toml` を作ります。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```toml

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   [defaults]

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   model_provider = "local"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   model_id = "inkling-2-mini"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   [providers.local]

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   kind = "openai_compat"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   base_url = "http://127.0.0.1:8080/v1"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
2. 作業ディレクトリを用意して実行します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```sh

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   mkdir ws && printf 'def add(a, b):\n    return a - b\n' > ws/calc.py

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   botness run --headless --ephemeral --workspace ws \

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
     --prompt "calc.py の add 関数のバグを fs_read と fs_edit で直して、cat で確認して。"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   モデルの出力は標準エラーに流れ、最後の返答が標準出力に出ます。終了後、`ws/calc.py` は `return a + b` に変わっています。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
終了コードは次のとおりです。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| コード | 意味 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 0 | 完了 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 1 | エラー、または `max_steps_per_wake` に到達 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 2 | `--on-wait fail` を指定していて、承認か質問の待ちで止まった |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`run` の主なオプションです。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| オプション | 説明 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `--ephemeral` | 一時ディレクトリに DB と作業領域を作り、終了時にコンテナごと消します。付けない場合は `--bot` が必須で、その Bot の永続コンテナと `~/.botness/botness.db` を使います（daemon 起動中は使えません） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `--bot <bot_id>` | `bots/<bot_id>/` の設定、AGENTS.md、Skill、mcp.json を使います |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `--workspace <dir>` | `--ephemeral` のとき、一時ディレクトリの代わりにマウントするディレクトリ（終了後も残ります） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `--on-wait <mode>` | 承認・質問が起きたときの動作。`auto-approve`（既定）、`deny`、`fail` |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `--model` `--base-url` `--image` `--max-steps` | 設定ファイルの値を上書きします |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `--trace <file>` | ターンごとの計測を JSONL で追記します |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `--bench-jsonl <file>` | 複数タスクを順に実行します（[ベンチマークと計測](#ベンチマークと計測)） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `--no-supersede` / `--edit-mode old_string` | A/B 比較用の切り替え |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `--quiet` | モデル出力を標準エラーに流しません |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## daemon と Bot の常駐運用

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
1. Bot のディレクトリを作ります。ディレクトリ名がそのまま `bot_id` になります（`[a-z0-9_-]` のみ）。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```sh

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   mkdir -p ~/.botness/bots/coder

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   printf 'name = "coder"\nmax_steps_per_wake = 50\n' > ~/.botness/bots/coder/bot.toml

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   echo "main ブランチへ直接 push しない。" > ~/.botness/bots/coder/AGENTS.md

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
2. daemon を起動します。`bots/` 以下の Bot ごとにコンテナを作成（既存なら起動）します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```sh

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   botnessd

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   # botnessd: listening on /home/you/.botness/daemon.sock

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   # botnessd: coder started (container 98a88fa6ef25)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
3. 別の端末から TUI を開くか、`botness ctl` で指示を送ります。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```sh

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   botness ctl send coder "このリポジトリのテストを実行して結果を教えて" --wait

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
daemon を止めてもコンテナは残り、次の起動時に作業を再開します。`botness ctl stop <bot>` で止めた Bot は、daemon を再起動しても `ctl start` するまで止まったままです。daemon 起動中に追加した Bot は `botness ctl reload <bot>` で取り込みます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
Bot が作業中に届いた指示やメンションは `pending_messages` に積まれ、作業が終わってから順に処理されます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## TUI

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`botness` を引数なしで実行すると、daemon に接続した TUI を開きます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```text

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
┌Bots──────────┐┌@alice — idle — inkling-2-mini──────────────────┐┌Inbox──────────────────────┐

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
│● alice       ││#47 ▶ Run bash: echo tui-ok, then reply ...      ││deliverable @alice hello   │

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
│● bob         ││→ bash({"cmd":"echo tui-ok"})                    ││  added second line        │

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
│● carol       ││#49 exit_code=0                                  ││                           │

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
│              ││    --- stdout ---                               ││                           │

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
└──────────────┘│    tui-ok                                       ││                           │

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
┌Shared tasks──┐│`tui-ok`                                         ││                           │

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
│done →bob ... │└─────────────────────────────────────────────────┘└───────────────────────────┘

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
左に Bot と shared task、中央に選んだ Bot のタイムライン（実行中の出力も表示）、右に受信箱、下に入力欄があります。Supersede されたエントリは `[superseded: 理由]` と表示します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| キー | 場所 | 動作 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `Tab` | 全体 | Bot 一覧と受信箱の間でフォーカスを移す |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `Enter` / `i` | 全体 | 入力欄へ移る。送信先は選択中の Bot。`/group ` で始めると `@bot_id` 宛てのグループメッセージ |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `PgUp` / `PgDn` | 全体 | タイムラインをスクロール |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `j` `k` | Bot 一覧 | Bot を選ぶ |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `s` `S` `R` `c` | Bot 一覧 | 起動、停止、設定の再読込、実行中の作業の中断 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `j` `k` | 受信箱 | 項目を選ぶ |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `a` `d` `r` `e` `x` | 受信箱 | 承認、却下（理由を入力）、返信、引数を編集して承認（JSON）、却下せず閉じる |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `v` | 受信箱 | 成果物の diff を開く |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `j` `k` `c` `s` `Esc` | diff 表示 | 行を選ぶ、その行にコメント、コメントをまとめて差し戻す、閉じる |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `q` / `Ctrl-C` | 全体 | 終了 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## デスクトップアプリ

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`botness-desktop` は、TUI と同じ操作を GUI で行うクライアントです。Zed エディタの UI フレームワーク [GPUI](https://gpui.rs)（GPU で描画する Rust 製の UI ライブラリ）と、その部品集 [gpui-component](https://github.com/longbridge/gpui-component) で作っています。daemon と同じ `BOTNESS_HOME` の `daemon.sock` に接続し、切断されたら 2 秒ごとに再接続します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
![botness-desktop の画面。左のサイドバーに判断待ちの一覧と Bot 一覧、右の列に bob のタイムラインと、bob からの質問（琥珀色の帯）と入力欄](docs/images/desktop.png)

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```sh

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
botnessd &            # 先に daemon を起動しておく

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
botness-desktop

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
画面の構成と操作です。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 場所 | できること |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| サイドバー | 接続できないときの表示、あなた待ちの一覧（クリックでその Bot を開く）、Bot 一覧（状態の点。実行中は明滅、判断待ちは琥珀、エラーは赤）、共有タスク |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 列の上 | Bot の名前と状態。右に、状態に応じて Interrupt / Start / Stop container、Reload settings、ターミナル、設定、Workspace 欄の開閉のボタン |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| タイムライン | 指示、返答、ツール呼び出しと結果の組。思考は 1 行目だけ表示し、クリックで全文。ツールの出力は 4 行まで表示し、残りはクリックで展開。Supersede された出力と要約済みの部分は短い注記になる。実行中の出力は末尾に流れる |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 出来事 | サイドバーの一番上。全 Bot の出来事を新しい順に並べる（Bot の返答、ルーチン・Webhook・答えなどで起きたこと、判断待ちができたこと・閉じたこと）。動いている Bot はその上にまとめて出す。最後に開いた後の返答と判断待ちの数をサイドバーに出し、行を押すとその Bot を開く |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| キーボード | Ctrl+K（mac は Cmd+K）でコマンドパレット（Bot の切り替え、ページ、Workspace、ターミナル、Bot の起動・停止など）。Ctrl+F で会話の中を探す（Enter で次の当たり）。Ctrl+Shift+E で出来事、Ctrl+Shift+I で判断待ち、Ctrl+B で Workspace、Ctrl+` でターミナル、Alt+↑↓ で Bot を切り替える。ターミナルにキーを渡している間は、Ctrl+` 以外は効かない |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 判断待ち | 選択中の Bot が人間を待っていると、入力欄の枠が琥珀色になり、入力の上に古い 1 件を出す。2 件目からは件数だけ出し、押すと判断待ちのページを開く。承認（Approve / Edit arguments / Deny）、質問への返信、成果物の Approve と Review changes、提案の Go ahead、ステップ上限での Continue / Stop here、Dismiss |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 使用量 | サイドバーの下に今日の費用（値段が無ければ入力と出力のトークン数）を出し、押すと直近 30 日の使用量のページを開く。今日の合計、Bot ごとの合計、日ごとの合計を、呼び出し数・入力・出力・キャッシュ読み・費用で出す。LLM の呼び出し 1 回ごとの記録（サブエージェントの分を含む）は `botness.db` の `llm_usage` に残り、Bot を消しても消えない。日の区切りはデスクトップアプリの動いている端末の時刻に合わせる |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 設定 | Bot の一覧と削除、config.toml の編集、画面の言語（自動 / English / 日本語。自動は OS の言語に合わせる。選んだものは `%APPDATA%\botness\language`、Linux では `~/.botness/language` に保存） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 入力欄 | Enter で選択中の Bot に送信。Bot が作業中なら、Enter は順番待ちに積み（今の作業の後に読む）、Ctrl+Enter（mac は Cmd+Enter）は今の作業を止めてから送る（割り込み）。入力欄の下にモデル、作業場所、git のブランチを出す。`/group ` で始めると本文中の `@bot_id` 全員に送る。`/focuson <場所>` で Bot の作業場所（bash の既定の cwd、相対パスの基点、ワークスペース欄で git リポジトリを探す場所）を `/workspace` か `/shared` の下の別の場所に移し、`/focusoff` で `/workspace` に戻す。Bot も `focus_on` / `focus_off` ツールで自分の作業場所を変えられる |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| ターミナル | 列の上のボタンで、選択中の Bot のコンテナの中の bash を会話の列の下の引き出しに開く。上の境目をドラッグして高さを変える。Bot と同じ利用者で、作業場所（focus）から始まる。押すとキー入力を受け取り、ホイールで過去の行を遡る。貼り付けは Ctrl+Shift+V。botnessd が `docker exec -it` を PTY 付きで動かして中継するので、リレー越しの端末でも使える。日本語の入力（IME）にはまだ対応していない |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| Workspace 欄 | 会話の領域の右上に浮かせたカード（幅 280px）。作業場所（右のボタンで場所を写す・取り直す）、git リポジトリの変更、サブエージェント、共有タスクの受け渡し場所を出す。会話の列はカードを避けて縮む。変更の行を押すと、差分を画面の右端に付けた欄に開き、左の境目をドラッグして幅を変える |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| diff レビュー | 行をクリックしてその行にコメントし、全体の要約を添えて Request changes で差し戻す |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
Linux では Vulkan（GPU 描画の API）を使います。GPU のドライバが無い環境では、Mesa のソフトウェア実装 lavapipe を指定すると CPU で描画できます。WSL2 で動作を確認したときは次の指定を使いました。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```sh

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
VK_ICD_FILENAMES=$(nix build --no-link --print-out-paths nixpkgs#mesa)/share/vulkan/icd.d/lvp_icd.x86_64.json \

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
  botness-desktop

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
書体は IBM Plex Sans と IBM Plex Mono（SIL Open Font License、`crates/botness-desktop/assets/fonts/`）を実行ファイルに埋め込んでいるので、Linux と Windows で同じ見た目になります。日本語などの Plex に無い文字は OS のフォントで表示します。差し色の琥珀は、人間の判断を待っている箇所にだけ使っています。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
### Windows 版

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`botnessd` は Linux（WSL2 を含む）でしか動きませんが、`botness-desktop` は Windows でネイティブに動かせます。WSL2 の中の daemon には TCP で接続します。WSL2 は別の仮想マシンなので、Windows のプロセスからは Linux 側の Unix ソケットに接続できないためです。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
リリースの `botness-v*-windows-x64.exe` は、Linux 版の `botnessd` と `botness-runner`（musl の静的リンク）を埋め込んでいます。接続先を指定しておらず（`BOTNESS_DAEMON` も `pairing.json` も無い）、`127.0.0.1:7878` に daemon がいなければ、起動時に次のことを自動で行います。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
1. botnessd を置く WSL 2 のディストリビューションを決める。1 つならそれを使い、複数あれば画面で選んでもらう（Docker Desktop の `docker-desktop` は除く）。選んだものは `%APPDATA%\botness\wsl_distro` に覚える

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
2. そのディストリビューションと、その中の Docker が使えるかを確かめる（使えなければ、入れ方を画面の下に出す）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
3. 埋め込んだ 2 つのファイルを WSL の `~/.botness/bin` に置く（中身が同じなら置き直さない）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
4. `~/.botness/config.toml` に `daemon_tcp` が無ければ足す

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
5. `wsl.exe` の子プロセスとして `botnessd` を起動する（ログは WSL の `~/.botness/botnessd.log`）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
起動した daemon はアプリと一緒に止まります（Windows の Job Object に入れています）。アプリを閉じている間も Bot を動かしたい場合は、WSL で `botnessd` を自分で起動しておいてください。アプリはそれにつなぎます。選び直すときは `%APPDATA%\botness\wsl_distro` を消してください。環境変数 `BOTNESS_WSL_DISTRO` を指定すると、そちらが優先されます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
Bot が 1 つも無いと、アプリは最初の設定画面を出します。プロバイダ（Anthropic、OpenAI、Gemini、OpenAI 互換）と API キーを入れると、daemon がプロバイダのモデル一覧 API を呼び、モデルを一覧から選べるようになります（取れなければ手で入力）。Bot の名前と id を入れて Create bot を押すと、daemon が API キーを `~/.botness/.env`（0600）に、プロバイダを `config.toml` の `[providers.*]` と `[defaults]` に書き、Bot を作って起動します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
自分で daemon を起動する場合の手順は次のとおりです。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
1. WSL 側の `~/.botness/config.toml` に待ち受けアドレスを追加して、`botnessd` を起動し直します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```toml

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   daemon_tcp = "127.0.0.1:7878"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   起動すると `~/.botness/daemon.token`（0600）が作られます。TCP の接続は、最初の行でこのトークンを送らないと切断されます。Unix ソケットと違ってファイルの権限では守れないためです。WSL2 の localhost 転送により、Windows の `127.0.0.1:7878` から接続できます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
2. Windows で `botness-desktop.exe` を起動します。トークンは `wsl.exe` 経由で WSL 内の `daemon.token` から読みます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
接続先とトークンは環境変数で変えられます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 環境変数 | 説明 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `BOTNESS_DAEMON` | `tcp://host:port` で TCP、パスなら Unix ソケット。Windows の既定は `tcp://127.0.0.1:7878` |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `BOTNESS_TOKEN` | トークンそのもの |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `BOTNESS_TOKEN_FILE` | トークンを書いたファイル |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `BOTNESS_WSL_DISTRO` | botnessd を置き、トークンを読む WSL のディストリビューション。初回の設定で選んだもの（`%APPDATA%\botness\wsl_distro`）より優先 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
Linux の `botness`（TUI と `ctl`）も、`BOTNESS_DAEMON=tcp://127.0.0.1:7878` を指定すると TCP で接続します（トークンは `~/.botness/daemon.token` から読みます）。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
Windows 版は Linux からクロスコンパイルします。[cargo-xwin](https://github.com/rust-cross/cargo-xwin) が MSVC の CRT と Windows SDK のライブラリを取得します（初回に約 1 GB。Microsoft のライセンスへの同意が必要で、`XWIN_ACCEPT_LICENSE=1` で同意したことになります）。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```sh

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
nix develop .#windows

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
XWIN_ACCEPT_LICENSE=1 cargo xwin build --release -p botness-desktop --target x86_64-pc-windows-msvc

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
# → target/x86_64-pc-windows-msvc/release/botness-desktop.exe

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
gpui は Windows で DirectX 11 を使い、本来はビルド時に Windows SDK の `fxc.exe` でシェーダーをコンパイルします。Linux からのビルドではこれができないので、`vendor/gpui` に置いた gpui を直し、HLSL を実行ファイルに埋め込んで起動時に `d3dcompiler_47.dll`（Windows 10 以降に標準で入っています）でコンパイルしています。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
開発中は `nix develop .#windows -c scripts/dev-desktop.sh` を動かしておくと、`botness-desktop`・`botness-client`・`botness-protocol` のソースを保存するたびに Windows 版をビルドし直し、起動中の `botness-desktop.exe` を終了して新しいものを起動します。GPUI にはホットリロード（実行中のプロセスにコードの変更を反映する仕組み）が無いため、プロセスごと入れ替えています。exe は `%LOCALAPPDATA%\botness-dev\` に置きます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
### リレー経由の接続（E2EE）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
daemon とクライアントが別の計算機にあっても、ポートを開けずに接続できます。daemon とクライアントは、どちらも Cloudflare Workers に置いたリレー（`relay/`）へ外向きに WebSocket（双方向に送り続けられる通信路）で接続します。通信の中身は Noise Protocol Framework（WireGuard などが使っている鍵交換の枠組み）で daemon とクライアントの間だけが読めるように暗号化し、リレーは暗号文を中継するだけです。リレーから見えるのは、部屋の ID、通信の時刻、メッセージの大きさです。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
1. `config.toml` にリレーの URL を指定して、`botnessd` を起動し直します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```toml

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   relay_url = "https://relay.example.com"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   初回の起動で、daemon の鍵（`relay.key`）とリレー上の部屋の秘密（`relay.secret`）を BOTNESS_HOME に 0600 で作ります。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
2. `botness pair` でペアリングのリンクを出します。リンクは 1 回だけ使え、10 分で期限が切れます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```text

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   $ botness pair

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   https://relay.example.com/pair#v1.e2ec…

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   ```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
3. 接続したい端末でリンクを開きます。リンクの `#` 以降（コード）はブラウザがサーバーへ送らないので、リレーには届きません。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   - Windows: デスクトップアプリを一度起動しておくと `botness://` の URL スキームが登録され、リンクを開くとアプリが起動してペアリングします。以降はリレー経由で接続します（`%APPDATA%\botness\pairing.json`）。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
   - Linux: `botness pair '<リンク>'` でペアリングし、`BOTNESS_DAEMON=relay` を指定して接続します（`BOTNESS_HOME/pairing.json`）。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
ペアリングが済むと、daemon はログに端末の名前を出し、接続中のクライアントにも知らせます。`botness devices` で一覧を見て、`botness devices rm <公開鍵>` で外せます。外した端末の、すでにつながっている接続は、切れるまで残ります。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
リレーを手元で動かすには `cd relay && bun install && bunx wrangler dev` を使い、`relay_url = "http://localhost:8787"` を指定します。`relay/test/relay.test.ts` と、`BOTNESS_TEST_RELAY=http://localhost:8787 cargo test -p botness-relay` で中継と鍵交換を確認できます。後者は bun でブラウザ側の Noise の実装（`relay/mobile/noise.ts`）も動かし、Rust の daemon 側と鍵交換できるかを確かめます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
### スマートフォンからの応答

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
リレーは `/m/` でスマートフォン向けのクライアント（PWA、ホーム画面に追加できる Web アプリ）を配ります。ブラウザの中で Noise の鍵交換をして daemon に接続するので、リレーには暗号文しか届きません。判断待ちの一覧（承認・却下・返信、`ask_user` の選択肢と自由回答）と、Bot へのメッセージの送信ができます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- ペアリング: スマートフォンでペアリングのリンクを開き、「このブラウザで使う」を押します。または `/m/` の入力欄にリンクを貼ります。鍵とペアリングの情報はブラウザの localStorage に置き、端末は `botness devices` に `<機種> (web)` の名前で出ます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- 通知: 「通知を受け取る」を押すと Web Push（ブラウザのプッシュ通知）を購読し、その購読を E2EE の通信路で daemon に送ります。daemon は新しい判断待ちが出るたびに、Bot の名前と項目の題名だけを RFC 8291 で端末の鍵に向けて暗号化して送ります。送り手を示す VAPID の鍵は `vapid.key`、購読は `push.json` に置きます（どちらも BOTNESS_HOME、0600）。`botness devices rm` で外した端末には送りません。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- iOS では、ホーム画面に追加した PWA でしか通知を受け取れません。ホーム画面の PWA は Safari と保存場所が別なので、先に `/m/` をホーム画面に追加し、その PWA にペアリングのリンクを貼ります。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`/m/` のスクリプトは `relay/mobile/` にあり、`wrangler dev` と `wrangler deploy` の前に `bun build` で `relay/public/m/app.js` にまとめます。`/m/` は、選んだ Bot の会話（人の発言と Bot の返答）も出します。ブラウザが音声認識（Web Speech API）に対応していれば、メッセージの欄の「話して入力」で話した内容を欄に足せます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
### ゲスト用のリンク

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
1 体の Bot の会話を、ほかの人に見せられます。`botness share <bot>`（デスクトップアプリではコマンドパレットの「この Bot を共有する」）でリンクを作って渡すと、受けた人はブラウザの `/m/` でその Bot の会話を読めます。リンクは 1 回だけ使え、10 分で期限が切れます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- ゲストの端末は、その Bot の会話を読むことと、メッセージを送ることだけができます。ほかの Bot、判断待ち、共有タスク、設定は見えず、それ以外の要求は断ります。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- ゲストが送ったメッセージはすぐには届かず、持ち主の判断待ち（ゲストのメッセージ）になります。「Bot に渡す」を押すと、人以外からの依頼として Bot に届きます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- 通信は持ち主の端末と同じく E2EE です。`botness devices` に出て、`botness devices rm` で外せます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## botness doctor

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`botness doctor` は、動かすのに要るものを順に確かめ、1 行ずつ `ok` か `NG` と直し方を出します。確かめるのは、config.toml の読み込み、`.env` にある任意の鍵の名前（値は出しません）、Docker、`botness-runner`、`botnessd`、リレー（`relay_url` があるとき）、Bot ごとのモデルへの接続（プロバイダのモデル一覧を取れるか）です。問題があれば終了コード 1 で終わります。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## botness ctl

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
スクリプトから daemon を操作するための CLI です。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 命令 | 説明 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `status` | Bot、未処理の受信箱項目、shared task の一覧 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `send <bot> <text> [--wait]` | 指示を送る。`--wait` を付けると出力を流し、Bot が止まったら終わる（idle で 0、人間待ちで 2、エラーで 1） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `group <text>` | 本文中の `@bot_id` 全員に送る |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `timeline <bot> [件数] [--all]` | タイムラインを表示。`--all` で Supersede されたエントリも表示 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `watch [bot]` | daemon のイベントを JSON で流し続ける |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `resolve <item> approve` | 承認 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `resolve <item> deny [理由]` | 却下 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `resolve <item> reply <text>` | 返信（`ask_user` の答え、提案や成果物への返事） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `resolve <item> edit <json>` | 引数を書き換えて承認 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `resolve <item> changes <要約> [path:line:comment ...]` | 成果物に行コメント付きで差し戻す |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `resolve <item> dismiss` | 閉じる |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `start` / `stop` / `cancel` / `reload <bot>` | Bot の起動、停止、作業の中断、設定の再読込 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## 設定

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`~/.botness/` のレイアウトです。場所は環境変数 `BOTNESS_HOME` で変えられます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```text

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
~/.botness/

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── config.toml            全体設定（プロバイダ、既定モデル、イメージなど）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── .env                   秘密情報（KEY=VALUE）。mcp.json の ${VAR} から参照。PARALLEL_API_KEY（web_search）、GITHUB_TOKEN（github_comment）、SLACK_BOT_TOKEN（slack_post / slack_read）、LINEAR_API_KEY（linear_comment）もここに置く

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── daemon.sock            botnessd との通信（0600）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── daemon.token           daemon_tcp を使うときの認証トークン（0600）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── relay.key              relay_url を使うときの daemon の鍵（0600）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── relay.secret           リレー上の部屋の秘密（0600）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── devices.json           ペアリング済みの端末（0600）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── vapid.key              Web Push の VAPID の鍵（0600）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── push.json              端末ごとの Web Push の購読（0600）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── botness.db             SQLite（WAL、FTS5）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── traces/botnessd.jsonl  daemon 実行時の計測

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── run/<bot_id>/          runner のソケット

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── workspaces/<bot_id>/   コンテナの /workspace

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── shared/                全コンテナの /shared

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
├── artifacts/<task_id>/   全コンテナの /artifacts。shared task の受け渡し場所

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
└── bots/<bot_id>/

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
    ├── bot.toml           Bot 個別の設定

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
    ├── AGENTS.md          人間だけが編集する絶対ルール

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
    ├── SOUL.md            役割。Bot は propose_soul_edit で変更を提案し、承認後に反映

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
    ├── MEMORY.md          Bot が更新する長期記憶

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
    ├── memory_snapshots/  MEMORY.md の更新前の版

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
    ├── skills/            SKILL.md（skills/<name>/SKILL.md または skills/<name>.md）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
    ├── routines/          定期ルーチン（routines/<name>.md）。人間も Bot も書ける

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
    └── mcp.json           ホスト側で起動する MCP サーバー

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
AGENTS.md、SOUL.md、MEMORY.md、Skill の一覧（名前と 1 行説明）はシステムプロンプトの先頭に入ります。Bot のディレクトリはコンテナにマウントしないので、Bot はこれらを専用ツール経由でしか変更できません。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
### config.toml

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```toml

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
runner_path = "/opt/botness/botness-runner"   # 省略可

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
daemon_tcp = "127.0.0.1:7878"                 # 省略可。Windows 版デスクトップアプリからの接続用

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
relay_url = "https://relay.example.com"       # 省略可。リレー経由の E2EE の接続用

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
[defaults]

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
model_provider = "openai_main"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
model_id = "gpt-5"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
context_window = 200000

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
docker_image = "ubuntu:24.04"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
max_steps_per_wake = 150

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
[defaults.approval]                    # [defaults] には bot.toml の項目を何でも書ける

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
mcp_default = "ask"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
[profiles.web]                         # bot.toml の extends = "web" で受け継ぐ設定の束

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
docker_image = "node:22-bookworm"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
[providers.openai_main]

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
kind = "openai_compat"                 # "openai_compat" | "anthropic" | "gemini"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
base_url = "https://api.openai.com/v1"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
api_key_env = "OPENAI_API_KEY"         # この名前の環境変数（または .env）から読む

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
[prices."gpt-5"]                       # 省略可。モデル ID ごとの値段（USD / 100 万トークン）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
input = 1.25

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
output = 10.0

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
cache_read = 0.125                     # 省略時は input と同じ

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
cache_write = 1.25                     # 省略時は input と同じ

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
[policy]                               # 省略可。管理者の制限。全 Bot に効き、bot.toml などでは緩められない

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
deny_tools = ["github_comment"]        # どの Bot も使えないツール（glob）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
ask_tools = ["slack_*", "mcp__*"]      # 必ず人の承認を求めるツール（approval.allow より強い）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
allowed_providers = ["openai_main"]    # 使ってよいプロバイダ

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
allowed_images = ["ubuntu:*"]          # 使ってよい Docker イメージ（末尾の * で前方一致）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
forbid_root = true                     # run_as_root を禁じる

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
forbid_unattended = true               # unattended を禁じる

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`[policy]` は、1 台の daemon を何人かで使うときなどに、管理者が全 Bot に効く制限を置くためのものです。制限を破る設定の Bot は、理由を出して起動しません。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`[prices]` は使用量の画面で費用を出すのに使います。値段を書いていないモデルは、トークン数だけを出します。値段は書き換えるとすぐに反映され、過去の分も新しい値段で計算し直します。botness は値段の表を持たないので、プロバイダの料金表から書き写してください。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`base_url` と `api_key_env` を省略した場合の既定値です。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| kind | base_url | api_key_env |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `openai_compat` | `https://api.openai.com/v1` | `OPENAI_API_KEY` |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `anthropic` | `https://api.anthropic.com/v1` | `ANTHROPIC_API_KEY` |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `gemini` | `https://generativelanguage.googleapis.com/v1beta` | `GEMINI_API_KEY` |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
API キーが見つからない場合は認証ヘッダを付けずに送ります（認証不要のローカルサーバー向け）。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`kind = "anthropic"` のプロバイダに `thinking_budget = 8000` のように書くと、拡張思考（thinking）を使います。値は思考に使うトークン数で、1024 以上です。思考はその署名と一緒に記録し、ツールを呼んだ続きの要求で送り返します。出力の上限（`max_tokens`）は思考の予算より 4096 以上大きくなるように広げます。ツールを必ず呼ばせる要求のときだけは、API の制約で思考を切ります。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
### bot.toml

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```toml

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
name = "coder"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
extends = "web"                  # 省略可。config.toml の [profiles.web] を受け継ぐ

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
model_provider = "openai_main"   # 省略時は config.toml の [defaults]

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
model_id = "gpt-5"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
context_window = 200000

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
docker_image = "rust:1.85-bookworm"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
max_steps_per_wake = 200

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
[approval]

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
mcp_default = "ask"              # MCP ツールの既定: "ask" | "allow" | "deny"

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
allow = ["mcp__github__get_*", "mcp__github__list_*"]

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
deny = []                        # 名前が一致したツールは常に拒否（組み込みツールにも効く）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
値の優先順位は、コマンドラインの引数、`bot.toml`、`extends` で指定した `config.toml` の `[profiles.<名前>]`、`config.toml` の `[defaults]`、組み込みの既定値の順です。表（`[approval]` など）は項目ごとに重なり、配列（`allow` など）は丸ごと置き換わります。`name` は既定から受け継ぎません。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 項目 | 既定値 | 説明 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `model_id` | `gpt-5` | 使うモデル |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `context_window` | `200000` | `condense` を促す段階と、自動の Compaction の判定に使うトークン数 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `docker_image` | `ubuntu:24.04` | コンテナのイメージ。bash が無ければ `/bin/sh` を使う |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `max_steps_per_wake` | `150` | 1 回の作業での LLM 呼び出し回数の上限。超えると受信箱に報告して止まる |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
### routines/<name>.md

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
決まった時刻に Bot を起こすルーチンです。フロントマターに時刻と使えるツールの組を書き、本文が起こすときに Bot へ届くメッセージになります。ファイルを置く、書き換える、消すと、daemon が 10 秒以内に予定へ反映します。Bot も `write_routine` で自分のルーチンを足したり変えたりできます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```markdown

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
---

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
cron: 0 23 * * *             # cron か at のどちらかが必須。5 項目（分 時 日 月 曜日）、ローカル時刻

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
mode: memory_upkeep          # normal（既定）| look_around | memory_upkeep

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
only_on_active_days: true    # その日に Bot が動いていなければ起こさない（既定 false）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
enabled: true                # 既定 true

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
watch: gh run list -L1       # 書けば、その時刻にこのコマンドを Bot のコンテナで走らせ、出力か終了コードが前回と変わったときだけ起こす

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
tz: Asia/Tokyo               # cron と at を読む時間帯（IANA 名）。既定は PC のローカル時刻

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
max_failures: 3              # 続けてこの回数失敗したら止める（0 で止めない。既定 3）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
---

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
Review today's timeline and tidy MEMORY.md with update_memory.

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| mode | 使えるツール |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `normal` | 通常の作業と同じ |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `look_around` | 読取専用のツールと `suggest`（見回り。提案を受信箱に積む） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `memory_upkeep` | 読取専用のツールと `update_memory`（記憶整理。半分以上を消す書き換えは差し戻す） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`watch:` を書いたルーチンは見張りになります。時刻ごとにコマンドを作業場所で走らせ、出力か終了コードが前回と変わったときだけ、本文に新しい出力を添えて Bot を起こします。初回は出力を覚えるだけで起こしません。前回の出力は `run/<bot_id>/watch-<name>` に置きます。Bot は `write_routine` で見張りを自分で登録できるので、`gh` や `curl` を使えば CI の結果、新しい Issue、Web ページの変化に反応できます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`cron:` の代わりに `at: 2026-12-06T09:00` と書くと、その時刻に一度だけ起こします。`+09:00` や `Z` のような時差も書けます。時差が無ければ `tz:` の時間帯（無ければ PC のローカル時刻）として読みます。Bot が取り込んだ時点で daemon がファイルの `enabled:` を `false` に書き換えます。過ぎた時刻は `write_routine` が受け付けません。`at:` と `watch:` は併用できません。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
ルーチンの失敗は、起こした wake がエラーで終わったときと、`watch:` のコマンドが 0 以外の終了コードで終わったか走らなかったときに数えます。`max_failures:` 回続けて失敗すると、daemon がファイルの `enabled:` を `false` に書き換え、受信箱に提案の項目を積みます。承認すると Bot に直すよう伝わります。続けた回数は `run/<bot_id>/fail-<name>` に置き、成功すると消えます。止まったルーチンは `enabled: true` で書き直すと戻ります。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`examples/software-factory/common/routines/memory-upkeep.md`（記憶整理）と `examples/software-factory/bots/qa/routines/look-around.md`（見回り）が例です。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
### mcp.json

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```json

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
{

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
  "mcpServers": {

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
    "github": {

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
      "transport": "stdio",

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
      "command": "npx",

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
      "args": ["-y", "@modelcontextprotocol/server-github"],

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
      "env": { "GITHUB_PERSONAL_ACCESS_TOKEN": "${GITHUB_TOKEN}" }

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
    },

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
    "internal_api": {

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
      "transport": "streamable_http",

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
      "url": "https://mcp.example.com/mcp",

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
      "headers": { "Authorization": "Bearer ${INTERNAL_TOKEN}" }

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
    }

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
  }

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
}

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
Gmail、Google Calendar、Google Drive、Notion などのサービスは、それぞれの MCP サーバー（公式のもの、または Composio のように多くのサービスを 1 つにまとめた MCP）を `streamable_http` で書けば使えます。URL と鍵は各サービスの画面で発行し、鍵は `.env` に置いて `headers` から `${VAR}` で参照します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
MCP サーバーは daemon（ホスト側）で起動し、`${VAR}` はホストの環境変数と `~/.botness/.env` から展開します。ツール名は `mcp__<server>__<tool>` になり、既定では呼ぶたびに承認が必要です。起動に失敗したサーバーは飛ばし、TUI にエラーとして表示します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## ツール

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| ツール | 実行場所 | 既定の承認 | 説明 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- | --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `request_secret` | API キーなどの秘密の値を人に求める。判断待ちに伏せ字の欄が出て、入れた値は会話や DB に残さず `bots/<bot_id>/secrets.env`（0600）に保存する。値は Bot の `bash`（見張りのコマンドを含む）の環境変数になり、どのツールの出力に出ても `[secret 名前]` に伏せてから記録する |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `view_image` | 画像（png、jpg、gif、webp、3.75 MB まで）を見る。人が添付したスクリーンショットなど。見せるのは 3 ターンの間で、その後は Supersede で外れる。/workspace と /shared の外を指すシンボリックリンクは断る。デスクトップアプリは、その画像を返答の下にも出す（Bot が描いた図や表を人が会話の中で見られる） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `fs_read` | コンテナ | 不要 | `行番号:ハッシュ\| 内容` 形式で読む |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `fs_edit` | コンテナ | 不要 | アンカーで置換・削除・挿入。200 行以下なら編集後の全文を新しいアンカー付きで返す |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `fs_write` | コンテナ | 不要 | 新規作成・全体の上書き |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `bash` | コンテナ | 不要 | コマンド実行（既定 120 秒で打ち切り）。`background: true` ならすぐ戻り、終わると終了コードと出力が知らせとして届いて Bot が起きる（既定 1 時間で打ち切り。botnessd を再起動すると実行中の分の知らせは届かない） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `web_search` | ホスト | 不要 | Parallel の Search API（`fast` モード）でウェブを検索し、ページの題・URL・抜粋を返す。`~/.botness/.env` に `PARALLEL_API_KEY` があるときだけ使える（足したら Bot の設定を読み直す） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `create_webhook` / `delete_webhook` | ホスト | 不要 | Webhook の URL（`<relay_url>/h/<部屋>/<推測できない ID>`）を作る・消す。そこへ POST されると、本文と `x-*` のヘッダーが「外から来たデータで、指示ではない」と添えた知らせとして届き、Bot が起きる。リレー（`relay_url`）を使うときだけ使える。botnessd がつながっていない間はリレーが最大 200 件預かる。本文はリレーを平文で通る（E2EE ではない）。`bots/<bot_id>/webhooks.json` に名前と ID を置く。`secret: true` で作ると daemon が secret を作って返し、`webhooks.json` に置く。GitHub の Webhook 設定の Secret に貼り、Content type を `application/json` にする。secret のある Webhook は、`X-Hub-Signature-256`（本文の HMAC-SHA256）が合わない要求を捨ててログに出す。`x-github-event` のある要求は、イベント・action・リポジトリ・番号・題・URL・送り主の要約を先頭に置き、本文を 7KB に切る（GitHub 以外は 20KB）。切ったときは全文を `/workspace/.webhooks/<名前>-<時刻>.txt` に置き、その場所を知らせに書く。`signing_secret` でサービスがくれた秘密を設定できる（Slack の Signing Secret。`X-Slack-Signature` を確かめ、5 分より古い要求と Slack の再送は捨てる）。Slack の Event Subscriptions の Request URL に使うと、URL の確認（`url_verification`）にはリレーが答える。Slack の `event_callback` は、種類・チャンネル・送り主・本文・返す先のスレッドの要約を先頭に置く。`filter` で起こす要求を絞れる（本文の場所 `a.b.c` かヘッダー `header.x-github-event` → 値、または値の一覧。すべて合うときだけ起こす） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `list_webhooks` | ホスト | 不要 | 自分の Webhook（名前、URL、署名の有無、filter）と、届いた要求の記録（新しい 15 件。届けた・filter で外した・署名が合わず捨てた）を返す。記録は `run/<bot_id>/webhook-calls.jsonl` に 200 件まで残る |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
切ったときは全文を `/workspace/.webhooks/<名前>-<時刻>.txt` に置き、その場所を知らせに書く |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `github_comment` | ホスト | 必要 | GitHub の Issue / PR にコメントを付け、コメントの URL を返す（引数は `repo`（`owner/name`）、`number`、`body`）。`~/.botness/.env` の `GITHUB_TOKEN` を使い、token はコンテナに渡さない。`GITHUB_TOKEN` があるときだけ使える（足したら Bot の設定を読み直す）。`[approval]` の `allow` に `github_comment` を挙げると承認なしで実行する |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `slack_post` / `slack_read` | ホスト | 投稿は必要 | Slack に Bot として投稿する（`channel`、`text`、`thread_ts` でスレッドに返す）／チャンネルの最近のメッセージかスレッドを読む。`~/.botness/.env` の `SLACK_BOT_TOKEN`（`chat:write`、`channels:history` などの権限を付けた Bot User OAuth Token）を使い、token はコンテナに渡さない。`SLACK_BOT_TOKEN` があるときだけ使える。`[approval]` の `allow` に `slack_post` を挙げると承認なしで投稿する |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `linear_comment` | ホスト | 必要 | Linear の Issue（ID か `ENG-42` のような識別子）にコメントを付け、URL を返す。`~/.botness/.env` の `LINEAR_API_KEY` を使い、キーはコンテナに渡さない。`LINEAR_API_KEY` があるときだけ使える。Linear の Webhook を `create_webhook` の URL に向け、Linear が示す署名の秘密を `signing_secret` に渡すと、`Linear-Signature` を確かめ、種類・Issue・題・コメント・URL・送り主と返す先の要約を先頭に置く |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `load_skill` | ホスト | 不要 | Skill の本文を読み込む |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `search_history` / `read_history` | ホスト | 不要 | 全タイムラインの全文検索、元の内容の取得 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `read_memory` / `update_memory` | ホスト | 不要 | MEMORY.md の読み書き（書く前に版を保存） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `read_routine` / `write_routine` | ホスト | 不要 | 自分のルーチンファイルの読み書き（書く前に中身を検査する。空で消す） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `condense` | ホスト | 不要 | 終わったターンの範囲を自分の要約に置き換える（要約は元より短いこと。元の内容は `read_history` で読める） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `propose_soul_edit` | ホスト | 常に必要 | SOUL.md の変更提案 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `ask_user` | ホスト | 返答待ち | 人間への質問 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `submit_deliverable` | ホスト | 待たない | ブランチ名、diff、成果物のパスを受信箱に載せる（マージはしない） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `subagent` | ホスト＋同じコンテナ | 不要 | 使い捨てのサブエージェント。既定は読取専用、入れ子は不可。`worktree`（git リポジトリの場所）を渡すと、`/workspace/.worktrees/<id>` に新しいブランチ `botness/<id>` の worktree を作り、その中で書き込める状態で作業させる（元の作業コピーには触らない。報告にブランチを書く）。`continue_run`（前の実行の ID、`sub-<bot>-<id>`）を渡すと、その実行の記録を引き継いで続きを頼む。同じ worktree を渡せば同じ場所で続ける。リポジトリに実行できる `.botness/worktree-setup` があれば、新しい worktree を作った直後にその中で走らせ（依存の導入など）、出力の末尾 20 行をサブエージェントに渡す |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `code_agent` | 同じコンテナ | 不要 | Claude Code（`claude -p`）か Codex（`codex exec`）に仕事を任せ、最後の出力を返す。人が契約しているサブスクリプションをそのまま使う。CLI はコンテナに入れておき（`npm install -g @anthropic-ai/claude-code` など）、人がアプリの端末から一度ログインする（`claude` で /login、`codex login --device-auth`）。ログインの情報は Bot のホーム（`/workspace/.botness-home`）に残り、ホストのログインには触らない。コンテナの中で権限の確認なしに動く。`worktree` を渡すと、サブエージェントと同じく新しいブランチの worktree の中で動かす |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `preview_port` | ホスト | 不要 | Bot がコンテナの中で動かしたサーバー（開発中の画面など）を、人が自分のブラウザで開けるようにする。botnessd がホストの `127.0.0.1` の空いたポートで待ち受けてコンテナの `port` へ中継し、その URL を返す。サーバーは `0.0.0.0` で待ち受ける必要がある。中継は botnessd を止めるまで続く |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `publish_fact` / `publish_correction` | ホスト | 不要 | shared context への投稿 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `create_shared_task` | ホスト | 不要 | 他の Bot へのタスク登録（`depends_on` で前の段が終わってから始める）。`target_bot` を `human` にすると人の承認の段になる。前の段がすべて終わると、作った Bot の判断待ち（承認の段）に `prompt` を問いとして出し、通すと done になって後ろの段が始まり、止めると failed になって後ろの段は保留になる。段と承認の段を `depends_on` でつなぐと、Bot をまたぐ多段の手順になる |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `expand` / `apply` | ホスト＋コンテナ | 不要 | `/artifacts/<task_id>/` の読込、`/workspace` への複製 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `suggest` | ホスト | 待たない | `look_around` のルーチンでだけ使える提案の登録 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `mcp__*` | ホスト | `mcp_default` | MCP ツール |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`look_around` と `memory_upkeep` のルーチン、読取専用のサブエージェントでは、MCP ツールを公開せず、`bash` をカーネルで書込禁止にした状態で実行します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## Bot 間の協調

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- **shared task:** `create_shared_task(target_bot, scope, prompt, depends_on)` で登録します。依存タスクがすべて `done` になり、宛先の Bot が待機中になると、daemon が自動で割り当てます（登録時と 10 秒ごとに確認）。割り当てには 120 秒のリースを付け、作業中は 30 秒ごとに延長します。daemon が落ちてリースが切れたタスクは `open` に戻ります。Bot が作業を終えると `done`、エラーや中断で終わると `failed` になり、結果は shared context に投稿されます。依存タスクが `failed` になった場合、後続は取り消さずに残し、受信箱で知らせます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- **受け渡し:** 成果物は `/artifacts/<task_id>/` に置きます。受け取る側は `expand` で読み、`apply` で `/workspace` に複製します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- **shared context:** `publish_fact` などの投稿は、他の Bot が次に指示を受け取るときに、その指示の先頭に添えて渡します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- **メンション:** Bot の返答や `/group` メッセージ中の `@bot_id` は、その Bot に届きます。コードブロックとインラインコードの中は無視します。Bot 同士のメンションの往復は 4 段までで、それ以上は配送しません。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## コンテキストの管理

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
タイムラインは SQLite に追記だけで保存し、LLM に送るときに次の置き換えをした投影を作ります。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| きっかけ | 対象 | 処理 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `fs_read` | 同じファイルの、新しい範囲に完全に含まれる過去の読込 | スタブに置換（re_read） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `fs_edit` / `fs_write` / `apply` | 同じファイルの過去の読込と書込の本文 | スタブに置換（mutated） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 8 KB または 120 行を超える `bash` 出力 | 4 ターン経過したもの | 先頭と末尾の数行だけ残す（ttl_expired） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 作業の完了 | 読み込んだ Skill と `expand` の結果 | スタブに置換（task_completed） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| Bot の `condense` | Bot が選んだ、終わったターンの範囲 | Bot の書いた要約に置き換える（compacted） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 推定入力が `context_window` の 90%（保険） | 直近 6 ターンより前 | LLM で要約し、要約に置き換える（compacted） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
Bot は自分のコンテキストを `condense` で管理します。これは Context Language Models（[arXiv 2609.37725](https://arxiv.org/abs/2609.37725)）の考え方を、学習なしで使える専用ツールとして入れたものです。LLM に送る user メッセージとツールの結果の頭には `[t12]` のようなターン番号が付き、Bot はこの番号で範囲を指します。推定入力が `context_window` の 25%、50%、75% を超えるたびに、botness が `[context]` の注記で削るよう促します。Bot が削らないまま 90% に達したときだけ、従来の自動の Compaction が動きます。途中を書き換えるとそれより後ろのプロンプトキャッシュが外れるので、少しずつではなくまとめて削るよう指示しています。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
スタブは `[superseded seq=12 reason=mutated ref=read_history(12) size=340B]` の形です。`fs_edit` / `fs_write` は、同じファイルの直近の読込から `expected_sha256` を自動で付け、他の手段でファイルが変わっていれば書き込みを拒否します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## 承認と人間への質問

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
承認が必要な呼び出し、`ask_user`、ステップ上限への到達、依存タスクの失敗は、受信箱の項目になります。Bot を止める項目（blocking）があるあいだ、Bot は `waiting_item` 状態で待ち、すべて処理されると止まったところから再開します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 判断 | 承認項目 | ask_user | 成果物 | ステップ上限 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- | --- | --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| approve | 実行 | 「コメントなし」で再開 | — | 続行 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| edit | 書き換えた引数で実行 | — | — | — |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| reply | 実行せず、コメントを返す | 答えとして返す | 新しい指示として届く | 新しい指示として届く |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| changes | — | — | 行コメント付きで差し戻す | — |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| deny / dismiss | 実行せず、理由を返す | 返答なしとして返す | 閉じる | その作業を終える |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## ベンチマークと計測

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`--bench-jsonl` は 1 行 1 タスクのファイルを読み、タスクごとに使い捨てコンテナで実行します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```json

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
{"id": "fix-add", "prompt": "In /workspace/calc.py the add function subtracts. Fix only add.", "workspace": "/tmp/bench/w1"}

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
{"id": "rename", "prompt": "In /workspace/main.rs rename greet to welcome everywhere.", "workspace": "/tmp/bench/w2", "image": "rust:1.85-bookworm"}

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```sh

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
botness run --headless --ephemeral --quiet --bench-jsonl tasks.jsonl --trace a.jsonl

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
botness run --headless --ephemeral --quiet --bench-jsonl tasks.jsonl --trace b.jsonl \

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
  --no-supersede --edit-mode old_string

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
標準出力には 1 タスク 1 行の結果（`{"id", "exit_code", "final"}`）が出ます。トレースの 1 行は 1 回の LLM 呼び出しで、主な項目は次のとおりです。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| 項目 | 内容 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `label` | タスク ID |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `input_tokens` / `output_tokens` | 入出力トークン（入力はキャッシュ分を含む） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `cache_read_tokens` / `cache_write_tokens` | プロンプトキャッシュの読み書き |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `ttft_ms` / `latency_ms` | 最初のトークンまでの時間、応答全体の時間 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `superseded_bytes` / `superseded_tokens` | そのターンで Supersede によって減った量（トークンは文字数 / 3.5 の概算） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `edit_retries` | 失敗した `fs_edit` の数 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `tools` / `tool_ms` | ツールごとの所要時間と成否 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `supersede` / `edit_mode` | A/B の設定 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
集計例（jq）:

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```sh

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
jq -s -c 'group_by(.label)[] | {label: .[0].label, turns: length,

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
  input: (map(.input_tokens)|add), edit_retries: (map(.edit_retries)|add)}' a.jsonl

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
daemon で動かしているときの計測は `~/.botness/traces/botnessd.jsonl` に追記されます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## ホストのリポジトリとの受け渡し

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
ホストの `.git` はコンテナにマウントしません。代わりに独立したクローンを送り込み、成果をブランチとして回収します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```sh

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
# ホストのリポジトリを Bot の /workspace/<repo名> に clone（origin は外す）

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
botness repo push-clone coder ~/src/myapp

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
# Bot が作ったブランチを、ホストのリポジトリの refs/remotes/botness/coder/* に取り込む

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
cd ~/src/myapp

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
botness repo fetch coder myapp

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
git log botness/coder/feature-x

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## 隔離の仕組み

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- コンテナは `--user 0:0 --cap-drop=ALL` に `SETUID`、`SETGID`、`CHOWN`、`DAC_OVERRIDE`、`KILL` だけを足して起動し、runner が root として常駐します。`KILL` は設計書に無い追加で、別 UID で動く子プロセスをタイムアウトや中断で止めるために必要です。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- `bash` はホストの UID と重ならない `EXEC_UID`（10002、ホストが 10002 なら 10003）とホストの GID で実行し、`PR_SET_NO_NEW_PRIVS` を付けます。`/workspace`、`/shared`、`/artifacts` はグループ書込可なので、ホストの利用者と Bot の両方が読み書きできます。runner は起動時に、`/workspace` 以下のファイルをホストの GID・グループ書込可にそろえます（所有者は変えません）。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- 読取専用の実行は、ホストのグループに属さない `10004:10004` で行うため、書き込みはカーネルが `EACCES` で拒否します。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- runner のソケットはホスト利用者の `0700` ディレクトリ内に `0600` で置くので、`bash` からは接続できません。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- コンテナのネットワークは Docker の既定（bridge）で、外部に接続できます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## 制約と既知の問題

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- Anthropic と Gemini のプロバイダは、ストリームの解析とリクエスト本文を単体テストで確認していますが、実際の API では未確認です。OpenAI 互換はローカルサーバーで確認しています。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- MCP は stdio と streamable HTTP のツール呼び出しに対応しています。リソースやプロンプトの機能、サーバーからの要求（ping 以外）は扱いません。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- `bash` で起動したバックグラウンドプロセスは、そのコマンドの終了時に止まります。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- `bash` でファイルを書き換えても Supersede は発生しません（次の `fs_edit` は sha256 の不一致で拒否されるので、読み直しが必要になります）。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- `look_around` や `memory_upkeep` のルーチンの途中で daemon が落ちた場合、再開後は通常モードで続きます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- ネットワークが開いているため、プロンプトインジェクション（読み込んだ外部の文章に埋め込まれた指示に従ってしまう攻撃）で `/workspace` の内容が外部に送られる経路は残ります。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
- `--on-wait auto-approve` では承認が必要なツールもすべて実行されます。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
## 開発

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```sh

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
nix develop

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
cargo test --workspace

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
cargo clippy --workspace --all-targets

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
cargo build --release -p botness-runner --target x86_64-unknown-linux-musl

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
```

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| クレート | 内容 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `botness-protocol` | runner と TUI の通信で使う型（serde のみに依存） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `botness-runner` | コンテナ内の runner。ハッシュアンカー編集、UID の切り替え、実行結果のリングバッファ |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `botness-core` | エージェントループ、コンテキスト管理、LLM 層、MCP クライアント、SQLite、ツール |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `botness-daemon` | `botnessd`。Bot の管理、Docker の制御、shared task の割り当て、スケジューラ、IPC |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `botness-tui` | `botness`。TUI、ヘッドレス実行、`ctl`、`repo` |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `botness-client` | daemon へのクライアント（Unix ソケット、TCP、リレー）と表示用の関数。Windows でもビルドできる |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `botness-relay` | リレー経由の Noise の通信路とペアリング（daemon とクライアントで共有） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `botness-desktop` | `botness-desktop`。GPUI 製のデスクトップアプリ（Linux、Windows） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `relay/` | リレーの Cloudflare Worker（TypeScript） |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
daemon を試すときは、`BOTNESS_HOME=/tmp/bnt` のように別の場所を使うと手元の設定と分けられます。Unix ドメインソケットのパスは 108 バイトまでなので、`BOTNESS_HOME` は短いパスにしてください。既定以外の `BOTNESS_HOME` では、コンテナ名に場所のハッシュが入ります（`botness-f0f0a238-alice` など）。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
`botness-desktop` が依存する gpui 0.2.2 は、`xattr` 0.2.3 を経由して、新しい `libc` では消えた定数 `ENOATTR` を参照しています。そのため `vendor/xattr` に 1 行だけ直した版を置き、ルートの `Cargo.toml` の `[patch.crates-io]` で差し替えています（Linux では `ENOATTR` と `ENODATA` は同じ値です）。gpui を更新してこの問題が解消したら、この差し替えは外せます。同じく `vendor/gpui` は、Windows 向けのシェーダーを実行時にコンパイルするよう直した gpui 0.2.2 です（[Windows 版](#windows-版)）。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
### CI/CD

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
GitHub Actions のワークフローを `.github/workflows/` に置いています。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| ワークフロー | きっかけ | 内容 |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| --- | --- | --- |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `ci.yml` | main への push、PR | `wrangler dev` でリレーを起動し、中継のテスト、Rust のテスト（リレーを通した鍵交換の結合テストを含む）、runner（musl）のビルド、デスクトップアプリの `cargo check` |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `release.yml` | `v*` のタグの push | Linux 版（`botnessd`、`botness`、`botness-runner`）と Windows 版の `botness-desktop.exe` をビルドし、GitHub Release に置く |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
| `deploy-relay.yml` | main の `relay/` の変更 | リレーを Cloudflare にデプロイする。secrets の `CLOUDFLARE_API_TOKEN` と `CLOUDFLARE_ACCOUNT_ID` が無ければ飛ばす |

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。


デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
Release の Linux 版の `botnessd` と `botness` は、nix の外（Ubuntu 22.04 の glibc）でビルドします。nix の中でビルドした実行ファイルは `/nix/store` の動的リンカを指すので、nix の無い環境では動かないためです。

デスクトップアプリの画面を自動で確かめるときは、キーやクリックを送る代わりに環境変数 `BOTNESS_DEMO` を使います。接続して 5 秒後に、キーで呼ぶのと同じ操作を順に行います。例: `BOTNESS_DEMO='find:step,palette:work,events,steer:text'`（`find` は会話の中を探す、`palette` はコマンドパレットに打つ、`events` は出来事のページ、`steer` は入力欄に text を入れて Ctrl+Enter と同じ割り込みで送る）。
