//! メイン画面。左のサイドバー（あなた待ち・Bot・共有タスク）と、右の会話の列（タイムライン、
//! 判断待ちの帯、入力欄）の 2 列。差し色の琥珀は「人間の判断待ち」にだけ使う。

use crate::assets::Ico;
use crate::bridge::{Control, Incoming};
use crate::i18n::{t, tf};
use crate::model::{usage_by, Conn, Model, Row, UsageSum};
use crate::settings;
use botness_client::envs::{self, At, Env};
use botness_client::{parse_diff, request_id, short, superseded_reason, DiffLine};
use botness_protocol::{BotItemSummary, BotStatus, DaemonToTui, DiffLineComment, ItemDecision, TimelineEntry, TuiToDaemon};
use futures::StreamExt;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Enter, Escape, IndentInline, Input, InputEvent, InputState, MoveDown, MoveUp, Paste, RopeExt};
use gpui_component::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};
use gpui_component::scroll::ScrollableElement;
use gpui_component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_component::{h_flex, v_flex, ActiveTheme};
use gpui_component::{Icon, IconName, Sizable};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;

mod ade;
mod diff;
mod environments;
mod helpers;
mod markdown;
mod mcp;
mod overlays;
mod pages;
mod providers;
mod routines;
mod skills;
pub(crate) mod slash;
mod split;
mod theme;
mod timeline;
mod triggers;
mod workspace;
use ade::*;
pub use helpers::bot_color;
use helpers::*;
use mcp::*;
use providers::*;
use routines::*;
use skills::*;
use split::*;
use triggers::*;
/// 色。地は深みのあるグラファイト、文字は陶器色、琥珀は判断待ちだけ
pub mod pal {
    pub const BG: u32 = 0x0B0B0D;
    pub const SIDEBAR: u32 = 0x111114;
    pub const SURFACE: u32 = 0x1A1A1F;
    pub const HOVER: u32 = 0x16161B;
    pub const LINE: u32 = 0x222228;
    pub const TEXT: u32 = 0xF3F3F5;
    pub const MUTED: u32 = 0x9C9CA6;
    pub const FAINT: u32 = 0x6A6A74;
    pub const AMBER: u32 = 0xE2A54A;
    pub const AMBER_BG: u32 = 0x1E180F;
    pub const ROSE: u32 = 0xD7727C;
    pub const ADD_BG: u32 = 0x101E15;
    pub const DEL_BG: u32 = 0x231418;
    /// Zed 風の行内差分ハイライトとハンク見出しの背景
    pub const ADD_WORD_BG: u32 = 0x1E4229;
    pub const DEL_WORD_BG: u32 = 0x4A1E26;
    pub const HUNK_BG: u32 = 0x14171F;
    /// 差分の追加行数（削除は ROSE）
    pub const GREEN: u32 = 0x8FBF8A;
}

pub fn c(hex: u32) -> Hsla {
    theme::color(hex)
}

/// ページ（出来事・設定など）の列の最大幅
const COLUMN: f32 = 820.;
/// 会話の本文の最大幅と、その左右の余白（T3 Code のゆとりある本文幅＋右端目印レールとも干渉しない 32px 余白）。
/// 会話の行・判断待ち・入力欄の縁は、どれもこの幅の左右の端にそろえる
const LANE: f32 = 720.;
const LANE_PAD: f32 = 32.;
/// サイドバーの幅（Orca 流の 2 段ステータスカードと 4 連計器バーが収まる重厚幅）
const SIDEBAR_W: f32 = 272.;
/// 会話の本文の列（最大 LANE 幅と左右の余白）を中央に置く。子の幅が決まるので長い文や表も必ず列内で折り返す
fn centered(child: impl IntoElement) -> Div {
    h_flex().w_full().min_w_0().justify_center().child(div().w_full().max_w(px(LANE + 2. * LANE_PAD)).min_w_0().overflow_x_hidden().child(child))
}

/// コンポーザー列用の中央寄せ（`overflow_x_hidden` の矩形マスクを掛けず、ポップオーバーや浮遊影が欠けないようにする）
fn centered_unclipped(child: impl IntoElement) -> Div {
    h_flex().w_full().min_w_0().justify_center().child(div().w_full().max_w(px(LANE + 2. * LANE_PAD)).min_w_0().child(child))
}

/// 秘密の n 番目の欄に出す名前と入力例（2 欄以上なら何欄目か）
fn secret_prompt(fields: &[Value], n: usize) -> String {
    let f = &fields[n];
    let label = f["label"].as_str().or(f["name"].as_str()).unwrap_or("");
    let s = match f["placeholder"].as_str().filter(|s| !s.is_empty()) {
        Some(ex) => format!("{label}: {ex}"),
        None => label.to_string(),
    };
    if fields.len() > 1 {
        format!("{s} ({}/{})", n + 1, fields.len())
    } else {
        s
    }
}

/// ツールの出力を開いたときに見せる最大行数
const OUTPUT_LINES: usize = 400;
/// 判断待ちのカードで、成果物の説明などを畳まずに出す行数
const DETAIL_LINES: usize = 10;

/// 差分の欄の幅
const DIFF_WIDTH: f32 = 560.;
/// 差分の欄で 1 ファイルに出す最大の行数
const DIFF_FILE_LINES: usize = 400;
/// 処理中の表示で「何も届いていない」と出すまでの秒数
const QUIET_SECS: u64 = 20;
/// 全 Bot の出来事を取る件数
const ACTIVITY_LIMIT: u32 = 150;
/// 会話の上の端に近づいたときに読み足す、前の記録の件数
const OLDER_PAGE: usize = 200;
/// Workspace のカード（T3 Code の詳細の欄）の幅、右と上の間、会話の列との間
const DETAILS_W: f32 = 280.;
const DETAILS_GAP: f32 = 12.;
const DETAILS_CLEARANCE: f32 = 32.;
/// Workspace 欄の行の高さ（T3 Code の h-8）
const WS_ROW: f32 = 32.;
const SIDE_TOP: f32 = 52.;
/// Windows では OS のタイトルバーを出さず、上端の SIDE_TOP の帯をつかんでウィンドウを動かし、右上に最小化・最大化・閉じるを描く。
/// CAPTION_W はそのボタン 1 つの幅（Windows 11 と同じ）、RESIZE_EDGE は上端で大きさを変えるために空けておく高さ
const OWN_TITLEBAR: bool = cfg!(windows);
const CAPTION_W: f32 = 46.;
const RESIZE_EDGE: f32 = 4.;
const WS_REFRESH_SECS: u64 = 8;
/// これより狭い窓ではワークスペース欄を出さない（会話の列を狭めないため）
const WS_MIN_WINDOW: f32 = 1100.;

/// ストリーム出力のうち持っておく末尾の行数
const LIVE_KEEP_LINES: usize = 200;
/// プロバイダから取ったモデル一覧か、取れなかった理由
type ModelList = Result<Vec<String>, String>;
/// 実行中のツールの出力を何行出すかの選択肢（設定画面）
const OUTPUT_LINE_CHOICES: [usize; 4] = [1, 3, 10, 30];
/// 開閉の矢印の回転と、開いた中身が現れるまでの時間
const MORPH: Duration = Duration::from_millis(220);
/// サイドバーのグループ見出しの高さと、2 段組 Bot カード（単独・グループ内）・行間の高さ
const BOT_ROW: f32 = 34.;
const BOT_CARD_H: f32 = 54.;
const BOT_NESTED_H: f32 = 42.;
const SIDE_ROW_GAP: f32 = 3.;
/// ウィンドウ最下部のグローバル・ステータスバー（計器フッター）の高さ
const STATUS_BAR_H: f32 = 26.;
/// サイドバーの行の内側の左右の余白、アイコンと文字の間、アイコン（アバター）の幅（T3 Code の px-2.5・gap-2.5）
const ROW_PAD: f32 = 10.;
const ROW_GAP: f32 = 10.;
const ROW_ICON: f32 = 18.;
/// 返答で終わっていない作業のまとまりで、畳まずに出す最近の手順の数
const RECENT_STEPS: usize = 4;
/// 会話を遡る目印の欄の幅（押せる範囲）、目印 1 つの最大の高さ（多いと縮める）、乗せたときに出すカードの幅
const MARK_W: f32 = 28.;
const MARK_PITCH: f32 = 12.;
const MARK_CARD_W: f32 = 300.;
/// 伸ばしながら出す中身の高さが分からないときの仮の値
const GROW_GUESS: f32 = 240.;
/// 端末の文字の大きさ・行の高さ・枠の高さ・内側の余白・遡れる行数
const TERM_FONT: f32 = 13.;
const TERM_LINE: f32 = 18.;
const TERM_HEIGHT: f32 = 300.;
const TERM_PAD: f32 = 16.;
/// 端末の欄の上のタブの行の高さ
const TERM_TABS_H: f32 = 30.;
const TERM_SCROLLBACK: usize = 2000;

/// ドラッグで大きさを変えている境目
#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    Panel,
    Term,
    Split(SplitId),
}

/// 判断の帯やレビューで、入力欄に何を書いているか
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Reply(String),
    Deny(String),
    Edit(String),
    Comment { path: String, line: usize },
}

pub struct Review {
    pub item_id: String,
    pub title: String,
    pub lines: Vec<DiffLine>,
    pub comments: Vec<DiffLineComment>,
}

pub struct DiffPane {
    pub bot_id: String,
    pub repo: String,
    pub files: Vec<crate::model::DiffFile>,
}

/// 人が使う端末 1 つ。画面の状態は vt100 が持ち、大きさは描いた枠から決める
pub struct TermView {
    id: String,
    bot_id: String,
    parser: vt100::Parser,
    /// (cols, rows)。botnessd に伝えた大きさ
    size: (u16, u16),
    focus: FocusHandle,
    ime: Entity<crate::term::TermIme>,
    last_sent_counter: u64,
    /// 前のフレームで描いた枠。ここから桁数と行数を出す
    bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    exited: bool,
}

#[derive(Clone)]
pub struct WsView {
    pub bot_id: String,
    pub host_root: String,
    pub repos: Vec<botness_protocol::RepoStatus>,
    pub artifacts_root: String,
    pub artifacts: Vec<botness_protocol::ArtifactDir>,
    pub subagents: Vec<botness_protocol::SubagentRun>,
    /// Bot の作業場所（/focuson で変わる）
    pub focus: String,
    /// `.botness/project.toml` で見つかったプロジェクト共通スクリプト
    pub project_scripts: Vec<botness_protocol::ProjectScript>,
    /// 巻き戻し用チェックポイント（新しい順）
    pub checkpoints: Vec<botness_protocol::CheckpointSummary>,
    /// コンテナ内で待ち受けを検知してホスト 127.0.0.1 へ転送中のポート一覧
    pub ports: Vec<botness_protocol::ForwardedPort>,
}

/// 人の発言からの巻き戻しの頼み。label は戻す先に選んだチェックポイントの名前（選ぶまでは None）
pub struct RewindAsk {
    bot_id: String,
    seq: u64,
    text: String,
    files: bool,
    label: Option<String>,
}

pub struct Mention {
    /// 入力欄での `@` のバイト位置
    pub at: usize,
    pub candidates: Vec<crate::model::Candidate>,
    pub selected: usize,
}

pub struct BotnessApp {
    model: Model,
    cmd: UnboundedSender<TuiToDaemon>,
    /// つなぐ先の切り替えとペアリング（bridge へ）
    ctl: UnboundedSender<Control>,
    /// つなぐ先の daemon（環境）。先頭はこの PC。env_active はつないでいる環境の id（None は環境変数 BOTNESS_DAEMON の接続先）。
    /// env_switching の間は、前の daemon から届いた出来事を捨てる（次の Connected まで）
    envs: Vec<Env>,
    env_active: Option<String>,
    env_switching: bool,
    /// 設定の環境のタブ: 足す環境の名前・接続先・トークンの欄、ペアリングの返事待ち（足す名前）、消すのを確かめている環境
    env_name_input: Entity<InputState>,
    env_addr_input: Entity<InputState>,
    env_token_input: Entity<InputState>,
    env_pairing: Option<String>,
    confirm_env_remove: Option<String>,
    /// 環境のタブに並べる WSL のディストリビューション（Windows だけ）と、押して環境を足している途中のもの
    wsl_distros: Vec<crate::local::Distro>,
    wsl_adding: Option<String>,
    /// 初回の設定で選んだ WSL のディストリビューションを bridge に返す
    distro_tx: std::sync::mpsc::Sender<String>,
    list: ListState,
    rows: Vec<Row>,
    prompt: Entity<InputState>,
    /// 入力欄の @ メンション候補
    mention: Option<Mention>,
    /// 直前に送った内容と時刻（二重送信を防ぐ）
    last_sent: Option<(String, std::time::Instant)>,
    action_input: Entity<InputState>,
    summary_input: Entity<InputState>,
    action: Option<Action>,
    /// 選択肢つきの質問で選んだもの（item_id → 選択肢の番号）
    picked: HashMap<String, Vec<usize>>,
    /// 秘密を求める項目で、入れ終えた欄の値（欄は 1 つずつ順に入れる）
    secret_vals: Vec<String>,
    review: Option<Review>,
    /// bot.toml / SOUL.md / MEMORY.md / AGENTS.md を編集中の Bot と、保存の返事待ちか
    settings: Option<String>,
    settings_tab: u8,
    bot_file_preview: bool,
    bot_files: (String, String, String),
    bot_file_input: Entity<InputState>,
    routines: RoutineStudio,
    saving: bool,
    settings_input: Entity<InputState>,
    /// Bot の設定画面の秘密の値: 入っている名前（値は受け取らない）、名前と値の入力欄、保存の返事待ちの名前
    secret_names: Vec<String>,
    secret_name_input: Entity<InputState>,
    secret_value_input: Entity<InputState>,
    secret_saving: Option<String>,
    /// Bot の設定のフォームのスクロール位置
    settings_scroll: ScrollHandle,
    /// 全体の設定画面の config.toml 欄
    global_input: Entity<InputState>,
    /// 全体の設定画面のタブ: 0 = Bots, 1 = config.toml, 2 = Diagnostics
    app_tab: u8,
    /// 実行中のツールの行の下に出す、流れている出力の行数（設定。既定 1）
    output_lines: usize,
    /// アプリが前に出ていないときの OS の通知: "all"（判断待ちと作業の終わり）| "items"（判断待ちだけ）| "off"
    notify: &'static str,
    /// Workspace の欄の「エディタで開く」に使うもの（起動したときに探す。Windows 以外は None）
    editor: Option<crate::local::Editor>,
    /// Bot ごとの下書き（切り替えや再起動でも消えない）
    drafts: HashMap<String, String>,
    /// 退避したプロンプト（Prompt Stash）
    prompt_stash: Vec<String>,
    /// Stash ポップオーバーを開いているか
    stash_open: bool,
    /// 会話の右にワークスペース欄を出している
    ws_open: bool,
    /// Workspace 欄を閉じた時刻。閉じる動きの間だけ描き続ける
    ws_closed_at: Option<std::time::Instant>,
    /// 右の欄の幅と端末の高さ。境目をドラッグして変える（drag はドラッグ中か）
    ws_width: f32,
    term_height: f32,
    drag: Option<Drag>,
    /// 選択中の Bot のワークスペースの状態（最後に受け取ったもの）と、全 Bot 分の最新キャッシュ
    ws: Option<WsView>,
    ws_by_bot: HashMap<String, WsView>,
    /// ワークスペース欄の Changes から開いた差分（開いている間はワークスペース欄の代わりに右に出す）
    diff_pane: Option<DiffPane>,
    /// Zed 風の差分表示: true で Split（左右 2 列）、false で Unified
    diff_split: bool,
    /// Orca 風の差分インライン行コメント: 編集中 (path, line) と入力欄、全体のレビュー補足欄、送信待ちコメント群
    diff_comment_target: Option<(String, usize)>,
    diff_comment_input: Entity<InputState>,
    diff_review_note_input: Entity<InputState>,
    diff_draft_comments: Vec<(String, usize, String)>,
    /// T3 Code 風のインライン・モデル切替ピッカー
    model_picker_open: bool,
    model_picker_input: Entity<InputState>,
    /// ピッカーを開いたときに取りに行った、その Bot のプロバイダのモデル一覧（要求 id と、届いた結果。None なら取得中）
    picker_models: Option<(String, Option<ModelList>)>,
    /// ピッカーの一覧で選んでいる行と、前に選んだモデル（新しい順に 5 つ。次に開いたとき今のモデルの下に出す）
    picker_sel: usize,
    recent_models: Vec<String>,
    /// T3 Code 式の統合プロバイダースタジオ（Settings → Providers）
    providers: ProviderStudio,
    /// ホスト側 MCP サーバー管理スタジオ（Settings → MCP）
    mcp: McpStudio,
    /// スキル管理スタジオ（Settings → Skills / Bot スタジオ → Skills）
    skills: SkillStudio,
    /// Webhook トリガー管理スタジオ（Bot スタジオ → Triggers）
    triggers: TriggerStudio,
    /// 二分木タイリング分割（アクティブなペインは selected / list / rows / prompt に直接持ち、他は extra_panes に持つ）
    pane_tree: SplitNode,
    active_pane: PaneId,
    extra_panes: HashMap<PaneId, ExtraPane>,
    tool_panes: HashMap<PaneId, ToolPane>,
    repo_modal: RepoModal,
    new_bot_modal: NewBotModal,
    remove_replicas_modal: RemoveReplicasModal,
    pending_scale_out: HashMap<String, (u32, std::time::Instant)>,
    pending_merge_retire: Option<(String, String)>,
    active_race_bots: Vec<String>,
    next_pane_id: PaneId,
    next_split_id: SplitId,
    split_bounds: std::rc::Rc<std::cell::RefCell<HashMap<SplitId, Bounds<Pixels>>>>,
    /// Bot / ペインのドラッグ中にホバーしているドロップ先ペインと予測図形情報
    drop_preview: Option<DropPreview>,
    root_drop_preview: Option<DropPreview>,
    dragging_pane: Option<PaneId>,
    sidebar_drop_hover: bool,
    overlay_drop_hover: Option<(String, String, Option<String>, Option<String>)>,
    /// `/` スラッシュコマンド補完候補と選択位置
    slash: Vec<slash::SlashCmd>,
    slash_sel: usize,
    /// 共有タスクの一覧で開いている行（task_id と、受け取った中身）
    task_preview: Option<String>,
    task_detail: Option<botness_protocol::SharedTaskDetail>,
    /// TOML をそのまま編集しているか（false ならフォーム）
    settings_raw: bool,
    /// 最後に読んだ bot.toml。フォームの値はこれに重ねて保存する
    settings_src: String,
    /// settings::fields() と同じ順。文字の項目は入力欄、Bool / Choice は値
    form_inputs: Vec<Entity<InputState>>,
    form_vals: Vec<String>,
    /// サイドバーで新しい Bot の名前を入力中か、作成の返事待ちの bot_id
    adding_bot: bool,
    /// 全体の設定画面を開いているか、削除の確認を出している Bot
    app_settings: bool,
    /// 判断待ちの一覧のページを出しているか
    inbox: bool,
    /// 使用量のページを出しているか
    usage_page: bool,
    /// 共有タスクの一覧のページを出しているか
    tasks_page: bool,
    /// 全 Bot の出来事のページを出しているか。activity は最後に受け取った出来事、activity_seen はページを最後に見た時点（これより新しいものが未読）
    activity_page: bool,
    activity: Vec<botness_protocol::ActivityEvent>,
    activity_seen: i64,
    /// Bot ごとに、見た返答のうち最新のものの時刻（出来事の at）。これより新しい返答があれば、サイドバーで未読にする。
    /// 無い Bot は activity_seen まで見たことにする
    bot_seen: HashMap<String, i64>,
    /// コマンドパレット（Ctrl+K）。開いているか、打った語、選んでいる行
    /// 画面全体のフォーカス。何も選んでいないときもキーの割り当てが効くように、一番外の要素に持たせる
    focus: FocusHandle,
    palette_open: bool,
    palette_input: Entity<InputState>,
    palette_sel: usize,
    /// パレットとスラッシュ候補の一覧のスクロール（選んだ行が見えるように送る）
    palette_scroll: ScrollHandle,
    slash_scroll: ScrollHandle,
    /// 会話の中の検索（Ctrl+F）。当たった行（list の番号）と、今見ている当たり
    find_open: bool,
    find_input: Entity<InputState>,
    find_hits: Vec<usize>,
    find_cur: usize,
    /// 会話を遡る目印のうち、乗せている目印の番号
    mark_hover: Option<usize>,
    /// 会話の上の端に近づいたら前の記録を読み足す。頼んでいる Bot と、そのとき一番古かった seq。最初まで読んだ Bot
    older_req: HashMap<String, u64>,
    older_end: HashSet<String>,
    /// 前の記録が届いた Bot（次に行を並べ直すとき、そのペインの見ている場所を保つ）
    older_arrived: HashSet<String>,
    /// ウィンドウを動かした回数。動きが止まってから場所を覚えるのに使う
    bounds_gen: u64,
    /// 人の発言から巻き戻す（T3 Code の Edit from here）。確かめの行を出している発言（Bot と seq）と、チェックポイントの一覧を待っている頼み
    rewind_confirm: Option<(String, u64)>,
    rewind_ask: Option<RewindAsk>,
    /// コマンドパレットからの会話の検索。頼んだ要求の id と語、届いた当たり。打った回数（打つのが止まってから頼む）
    palette_search: Option<(String, String, Vec<botness_protocol::SearchHit>)>,
    palette_typed: u64,
    /// 検索で選んだ発言（Bot と seq）。その Bot の記録が届いて、その発言の行ができたら送る
    pending_jump: Option<(String, u64)>,
    confirm_delete: Option<String>,
    creating: Option<String>,
    new_bot_input: Entity<InputState>,
    /// Bot が 1 つも無いときに出す最初の設定画面
    setup: Setup,
    /// 出力を全部見せているツール呼び出し（tool_call_id）、開いている思考や要約
    expanded: HashSet<String>,
    /// 開閉を切り替えた時刻。押した直後だけ矢印の回転と中身の現れ方を補間する
    toggled: HashMap<String, std::time::Instant>,
    /// 開いている端末（全 Bot。Bot を切り替えても、欄を隠しても動き続ける）。並びはタブの並び
    terms: Vec<TermView>,
    /// Bot ごとの、見せている端末（タブ）の id
    term_tab: HashMap<String, String>,
    /// 端末の欄を出している Bot（Ctrl+` で出し入れする）と、最後に隠した Bot と時刻（隠す動きの間だけ描く）
    term_shown: HashSet<String>,
    term_hidden_at: Option<(String, std::time::Instant)>,
    /// 最後の端末を閉じたときの端末と閉じた時刻（閉じる動きの間だけ描く）
    term_closing: Option<(TermView, std::time::Instant)>,
    /// 接続直後の初回 `TermSessions` でスクロールバックを再構築済みか
    term_synced_on_connect: bool,
    /// サイドバーで選んでいる Bot の行と、前に選んでいた行・切り替えた時刻（背景を滑らせる）
    sel_ix: Option<usize>,
    sel_from: Option<(Option<usize>, std::time::Instant)>,
    /// サイドバーで閉じているワーカーグループ
    collapsed_groups: HashSet<String>,
    /// 伸ばしながら出す中身の、前に描いたときの高さ（key ごと）
    heights: std::rc::Rc<std::cell::RefCell<HashMap<String, f32>>>,
    /// 作業の枠ごとのスクロール状態（キーはまとまりの先頭の seq）
    /// 入力欄の placeholder を合わせた Bot
    placeholder_for: Option<String>,
    _subs: Vec<Subscription>,
}

#[derive(Clone, Copy)]
enum Kind {
    Primary,
    Quiet,
    Danger,
}

/// 最初の設定画面で選べるプロバイダ（TuiToDaemon::Setup の provider、表示名、最初に入れておくモデル）
const SETUP_PROVIDERS: &[(&str, &str, &str)] =
    &[("anthropic", "Anthropic", "claude-sonnet-5-5"), ("openai", "OpenAI", "gpt-6.3-astra"), ("gemini", "Gemini", "gemini-4-neon"), ("custom", "OpenAI compatible", "")];

struct Setup {
    provider: &'static str,
    model: Entity<InputState>,
    key: Entity<InputState>,
    /// custom のときだけ使う
    url: Entity<InputState>,
    /// 画面に出す名前と、bot_id
    name: Entity<InputState>,
    bot: Entity<InputState>,
    /// 打ち終わりを待ってからモデル一覧を頼むための連番
    typed: u64,
    /// 最後に頼んだモデル一覧（request_id と、そのときのプロバイダ・URL・キー）。違う返事は捨てる
    models_req: Option<(String, String)>,
    /// プロバイダのモデル一覧。取れたら Model の欄を選択式にする（選んだ値は model に入れる）
    models: Option<Entity<SelectState<SearchableVec<String>>>>,
    /// 一覧を取得中か、取れなかった理由（そのときは model に手で入れてもらう）
    models_note: Option<String>,
    models_sub: Option<Subscription>,
    /// 返事待ち
    busy: bool,
}

impl BotnessApp {
    pub fn new(
        cmd: UnboundedSender<TuiToDaemon>,
        ctl: UnboundedSender<Control>,
        distro_tx: std::sync::mpsc::Sender<String>,
        mut events: futures::channel::mpsc::UnboundedReceiver<Incoming>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let saved_layout: Option<SavedSplitLayout> = saved("split_layout").and_then(|s| SavedSplitLayout::from_json(&s));
        let active_pane = saved_layout.as_ref().map_or(1, |l| l.active);
        // 複数行（Enter で送り、Shift+Enter で改行。貼った文の改行も残す）
        let (prompt, root_prompt_sub) = Self::make_pane_prompt(active_pane, window, cx);
        let action_input = cx.new(|cx| InputState::new(window, cx));
        let summary_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("What should change overall? (optional)")));
        let settings_input = cx.new(|cx| InputState::new(window, cx).multi_line(true));
        let secret_name_input = cx.new(|cx| InputState::new(window, cx).placeholder("GITHUB_TOKEN"));
        let secret_value_input = cx.new(|cx| InputState::new(window, cx).masked(true));
        let global_input = cx.new(|cx| InputState::new(window, cx).multi_line(true));
        let form_inputs = settings::fields().map(|f| cx.new(|cx| InputState::new(window, cx).placeholder(t(f.hint)))).collect();
        let form_vals = settings::fields().map(|_| String::new()).collect();
        let new_bot_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("bot id (a-z 0-9 _ -)")));
        let palette_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Type a command or a bot name")));
        let find_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Find in conversation")));
        let setup = Setup {
            provider: SETUP_PROVIDERS[0].0,
            model: cx.new(|cx| InputState::new(window, cx).default_value(SETUP_PROVIDERS[0].2)),
            key: cx.new(|cx| InputState::new(window, cx).masked(true)),
            url: cx.new(|cx| InputState::new(window, cx).placeholder("https://example.com/v1")),
            name: cx.new(|cx| InputState::new(window, cx).default_value(t("Assistant"))),
            bot: cx.new(|cx| InputState::new(window, cx).default_value("assistant")),
            typed: 0,
            models_req: None,
            models: None,
            models_note: None,
            models_sub: None,
            busy: false,
        };
        theme::init();
        // 保存してあったテーマを入力欄などの部品にも効かせる（main で塗った時点では既定のテーマ）
        crate::apply_theme(cx);
        let diff_comment_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Comment on this line (Enter to add)")));
        let diff_review_note_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Overall review summary (optional, Enter to submit)")));
        let model_picker_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Filter providers or models (Enter to switch)")));
        let repo_filter_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Filter or enter a host git path…")));
        let repo_branch_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Task branch (blank: botness/<bot>)")));
        let race_prompt_input = cx.new(|cx| InputState::new(window, cx).multi_line(true).placeholder(t("Prompt to send to all selected bots…")));
        let repo_subs = vec![
            cx.subscribe_in(&repo_filter_input, window, |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } if !this.repo_modal.race_tab => this.submit_import_host_repo(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
            cx.subscribe_in(&repo_branch_input, window, |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.submit_import_host_repo(window, cx);
                }
            }),
            cx.subscribe_in(&race_prompt_input, window, |_, _, ev: &InputEvent, _, cx| {
                if let InputEvent::Change = ev {
                    cx.notify();
                }
            }),
        ];
        let repo_modal = RepoModal {
            open: false,
            race_tab: false,
            filter_input: repo_filter_input,
            branch_input: repo_branch_input,
            race_prompt_input,
            host_repos: vec![],
            selected_repo: None,
            selected_bots: vec![],
            _subs: repo_subs,
        };
        let nb_id_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("bot id (a-z 0-9 _ -)")));
        let nb_name_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Assistant")));
        let nb_subs = vec![
            cx.subscribe_in(&nb_id_input, window, |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => this.submit_new_bot_modal(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            }),
            cx.subscribe_in(&nb_name_input, window, |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.submit_new_bot_modal(window, cx);
                }
            }),
        ];
        let new_bot_modal = NewBotModal {
            open: false,
            template: "builder",
            provider: None,
            replicas: 1,
            max_replicas: 1,
            id_input: nb_id_input,
            name_input: nb_name_input,
            _subs: nb_subs,
        };
        let bot_file_input = cx.new(|cx| InputState::new(window, cx).multi_line(true));
        let routine_name_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("routine-name (a-z 0-9 _ -)")));
        let routine_body_input = cx.new(|cx| InputState::new(window, cx).multi_line(true));
        let routines = RoutineStudio {
            items: vec![],
            errors: vec![],
            selected: None,
            creating_new: false,
            preview: true,
            confirm_delete: None,
            name_input: routine_name_input,
            body_input: routine_body_input,
        };
        let providers = ProviderStudio::new(window, cx);
        let mcp = McpStudio::new(window, cx);
        let skills = SkillStudio::new(window, cx);
        let triggers = TriggerStudio::new(window, cx);
        let subs = vec![
            root_prompt_sub,
            cx.subscribe_in(&skills.host_filter_input, window, |_, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe_in(&diff_comment_input, window, |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.commit_diff_comment(false, window, cx);
                }
            }),
            cx.subscribe_in(&diff_review_note_input, window, |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    let target = this
                        .tool_panes
                        .iter()
                        .find_map(|(&pid, tp)| match tp {
                            ToolPane::Diff(_) => {
                                if pid == this.active_pane {
                                    this.model.selected.clone()
                                } else {
                                    this.extra_panes.get(&pid).and_then(|ep| ep.bot_id.clone())
                                }
                            }
                            _ => None,
                        })
                        .or_else(|| this.diff_pane.as_ref().map(|p| p.bot_id.clone()))
                        .or_else(|| this.model.selected.clone());
                    if let Some(bot) = target {
                        this.submit_diff_review(&bot, window, cx);
                    }
                }
            }),
            cx.subscribe_in(&model_picker_input, window, |this, _, ev: &InputEvent, window, cx| {
                match ev {
                    // 一覧で選んでいるプロバイダー＋モデルにする。打った文字に当たる候補が無ければ、打ったまま使う（provider/model も書ける）
                    InputEvent::PressEnter { .. } => {
                        let choices = this.build_picker_choices(cx);
                        let typed = this.model_picker_input.read(cx).value().trim().to_string();
                        if let Some(ch) = choices.get(this.picker_sel.min(choices.len().saturating_sub(1))).cloned() {
                            if let Some(bot_id) = this.model.selected.clone() {
                                this.apply_provider_model_choice(bot_id, ch.harness, ch.api_provider, ch.model_id, ch.provider_label, window, cx);
                            }
                        } else if !typed.is_empty() {
                            this.apply_inline_model(typed, window, cx);
                        }
                    }
                    // 打った文字で一覧を絞り込み、先頭を選ぶ
                    InputEvent::Change => {
                        this.picker_sel = 0;
                        cx.notify();
                    }
                    _ => {}
                }
            }),
            // API キーや URL を打ち終えたら、モデルの一覧を取りに行く
            cx.subscribe_in(&setup.key, window, |this, _, ev: &InputEvent, window, cx| this.typed_setup(ev, window, cx)),
            cx.subscribe_in(&setup.url, window, |this, _, ev: &InputEvent, window, cx| this.typed_setup(ev, window, cx)),
            cx.subscribe_in(&action_input, window, |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.submit_action(window, cx);
                }
            }),
            cx.subscribe_in(&palette_input, window, |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => this.run_palette(None, window, cx),
                InputEvent::Change => {
                    this.palette_sel = 0;
                    this.palette_scroll.scroll_to_item(0);
                    this.search_conversations(cx);
                    cx.notify();
                }
                _ => {}
            }),
            cx.subscribe_in(&find_input, window, |this, _, ev: &InputEvent, _, cx| match ev {
                InputEvent::PressEnter { .. } => this.find_step(1, cx),
                InputEvent::Change => this.find_update(cx),
                _ => {}
            }),
            cx.subscribe_in(&new_bot_input, window, |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.create_bot(window, cx);
                }
            }),
            cx.subscribe_in(&secret_name_input, window, |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.save_secret(window, cx);
                }
            }),
            cx.subscribe_in(&secret_value_input, window, |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.save_secret(window, cx);
                }
            }),
            cx.subscribe_in(&summary_input, window, |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.request_changes(window, cx);
                }
            }),
            // ウィンドウに戻ってきたら描き直す（見ている Bot の返答を既読にする）
            cx.observe_window_activation(window, |_, _, cx| cx.notify()),
            // ウィンドウの場所と大きさは、動かすのが 0.5 秒止まったら覚える（次に開くときに使う。強制終了されても残る）
            cx.observe_window_bounds(window, |this, window, cx| {
                this.bounds_gen += 1;
                let (n, wb) = (this.bounds_gen, window.window_bounds());
                cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(Duration::from_millis(500)).await;
                    let _ = this.update(cx, |this, _| {
                        if this.bounds_gen == n {
                            crate::save_window(wb);
                        }
                    });
                })
                .detach();
            }),
        ];
        // 起動したら入力欄で打てるようにする（キーの割り当てもここから効く）
        prompt.update(cx, |s, cx| s.focus(window, cx));
        cx.spawn_in(window, async move |this, cx| {
            while let Some(msg) = events.next().await {
                if this.update_in(cx, |this, window, cx| this.on_incoming(msg, window, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        // 右のワークスペース欄は Bot の作業で変わるので、出している間は数秒ごとに取り直す
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(WS_REFRESH_SECS)).await;
            let alive = this.update(cx, |this, _| {
                if let Some(t) = this.task_preview.clone() {
                    this.send(TuiToDaemon::GetSharedTask { task_id: t });
                }
                // 送信待ち・ワークスペース状態・ADE ツールタイルを表示中の全 Bot 分まとめて更新する
                for id in this.visible_bot_ids() {
                    this.send(TuiToDaemon::GetQueue { bot_id: id.clone() });
                    this.send(TuiToDaemon::GetWorkspace { bot_id: id.clone() });
                    this.refresh_bot_ade_panes(&id);
                }
                if let Some(id) = this.model.selected.clone() {
                    // 旧式の浮遊差分を開いていれば、それも取り直す
                    if let Some(p) = this.diff_pane.as_ref().filter(|p| p.bot_id == id) {
                        this.send(TuiToDaemon::GetRepoDiff { bot_id: id, repo: p.repo.clone(), scope: None });
                    }
                }
            });
            if alive.is_err() {
                break;
            }
        })
        .detach();
        // Supersede で書き換わったタイムラインはまとめて取り直す
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_millis(500)).await;
            if this
                .update(cx, |this, cx| {
                    for m in this.model.take_refetch() {
                        this.send(m);
                    }
                    if this.model.expire_status(Duration::from_secs(6)) {
                        cx.notify();
                    }
                })
                .is_err()
            {
                break;
            }
        })
        .detach();
        let drafts: HashMap<String, String> = saved("drafts").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let prompt_stash: Vec<String> = saved("prompt_stash").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        let (pane_tree, init_bot, extra_panes, saved_tools, next_pane_id, next_split_id) = if let Some(layout) = saved_layout {
            let bot_map: HashMap<PaneId, Option<String>> = layout.bots.into_iter().collect();
            let tool_set: HashSet<PaneId> = layout.tools.iter().map(|(pid, _)| *pid).collect();
            let active_bot = bot_map.get(&active_pane).cloned().flatten().or_else(|| saved("selected_bot"));
            let mut extras = HashMap::new();
            for leaf in layout.tree.leaf_ids() {
                if leaf == active_pane {
                    continue;
                }
                let bot_id = bot_map.get(&leaf).cloned().flatten();
                let (p_input, p_sub) = Self::make_pane_prompt(leaf, window, cx);
                if !tool_set.contains(&leaf) {
                    if let Some(d) = bot_id.as_deref().and_then(|id| drafts.get(id)).filter(|s| !s.is_empty()) {
                        let d = d.clone();
                        p_input.update(cx, |s, cx| set_text_end(s, d, window, cx));
                    }
                }
                extras.insert(
                    leaf,
                    ExtraPane {
                        id: leaf,
                        bot_id,
                        list: ListState::new(0, ListAlignment::Bottom, px(2000.)).smooth_scroll(),
                        rows: vec![],
                        prompt: p_input,
                        placeholder_for: None,
                        _sub: p_sub,
                    },
                );
            }
            let (max_p, max_s) = layout.tree.max_ids();
            (layout.tree, active_bot, extras, layout.tools, max_p + 1, max_s + 1)
        } else {
            (SplitNode::Leaf(1), saved("selected_bot"), HashMap::new(), vec![], 2, 1)
        };
        if !saved_tools.iter().any(|(pid, _)| *pid == active_pane) {
            if let Some(d) = init_bot.as_deref().and_then(|id| drafts.get(id)).filter(|s| !s.is_empty()) {
                let d = d.clone();
                prompt.update(cx, |s, cx| set_text_end(s, d, window, cx));
            }
        }
        // 前に開いていた Bot（一覧に残っていれば、接続したときにそのまま選ぶ）
        let mut model = Model { selected: init_bot, ..Model::new() };
        // つなぐ先を決めて bridge に伝える。環境変数 BOTNESS_DAEMON があれば、それにつなぐ
        let envs = envs::load().unwrap_or_else(|e| {
            model.set_status(tf("Could not read the environments: {error}", &[("error", &format!("{e:#}"))]));
            vec![Env::local()]
        });
        let env_active = std::env::var_os("BOTNESS_DAEMON").is_none().then(|| envs::selected(&envs, saved("environment").as_deref()).id.clone());
        let _ = ctl.send(Control::Switch(env_active.as_ref().and_then(|id| envs.iter().find(|e| &e.id == id)).cloned()));
        let env_name_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Blank: the daemon's machine name")));
        let env_addr_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Pairing link or host:port")));
        let env_token_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("daemon.token, for host:port")).masked(true));
        let mut app = BotnessApp {
            model,
            cmd,
            ctl,
            envs,
            env_active,
            env_switching: true,
            env_name_input,
            env_addr_input,
            env_token_input,
            env_pairing: None,
            confirm_env_remove: None,
            wsl_distros: vec![],
            wsl_adding: None,
            distro_tx,
            list: ListState::new(0, ListAlignment::Bottom, px(2000.)).smooth_scroll(),
            rows: vec![],
            prompt,
            action_input,
            summary_input,
            action: None,
            picked: HashMap::new(),
            secret_vals: Vec::new(),
            review: None,
            settings: None,
            settings_tab: 0,
            bot_file_preview: true,
            bot_files: (String::new(), String::new(), String::new()),
            bot_file_input,
            routines,
            providers,
            mcp,
            skills,
            triggers,
            saving: false,
            settings_input,
            secret_names: Vec::new(),
            secret_name_input,
            secret_value_input,
            secret_saving: None,
            settings_scroll: ScrollHandle::new(),
            global_input,
            app_tab: 4,
            output_lines: saved("tool_output_lines").and_then(|s| s.parse().ok()).filter(|n| OUTPUT_LINE_CHOICES.contains(n)).unwrap_or(1),
            editor: crate::local::editor(),
            notify: match saved("notify").as_deref() {
                Some("items") => "items",
                Some("off") => "off",
                _ => "all",
            },
            drafts,
            prompt_stash,
            stash_open: false,
            ws_open: false,
            ws_closed_at: None,
            ws_width: saved("panel_width").and_then(|s| s.parse().ok()).unwrap_or(DIFF_WIDTH),
            term_height: saved("term_height").and_then(|s| s.parse().ok()).unwrap_or(TERM_HEIGHT),
            drag: None,
            ws: None,
            ws_by_bot: HashMap::new(),
            diff_pane: None,
            diff_split: false,
            diff_comment_target: None,
            diff_comment_input,
            diff_review_note_input,
            diff_draft_comments: vec![],
            model_picker_open: false,
            model_picker_input,
            picker_models: None,
            picker_sel: 0,
            recent_models: saved("recent_models").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            pane_tree,
            active_pane,
            extra_panes,
            tool_panes: HashMap::new(),
            repo_modal,
            new_bot_modal,
            remove_replicas_modal: RemoveReplicasModal {
                open: false,
                base_id: String::new(),
                checked: HashSet::new(),
                delete_data: true,
            },
            pending_scale_out: HashMap::new(),
            pending_merge_retire: None,
            active_race_bots: vec![],
            next_pane_id,
            next_split_id,
            split_bounds: Default::default(),
            drop_preview: None,
            root_drop_preview: None,
            dragging_pane: None,
            sidebar_drop_hover: false,
            overlay_drop_hover: None,
            slash: vec![],
            slash_sel: 0,
            task_preview: None,
            task_detail: None,
            settings_raw: false,
            settings_src: String::new(),
            form_inputs,
            form_vals,
            adding_bot: false,
            app_settings: false,
            inbox: false,
            usage_page: false,
            tasks_page: false,
            activity_page: false,
            activity: vec![],
            activity_seen: botness_client::setting("activity_seen").and_then(|s| s.trim().parse().ok()).unwrap_or(0),
            bot_seen: saved("bot_seen").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default(),
            focus: cx.focus_handle(),
            palette_open: false,
            palette_input,
            palette_sel: 0,
            palette_scroll: ScrollHandle::new(),
            slash_scroll: ScrollHandle::new(),
            find_open: false,
            find_input,
            find_hits: vec![],
            find_cur: 0,
            mark_hover: None,
            older_req: HashMap::new(),
            older_end: HashSet::new(),
            older_arrived: HashSet::new(),
            bounds_gen: 0,
            rewind_confirm: None,
            rewind_ask: None,
            palette_search: None,
            palette_typed: 0,
            pending_jump: None,
            confirm_delete: None,
            creating: None,
            new_bot_input,
            setup,
            expanded: HashSet::new(),
            toggled: HashMap::new(),
            terms: vec![],
            term_tab: saved("term_ui_state")
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .and_then(|v| serde_json::from_value(v.get("tabs")?.clone()).ok())
                .unwrap_or_default(),
            term_shown: saved("term_ui_state")
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
                .and_then(|v| serde_json::from_value(v.get("shown")?.clone()).ok())
                .unwrap_or_default(),
            term_hidden_at: None,
            term_closing: None,
            term_synced_on_connect: false,
            sel_ix: None,
            sel_from: None,
            collapsed_groups: HashSet::new(),
            heights: Default::default(),
            placeholder_for: None,
            mention: None,
            last_sent: None,
            _subs: subs,
        };
        let valid_leaves = app.pane_tree.leaf_ids();
        for (pid, spec) in saved_tools {
            if valid_leaves.contains(&pid) {
                if let Some(bot_id) = app.bot_of_pane(pid) {
                    let tp = match spec {
                        AdeToolSpec::Terminal => ToolPane::Terminal(TermTile { active_term: None }),
                        other => app.create_tool_pane(pid, &bot_id, other, window, cx),
                    };
                    app.tool_panes.insert(pid, tp);
                }
            }
        }
        app
    }

    fn send(&self, m: TuiToDaemon) {
        let _ = self.cmd.send(m);
    }

    fn on_incoming(&mut self, msg: Incoming, window: &mut Window, cx: &mut Context<Self>) {
        match msg {
            Incoming::Connected(route) => {
                self.model.conn = Conn::Connected;
                self.env_switching = false;
                self.term_synced_on_connect = false;
                // 画面の確認用の操作（最初につながったときに 1 回だけ）
                static DEMO: std::sync::Once = std::sync::Once::new();
                if let Ok(demo) = std::env::var("BOTNESS_DEMO") {
                    DEMO.call_once(|| {
                        cx.spawn_in(window, async move |this, cx| {
                            cx.background_executor().timer(Duration::from_secs(5)).await;
                            let _ = this.update_in(cx, |this, window, cx| this.run_demo(&demo, window, cx));
                        })
                        .detach();
                    });
                }
                self.model.route = route;
                self.model.daemon_host = None;
                self.model.status.clear();
                // 切れる前に頼んだ前の記録の返事は来ないので、もう一度頼めるようにする
                self.older_req.clear();
                // 切れる前に開いた端末は、daemon の側で閉じている
                for t in &mut self.terms {
                    t.exited = true;
                }
            }
            Incoming::Disconnected(why) => self.model.conn = Conn::Disconnected(why),
            Incoming::Notice(s) => self.model.set_status(s),
            Incoming::ChooseDistro(list) => self.model.distros = Some(list),
            Incoming::Paired(r) => self.paired(r, cx),
            // つなぐ先を替えた後、新しい daemon につながるまでに届いたのは、前の daemon の出来事
            Incoming::Event(_) if self.env_switching => {}
            Incoming::Event(ev) => match *ev {
                DaemonToTui::BotConfig { bot_id, toml } => {
                    if self.creating.as_ref() == Some(&bot_id) {
                        // 作ったばかりの Bot を選び、初期プロバイダー指定があれば適用して、そのまま設定を開く
                        self.creating = None;
                        self.select_bot(bot_id.clone(), window, cx);
                        if let Some(pid) = self.new_bot_modal.provider.take() {
                            self.use_provider_on_selected_bot(&pid, window, cx);
                        }
                        self.settings = Some(bot_id.clone());
                        self.settings_tab = 0;
                        self.bot_files = (String::new(), String::new(), String::new());
                        self.send(TuiToDaemon::ListSecrets { bot_id: bot_id.clone() });
                        self.send(TuiToDaemon::GetBotFiles { bot_id: bot_id.clone() });
                        self.fill_settings(toml, window, cx);
                        self.model.set_status(tf("Created {bot_id}. Set it up, then press Start.", &[("bot_id", &bot_id)]));
                    } else if self.settings.as_ref() == Some(&bot_id) {
                        if std::mem::take(&mut self.saving) {
                            self.settings = None;
                            self.model.set_status(tf("Saved. {bot_id} reloaded its settings.", &[("bot_id", &bot_id)]));
                        } else {
                            self.fill_settings(toml, window, cx);
                        }
                    }
                }
                DaemonToTui::Secrets { bot_id, names, saved } => {
                    if self.settings.as_ref() == Some(&bot_id) {
                        self.secret_names = names;
                        // 設定を開いたときの一覧の返事は saved が無い。保存の返事のときだけ値の欄を空にする
                        if let Some(name) = saved.filter(|n| self.secret_saving.as_ref() == Some(n)) {
                            self.secret_saving = None;
                            self.secret_value_input.update(cx, |s, cx| s.set_value("", window, cx));
                            self.model.set_status(tf("Saved {name} for {bot}", &[("name", &name), ("bot", &self.model.name_of(&bot_id))]));
                        }
                    }
                }
                DaemonToTui::GlobalConfig { toml } => {
                    if std::mem::take(&mut self.saving) {
                        self.model.set_status(t("Saved provider & global settings.").into());
                    }
                    self.global_input.update(cx, |s, cx| s.set_value(toml, window, cx));
                }
                DaemonToTui::Providers { providers, probed_bot_id } => {
                    self.receive_providers(providers, probed_bot_id, window, cx);
                }
                DaemonToTui::McpServers { servers, presets } => {
                    if std::mem::take(&mut self.saving) {
                        self.model.set_status(t("Saved MCP server settings.").into());
                    }
                    self.receive_mcp_servers(servers, presets, window, cx);
                }
                DaemonToTui::Skills { skills, host_skills } => {
                    self.receive_skills(skills, host_skills, window, cx);
                }
                DaemonToTui::Webhooks { bot_id, relay_configured, webhooks, recent_calls, revealed_secret } => {
                    self.receive_webhooks(bot_id, relay_configured, webhooks, recent_calls, revealed_secret, window, cx);
                }
                DaemonToTui::Models { request_id, models, error } => {
                    if let Some((_, got)) = self.picker_models.as_mut().filter(|(id, _)| *id == request_id) {
                        *got = Some(match error {
                            Some(e) => Err(e),
                            None => Ok(models),
                        });
                    } else if self.setup.models_req.as_ref().is_some_and(|(id, _)| *id == request_id) {
                        match error {
                            Some(e) => self.setup.models_note = Some(tf("Couldn't list models ({e}). Check the API key, or type the model id.", &[("e", &e)])),
                            None => self.show_models(models, window, cx),
                        }
                    }
                }
                ev @ DaemonToTui::Error { .. } if self.saving || self.creating.is_some() || self.setup.busy || self.secret_saving.is_some() => {
                    // 保存や作成に失敗した。編集中の内容はそのまま残す
                    if self.app_settings && self.app_tab == 5 {
                        if let DaemonToTui::Error { message, .. } = &ev {
                            self.mcp.form_error = Some(message.clone());
                        }
                        self.mcp.probing = false;
                        self.mcp.pending_select = None;
                    }
                    self.saving = false;
                    self.secret_saving = None;
                    self.creating = None;
                    self.setup.busy = false;
                    for m in self.model.apply(ev) {
                        self.send(m);
                    }
                }
                DaemonToTui::Workspace { bot_id, host_root, repos, artifacts_root, artifacts, focus, subagents, project_scripts, checkpoints, ports } => {
                    let focus = if focus.is_empty() { "/workspace".into() } else { focus };
                    let view =
                        WsView { bot_id: bot_id.clone(), host_root, repos, artifacts_root, artifacts, subagents, focus, project_scripts, checkpoints, ports };
                    self.ws_by_bot.insert(bot_id.clone(), view.clone());
                    if self.model.selected.as_ref() == Some(&bot_id) {
                        self.ws = Some(view);
                    }
                }
                DaemonToTui::Checkpoints { bot_id, checkpoints } => {
                    // 発言から巻き戻すときは、その発言を送る前に刻んだチェックポイント（発言より前の位置のうち最新）へ戻す
                    if let Some((seq, files)) = self.rewind_ask.as_ref().filter(|a| a.bot_id == bot_id && a.label.is_none()).map(|a| (a.seq, a.files)) {
                        match checkpoints.iter().filter(|c| c.entry_seq < seq).max_by_key(|c| c.entry_seq) {
                            Some(cp) => {
                                if let Some(a) = self.rewind_ask.as_mut() {
                                    a.label = Some(cp.label.clone());
                                }
                                self.send(TuiToDaemon::RewindCheckpoint {
                                    bot_id: bot_id.clone(),
                                    checkpoint_id: cp.checkpoint_id.clone(),
                                    restore_files: files,
                                });
                            }
                            None => {
                                self.rewind_ask = None;
                                self.model.set_status(t("No checkpoint before this message").into());
                            }
                        }
                    }
                    if let Some(ws) = self.ws_by_bot.get_mut(&bot_id) {
                        ws.checkpoints = checkpoints.clone();
                    }
                    if let Some(ws) = self.ws.as_mut().filter(|w| w.bot_id == bot_id) {
                        ws.checkpoints = checkpoints;
                    }
                }
                DaemonToTui::Found { request_id, hits } => {
                    if let Some(s) = self.palette_search.as_mut().filter(|s| s.0 == request_id) {
                        s.2 = hits;
                    }
                }
                DaemonToTui::Rewound { bot_id, checkpoint_id, entry_seq, files_restored } => {
                    // daemon は entry_seq より後の記録を消した。届く BotTimeline は残った分を足すだけなので、手元の記録からも外す
                    if let Some(tl) = self.model.timelines.get_mut(&bot_id) {
                        tl.retain(|e| e.seq <= entry_seq);
                    }
                    let ask = self.rewind_ask.take_if(|a| a.bot_id == bot_id);
                    // チェックポイントは id ではなく、欄に出している名前で言う
                    let to = self
                        .ws
                        .as_ref()
                        .and_then(|w| w.checkpoints.iter().find(|c| c.checkpoint_id == checkpoint_id))
                        .map(|c| c.label.clone())
                        .or_else(|| ask.as_ref().and_then(|a| a.label.clone()))
                        .unwrap_or(checkpoint_id);
                    let args: &[(&str, &dyn std::fmt::Display)] = &[("bot", &self.model.name_of(&bot_id)), ("checkpoint", &to)];
                    let msg = if files_restored {
                        tf("Rewound {bot} to {checkpoint} and restored the files", args)
                    } else {
                        tf("Rewound {bot} to {checkpoint}", args)
                    };
                    self.model.set_status(msg);
                    // 発言から戻したときは、その発言を入力欄に戻して、直して送り直せるようにする
                    if let Some(a) = ask {
                        let input = match self.pane_of_bot(&bot_id) {
                            Some(pid) if pid != self.active_pane => self.extra_panes.get(&pid).map(|p| p.prompt.clone()).unwrap_or_else(|| self.prompt.clone()),
                            _ => self.prompt.clone(),
                        };
                        input.update(cx, |s, cx| {
                            set_text_end(s, a.text, window, cx);
                            s.focus(window, cx);
                        });
                    }
                    self.send(TuiToDaemon::GetWorkspace { bot_id: bot_id.clone() });
                    self.refresh_bot_ade_panes(&bot_id);
                }
                DaemonToTui::SharedTaskDetail { detail } => {
                    if self.task_preview.as_ref() == Some(&detail.task_id) {
                        self.task_detail = Some(detail);
                    }
                }
                DaemonToTui::TermOutput { term_id, data } => {
                    use base64::Engine as _;
                    if let (Some(t), Ok(b)) =
                        (self.terms.iter_mut().find(|t| t.id == term_id), base64::engine::general_purpose::STANDARD.decode(data.as_bytes()))
                    {
                        t.parser.process(&b);
                    }
                }
                DaemonToTui::TermExit { term_id } => {
                    if let Some(t) = self.terms.iter_mut().find(|t| t.id == term_id) {
                        t.exited = true;
                        t.ime.update(cx, |ime, _| ime.exited = true);
                    }
                }
                DaemonToTui::TermSessions { terms } => {
                    self.apply_term_sessions(terms, cx);
                }
                DaemonToTui::RepoDiff { bot_id, repo, scope, diff } => {
                    self.on_repo_diff_event(&bot_id, &repo, &scope, &diff);
                    if self.diff_pane.as_ref().is_some_and(|p| p.bot_id == bot_id && p.repo == repo) && (scope.is_empty() || scope == "working") {
                        self.diff_pane = Some(DiffPane { bot_id, repo, files: crate::model::split_diff(&diff) });
                    }
                }
                DaemonToTui::WorkspaceFile { bot_id, request_id, path, content, total_lines, binary } => {
                    self.on_workspace_file_event(&bot_id, &request_id, path, content, total_lines, binary);
                }
                DaemonToTui::BotFiles { bot_id, soul, memory, agents, routines, routine_errors } => {
                    if self.settings.as_ref() == Some(&bot_id) {
                        self.bot_files = (soul, memory, agents);
                        if self.settings_tab > 0 && self.settings_tab < 4 {
                            let txt = self.bot_file_content_for_tab(self.settings_tab).to_string();
                            self.bot_file_preview = !txt.trim().is_empty();
                            self.bot_file_input.update(cx, |s, cx| set_text_end(s, txt, window, cx));
                        }
                        self.on_routines_loaded(routines, routine_errors, window, cx);
                    }
                }
                DaemonToTui::GitActionDone { bot_id, summary, .. } => {
                    self.model.set_status(summary);
                    self.send(TuiToDaemon::GetWorkspace { bot_id: bot_id.clone() });
                    self.refresh_bot_ade_panes(&bot_id);
                }
                DaemonToTui::PullRequestReady { bot_id, url, summary, .. } => {
                    self.model.set_status(summary);
                    self.send(TuiToDaemon::GetWorkspace { bot_id: bot_id.clone() });
                    self.refresh_bot_ade_panes(&bot_id);
                    cx.open_url(&url);
                }
                DaemonToTui::HostRepos { repos } => {
                    self.repo_modal.host_repos = repos;
                    if self.repo_modal.selected_repo.is_none() && !self.repo_modal.race_tab {
                        self.repo_modal.selected_repo = self.repo_modal.host_repos.first().map(|r| r.path.clone());
                    }
                }
                DaemonToTui::FanoutStarted { bots, summary } => {
                    self.model.set_status(summary);
                    self.active_race_bots = bots.clone();
                    for b in &bots {
                        self.send(TuiToDaemon::GetWorkspace { bot_id: b.clone() });
                        self.refresh_bot_ade_panes(b);
                    }
                    self.tile_bots_for_race(&bots, window, cx);
                }
                DaemonToTui::Attached { bot_id, path, .. } => {
                    if self.model.selected.as_ref() == Some(&bot_id) {
                        self.insert_attachment(&path, window, cx);
                    }
                }
                // ゲスト用のリンク（コマンドパレットの「共有する」）を写す
                DaemonToTui::PairLink { url } => {
                    cx.write_to_clipboard(ClipboardItem::new_string(url));
                    self.model.set_status(t("Copied a guest link (valid 10 minutes, once)").into());
                }
                DaemonToTui::Activity { events } => {
                    self.activity = events;
                    // 見ている間に届いたものは、そのまま既読にする
                    if self.activity_page && window.is_window_active() {
                        self.mark_activity_seen();
                    }
                }
                ev => {
                    let ws_files_bot = match &ev {
                        DaemonToTui::WorkspaceFiles { bot_id, .. } => Some(bot_id.clone()),
                        _ => None,
                    };
                    let status_changed_bot = match &ev {
                        DaemonToTui::BotStatusChanged { bot_id, .. } => Some(bot_id.clone()),
                        _ => None,
                    };
                    if let DaemonToTui::DaemonInfo { host_name, .. } = &ev {
                        self.name_env(host_name);
                    }
                    // 出来事が増えうる知らせが来たら、全 Bot の出来事を取り直す
                    if matches!(ev, DaemonToTui::Snapshot { .. } | DaemonToTui::ItemCreated { .. } | DaemonToTui::ItemResolved { .. })
                        || matches!(ev, DaemonToTui::BotStatusChanged { status, .. } if status != BotStatus::Running)
                    {
                        self.send(TuiToDaemon::GetActivity { limit: ACTIVITY_LIMIT });
                    }
                    let is_snapshot = matches!(ev, DaemonToTui::Snapshot { .. });
                    // 頼んだ前の記録の返事（頼んだ位置より前の行だけが来る）。1 回分に足りなければ最初まで読んだ
                    if let DaemonToTui::BotTimeline { bot_id, entries } = &ev {
                        if self.older_req.get(bot_id).is_some_and(|before| entries.iter().all(|e| e.seq < *before)) {
                            self.older_req.remove(bot_id);
                            if entries.len() < OLDER_PAGE {
                                self.older_end.insert(bot_id.clone());
                            }
                            self.older_arrived.insert(bot_id.clone());
                        }
                    }
                    // アプリが前に出ていないときは、人の判断が要ることと作業が終わったことを OS の通知で知らせる（設定の「通知」で絞る）
                    if !window.is_window_active() && self.notify != "off" {
                        match &ev {
                            DaemonToTui::ItemCreated { item } => {
                                let who = self.model.name_of(&item.bot_id);
                                let body = item.payload_json["question"].as_str().unwrap_or("").to_string();
                                notify(tf("{who} is waiting on you: {title}", &[("who", &who), ("title", &item.title)]), body);
                            }
                            DaemonToTui::BotStatusChanged { bot_id, status: BotStatus::Idle }
                                if self.notify == "all" && self.model.bots.iter().any(|b| &b.bot_id == bot_id && b.status == BotStatus::Running) =>
                            {
                                notify(tf("{who} finished", &[("who", &self.model.name_of(bot_id))]), String::new());
                            }
                            _ => {}
                        }
                    }
                    let switch_after_retire = match (&ev, &self.pending_merge_retire) {
                        (DaemonToTui::Snapshot { bots, .. }, Some((rep_id, base_id)))
                            if !bots.iter().any(|b| &b.bot_id == rep_id) && bots.iter().any(|b| &b.bot_id == base_id) =>
                        {
                            let focus_was_rep = self.model.selected.as_deref() == Some(rep_id.as_str());
                            Some((rep_id.clone(), base_id.clone(), focus_was_rep))
                        }
                        _ => None,
                    };
                    for m in self.model.apply(ev) {
                        self.send(m);
                    }
                    if let Some((rep_id, base_id, focus_was_rep)) = switch_after_retire {
                        self.pending_merge_retire = None;
                        let close_panes: Vec<PaneId> = self
                            .extra_panes
                            .iter()
                            .filter_map(|(&pid, ep)| (ep.bot_id.as_deref() == Some(rep_id.as_str())).then_some(pid))
                            .collect();
                        for pid in close_panes {
                            self.close_pane(pid, window, cx);
                        }
                        if focus_was_rep {
                            self.select_bot(base_id, window, cx);
                        }
                    }
                    // 接続時・再接続時・Bot 削除後の Snapshot で、消えた Bot のペインや設定画面を片付け、残っているペインを取り寄せる
                    if is_snapshot {
                        let bots_snap = &self.model.bots;
                        self.pending_scale_out.retain(|base, (target, at)| {
                            let actual = bots_snap.iter().filter(|b| &b.bot_id == base || &b.group == base).count() as u32;
                            at.elapsed() < Duration::from_secs(8) && actual < *target
                        });
                        if self.remove_replicas_modal.open {
                            let base = self.remove_replicas_modal.base_id.clone();
                            let valid_secondaries: HashSet<String> =
                                self.model.bots.iter().filter(|b| b.group == base && b.bot_id != base).map(|b| b.bot_id.clone()).collect();
                            self.remove_replicas_modal.checked.retain(|id| valid_secondaries.contains(id));
                            if valid_secondaries.is_empty() {
                                self.remove_replicas_modal.open = false;
                            }
                        }
                        if self.settings.as_ref().is_some_and(|s| !self.model.bots.iter().any(|b| &b.bot_id == s)) {
                            self.settings = None;
                        }
                        if self.model.selected.is_none() {
                            self.tool_panes.remove(&self.active_pane);
                        }
                        for (&pid, ep) in self.extra_panes.iter_mut() {
                            if ep.bot_id.as_ref().is_some_and(|id| !self.model.bots.iter().any(|b| &b.bot_id == id)) {
                                ep.bot_id = None;
                                self.tool_panes.remove(&pid);
                            }
                        }
                        let extra_bots: Vec<String> =
                            self.extra_panes.values().filter_map(|p| p.bot_id.clone()).filter(|id| self.model.bots.iter().any(|b| &b.bot_id == id)).collect();
                        for bot_id in extra_bots {
                            self.send(TuiToDaemon::GetBotTimeline { bot_id: bot_id.clone(), before_seq: None, limit: 300, include_superseded: false });
                            self.send(TuiToDaemon::GetQueue { bot_id });
                        }
                        let all_bot_ids: Vec<String> = self.model.bots.iter().map(|b| b.bot_id.clone()).collect();
                        let visible_set: HashSet<String> = self.visible_bot_ids().into_iter().collect();
                        for bot_id in all_bot_ids {
                            self.send(TuiToDaemon::GetWorkspace { bot_id: bot_id.clone() });
                            if visible_set.contains(&bot_id) {
                                self.send(TuiToDaemon::GetQueue { bot_id: bot_id.clone() });
                                self.refresh_bot_ade_panes(&bot_id);
                            }
                        }
                        let term_leaves: Vec<(PaneId, String)> = self
                            .pane_tree
                            .leaf_ids()
                            .into_iter()
                            .filter_map(|pid| {
                                let bot = self.bot_of_pane(pid)?;
                                if !self.model.bots.iter().any(|b| b.bot_id == bot) {
                                    return None;
                                }
                                let needs = match self.tool_panes.get(&pid) {
                                    Some(ToolPane::Terminal(tt)) => {
                                        tt.active_term.as_ref().is_none_or(|id| !self.terms.iter().any(|t| &t.id == id && !t.exited))
                                    }
                                    _ => false,
                                };
                                needs.then_some((pid, bot))
                            })
                            .collect();
                        for (pid, bot) in term_leaves {
                            let tid = self.ensure_bot_term(&bot, window, cx);
                            if let Some(ToolPane::Terminal(tt)) = self.tool_panes.get_mut(&pid) {
                                tt.active_term = Some(tid);
                            }
                        }
                    }
                    if let Some(ref b) = status_changed_bot {
                        self.send(TuiToDaemon::GetWorkspace { bot_id: b.clone() });
                        self.refresh_bot_ade_panes(b);
                    }
                    // 判断待ちの数をウィンドウの題名にも出す（タスクバーで見える）
                    let n = self.model.items.len();
                    window.set_window_title(&if n > 0 { format!("botness ({n})") } else { "botness".into() });
                    // 候補を出している最中に一覧が届いたら並べ直す
                    if let Some(ref b) = ws_files_bot {
                        self.on_workspace_files_updated(b);
                        self.update_mention(cx);
                    }
                }
            },
        }
        self.sync_rows();
        cx.notify();
    }

    /// 行の構成が変わったときだけ list の計測をやり直す。末尾への追加なら差分だけ伝える
    fn sync_rows(&mut self) {
        let new = self.model.rows();
        let touched = std::mem::take(&mut self.model.touched);
        let older = self.model.selected.as_ref().is_some_and(|b| self.older_arrived.remove(b));
        Self::sync_list(&mut self.rows, &mut self.list, new, touched, older);
        let pane_ids: Vec<PaneId> = self.extra_panes.keys().copied().collect();
        for pid in pane_ids {
            let bot = self.extra_panes.get(&pid).and_then(|p| p.bot_id.clone());
            let snew = bot.as_deref().map(|b| self.model.rows_for(b)).unwrap_or_default();
            let solder = bot.as_ref().is_some_and(|b| self.older_arrived.remove(b));
            if let Some(p) = self.extra_panes.get_mut(&pid) {
                Self::sync_list(&mut p.rows, &mut p.list, snew, touched, solder);
            }
        }
        self.try_jump();
    }

    /// older は、前の記録を読み足した直後か（行が先頭に足されたなら、見ている場所を保つ）
    fn sync_list(rows: &mut Vec<Row>, list: &mut ListState, new: Vec<Row>, touched: bool, older: bool) {
        let live = |rows: &[Row]| matches!(rows.last(), Some(Row::Group { live: true, .. }));
        if new == *rows {
            let n = new.len();
            if touched {
                list.splice(0..n, n);
            } else if live(&new) {
                // ストリーム出力が伸びた最後の行だけ測り直す
                list.splice(n - 1..n, 1);
            }
            return;
        }
        let old = std::mem::replace(rows, new);
        let keep = old.iter().zip(rows.iter()).take_while(|(a, b)| a == b).count();
        if let Some(added) = older.then(|| prepended(&old, rows)).flatten() {
            // 前の記録を読み足した。見ていた行を足した分だけ下にずらして、同じところを見せ続ける
            let top = list.logical_scroll_top();
            list.reset(rows.len());
            list.scroll_to(ListOffset { item_ix: top.item_ix + added, offset_in_item: top.offset_in_item });
        } else if keep == 0 {
            list.reset(rows.len());
        } else if touched {
            // 既存の行の中身も変わった（ツールの結果が届いた）ので全体を測り直す
            list.splice(0..old.len(), rows.len());
        } else {
            // 末尾のまとまりに手順が増えた、または行が足された
            list.splice(keep..old.len(), rows.len() - keep);
        }
    }

    fn select_bot(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        // Bot を選んだら全体の設定画面から会話に戻る
        self.app_settings = false;
        self.inbox = false;
        self.usage_page = false;
        self.activity_page = false;
        self.tasks_page = false;
        self.review = None;
        self.settings = None;
        self.confirm_delete = None;
        // すでに別の分割ペインで開いている Bot を押したときは、複製せずそのペインにフォーカスを移す
        if let Some(existing) = self.pane_of_bot(&id) {
            if existing != self.active_pane {
                self.activate_pane(existing, true, window, cx);
                return;
            }
        }
        // アクティブペインが ADE ツールタイル（Diff / Files / Terminal）のときにサイドバーで Bot を選んだ場合は、
        // ツールタイルを上書きせず既存の会話ペインへフォーカスを移してから切り替える
        if self.tool_panes.contains_key(&self.active_pane) {
            if let Some(chat_pid) = self.first_chat_pane() {
                self.activate_pane(chat_pid, false, window, cx);
            } else {
                self.tool_panes.remove(&self.active_pane);
            }
        }
        // 切り替え前の Bot の書きかけの下書きを保存する
        if let Some(prev) = self.model.selected.clone() {
            if prev != id {
                let draft = self.prompt.read(cx).value().to_string();
                if draft.is_empty() {
                    self.drafts.remove(&prev);
                } else {
                    self.drafts.insert(prev, draft);
                }
                self.persist_drafts();
            }
        }
        let _ = botness_client::save_setting("selected_bot", &id);
        self.ws = self.ws_by_bot.get(&id).cloned();
        self.diff_pane = None;
        self.stash_open = false;
        self.model_picker_open = false;
        self.send(TuiToDaemon::GetWorkspace { bot_id: id.clone() });
        self.send(TuiToDaemon::GetQueue { bot_id: id.clone() });
        if self.model.selected.as_deref() != Some(id.as_str()) {
            for m in self.model.select(&id) {
                self.send(m);
            }
            let next_draft = self.drafts.get(&id).cloned().unwrap_or_default();
            self.prompt.update(cx, |s, cx| set_text_end(s, next_draft, window, cx));
            self.mention = None;
            self.slash.clear();
            self.action = None;
            self.expanded.clear();
            self.mark_hover = None;
            self.sync_rows();
        }
        self.save_split_layout();
        cx.notify();
    }

    /// 入力欄の送信。interrupt（Ctrl+Enter、mac は Cmd+Enter）なら、作業中の Bot を止めてから送り、すぐ読ませる
    fn submit_prompt(&mut self, interrupt: bool, window: &mut Window, cx: &mut Context<Self>) {
        if interrupt {
            if let Some(b) = self.model.selected_bot().filter(|b| b.status == BotStatus::Running) {
                self.send(TuiToDaemon::CancelBot { bot_id: b.bot_id.clone() });
            }
        }
        self.send_prompt(window, cx)
    }

    /// BOTNESS_DEMO（画面の確認用）: 接続して少し後に、キーで呼ぶのと同じ操作を順に行う。
    /// 例 `bot:coder,palette:work,find:hello,events,steer:text`（steer は入力欄に text を入れて Ctrl+Enter と同じ送り方をする。pick:<n> はパレットの n 番目を選ぶ）。
    /// ほかに inbox / usage / settings:<タブ> / botsettings / ws / term / newterm（端末のタブを足す） / closeterm（見せているタブを閉じる） / model / type:<入力欄の文> / split:<bot> / task:<番号> /
    /// status:<知らせ> / open:<畳んだ行の鍵> / mark:<会話を遡る目印の番号> / top（会話の一番上へ） / rewindask:<目印の番号>（ここまで戻すの確かめの行） / envadd:<host:port>|<トークン> / env:<環境の id> / wsl:<ディストリビューション> /
    /// sample:<ask|approval|secret|deliverable|fuse>（daemon に無い判断待ちを画面にだけ足す。答えても daemon は知らない項目として断る）/
    /// secret:<NAME>=<値>（botsettings の後で、秘密の値の欄に入れて保存する）/ sleep:<秒>（残りの手順を秒数の後に行う）/ ctx:<トークン>（文脈の目盛り）/ userimg:<PNG のパス>（画像を添えた人の発言）/ diff（見本の差分）
    fn run_demo(&mut self, demo: &str, window: &mut Window, cx: &mut Context<Self>) {
        let steps: Vec<&str> = demo.split(',').collect();
        for (i, step) in steps.iter().enumerate() {
            let (cmd, arg) = step.split_once(':').unwrap_or((step, ""));
            match cmd {
                "sleep" => {
                    let (secs, rest) = (arg.parse().unwrap_or(1), steps[i + 1..].join(","));
                    cx.spawn_in(window, async move |this, cx| {
                        cx.background_executor().timer(Duration::from_secs(secs)).await;
                        let _ = this.update_in(cx, |this, window, cx| this.run_demo(&rest, window, cx));
                    })
                    .detach();
                    break;
                }
                "bot" => self.select_bot(arg.to_string(), window, cx),
                "palette" => {
                    self.open_palette(window, cx);
                    self.palette_input.update(cx, |s, cx| s.set_value(arg.to_string(), window, cx));
                }
                // パレットの n 番目の行を選ぶ（Enter と同じ）
                "pick" => self.run_palette(arg.parse().ok(), window, cx),
                // 選んでいる Bot の手元の記録に、手元の PNG を @ で添えた人の発言を足す（画面にだけ。発言の画像を確かめる）
                "userimg" => {
                    use base64::Engine as _;
                    if let (Some(bot), Ok(bytes)) = (self.model.selected.clone(), std::fs::read(arg)) {
                        let seq = self.model.timelines.get(&bot).and_then(|t| t.last()).map_or(1, |e| e.seq + 1);
                        let payload = serde_json::json!({"text": "この画面を見て @.attachments/pasted.png", "source": "user"});
                        self.model.timelines.entry(bot.clone()).or_default().push(TimelineEntry {
                            seq,
                            turn: 0,
                            role: "user".into(),
                            payload,
                            lifecycle: serde_json::json!("Active"),
                            created_at: 0,
                        });
                        let image = botness_protocol::ItemImage {
                            caption: "pasted.png".into(),
                            mime: "image/png".into(),
                            data: base64::engine::general_purpose::STANDARD.encode(bytes),
                        };
                        self.model.msg_images.insert((bot, seq), vec![image]);
                        self.sync_rows();
                    }
                }
                // 2 つのファイルの見本の差分を、差分の欄に出す（画面にだけ）
                "diff" => {
                    if let Some(bot_id) = self.model.selected.clone() {
                        let sample = "diff --git a/src/game.js b/src/game.js\n--- a/src/game.js\n+++ b/src/game.js\n@@ -1,3 +1,3 @@\n const speed = 2;\n-let lives = 3;\n+let lives = 5;\n start();\ndiff --git a/README.md b/README.md\n--- a/README.md\n+++ b/README.md\n@@ -1 +1,2 @@\n # Star Keeper\n+Press R to restart.\n";
                        self.diff_pane = Some(DiffPane { bot_id, repo: ".".into(), files: crate::model::split_diff(sample) });
                    }
                }
                // 選んでいる Bot の手元の記録に、送った文脈の大きさ（トークン）を持つ返答を足す（画面にだけ。文脈の目盛りを確かめる）
                "ctx" => {
                    if let Some(tl) = self.model.selected.clone().and_then(|b| self.model.timelines.get_mut(&b)) {
                        let seq = tl.last().map_or(1, |e| e.seq + 1);
                        tl.push(TimelineEntry {
                            seq,
                            turn: 0,
                            role: "assistant".into(),
                            payload: serde_json::json!({"text": "", "input_tokens": arg.parse::<u64>().unwrap_or(0)}),
                            lifecycle: serde_json::json!("Active"),
                            created_at: 0,
                        });
                    }
                }
                "find" => {
                    self.open_find(window, cx);
                    self.find_input.update(cx, |s, cx| s.set_value(arg.to_string(), window, cx));
                    self.find_update(cx);
                }
                "events" => self.open_activity(cx),
                "inbox" => self.open_inbox(cx),
                "usage" => self.open_usage(cx),
                "tasks" => self.open_tasks(cx),
                "settings" => self.open_app_settings(arg.parse().ok(), cx),
                "botsettings" => {
                    if let Some(b) = self.model.selected.clone() {
                        self.open_settings(b, window, cx);
                    }
                }
                "ws" => self.toggle_ws(cx),
                "term" => self.toggle_term(window, cx),
                "newterm" => self.new_term(window, cx),
                // 見せている端末を隠す（Hide）。明示的に破棄する場合は killterm
                "closeterm" => {
                    if let Some(b) = self.model.selected.clone() {
                        self.hide_term(&b, window, cx);
                    }
                }
                "killterm" => {
                    if let Some(id) = self.model.selected.as_ref().and_then(|b| self.term_tab.get(b)).cloned() {
                        self.kill_term(&id, window, cx);
                    }
                }
                "model" => self.toggle_model_picker(window, cx),
                "type" => {
                    // \n は改行にする（複数行の入力欄の見た目を確かめる）
                    self.prompt.update(cx, |s, cx| set_text_end(s, arg.replace("\\n", "\n"), window, cx));
                    self.update_mention(cx);
                }
                "split" => self.toggle_split_bot_axis(arg.to_string(), SplitAxis::Horizontal, window, cx),
                "vsplit" => self.toggle_split_bot_axis(arg.to_string(), SplitAxis::Vertical, window, cx),
                "task" => {
                    if let Some(t) = self.model.tasks.iter().rev().nth(arg.parse().unwrap_or(0)) {
                        let id = t.task_id.clone();
                        self.open_tasks(cx);
                        self.pick_task(id, cx);
                    }
                }
                "sample" => {
                    if let Some(bot_id) = self.model.selected.clone() {
                        let (title, payload_json) = match arg {
                            "approval" => ("bash", serde_json::json!({"tool_name": "bash", "args": {"cmd": "rm -rf build && npm run build"}})),
                            "secret" => (
                                "GITHUB_TOKEN",
                                serde_json::json!({"name": "GITHUB_TOKEN", "reason": "Push the branch and open a pull request", "url": "https://github.com/settings/tokens"}),
                            ),
                            "deliverable" => (
                                "Star Keeper",
                                serde_json::json!({"title": "Star Keeper", "summary": "Built the game and checked it in a browser.", "branch": "feat/star-keeper", "artifact_path": "/shared/arcade/star-keeper/index.html"}),
                            ),
                            // 作業の上限で止まった知らせ（daemon の engine と同じ形）
                            "fuse" => (
                                "max_steps_per_wake reached",
                                serde_json::json!({
                                    "question": format!("{bot_id} ran 120 steps in one wake and was paused. Approve to continue, reply to give new instructions, or deny to stop."),
                                    "task": "game: kana-chain",
                                    "recent": [{"name": "bash", "arg": "node --check /shared/arcade/kana-chain/game.js"}, {"name": "fs_edit", "arg": "/shared/arcade/kana-chain/game.js"}, {"name": "browse", "arg": "file:///shared/arcade/kana-chain/index.html"}],
                                }),
                            ),
                            _ => (
                                "Which palette?",
                                serde_json::json!({"question": "Which palette should the title screen use?", "options": ["Amber", "Teal", "Gray"]}),
                            ),
                        };
                        let kind = if matches!(arg, "approval" | "secret" | "deliverable") { arg } else { "ask" };
                        self.model.items.push(BotItemSummary {
                            item_id: format!("demo-{kind}"),
                            bot_id,
                            kind: kind.into(),
                            blocks_bot: true,
                            title: title.into(),
                            payload_json,
                            status: "open".into(),
                            created_at: 0,
                        });
                    }
                }
                "steer" => {
                    self.prompt.update(cx, |s, cx| s.set_value(arg.to_string(), window, cx));
                    self.submit_prompt(true, window, cx);
                }
                // Bot の設定の秘密の値の欄（フォームの末尾）まで送り、入れて保存する（secret:NAME=値。値が無ければ入れるだけ）
                "secret" => {
                    let (name, value) = arg.split_once('=').unwrap_or((arg, ""));
                    self.settings_scroll.scroll_to_bottom();
                    self.secret_name_input.update(cx, |s, cx| s.set_value(name.to_string(), window, cx));
                    self.secret_value_input.update(cx, |s, cx| s.set_value(value.to_string(), window, cx));
                    self.save_secret(window, cx);
                }
                "status" => self.model.set_status(arg.to_string()),
                // 設定の環境のタブで、接続先とトークンを入れて「足してつなぐ」を押す（envadd:host:port|トークン）
                "envadd" => {
                    let (addr, token) = arg.split_once('|').unwrap_or((arg, ""));
                    self.env_addr_input.update(cx, |s, cx| s.set_value(addr.to_string(), window, cx));
                    self.env_token_input.update(cx, |s, cx| s.set_value(token.to_string(), window, cx));
                    self.add_env(window, cx);
                }
                // 環境の一覧の行を押す（env:<id>。この PC は local）
                "env" => self.switch_env(arg.to_string(), cx),
                // 環境のタブで WSL のディストリビューションを押す（wsl:<名前>）
                "wsl" => self.add_wsl(crate::local::Distro { name: arg.to_string(), default: false }, cx),
                // 会話を遡る目印の n 番目（上から 0, 1, …）に乗せて押す
                "mark" => {
                    let n = arg.parse().unwrap_or(0);
                    if let Some(m) = self.marks().get(n) {
                        self.mark_hover = Some(n);
                        self.jump_to_mark(m.row, cx);
                    }
                }
                // 畳んだ行を開く（expanded の鍵。dock-done-open など）
                "open" => self.toggle(arg.to_string(), cx),
                // 会話の一番上まで送る（前の記録を読み足すのを確かめる）
                "top" => self.list.scroll_to(ListOffset { item_ix: 0, offset_in_item: px(0.) }),
                // 目印の n 番目の発言で「ここまで戻す」を押し、確かめの行を出す（戻すボタンは押さない）
                "rewindask" => {
                    let n = arg.parse().unwrap_or(0);
                    if let (Some(m), Some(bot)) = (self.marks().get(n).cloned(), self.model.selected.clone()) {
                        if let Some(Row::Entry(seq)) = self.rows.get(m.row) {
                            self.rewind_confirm = Some((bot, *seq));
                        }
                        self.jump_to_mark(m.row, cx);
                    }
                }
                _ => {}
            }
        }
        cx.notify();
    }

    /// 全体の設定画面を開く。tab（0 = Bot、1 = config.toml、2 = 診断）を渡さなければ前に見ていたタブ
    fn open_app_settings(&mut self, tab: Option<u8>, cx: &mut Context<Self>) {
        if let Some(tab) = tab {
            self.app_tab = tab;
        }
        self.app_settings = true;
        self.inbox = false;
        self.usage_page = false;
        self.activity_page = false;
        self.tasks_page = false;
        self.confirm_delete = None;
        self.review = None;
        self.settings = None;
        self.action = None;
        self.send(TuiToDaemon::GetGlobalConfig);
        if self.app_tab == 4 {
            let probe_bot_id = self.providers.probed_bot_id.clone().or_else(|| self.model.selected.clone());
            self.providers.probing = true;
            self.send(TuiToDaemon::GetProviders { probe_bot_id, refresh_probe: true });
        }
        if self.app_tab == 5 {
            self.send(TuiToDaemon::ListMcpServers { probe: false });
        }
        if self.app_tab == 6 {
            self.send(TuiToDaemon::ListSkills);
        }
        if self.app_tab == 2 {
            self.send(TuiToDaemon::GetHealth);
        }
        if self.app_tab == 3 {
            self.load_wsl_distros(cx);
        }
        cx.notify();
    }

    fn send_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // 日本語入力の変換中の Enter は確定のためのもので、送信ではない
        if self.prompt.update(cx, |s, cx| s.marked_text_range(window, cx).is_some()) {
            return;
        }
        let text = self.prompt.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        // 1 回の Enter が何度も届いても、同じ内容を 1 秒以内に二重に送らない
        if self.last_sent.as_ref().is_some_and(|(t, at)| *t == text && at.elapsed() < Duration::from_secs(1)) {
            return;
        }
        self.last_sent = Some((text.clone(), std::time::Instant::now()));
        // スラッシュコマンド（T3 Code / Orca 式）
        let (cmd, arg) = text.split_once(' ').map_or((text.as_str(), ""), |(c, a)| (c, a.trim()));
        let cmd_lc = cmd.to_ascii_lowercase();
        let handled = match cmd_lc.as_str() {
            "/focuson" | "/focus" if !arg.is_empty() => {
                if let Some(bot) = self.model.selected.clone() {
                    self.send(TuiToDaemon::SetFocus { bot_id: bot.clone(), path: Some(arg.to_string()) });
                    self.send(TuiToDaemon::GetWorkspace { bot_id: bot });
                }
                true
            }
            "/focusoff" => {
                if let Some(bot) = self.model.selected.clone() {
                    self.send(TuiToDaemon::SetFocus { bot_id: bot.clone(), path: None });
                    self.send(TuiToDaemon::GetWorkspace { bot_id: bot });
                }
                true
            }
            "/stop" => {
                if let Some(bot) = self.model.selected.clone() {
                    self.send(TuiToDaemon::CancelBot { bot_id: bot });
                }
                true
            }
            "/diff" => {
                if let Some(bot) = self.model.selected.clone() {
                    let spec = self.default_diff_spec(&bot, None);
                    self.open_or_focus_tool_pane(Some(self.active_pane), bot, spec, SplitAxis::Horizontal, window, cx);
                }
                true
            }
            "/files" => {
                if let Some(bot) = self.model.selected.clone() {
                    let path = (!arg.is_empty()).then(|| arg.to_string());
                    self.open_or_focus_tool_pane(Some(self.active_pane), bot, AdeToolSpec::Files { path }, SplitAxis::Horizontal, window, cx);
                }
                true
            }
            "/repo" => {
                if arg.starts_with('/') || arg.starts_with("~/") {
                    if let Some(bot_id) = self.model.selected.clone() {
                        let host_path = if let Some(rest) = arg.strip_prefix("~/") {
                            std::env::var("HOME").map(|h| format!("{h}/{rest}")).unwrap_or_else(|_| arg.to_string())
                        } else {
                            arg.to_string()
                        };
                        self.send(TuiToDaemon::ImportHostRepo { bot_id, host_path, branch: None, dest_name: None });
                    }
                } else {
                    self.open_repo_modal(false, None, window, cx);
                    if !arg.is_empty() {
                        let q = arg.to_string();
                        self.repo_modal.filter_input.update(cx, |s, cx| set_text_end(s, q, window, cx));
                    }
                }
                true
            }
            "/race" => {
                let prefill = (!arg.is_empty()).then(|| arg.to_string());
                self.open_repo_modal(true, prefill, window, cx);
                true
            }
            "/term" => {
                self.toggle_term(window, cx);
                true
            }
            "/ws" => {
                self.toggle_ws(cx);
                true
            }
            "/model" => {
                self.toggle_model_picker(window, cx);
                true
            }
            "/providers" => {
                self.open_app_settings(Some(4), cx);
                true
            }
            "/mcp" => {
                self.open_app_settings(Some(5), cx);
                true
            }
            "/skills" => {
                self.open_app_settings(Some(6), cx);
                true
            }
            "/mode" => {
                if arg.is_empty() {
                    self.cycle_permission_mode(cx);
                } else {
                    self.set_permission_mode(arg.to_string(), cx);
                }
                true
            }
            "/checkpoint" => {
                if let Some(bot) = self.model.selected.clone() {
                    let label = (!arg.is_empty()).then(|| arg.to_string());
                    self.send(TuiToDaemon::CreateCheckpoint { bot_id: bot.clone(), label });
                    self.model.set_status(tf("Saved a checkpoint for {bot}", &[("bot", &bot)]));
                }
                true
            }
            "/rewind" => {
                if !self.ws_open {
                    self.toggle_ws(cx);
                }
                if let Some(bot) = self.model.selected.clone() {
                    self.send(TuiToDaemon::GetWorkspace { bot_id: bot });
                }
                self.model.set_status(t("Pick a checkpoint in the workspace panel to rewind").into());
                true
            }
            "/stash" => {
                if arg.eq_ignore_ascii_case("pop") {
                    self.pop_stash(0, window, cx);
                } else {
                    self.stash_open = !self.stash_open;
                }
                true
            }
            "/handoff" if !arg.is_empty() => {
                let target = arg.trim_start_matches('@');
                if let Some(bot) = self.model.selected.clone() {
                    let prompt = format!(
                        "[handoff to @{target}] Prepare a structured handoff for @{target} and pass it with `create_shared_task` (or `mention` if immediate). \
                         Include dated sections: (1) Recent instructions & goal, (2) Decisions made, (3) Completed work & touched files/branches, (4) Open issues & next steps, (5) Human preferences, (6) Unknowns."
                    );
                    self.send(TuiToDaemon::SendPrompt { bot_id: bot, request_id: request_id(), content: prompt });
                }
                true
            }
            "/health" => {
                self.open_diagnostics(cx);
                true
            }
            "/split" => {
                if arg.is_empty() {
                    let next = self.pick_default_split_bot();
                    self.split_pane(self.active_pane, SplitAxis::Horizontal, next, window, cx);
                } else {
                    self.toggle_split_bot_axis(arg.trim_start_matches('@').to_string(), SplitAxis::Horizontal, window, cx);
                }
                true
            }
            "/vsplit" => {
                if arg.is_empty() {
                    let next = self.pick_default_split_bot();
                    self.split_pane(self.active_pane, SplitAxis::Vertical, next, window, cx);
                } else {
                    self.toggle_split_bot_axis(arg.trim_start_matches('@').to_string(), SplitAxis::Vertical, window, cx);
                }
                true
            }
            "/unsplit" => {
                self.close_pane(self.active_pane, window, cx);
                true
            }
            "/theme" => {
                let th = if !arg.is_empty() && theme::set_by_id(arg) {
                    theme::select(arg);
                    theme::current()
                } else {
                    theme::cycle()
                };
                crate::apply_theme(cx);
                self.model.set_status(tf("Theme: {name}", &[("name", &th.label)]));
                true
            }
            "/new" => {
                self.open_new_bot_modal(window, cx);
                true
            }
            "/soul" => {
                if let Some(bot) = self.model.selected.clone() {
                    self.open_settings_tab(bot, 1, window, cx);
                }
                true
            }
            "/memory" => {
                if let Some(bot) = self.model.selected.clone() {
                    self.open_settings_tab(bot, 2, window, cx);
                }
                true
            }
            "/routines" => {
                if let Some(bot) = self.model.selected.clone() {
                    self.open_settings_tab(bot, 4, window, cx);
                }
                true
            }
            "/triggers" => {
                if let Some(bot) = self.model.selected.clone() {
                    self.open_settings_tab(bot, 6, window, cx);
                }
                true
            }
            "/learn" => {
                if let Some(bot) = self.model.selected.clone() {
                    let suggested = if arg.is_empty() { "reusable-workflow" } else { arg };
                    let prompt = format!(
                        "[learn skill `{suggested}`] Distill the verified workflow, exact commands, invariants, and gotchas from our recent session into a reusable `SKILL.md` playbook. \
                         Output a single fenced ```markdown block starting with YAML frontmatter (`---\\nname: {suggested}\\ndescription: <concise trigger condition>\\n---`) followed by concise step-by-step instructions."
                    );
                    self.send(TuiToDaemon::SendPrompt { bot_id: bot, request_id: request_id(), content: prompt });
                }
                true
            }
            "/settings" => {
                if let Some(bot) = self.model.selected.clone() {
                    self.open_settings(bot, window, cx);
                }
                true
            }
            "/condense" => {
                if let Some(bot) = self.model.selected.clone() {
                    self.send(TuiToDaemon::SendPrompt {
                        bot_id: bot,
                        request_id: request_id(),
                        content: "Please use `condense` to summarize finished or stale turns in your context now.".into(),
                    });
                }
                true
            }
            "/btw" if !arg.is_empty() => {
                if let Some(bot) = self.model.selected.clone() {
                    self.send(TuiToDaemon::SendPrompt {
                        bot_id: bot,
                        request_id: request_id(),
                        content: format!("[btw — quick side question; answer briefly without editing files or changing the current plan]\n{arg}"),
                    });
                }
                true
            }
            _ => false,
        };
        if handled {
            self.prompt.update(cx, |s, cx| s.set_value("", window, cx));
            if let Some(bot) = &self.model.selected {
                if self.drafts.remove(bot).is_some() {
                    self.persist_drafts();
                }
            }
            self.mention = None;
            self.slash.clear();
            cx.notify();
            return;
        }
        if let Some(rest) = text.strip_prefix("/group ") {
            self.send(TuiToDaemon::PostGroupMessage { request_id: request_id(), content: rest.into() });
        } else if let Some(bot) = self.model.selected.clone() {
            self.send(TuiToDaemon::SendPrompt { bot_id: bot.clone(), request_id: request_id(), content: text });
            if self.drafts.remove(&bot).is_some() {
                self.persist_drafts();
            }
        } else {
            return;
        }
        self.prompt.update(cx, |s, cx| s.set_value("", window, cx));
        self.mention = None;
        self.slash.clear();
        cx.notify();
    }

    fn update_mention(&mut self, cx: &mut Context<Self>) {
        let s = self.prompt.read(cx);
        let text = s.value();
        self.slash = slash::matching(&text);
        if self.slash_sel >= self.slash.len() {
            self.slash_sel = 0;
            self.slash_scroll.scroll_to_item(0);
        }
        let prev = self.mention.as_ref().and_then(|m| m.candidates.get(m.selected).cloned());
        let sel = self.model.selected.clone();
        let found = crate::model::mention_at(&text, s.cursor()).map(|(at, q)| (at, q.to_string()));
        // ファイル一覧は 10 秒より古ければ取り直す。要求した時刻を先に入れて、打つたびに要求しないようにする
        if let (Some(_), Some(bot)) = (&found, &sel) {
            let entry = self.model.files.entry(bot.clone()).or_insert_with(|| (std::time::Instant::now() - Duration::from_secs(60), vec![]));
            if entry.0.elapsed() > Duration::from_secs(10) {
                entry.0 = std::time::Instant::now();
                let _ = self.cmd.send(TuiToDaemon::ListWorkspaceFiles { bot_id: bot.clone() });
            }
        }
        let files: &[String] = sel.as_ref().and_then(|b| self.model.files.get(b)).map(|(_, f)| f.as_slice()).unwrap_or(&[]);
        let active_skills = crate::model::active_skills_for_bot(&self.skills.skills, &self.model.bots, sel.as_deref());
        self.mention = found.and_then(|(at, q)| {
            // 話しかけている Bot 自身は出さない
            let candidates = crate::model::mention_candidates_with_skills(&self.model.bots, files, &active_skills, &q, sel.as_deref());
            // 打ち切った名前そのものだけが残ったなら出さない
            if candidates.is_empty() || (candidates.len() == 1 && candidates[0].text == q) {
                return None;
            }
            let selected = prev.and_then(|p| candidates.iter().position(|c| *c == p)).unwrap_or(0);
            Some(Mention { at, candidates, selected })
        });
        cx.notify();
    }

    /// 選んでいる Bot に人が送った発言（古い順。続けて同じものは 1 つ）。入力欄の ↑↓ で呼び出す
    fn sent_history(&self) -> Vec<String> {
        let Some(tl) = self.model.selected.as_ref().and_then(|b| self.model.timelines.get(b)) else { return vec![] };
        let mut v: Vec<String> = vec![];
        for e in tl.iter().filter(|e| e.role == "user" && e.payload["source"].as_str().unwrap_or("user") == "user" && e.payload.get("after_seq").is_none()) {
            let body = typed_part(&split_context(e.payload["text"].as_str().unwrap_or(""), e.payload["context_len"].as_u64()).1).trim().to_string();
            if !body.is_empty() && v.last() != Some(&body) {
                v.push(body);
            }
        }
        v
    }

    /// 入力欄の ↑（up）か ↓ で、前に送った発言を出す。カーソルが最初の行（↓ なら最後の行）に無いときと、
    /// 書きかけの文があるときは false（カーソルを動かすのに任せる）
    fn recall_sent(&mut self, up: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let s = self.prompt.read(cx);
        let text = s.value().to_string();
        let cursor = s.cursor().min(text.len());
        let edge = if up { !text[..cursor].contains('\n') } else { !text[cursor..].contains('\n') };
        let Some(next) = edge.then(|| recall(&self.sent_history(), &text, up)).flatten() else { return false };
        self.prompt.update(cx, |s, cx| set_text_end(s, next, window, cx));
        true
    }

    /// クリップボードの画像（スクリーンショットなど）を添付する。画像が無ければ false（文の貼り付けに任せる）
    fn paste_image(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(image) = cx.read_from_clipboard().and_then(|c| {
            c.into_entries().find_map(|e| match e {
                ClipboardEntry::Image(i) => Some(i),
                _ => None,
            })
        }) else {
            return false;
        };
        let ext = match image.format {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpg",
            ImageFormat::Gif => "gif",
            ImageFormat::Webp => "webp",
            ImageFormat::Svg => "svg",
            ImageFormat::Bmp => "bmp",
            ImageFormat::Tiff => "tiff",
        };
        let name = format!("pasted-{}.{ext}", chrono::Local::now().format("%Y%m%d-%H%M%S"));
        self.attach_bytes(name, &image.bytes);
        cx.notify();
        true
    }

    /// 添付の中身を daemon に送り、Bot のワークスペースの .attachments/ に置かせる（置いた場所は Attached で届く）
    fn attach_bytes(&mut self, name: String, data: &[u8]) {
        use base64::Engine as _;
        let Some(bot) = self.model.selected.clone() else { return };
        let data_base64 = base64::engine::general_purpose::STANDARD.encode(data);
        self.send(TuiToDaemon::AttachFile { bot_id: bot, request_id: request_id(), name: name.clone(), data_base64 });
        self.model.set_status(tf("Attaching {name}…", &[("name", &name)]));
    }

    /// 手元のファイルを添付する
    fn attach_paths(&mut self, paths: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        if self.model.selected.is_none() {
            return;
        }
        for p in paths {
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            match std::fs::metadata(&p) {
                Ok(m) if m.is_file() && m.len() <= 10 << 20 => {}
                Ok(m) if m.is_file() => {
                    self.model.set_status(tf("{name} is larger than 10 MB.", &[("name", &name)]));
                    continue;
                }
                _ => continue,
            }
            match std::fs::read(&p) {
                Ok(data) => self.attach_bytes(name, &data),
                Err(e) => self.model.set_status(tf("Could not read {name}: {e}", &[("name", &name), ("e", &e)])),
            }
        }
        cx.notify();
    }

    fn pick_attachments(&mut self, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: None });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await {
                let _ = this.update(cx, |this, cx| this.attach_paths(paths, cx));
            }
        })
        .detach();
    }

    /// 置いたファイルを `@path ` としてカーソル位置に入れる
    fn insert_attachment(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.prompt.update(cx, |s, cx| {
            let text = s.value();
            let before = &text[..s.cursor().min(text.len())];
            let pad = if before.is_empty() || before.ends_with(char::is_whitespace) { "" } else { " " };
            s.replace(format!("{pad}@{path} "), window, cx);
            s.focus(window, cx);
        });
        self.model.set_status(tf("Attached {path}. It is sent with your message.", &[("path", &path)]));
    }

    fn move_mention(&mut self, delta: isize, cx: &mut Context<Self>) {
        if let Some(m) = self.mention.as_mut() {
            let n = m.candidates.len() as isize;
            m.selected = ((m.selected as isize + delta).rem_euclid(n)) as usize;
            cx.notify();
        }
    }

    fn move_slash(&mut self, delta: isize, cx: &mut Context<Self>) {
        if !self.slash.is_empty() {
            let n = self.slash.len() as isize;
            self.slash_sel = ((self.slash_sel as isize + delta).rem_euclid(n)) as usize;
            self.slash_scroll.scroll_to_item(self.slash_sel);
            cx.notify();
        }
    }

    fn accept_slash(&mut self, pick: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let ix = pick.unwrap_or(self.slash_sel);
        let Some(cmd) = self.slash.get(ix).copied() else { return };
        self.slash.clear();
        if cmd.takes_arg {
            self.prompt.update(cx, |s, cx| {
                set_text_end(s, format!("{} ", cmd.name), window, cx);
                s.focus(window, cx);
            });
            cx.notify();
        } else {
            self.prompt.update(cx, |s, cx| s.set_value(cmd.name.to_string(), window, cx));
            self.send_prompt(window, cx);
        }
    }

    /// T3 Code 風のインライン・モデル切替ピッカーを開閉する
    fn toggle_model_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.model_picker_open = !self.model_picker_open;
        if self.model_picker_open {
            self.stash_open = false;
            self.picker_sel = 0;
            if let Some(b) = self.model.selected_bot() {
                let bot_id = b.bot_id.clone();
                // 入力欄は空にして、一覧の全体が見えるようにする（打つと絞り込む）
                self.model_picker_input.update(cx, |s, cx| {
                    s.set_value("", window, cx);
                    s.focus(window, cx);
                });
                let request_id =
                    format!("picker-{bot_id}-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0));
                self.picker_models = Some((request_id.clone(), None));
                self.send(TuiToDaemon::ListBotModels { request_id, bot_id: bot_id.clone() });
                self.send(TuiToDaemon::GetProviders { probe_bot_id: Some(bot_id), refresh_probe: false });
            }
        }
        cx.notify();
    }

    /// 選択中 Bot の `model_id`（および任意の `provider/model_id` や `acp:<agent>`）を daemon 側で原子的に書き換えてリロードする
    fn apply_inline_model(&mut self, spec: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bot_id) = self.model.selected.clone() else { return };
        let spec = spec.trim().to_string();
        if spec.is_empty() {
            return;
        }
        if let Some(agent) = spec.strip_prefix("acp:") {
            let (id, m) = match agent.split_once('/') {
                Some((a, m)) => (a.trim(), m.trim()),
                None => (agent.trim(), "default"),
            };
            if !id.is_empty() {
                self.apply_provider_model_choice(bot_id, Some(format!("acp:{id}")), None, m.to_string(), id.to_string(), window, cx);
                return;
            }
        }
        let (harness, provider, model_id) = match spec.split_once('/') {
            Some((p, m)) if !p.is_empty() && !m.is_empty() => {
                if let Some(ps) = self.providers.items.iter().find(|pr| pr.id == p) {
                    if ps.kind == "acp" {
                        (Some(format!("acp:{p}")), None, m.to_string())
                    } else {
                        (Some("builtin".into()), Some(p.to_string()), m.to_string())
                    }
                } else {
                    (None, Some(p.to_string()), m.to_string())
                }
            }
            _ => (None, None, spec.clone()),
        };
        self.send(TuiToDaemon::SetBotModel { bot_id: bot_id.clone(), harness, provider, model_id });
        self.model_picker_open = false;
        // 前に選んだモデルとして覚える（次に開いたとき、今のモデルの下に出す）。ACP のエージェントのモデルは、そのエージェントでしか使えないので覚えない
        if !self.model.selected_bot().is_some_and(|b| b.harness.starts_with("acp:")) {
            self.recent_models.retain(|m| *m != spec);
            self.recent_models.insert(0, spec.clone());
            self.recent_models.truncate(5);
            if let Ok(j) = serde_json::to_string(&self.recent_models) {
                let _ = botness_client::save_setting("recent_models", &j);
            }
        }
        // 切り替えられたかは daemon の返事（BotConfig か Error）で分かるので、ここでは「切り替え中」とだけ出す
        self.model.set_status(tf("Switching {bot} to {model}…", &[("bot", &bot_id), ("model", &spec)]));
        self.prompt.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    fn set_permission_mode(&mut self, mode: String, cx: &mut Context<Self>) {
        let Some(bot_id) = self.model.selected.clone() else { return };
        let mode = mode.trim().to_ascii_lowercase();
        if !matches!(mode.as_str(), "ask" | "auto" | "plan") {
            self.model.set_status(t("Mode must be ask, auto, or plan").into());
            cx.notify();
            return;
        }
        self.send(TuiToDaemon::SetPermissionMode { bot_id: bot_id.clone(), mode: mode.clone() });
        self.model.set_status(tf("{bot} is now in {mode} mode", &[("bot", &bot_id), ("mode", &mode)]));
        cx.notify();
    }

    fn cycle_permission_mode(&mut self, cx: &mut Context<Self>) {
        let cur = self.model.selected_bot().map(|b| b.permission_mode.as_str()).unwrap_or("ask");
        let next = match cur {
            "ask" => "plan",
            "plan" => "auto",
            _ => "ask",
        };
        self.set_permission_mode(next.into(), cx);
    }

    fn persist_drafts(&self) {
        if let Ok(j) = serde_json::to_string(&self.drafts) {
            let _ = botness_client::save_setting("drafts", &j);
        }
    }

    fn persist_stash(&self) {
        if let Ok(j) = serde_json::to_string(&self.prompt_stash) {
            let _ = botness_client::save_setting("prompt_stash", &j);
        }
    }

    fn stash_current(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.prompt.read(cx).value().trim().to_string();
        if text.is_empty() {
            self.stash_open = !self.stash_open;
            cx.notify();
            return;
        }
        self.prompt_stash.insert(0, text);
        self.prompt_stash.truncate(20);
        self.persist_stash();
        self.prompt.update(cx, |s, cx| s.set_value("", window, cx));
        if let Some(bot) = &self.model.selected {
            if self.drafts.remove(bot).is_some() {
                self.persist_drafts();
            }
        }
        self.model.set_status(tf("Stashed the draft ({n} saved)", &[("n", &self.prompt_stash.len())]));
        cx.notify();
    }

    fn pop_stash(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.prompt_stash.len() {
            self.model.set_status(t("No stashed drafts").into());
            cx.notify();
            return;
        }
        let text = self.prompt_stash.remove(ix);
        self.persist_stash();
        self.stash_open = false;
        self.prompt.update(cx, |s, cx| {
            set_text_end(s, text, window, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    fn remove_stash(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.prompt_stash.len() {
            self.prompt_stash.remove(ix);
            self.persist_stash();
            cx.notify();
        }
    }

    fn open_diagnostics(&mut self, cx: &mut Context<Self>) {
        self.open_app_settings(Some(2), cx);
    }

    /// `.botness/project.toml` のスクリプトをコンテナ端末でワンクリック実行する
    fn run_project_script(&mut self, repo: String, cmd: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bot_id) = self.model.selected.clone() else { return };
        // 見せている端末が動いていればそこで、無いか終わっていれば新しいタブで走らせる
        let need_open = !self.cur_term(&bot_id).is_some_and(|t| !t.exited);
        if need_open {
            self.new_term(window, cx);
        } else {
            self.term_shown.insert(bot_id);
        }
        let line = if repo == "." { format!("{cmd}\n") } else { format!("cd {repo} && {cmd}\n") };
        if need_open {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(300)).await;
                let _ = this.update(cx, |this, _| this.term_send(line.as_bytes()));
            })
            .detach();
        } else {
            self.term_send(line.as_bytes());
        }
        cx.notify();
    }

    fn rewind_checkpoint(&mut self, checkpoint_id: String, restore_files: bool, cx: &mut Context<Self>) {
        let Some(bot_id) = self.model.selected.clone() else { return };
        self.send(TuiToDaemon::RewindCheckpoint { bot_id, checkpoint_id, restore_files });
        cx.notify();
    }

    /// Orca 風の差分インライン行コメント入力を開く
    fn open_diff_comment(&mut self, path: String, line: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.diff_comment_target.as_ref() == Some(&(path.clone(), line)) {
            self.diff_comment_target = None;
        } else {
            self.diff_comment_target = Some((path, line));
            self.diff_comment_input.update(cx, |s, cx| {
                s.set_value("", window, cx);
                s.focus(window, cx);
            });
        }
        cx.notify();
    }

    fn commit_diff_comment(&mut self, send_now: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, line)) = self.diff_comment_target.take() else { return };
        let body = self.diff_comment_input.read(cx).value().trim().to_string();
        if !body.is_empty() {
            self.diff_draft_comments.push((path, line, body));
        }
        self.diff_comment_input.update(cx, |s, cx| s.set_value("", window, cx));
        if send_now {
            self.send_diff_comments(cx);
        }
        cx.notify();
    }

    fn send_diff_comments(&mut self, cx: &mut Context<Self>) {
        if self.diff_draft_comments.is_empty() {
            return;
        }
        let Some(bot) = self.diff_pane.as_ref().map(|p| p.bot_id.clone()).or_else(|| self.model.selected.clone()) else {
            return;
        };
        let mut msg = String::from("Please address these inline diff review comments:\n");
        for (path, line, body) in self.diff_draft_comments.drain(..) {
            msg.push_str(&format!("- `{path}:{line}`: {body}\n"));
        }
        self.send(TuiToDaemon::SendPrompt { bot_id: bot, request_id: request_id(), content: msg });
        self.model.set_status(t("Sent the review comments to the bot").into());
        cx.notify();
    }

    /// `@` からカーソルまでを `@<bot_id> ` に置き換える
    fn accept_mention(&mut self, pick: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.mention.take() else { return };
        let Some(id) = m.candidates.get(pick.unwrap_or(m.selected)).map(|c| c.text.clone()) else { return };
        self.prompt.update(cx, |s, cx| {
            let text = s.value().to_string();
            let cursor = s.cursor().min(text.len());
            let head = format!("{}@{id} ", &text[..m.at]);
            let rest = text[cursor..].strip_prefix(' ').unwrap_or(&text[cursor..]).to_string();
            s.set_value(format!("{head}{rest}"), window, cx);
            let pos = s.text().offset_to_position(head.len());
            s.set_cursor_position(pos, window, cx);
        });
        self.mention = None;
        cx.notify();
    }

    fn render_mention(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let m = self.mention.as_ref()?;
        const SHOWN: usize = 8;
        // 選んでいる行が見える範囲の 8 件
        let first = m.selected.saturating_sub(SHOWN - 1);
        let mono = cx.theme().mono_font_family.clone();
        let rows = m.candidates.iter().enumerate().skip(first).take(SHOWN).map(|(i, cand)| {
            let row = h_flex().id(("mention", i)).px_3().py_1p5().gap_2p5().rounded(px(6.)).cursor_pointer().when(i == m.selected, |d| d.bg(c(pal::HOVER)));
            let row = if let Some(desc) = cand.context_desc {
                let icon = if cand.text == "term" { Icon::new(IconName::SquareTerminal) } else { Icon::from(Ico::FileDiff) };
                row.child(icon.size_4().text_color(c(pal::AMBER)))
                    .child(div().font_family(mono.clone()).text_sm().font_weight(FontWeight::MEDIUM).child(format!("@{}", cand.text)))
                    .child(div().min_w_0().truncate().text_xs().text_color(c(pal::MUTED)).child(t(desc)))
            } else if let Some(ref desc) = cand.skill_desc {
                row.child(Icon::new(IconName::BookOpen).size_4().text_color(c(pal::GREEN)))
                    .child(div().font_family(mono.clone()).text_sm().font_weight(FontWeight::MEDIUM).child(format!("@{}", cand.text)))
                    .child(div().min_w_0().truncate().text_xs().text_color(c(pal::MUTED)).child(desc.clone()))
            } else if cand.is_file {
                let (dir, name) = cand.text.rsplit_once('/').map(|(d, n)| (format!("{d}/"), n.to_string())).unwrap_or((String::new(), cand.text.clone()));
                row.child(ico(IconName::File, c(pal::FAINT)))
                    .child(div().font_family(mono.clone()).text_sm().child(name))
                    .child(div().min_w_0().truncate().font_family(mono.clone()).text_xs().text_color(c(pal::FAINT)).child(dir))
            } else {
                let status = self.model.bots.iter().find(|b| b.bot_id == cand.text).map(|b| b.status).unwrap_or(BotStatus::Stopped);
                row.child(self.bot_avatar(&cand.text, 18.))
                    .child(status_dot(("mention-dot", i), status))
                    .child(div().text_sm().child(self.model.name_of(&cand.text)))
                    // 名前が id と同じなら @id は重ねない
                    .child(div().text_xs().text_color(c(pal::FAINT)).child(match self.model.name_of(&cand.text) == cand.text {
                        true => status_word(status).to_string(),
                        false => format!("@{} · {}", cand.text, status_word(status)),
                    }))
            };
            row.on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| this.accept_mention(Some(i), window, cx)))
        });
        Some(
            deferred(
                v_flex()
                    // 重なっている下の要素（タイムライン）にホイールやクリックを渡さない
                    .id("mention-popover")
                    .occlude()
                    .absolute()
                    .bottom_full()
                    .left_0()
                    .mb_1()
                    .min_w(px(240.))
                    .max_w(px(560.))
                    .p_1()
                    .rounded(px(8.))
                    .bg(c(pal::SURFACE))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .shadow_lg()
                    .children(rows),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }

    fn start_action(&mut self, action: Action, prefill: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Action::Reply(id) = &action {
            if !self.secret_fields(id).is_empty() {
                self.secret_vals.clear();
                self.action = Some(action.clone());
                self.prompt_secret_field(id, window, cx);
                window.focus(&self.action_input.focus_handle(cx));
                cx.notify();
                return;
            }
        }
        let placeholder = match &action {
            Action::Reply(_) => t("Write a reply").to_string(),
            Action::Deny(_) => t("Why not? The bot sees this (optional)").into(),
            Action::Edit(_) => t("Arguments as JSON").into(),
            Action::Comment { path, line } => tf("Comment on {path}, line {line}", &[("path", &path), ("line", &line)]),
        };
        self.action_input.update(cx, |s, cx| {
            s.set_placeholder(placeholder, window, cx);
            s.set_masked(false, window, cx);
            s.set_value(prefill, window, cx);
        });
        self.action = Some(action);
        window.focus(&self.action_input.focus_handle(cx));
        cx.notify();
    }

    /// 秘密を求める項目の欄（name, label, placeholder, secret）。秘密の項目でなければ空。fields の無い古い項目は name の 1 欄
    pub(super) fn secret_fields(&self, item_id: &str) -> Vec<Value> {
        let Some(i) = self.model.items.iter().find(|i| i.item_id == item_id && i.kind == "secret") else { return vec![] };
        let p = &i.payload_json;
        match p["fields"].as_array() {
            Some(f) => f.clone(),
            None => vec![serde_json::json!({"name": p["name"], "label": p["name"], "placeholder": "", "secret": true})],
        }
    }

    /// 次に入れる欄の名前と入力例を入力欄に出し、伏せ字にするかを切り替える
    fn prompt_secret_field(&mut self, item_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let fields = self.secret_fields(item_id);
        let n = self.secret_vals.len();
        let Some(f) = fields.get(n) else { return };
        let placeholder = secret_prompt(&fields, n);
        let masked = f["secret"].as_bool().unwrap_or(true);
        self.action_input.update(cx, |s, cx| {
            s.set_placeholder(placeholder, window, cx);
            s.set_masked(masked, window, cx);
            s.set_value("", window, cx);
        });
    }

    fn resolve(&mut self, item_id: String, decision: ItemDecision, cx: &mut Context<Self>) {
        self.send(TuiToDaemon::ResolveItem { item_id, decision });
        self.action = None;
        cx.notify();
    }

    fn submit_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(action) = self.action.clone() else { return };
        let text = self.action_input.read(cx).value().to_string();
        match action {
            // 秘密は欄を 1 つずつ入れ、最後の欄で渡す。2 欄以上は {"NAME": "値"} の JSON で渡す
            Action::Reply(id) if !self.secret_fields(&id).is_empty() => {
                let fields = self.secret_fields(&id);
                if text.trim().is_empty() {
                    return;
                }
                self.secret_vals.push(text.trim().to_string());
                if self.secret_vals.len() < fields.len() {
                    self.prompt_secret_field(&id, window, cx);
                    cx.notify();
                    return;
                }
                let vals = std::mem::take(&mut self.secret_vals);
                let message = match fields.len() {
                    1 => vals.into_iter().next().unwrap_or_default(),
                    _ => {
                        let m: serde_json::Map<String, Value> =
                            fields.iter().zip(vals).map(|(f, v)| (f["name"].as_str().unwrap_or("").to_string(), Value::from(v))).collect();
                        Value::Object(m).to_string()
                    }
                };
                self.resolve(id, ItemDecision::Reply { message }, cx)
            }
            Action::Reply(id) => {
                // 選んだ選択肢を 1 行目に、自由回答をその下に
                let opts = self.model.items.iter().find(|i| i.item_id == id).map(|i| i.payload_json["options"].clone()).unwrap_or_default();
                let mut picked = self.picked.get(&id).cloned().unwrap_or_default();
                picked.sort();
                let chosen: Vec<&str> = picked.iter().filter_map(|n| opts[*n].as_str()).collect();
                let message = [chosen.join(", "), text.trim().to_string()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
                if message.is_empty() {
                    return;
                }
                self.picked.remove(&id);
                self.resolve(id, ItemDecision::Reply { message }, cx)
            }
            Action::Deny(id) => self.resolve(id, ItemDecision::Deny { reason: (!text.trim().is_empty()).then_some(text) }, cx),
            Action::Edit(id) => match serde_json::from_str::<Value>(&text) {
                Ok(args_json) => self.resolve(id, ItemDecision::EditAndApprove { args_json }, cx),
                Err(e) => {
                    self.model.set_status(tf("Those arguments are not valid JSON: {e}", &[("e", &e)]));
                    cx.notify();
                    return;
                }
            },
            Action::Comment { path, line } => {
                if let Some(r) = self.review.as_mut() {
                    r.comments.retain(|c| !(c.path == path && c.line == line));
                    if !text.trim().is_empty() {
                        r.comments.push(DiffLineComment { path, line, comment: text });
                    }
                }
                self.action = None;
            }
        }
        self.action_input.update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    fn request_changes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.summary_input.read(cx).value().trim().to_string();
        if let Some(r) = self.review.take() {
            if r.comments.is_empty() && text.is_empty() {
                self.model.set_status(t("Add a comment on a line or a summary before requesting changes.").into());
                self.review = Some(r);
                cx.notify();
                return;
            }
            self.resolve(r.item_id, ItemDecision::RequestChanges { line_comments: r.comments, summary: (!text.is_empty()).then_some(text) }, cx);
            self.summary_input.update(cx, |s, cx| s.set_value("", window, cx));
        }
    }

    /// Bot の見せている端末（タブ）
    pub(super) fn cur_term(&self, bot: &str) -> Option<&TermView> {
        let id = self.term_tab.get(bot)?;
        self.terms.iter().find(|t| &t.id == id)
    }

    pub(super) fn save_term_ui_state(&self) {
        let val = serde_json::json!({
            "shown": &self.term_shown,
            "tabs": &self.term_tab,
        });
        let _ = botness_client::save_setting("term_ui_state", &val.to_string());
    }

    /// daemon 側で生存している全永続ターミナル一覧（接続時および明示的な削除時）をクライアント状態に同期する
    fn apply_term_sessions(&mut self, sessions: Vec<botness_protocol::TermSummary>, cx: &mut Context<Self>) {
        use base64::Engine as _;
        let rehydrate_all = !self.term_synced_on_connect;
        self.term_synced_on_connect = true;

        let mut old_by_id: HashMap<String, TermView> = self.terms.drain(..).map(|t| (t.id.clone(), t)).collect();
        let mut next_terms = Vec::with_capacity(sessions.len());

        for st in sessions {
            let cols = st.cols.max(2);
            let rows = st.rows.max(2);
            let raw = base64::engine::general_purpose::STANDARD.decode(st.buffer.as_bytes()).unwrap_or_default();
            if let Some(mut existing) = old_by_id.remove(&st.term_id) {
                existing.exited = st.exited;
                existing.ime.update(cx, |ime, _| ime.exited = st.exited);
                if rehydrate_all {
                    let mut parser = vt100::Parser::new(rows, cols, TERM_SCROLLBACK);
                    parser.process(&raw);
                    existing.parser = parser;
                    existing.size = (cols, rows);
                }
                next_terms.push(existing);
            } else {
                let mut parser = vt100::Parser::new(rows, cols, TERM_SCROLLBACK);
                parser.process(&raw);
                let tid = st.term_id.clone();
                let tx = self.cmd.clone();
                let exited = st.exited;
                let ime = cx.new(|_| {
                    let mut h = crate::term::TermIme::new(tid, tx);
                    h.exited = exited;
                    h
                });
                cx.observe(&ime, |_, _, cx| cx.notify()).detach();
                next_terms.push(TermView {
                    id: st.term_id,
                    bot_id: st.bot_id,
                    parser,
                    size: (cols, rows),
                    focus: cx.focus_handle(),
                    ime,
                    last_sent_counter: 0,
                    bounds: Default::default(),
                    exited,
                });
            }
        }
        self.terms = next_terms;

        let valid_ids: HashSet<String> = self.terms.iter().map(|t| t.id.clone()).collect();
        self.term_tab.retain(|bot, tid| self.terms.iter().any(|t| &t.id == tid && &t.bot_id == bot));
        for t in &self.terms {
            if !self.term_tab.contains_key(&t.bot_id) {
                self.term_tab.insert(t.bot_id.clone(), t.id.clone());
            }
        }
        self.term_shown.retain(|bot| self.terms.iter().any(|t| &t.bot_id == bot));

        // 開いている Terminal タイルに紐づくセッションが未設定または削除済みなら、生存しているタブを割り当てる
        for pid in self.pane_tree.leaf_ids() {
            let Some(bot) = self.bot_of_pane(pid) else { continue };
            if let Some(ToolPane::Terminal(tt)) = self.tool_panes.get_mut(&pid) {
                let needs_rebind = tt.active_term.as_ref().is_none_or(|id| !valid_ids.contains(id));
                if needs_rebind {
                    tt.active_term = self.term_tab.get(&bot).cloned();
                }
            }
        }
        self.save_term_ui_state();
    }

    /// 選んでいる Bot の端末の欄を出し入れする（隠しても端末は動き続ける）。端末が無ければ開く
    fn toggle_term(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bot) = self.model.selected.clone() else { return };
        if self.term_shown.contains(&bot) {
            self.hide_term(&bot, window, cx);
        } else if let Some((tid, focus)) = self
            .cur_term(&bot)
            .map(|t| (t.id.clone(), t.focus.clone()))
            .or_else(|| self.terms.iter().find(|t| t.bot_id == bot).map(|t| (t.id.clone(), t.focus.clone())))
        {
            self.term_tab.insert(bot.clone(), tid);
            self.term_shown.insert(bot);
            self.term_hidden_at = None;
            self.save_term_ui_state();
            window.focus(&focus);
            cx.notify();
        } else {
            self.new_term(window, cx);
        }
    }

    /// 端末セッションを破棄せず非表示（Hide）にする
    pub(super) fn hide_term(&mut self, bot: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.term_shown.remove(bot) {
            self.term_hidden_at = Some((bot.to_string(), std::time::Instant::now()));
            self.save_term_ui_state();
            if !self.tool_panes.contains_key(&self.active_pane) {
                self.prompt.update(cx, |s, cx| s.focus(window, cx));
            }
            cx.notify();
        }
    }

    /// 選んでいる Bot の端末を新しいタブで開き、欄（または開いている Terminal タイル）に出す
    fn new_term(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bot_id) = self.model.selected.clone() else { return };
        let term_tile = self
            .pane_tree
            .leaf_ids()
            .into_iter()
            .find(|&id| self.bot_of_pane(id).as_deref() == Some(bot_id.as_str()) && matches!(self.tool_panes.get(&id), Some(ToolPane::Terminal(_))));
        let tid = self.spawn_bot_term(bot_id, term_tile.is_none(), window, cx);
        if let Some(pid) = term_tile {
            if let Some(ToolPane::Terminal(tt)) = self.tool_panes.get_mut(&pid) {
                tt.active_term = Some(tid);
            }
            self.activate_pane(pid, true, window, cx);
        }
    }

    /// 明示的に端末セッションを終了・破棄する（Kill）。見せていたタブなら同じ Bot の隣のタブに移る
    pub(super) fn kill_term(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self.terms.iter().position(|t| t.id == id) else { return };
        let t = self.terms.remove(i);
        self.send(TuiToDaemon::TermClose { term_id: t.id.clone() });
        let bot = t.bot_id.clone();
        let next = self.terms[..i].iter().rev().chain(&self.terms[i..]).find(|x| x.bot_id == bot).map(|x| (x.id.clone(), x.focus.clone()));
        if self.term_tab.get(&bot) == Some(&t.id) {
            match &next {
                Some((next_id, focus)) => {
                    self.term_tab.insert(bot.clone(), next_id.clone());
                    window.focus(focus);
                }
                None => {
                    self.term_tab.remove(&bot);
                    if self.term_shown.remove(&bot) {
                        self.term_closing = Some((t, std::time::Instant::now()));
                    }
                    if !self.tool_panes.contains_key(&self.active_pane) {
                        self.prompt.update(cx, |s, cx| s.focus(window, cx));
                    }
                }
            }
        }
        for pid in self.pane_tree.leaf_ids() {
            if self.bot_of_pane(pid).as_deref() == Some(bot.as_str()) {
                if let Some(ToolPane::Terminal(tt)) = self.tool_panes.get_mut(&pid) {
                    if tt.active_term.as_deref() == Some(id) {
                        tt.active_term = next.as_ref().map(|(nid, _)| nid.clone());
                    }
                }
            }
        }
        self.save_term_ui_state();
        cx.notify();
    }

    fn term_send(&mut self, bytes: &[u8]) {
        use base64::Engine as _;
        let id = self.model.selected.as_ref().and_then(|b| self.term_tab.get(b)).cloned();
        if let Some(t) = self.terms.iter_mut().find(|t| Some(&t.id) == id.as_ref() && !t.exited) {
            // 入力したら最新の画面に戻す
            t.parser.set_scrollback(0);
            let msg = TuiToDaemon::TermInput { term_id: t.id.clone(), data: base64::engine::general_purpose::STANDARD.encode(bytes) };
            self.send(msg);
        }
    }

    fn side_row_metrics(rows: &[crate::model::SideRow], target_ix: usize) -> Option<(f32, f32)> {
        if target_ix >= rows.len() {
            return None;
        }
        let mut y = 0.0_f32;
        for (i, r) in rows.iter().enumerate() {
            let h = match r {
                crate::model::SideRow::Group { .. } => BOT_ROW,
                crate::model::SideRow::Bot { nested: true, .. } => BOT_NESTED_H,
                crate::model::SideRow::Bot { nested: false, .. } => BOT_CARD_H,
            };
            if i == target_ix {
                return Some((y, h));
            }
            y += h + SIDE_ROW_GAP;
        }
        None
    }

    /// サイドバーで選んだ Bot カードの重厚な枠＋左アクセント線。選び直した直後は前の位置・高さから補間して滑らせる
    fn sel_highlight(&self) -> Option<AnyElement> {
        let rows = crate::model::side_rows(&self.model.bots, &self.collapsed_groups);
        let (to_y, to_h) = Self::side_row_metrics(&rows, self.sel_ix?)?;
        let accent = self
            .model
            .selected_bot()
            .map(|b| if b.status == BotStatus::WaitingItem { c(pal::AMBER) } else { bot_color(&b.bot_id, b.color.as_deref()) })
            .unwrap_or_else(|| c(pal::TEXT));
        let hl = div()
            .absolute()
            .left(px(8.))
            .right(px(8.))
            .rounded(px(9.))
            .bg(c(pal::SURFACE))
            .border_1()
            .border_color(c(pal::LINE))
            .overflow_hidden()
            .child(div().absolute().left_0().top(px(8.)).bottom(px(8.)).w(px(2.5)).rounded_full().bg(accent));
        Some(match self.sel_from.and_then(|(prev, at)| (at.elapsed() < MORPH).then_some((prev?, at))) {
            Some((prev_ix, at)) => {
                let (from_y, from_h) = Self::side_row_metrics(&rows, prev_ix).unwrap_or((to_y, to_h));
                hl.with_animation(SharedString::from(format!("sel-{at:?}")), Animation::new(MORPH).with_easing(ease_out_quint()), move |d, t| {
                    d.top(px(from_y + (to_y - from_y) * t)).h(px(from_h + (to_h - from_h) * t))
                })
                .into_any_element()
            }
            None => hl.top(px(to_y)).h(px(to_h)).into_any_element(),
        })
    }

    /// 判断待ちの一覧のページを開く
    fn open_inbox(&mut self, cx: &mut Context<Self>) {
        self.inbox = true;
        self.usage_page = false;
        self.activity_page = false;
        self.tasks_page = false;
        self.app_settings = false;
        self.review = None;
        self.settings = None;
        self.action = None;
        cx.notify();
    }

    /// Workspace のカードを開け閉めする（閉じたら少しの間だけ描き続け、消えていく動きを見せる）
    fn toggle_ws(&mut self, cx: &mut Context<Self>) {
        self.ws_open = !self.ws_open;
        let _ = botness_client::save_setting("ws_open", if self.ws_open { "true" } else { "false" });
        self.ws_closed_at = (!self.ws_open).then(std::time::Instant::now);
        if self.ws_open {
            if let Some(id) = self.model.selected.clone() {
                self.send(TuiToDaemon::GetWorkspace { bot_id: id });
            }
        }
        cx.notify();
    }

    /// コマンドパレットの項目（見出し、右の補足、すること）。打った語で絞る
    fn palette_entries(&self, cx: &App) -> Vec<(String, String, crate::keys::Cmd)> {
        use crate::keys::Cmd;
        let m = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
        let mut v: Vec<(String, String, Cmd)> = vec![];
        for b in &self.model.bots {
            // 名前が id と同じなら @id は重ねて出さない（id でも絞れるよう、違うときだけ添える）
            let label = if b.name == b.bot_id { b.name.clone() } else { format!("{}  @{}", b.name, b.bot_id) };
            v.push((label, status_word(b.status).to_string(), Cmd::Bot(b.bot_id.clone())));
        }
        v.push((t("Events").into(), format!("{m}+Shift+E"), Cmd::Events));
        v.push((t("Waiting on you").into(), format!("{m}+Shift+I"), Cmd::Inbox));
        v.push((t("Shared tasks").into(), String::new(), Cmd::Tasks));
        v.push((t("Usage").into(), String::new(), Cmd::Usage));
        v.push((t("Hire a new bot").into(), "/new".into(), Cmd::NewBot));
        v.push((t("Configure providers").into(), "/providers".into(), Cmd::Providers));
        v.push((t("Configure MCP servers").into(), "/mcp".into(), Cmd::Mcp));
        v.push((t("Configure skills").into(), "/skills".into(), Cmd::Skills));
        v.push((t("Settings").into(), String::new(), Cmd::Settings));
        v.push((t("Diagnostics").into(), "/health".into(), Cmd::Diagnostics));
        if !self.model.bots.is_empty() {
            v.push((t("Fan out prompt across bots").into(), "/race".into(), Cmd::ParallelRace));
        }
        if let Some(b) = self.model.selected_bot() {
            v.push((t("Connect a host repository").into(), "/repo".into(), Cmd::ConnectRepo));
            v.push((t("Open Changes pane").into(), "/diff".into(), Cmd::OpenDiffPane));
            v.push((t("Open Files pane").into(), "/files".into(), Cmd::OpenFilesPane));
            v.push((t("Open Terminal pane").into(), String::new(), Cmd::OpenTerminalPane));
            v.push((t("Split right").into(), format!("{m}+\\"), Cmd::SplitRight));
            v.push((t("Split down").into(), format!("{m}+Shift+\\"), Cmd::SplitDown));
            if self.is_split() {
                v.push((t("Focus next pane").into(), "Alt+]".into(), Cmd::NextPane));
                v.push((t("Close pane").into(), format!("{m}+Shift+W"), Cmd::ClosePane));
            }
            v.push((t("Workspace").into(), format!("{m}+B"), Cmd::ToggleWorkspace));
            v.push((t("Terminal").into(), format!("{m}+`"), Cmd::ToggleTerminal));
            v.push((t("New terminal").into(), format!("{m}+Shift+`"), Cmd::NewTerminal));
            if let Some(ed) = self.editor.filter(|_| self.ws.as_ref().is_some_and(|w| w.bot_id == b.bot_id) && self.editor_distro().is_some()) {
                let label = match ed {
                    crate::local::Editor::Zed => t("Open in Zed"),
                    crate::local::Editor::VsCode => t("Open in VS Code"),
                    crate::local::Editor::Explorer => t("Open in Explorer"),
                };
                v.push((label.into(), String::new(), Cmd::OpenEditor));
            }
            v.push((t("Find in conversation").into(), format!("{m}+F"), Cmd::Find));
            v.push((t("Switch model").into(), format!("{m}+Shift+M"), Cmd::Model));
            v.push((t("Change the permission mode").into(), format!("{m}+Shift+A"), Cmd::Mode));
            v.push((t("Save a checkpoint").into(), "/checkpoint".into(), Cmd::Checkpoint));
            v.push((t("Stash the draft").into(), "/stash".into(), Cmd::Stash));
            v.push((t("SOUL.md (Role)").into(), "/soul".into(), Cmd::BotSoul));
            v.push((t("MEMORY.md (Memory)").into(), "/memory".into(), Cmd::BotMemory));
            v.push((t("Routines").into(), "/routines".into(), Cmd::BotRoutines));
            v.push((t("Skills").into(), String::new(), Cmd::BotSkills));
            v.push((t("Triggers (Webhooks)").into(), "/triggers".into(), Cmd::BotTriggers));
            v.push((t("Edit settings").into(), String::new(), Cmd::BotSettings));
            match b.status {
                BotStatus::Running => v.push((t("Interrupt").into(), String::new(), Cmd::Interrupt)),
                BotStatus::Stopped | BotStatus::Sleeping | BotStatus::Error => v.push((t("Start").into(), String::new(), Cmd::Start)),
                _ => {}
            }
            if !matches!(b.status, BotStatus::Stopped | BotStatus::Sleeping) {
                v.push((t("Stop container").into(), String::new(), Cmd::Stop));
            }
            v.push((t("Reload settings").into(), String::new(), Cmd::Reload));
            v.push((t("Share this bot (guest link)").into(), String::new(), Cmd::Share));
        }
        let q = self.palette_input.read(cx).value().to_string();
        let mut v: Vec<(String, String, Cmd)> = v.into_iter().filter(|(l, _, _)| crate::keys::matches(l, &q)).collect();
        // 会話の検索で当たった発言を、コマンドの後ろに新しい順で（T3 Code のパレットは発言と返答も探す）
        if let Some((_, _, hits)) = self.palette_search.as_ref().filter(|(_, sq, _)| *sq == q.trim()) {
            for h in hits {
                let bot = self.model.name_of(&h.bot_id);
                // 誰の発言か。人の発言と Bot への依頼（共有タスクなど）は、出どころ → 宛てた Bot
                let who = if h.role == "user" { format!("{} → {bot}", source_label(&h.source)) } else { bot };
                v.push((h.snippet.clone(), format!("{who} · {}", ago(h.at)), Cmd::Hit { bot: h.bot_id.clone(), seq: h.seq }));
            }
        }
        v
    }

    /// コマンドパレットに打った語で、全 Bot の会話を探す（打つのが 0.25 秒止まってから。2 文字から）
    fn search_conversations(&mut self, cx: &mut Context<Self>) {
        let q = self.palette_input.read(cx).value().trim().to_string();
        self.palette_typed += 1;
        if q.chars().count() < 2 {
            self.palette_search = None;
            return;
        }
        let n = self.palette_typed;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            let _ = this.update(cx, |this, _| {
                if this.palette_typed != n {
                    return;
                }
                let id = request_id();
                this.send(TuiToDaemon::SearchConversations { request_id: id.clone(), query: q.clone(), limit: 20 });
                // 同じ語の当たりは、新しい返事が届くまで出しておく
                let prev = this.palette_search.take().filter(|(_, pq, _)| *pq == q).map(|(_, _, h)| h).unwrap_or_default();
                this.palette_search = Some((id, q, prev));
            });
        })
        .detach();
    }

    fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = true;
        self.palette_sel = 0;
        self.palette_search = None;
        self.palette_input.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = false;
        self.prompt.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    /// pick が None なら選んでいる行を実行する
    fn run_palette(&mut self, pick: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        use crate::keys::Cmd;
        let entries = self.palette_entries(cx);
        let Some((_, _, cmd)) = entries.get(pick.unwrap_or(self.palette_sel)).cloned() else { return };
        self.close_palette(window, cx);
        let bot = self.model.selected.clone().unwrap_or_default();
        match cmd {
            Cmd::Bot(id) => self.select_bot(id, window, cx),
            Cmd::Events => self.open_activity(cx),
            Cmd::Inbox => self.open_inbox(cx),
            Cmd::Usage => self.open_usage(cx),
            Cmd::Tasks => self.open_tasks(cx),
            Cmd::Providers => self.open_app_settings(Some(4), cx),
            Cmd::Mcp => self.open_app_settings(Some(5), cx),
            Cmd::Skills => self.open_app_settings(Some(6), cx),
            Cmd::Settings => self.open_app_settings(None, cx),
            Cmd::ToggleWorkspace => self.toggle_ws(cx),
            Cmd::ToggleTerminal => self.toggle_term(window, cx),
            Cmd::NewTerminal => self.new_term(window, cx),
            Cmd::SplitRight => {
                let next = self.pick_default_split_bot();
                self.split_pane(self.active_pane, SplitAxis::Horizontal, next, window, cx);
            }
            Cmd::SplitDown => {
                let next = self.pick_default_split_bot();
                self.split_pane(self.active_pane, SplitAxis::Vertical, next, window, cx);
            }
            Cmd::ClosePane => self.close_pane(self.active_pane, window, cx),
            Cmd::NextPane => self.cycle_pane(1, window, cx),
            Cmd::OpenDiffPane => {
                let spec = self.default_diff_spec(&bot, None);
                self.open_or_focus_tool_pane(Some(self.active_pane), bot, spec, SplitAxis::Horizontal, window, cx);
            }
            Cmd::OpenFilesPane => {
                self.open_or_focus_tool_pane(Some(self.active_pane), bot, AdeToolSpec::Files { path: None }, SplitAxis::Horizontal, window, cx);
            }
            Cmd::OpenTerminalPane => {
                self.open_or_focus_tool_pane(Some(self.active_pane), bot, AdeToolSpec::Terminal, SplitAxis::Vertical, window, cx);
            }
            Cmd::ConnectRepo => self.open_repo_modal(false, None, window, cx),
            Cmd::ParallelRace => self.open_repo_modal(true, None, window, cx),
            Cmd::NewBot => self.open_new_bot_modal(window, cx),
            Cmd::BotSoul => self.open_settings_tab(bot, 1, window, cx),
            Cmd::BotMemory => self.open_settings_tab(bot, 2, window, cx),
            Cmd::BotRoutines => self.open_settings_tab(bot, 4, window, cx),
            Cmd::BotSkills => self.open_settings_tab(bot, 5, window, cx),
            Cmd::BotTriggers => self.open_settings_tab(bot, 6, window, cx),
            Cmd::OpenEditor => {
                if let (Some(ed), Some(distro), Some(path)) = (self.editor, self.editor_distro(), self.ws.as_ref().map(|w| w.host_root.clone())) {
                    self.open_in_editor(ed, distro, path, cx);
                }
            }
            Cmd::Find => self.open_find(window, cx),
            Cmd::BotSettings => self.open_settings(bot, window, cx),
            Cmd::Interrupt => self.send(TuiToDaemon::CancelBot { bot_id: bot }),
            Cmd::Start => self.send(TuiToDaemon::StartBot { bot_id: bot }),
            Cmd::Stop => self.send(TuiToDaemon::StopBot { bot_id: bot }),
            Cmd::Reload => self.send(TuiToDaemon::ReloadBot { bot_id: bot }),
            Cmd::Share => self.send(TuiToDaemon::CreateGuestLink { bot_id: bot }),
            Cmd::Checkpoint => {
                self.send(TuiToDaemon::CreateCheckpoint { bot_id: bot.clone(), label: None });
                self.model.set_status(tf("Saved a checkpoint for {bot}", &[("bot", &bot)]));
            }
            Cmd::Stash => self.stash_current(window, cx),
            Cmd::Diagnostics => self.open_diagnostics(cx),
            Cmd::Model => self.toggle_model_picker(window, cx),
            Cmd::Mode => self.cycle_permission_mode(cx),
            Cmd::Hit { bot, seq } => {
                self.select_bot(bot.clone(), window, cx);
                self.pending_jump = Some((bot, seq));
                self.try_jump();
            }
        }
        cx.notify();
    }

    fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.model.selected.is_none() {
            return;
        }
        self.find_open = true;
        self.find_input.update(cx, |s, cx| s.focus(window, cx));
        self.find_update(cx);
    }

    fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_open = false;
        self.find_hits.clear();
        self.prompt.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    /// 打った語を含む行を探し、いちばん新しい当たりを見せる
    fn find_update(&mut self, cx: &mut Context<Self>) {
        let q = self.find_input.read(cx).value().to_lowercase();
        let text = |seq: u64| self.model.entry(seq).map(|e| e.payload["text"].as_str().unwrap_or("").to_lowercase()).unwrap_or_default();
        self.find_hits = if q.trim().is_empty() {
            vec![]
        } else {
            self.rows
                .iter()
                .enumerate()
                .filter(|(_, r)| match r {
                    Row::Entry(seq) => text(*seq).contains(&q),
                    Row::Group { seqs, .. } => seqs.iter().any(|s| text(*s).contains(&q)),
                })
                .map(|(ix, _)| ix)
                .collect()
        };
        self.find_cur = self.find_hits.len().saturating_sub(1);
        if let Some(&ix) = self.find_hits.get(self.find_cur) {
            self.list.scroll_to_reveal_item(ix);
        }
        cx.notify();
    }

    /// 次（dir = 1）か前（-1）の当たりへ。端まで行ったら反対の端に戻る
    fn find_step(&mut self, dir: isize, cx: &mut Context<Self>) {
        let n = self.find_hits.len();
        if n == 0 {
            return;
        }
        self.find_cur = (self.find_cur as isize - dir).rem_euclid(n as isize) as usize;
        self.list.scroll_to_reveal_item(self.find_hits[self.find_cur]);
        cx.notify();
    }

    /// 全 Bot の出来事のページを開く。開いた時点までを既読にする
    fn open_activity(&mut self, cx: &mut Context<Self>) {
        self.activity_page = true;
        self.inbox = false;
        self.usage_page = false;
        self.tasks_page = false;
        self.app_settings = false;
        self.review = None;
        self.settings = None;
        self.action = None;
        self.send(TuiToDaemon::GetActivity { limit: ACTIVITY_LIMIT });
        self.mark_activity_seen();
        cx.notify();
    }

    fn mark_activity_seen(&mut self) {
        let newest = self.activity.first().map_or(0, |e| e.at);
        if newest > self.activity_seen {
            self.activity_seen = newest;
            let _ = botness_client::save_setting("activity_seen", &newest.to_string());
        }
    }

    /// 未読の出来事の数（Bot の返答と受信箱の項目だけ数える）
    fn activity_unread(&self) -> usize {
        self.activity.iter().filter(|e| e.at > self.activity_seen && (e.kind == "replied" || e.kind.starts_with("item:"))).count()
    }

    /// 見た後に Bot が返答した（Orca の未読の作業場所と同じく、サイドバーで名前を太くして印を付ける）
    pub(super) fn bot_unread(&self, id: &str) -> bool {
        unseen_reply(&self.activity, id, self.bot_seen.get(id).copied(), self.activity_seen).is_some()
    }

    /// 会話を出している全ペインの Bot の返答を既読にする。ウィンドウが前に出ているときだけ
    fn mark_shown_bots_seen(&mut self, window: &Window) {
        let conversation =
            !(self.app_settings || self.inbox || self.usage_page || self.activity_page || self.tasks_page || self.settings.is_some() || self.review.is_some());
        if !window.is_window_active() || !conversation {
            return;
        }
        for id in self.visible_bot_ids() {
            self.mark_bot_read(&id);
        }
    }

    /// Bot の返答を既読にする（会話を出したときと、サイドバーの右クリックの「既読にする」）
    pub(super) fn mark_bot_read(&mut self, id: &str) {
        if let Some(at) = unseen_reply(&self.activity, id, self.bot_seen.get(id).copied(), self.activity_seen) {
            self.bot_seen.insert(id.to_string(), at);
            if let Ok(j) = serde_json::to_string(&self.bot_seen) {
                let _ = botness_client::save_setting("bot_seen", &j);
            }
        }
    }

    /// 使用量のページを開く
    fn open_usage(&mut self, cx: &mut Context<Self>) {
        self.usage_page = true;
        self.inbox = false;
        self.activity_page = false;
        self.tasks_page = false;
        self.app_settings = false;
        self.review = None;
        self.settings = None;
        self.action = None;
        self.send(crate::model::usage_request());
        cx.notify();
    }

    /// 共有タスクの一覧のページを開く
    fn open_tasks(&mut self, cx: &mut Context<Self>) {
        self.tasks_page = true;
        self.usage_page = false;
        self.inbox = false;
        self.activity_page = false;
        self.app_settings = false;
        self.review = None;
        self.settings = None;
        self.action = None;
        cx.notify();
    }

    fn toggle(&mut self, key: String, cx: &mut Context<Self>) {
        self.toggled.insert(key.clone(), std::time::Instant::now());
        if !self.expanded.remove(&key) {
            self.expanded.insert(key);
        }
        let n = self.rows.len();
        self.list.splice(0..n, n);
        cx.notify();
    }

    /// key を切り替えたばかりなら、その時刻（アニメーションの id に入れて、押すたびに最初から動かす）
    fn just_toggled(&self, key: &str) -> Option<std::time::Instant> {
        self.toggled.get(key).copied().filter(|t| t.elapsed() < MORPH)
    }

    /// 開閉の矢印。closed の向きから turn 回転（1 で 1 周）した向きが開いた状態。押した直後は向きを補間して回す
    fn chevron(&self, key: &str, open: bool, closed: IconName, turn: f32, color: Hsla) -> AnyElement {
        let (from, to) = if open { (0., turn) } else { (turn, 0.) };
        let icon = ico(closed, color);
        match self.just_toggled(key) {
            Some(at) => icon
                .with_animation(SharedString::from(format!("chev-{key}-{at:?}")), Animation::new(MORPH).with_easing(ease_out_quint()), move |i, t| {
                    i.transform(Transformation::rotate(percentage(from + (to - from) * t)))
                })
                .into_any_element(),
            None => icon.transform(Transformation::rotate(percentage(to))).into_any_element(),
        }
    }

    /// 開いた中身。開いた直後は高さを伸ばしながら現れ、下の行もそれに合わせて動く
    fn appear(&self, key: &str, el: impl IntoElement + 'static) -> AnyElement {
        match self.just_toggled(key) {
            Some(at) => self.grow(SharedString::from(format!("appear-{key}-{at:?}")), key, el),
            None => el.into_any_element(),
        }
    }

    /// 高さを 0 から中身の高さまで伸ばしながら出す（周りの要素も一緒に動く）。
    /// 中身の高さは描くたびに key で覚え、伸ばしている間は覚えた高さを目標にする（初めてのときは仮の高さから 1 フレームで直る）
    fn grow(&self, id: SharedString, key: &str, el: impl IntoElement + 'static) -> AnyElement {
        let h = self.heights.borrow().get(key).copied().unwrap_or(GROW_GUESS);
        let (cache, k) = (self.heights.clone(), key.to_string());
        let inner =
            div().flex_none().relative().child(el).child(
                canvas(move |b, _, _| _ = cache.borrow_mut().insert(k, f32::from(b.size.height)), |_, _, _, _| {}).absolute().top_0().left_0().size_full(),
            );
        div()
            .flex_none()
            .overflow_hidden()
            .child(inner)
            .with_animation(id, Animation::new(MORPH).with_easing(ease_out_quint()), move |d, t| d.max_h(px(h * t)).opacity(t))
            .into_any_element()
    }

    // ------------------------------------------------------------------
    // サイドバー
    // ------------------------------------------------------------------

    /// 共有タスクの一覧で行を押したとき。中身を取りに行って行の下に開く。同じ行をもう一度押したら閉じる
    fn pick_task(&mut self, id: String, cx: &mut Context<Self>) {
        if self.task_preview.as_ref() == Some(&id) {
            self.task_preview = None;
        } else {
            self.task_preview = Some(id.clone());
            self.task_detail = None;
            self.send(TuiToDaemon::GetSharedTask { task_id: id });
        }
        cx.notify();
    }
}

impl Render for BotnessApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.mark_shown_bots_seen(window);
        // 自動で選ばれた場合も含め、入力欄の placeholder を選択中の Bot に合わせる
        // 開閉の途中は会話の行の高さが毎フレーム変わる。一覧は行の高さを覚えて描くので、その間は測り直させる
        if self.toggled.values().any(|t| t.elapsed() < MORPH + Duration::from_millis(60)) {
            let n = self.rows.len();
            self.list.splice(0..n, n);
            for p in self.extra_panes.values_mut() {
                let sn = p.rows.len();
                p.list.splice(0..sn, sn);
            }
        }
        if self.placeholder_for != self.model.selected {
            self.placeholder_for = self.model.selected.clone();
            let text = match &self.placeholder_for {
                Some(id) => tf("Message {id}", &[("id", &id)]),
                None => t("Message a bot").into(),
            };
            self.prompt.update(cx, |s, cx| s.set_placeholder(text, window, cx));
        }
        let column: AnyElement = match &self.review {
            _ if self.app_settings => h_flex()
                .size_full()
                .justify_center()
                .child(div().h_full().w_full().max_w(px(COLUMN)).min_w_0().child(self.render_app_settings(window, cx)))
                .into_any_element(),
            Some(r) => h_flex()
                .size_full()
                .justify_center()
                .child(div().h_full().w_full().max_w(px(COLUMN + 120.)).min_w_0().child(self.render_review(r, cx)))
                .into_any_element(),
            _ if self.activity_page => h_flex()
                .size_full()
                .justify_center()
                .child(div().h_full().w_full().max_w(px(COLUMN)).min_w_0().child(self.render_activity_page(cx)))
                .into_any_element(),
            _ if self.inbox => h_flex()
                .size_full()
                .justify_center()
                .child(div().h_full().w_full().max_w(px(COLUMN)).min_w_0().child(self.render_inbox(window, cx)))
                .into_any_element(),
            _ if self.usage_page => {
                h_flex().size_full().justify_center().child(div().h_full().w_full().max_w(px(COLUMN)).min_w_0().child(self.render_usage(cx))).into_any_element()
            }
            _ if self.tasks_page => h_flex()
                .size_full()
                .justify_center()
                .child(div().h_full().w_full().max_w(px(COLUMN)).min_w_0().child(self.render_tasks_page(window, cx)))
                .into_any_element(),
            None if self.settings.is_some() => {
                let bot = self.settings.clone().unwrap_or_default();
                h_flex()
                    .size_full()
                    .justify_center()
                    .child(div().h_full().w_full().max_w(px(COLUMN)).min_w_0().child(self.render_settings(&bot, window, cx)))
                    .into_any_element()
            }
            None => {
                let view = window.viewport_size();
                let wide = f32::from(view.width) >= WS_MIN_WINDOW;
                let sel = self.model.selected_bot().map(|b| b.bot_id.clone());
                // 境目は上端の帯の中でもつかむ場所にしない（occlude）
                let handle = div().id("panel-resize").occlude().absolute().left(px(-3.)).top_0().h_full().w(px(6.)).cursor_col_resize().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.drag = Some(Drag::Panel);
                        cx.stop_propagation();
                    }),
                );
                let panel_w = self.ws_width;
                let side = self.diff_pane.as_ref().filter(|p| wide && sel.as_ref() == Some(&p.bot_id)).map(|p| {
                    let tabs = h_flex().h(px(SIDE_TOP)).flex_none().pl_2().pr_3().items_center().child(
                        h_flex()
                            .h(px(24.))
                            .pl(px(6.))
                            .pr_2()
                            .rounded(px(6.))
                            .items_center()
                            .text_xs()
                            .bg(gpui::white().opacity(0.04))
                            .text_color(c(pal::TEXT))
                            .child(Icon::from(Ico::FileDiff).size_3().mr(px(4.)))
                            .child(t("Changes")),
                    );
                    v_flex()
                        .w(px(panel_w))
                        .h_full()
                        .flex_none()
                        .relative()
                        .bg(c(pal::SIDEBAR))
                        .border_l_1()
                        .border_color(c(pal::LINE))
                        .child(tabs)
                        .child(div().flex_1().min_h_0().child(self.render_diff_pane(p, cx)))
                        .child(handle)
                        .into_any_element()
                });
                let main_area = self.render_split_workspace(OWN_TITLEBAR && side.is_none(), window, cx);
                h_flex().size_full().child(div().flex_1().min_w_0().h_full().child(main_area)).children(side).into_any_element()
            }
        };
        // 画面を切り替えたら、新しい中身を浮かび上がらせる（複数ペイン分割中のフォーカス移動では画面全体を揺らさない）
        let page = if self.app_settings {
            "settings".to_string()
        } else if self.review.is_some() {
            "review".into()
        } else if self.activity_page {
            "activity".into()
        } else if self.inbox {
            "inbox".into()
        } else if self.usage_page {
            "usage".into()
        } else if self.tasks_page {
            "tasks".into()
        } else if self.settings.is_some() {
            format!("bot-settings-{}", self.settings.clone().unwrap_or_default())
        } else if self.is_split() {
            "split-workspace".into()
        } else {
            format!("bot-{}", self.model.selected.clone().unwrap_or_default())
        };
        let on_overlay_page =
            self.app_settings || self.review.is_some() || self.activity_page || self.inbox || self.usage_page || self.tasks_page || self.settings.is_some();
        let overlay_preview = (on_overlay_page && cx.has_active_drag()).then(|| self.render_overlay_page_drop_preview(cx)).flatten();
        let column = div()
            .size_full()
            .relative()
            .when(on_overlay_page, |d| {
                d.on_drag_move(cx.listener(|this, ev: &DragMoveEvent<DragBot>, _, cx| {
                    let inside = ev.bounds.contains(&ev.event.position);
                    let next = inside.then(|| {
                        let drag = ev.drag(cx);
                        (drag.label.clone(), drag.color_id.clone(), drag.color.clone(), drag.icon.clone())
                    });
                    if this.overlay_drop_hover != next {
                        this.overlay_drop_hover = next;
                        cx.notify();
                    }
                }))
                .on_drop(cx.listener(|this, drag: &DragBot, window, cx| this.on_overlay_page_drop_bot(drag, window, cx)))
            })
            .child(column)
            .children(overlay_preview)
            .with_animation(SharedString::from(format!("page-{page}")), Animation::new(MORPH).with_easing(ease_out_quint()), |d, t| {
                d.opacity(t).relative().top(px(6. * (1. - t)))
            })
            .into_any_element();
        // サイドバーで選んだ Bot が変わったら、背景を前の行から滑らせる
        // 位置はワーカーグループの見出しを含めた並びで数える
        let rows = crate::model::side_rows(&self.model.bots, &self.collapsed_groups);
        let sel_ix = crate::model::side_selected(&rows, &self.model.bots, self.model.selected.as_deref());
        if sel_ix != self.sel_ix {
            self.sel_from = Some((self.sel_ix, std::time::Instant::now()));
            self.sel_ix = sel_ix;
        }
        v_flex()
            .size_full()
            .bg(c(pal::BG))
            .text_color(c(pal::TEXT))
            .relative()
            // つかむ場所は一番奥に置き、帯の中の押せる要素は occlude で手前に重ねる
            .when(OWN_TITLEBAR, |d| d.child(titlebar_drag(window)))
            .child(h_flex().flex_1().min_h_0().w_full().child(self.render_sidebar(cx)).child(div().flex_1().h_full().min_w_0().child(column)))
            .child(self.render_status_bar(cx))
            .when(OWN_TITLEBAR, |d| d.child(caption_buttons(window)))
            // 右の欄の幅・端末の高さ・任意の分割境界を、ドラッグに合わせて変える
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                let Some(drag) = this.drag else { return };
                if ev.pressed_button != Some(MouseButton::Left) {
                    this.drag = None;
                    return;
                }
                let view = window.viewport_size();
                match drag {
                    Drag::Panel => this.ws_width = (f32::from(view.width) - f32::from(ev.position.x)).clamp(320., 960.),
                    Drag::Term => {
                        this.term_height = (f32::from(view.height) - STATUS_BAR_H - f32::from(ev.position.y)).clamp(120., f32::from(view.height) * 0.7)
                    }
                    Drag::Split(split_id) => {
                        let bounds = this.split_bounds.borrow().get(&split_id).copied();
                        if let (Some(b), Some(axis)) = (bounds, this.pane_tree.axis_of(split_id)) {
                            let ratio = match axis {
                                SplitAxis::Horizontal => (f32::from(ev.position.x - b.origin.x)) / f32::from(b.size.width).max(1.),
                                SplitAxis::Vertical => (f32::from(ev.position.y - b.origin.y)) / f32::from(b.size.height).max(1.),
                            };
                            this.pane_tree.set_ratio(split_id, ratio);
                        }
                    }
                }
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.drop_preview.take().is_some()
                        || this.root_drop_preview.take().is_some()
                        || this.dragging_pane.take().is_some()
                        || this.sidebar_drop_hover
                        || this.overlay_drop_hover.take().is_some()
                    {
                        this.sidebar_drop_hover = false;
                        cx.notify();
                    }
                    // ドラッグで変えた大きさは、次に開いたときも使う
                    if let Some(drag) = this.drag.take() {
                        match drag {
                            Drag::Split(_) => this.save_split_layout(),
                            _ => {
                                let _ = botness_client::save_setting("panel_width", &this.ws_width.to_string());
                                let _ = botness_client::save_setting("term_height", &this.term_height.to_string());
                            }
                        }
                    }
                }),
            )
            .children(self.palette_open.then(|| self.render_palette(cx)))
            .children(self.repo_modal.open.then(|| self.render_repo_modal(cx)))
            .children(self.new_bot_modal.open.then(|| self.render_new_bot_modal(cx)))
            .children(self.remove_replicas_modal.open.then(|| self.render_remove_replicas_modal(cx)))
            // キーボードの操作（割り当ては keys.rs）
            .key_context("BotnessApp")
            .track_focus(&self.focus)
            .on_action(cx.listener(
                |this, _: &crate::keys::CommandPalette, window, cx| {
                    if this.palette_open {
                        this.close_palette(window, cx)
                    } else {
                        this.open_palette(window, cx)
                    }
                },
            ))
            .on_action(cx.listener(|this, _: &Escape, window, cx| {
                if this.palette_open || this.repo_modal.open || this.new_bot_modal.open || this.remove_replicas_modal.open {
                    return;
                }
                if this.app_settings
                    || this.inbox
                    || this.usage_page
                    || this.activity_page
                    || this.tasks_page
                    || this.settings.is_some()
                    || this.review.is_some()
                {
                    this.clear_overlay_pages();
                    this.saving = false;
                    this.action = None;
                    this.focus_pane_target_safe(window, cx);
                    cx.notify();
                }
            }))
            .on_action(cx.listener(|this, _: &crate::keys::FindInConversation, window, cx| this.open_find(window, cx)))
            .on_action(cx.listener(|this, _: &crate::keys::OpenEvents, _, cx| this.open_activity(cx)))
            .on_action(cx.listener(|this, _: &crate::keys::OpenInbox, _, cx| this.open_inbox(cx)))
            .on_action(cx.listener(|this, _: &crate::keys::ToggleTerminal, window, cx| this.toggle_term(window, cx)))
            .on_action(cx.listener(|this, _: &crate::keys::NewTerminal, window, cx| this.new_term(window, cx)))
            .on_action(cx.listener(|this, _: &crate::keys::ToggleWorkspace, _, cx| this.toggle_ws(cx)))
            .on_action(cx.listener(|this, _: &crate::keys::NextBot, window, cx| this.step_bot(1, window, cx)))
            .on_action(cx.listener(|this, _: &crate::keys::PrevBot, window, cx| this.step_bot(-1, window, cx)))
            .on_action(cx.listener(|this, a: &crate::keys::JumpToBot, window, cx| this.jump_bot(a.0, window, cx)))
            .on_action(cx.listener(|this, _: &crate::keys::SwitchModel, window, cx| this.toggle_model_picker(window, cx)))
            .on_action(cx.listener(|this, _: &crate::keys::CycleMode, _, cx| this.cycle_permission_mode(cx)))
            .on_action(cx.listener(|this, _: &crate::keys::SplitRight, window, cx| {
                let next = this.pick_default_split_bot();
                this.split_pane(this.active_pane, SplitAxis::Horizontal, next, window, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::keys::SplitDown, window, cx| {
                let next = this.pick_default_split_bot();
                this.split_pane(this.active_pane, SplitAxis::Vertical, next, window, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::keys::ClosePane, window, cx| {
                this.close_pane(this.active_pane, window, cx);
            }))
            .on_action(cx.listener(|this, _: &crate::keys::NextPane, window, cx| this.cycle_pane(1, window, cx)))
            .on_action(cx.listener(|this, _: &crate::keys::PrevPane, window, cx| this.cycle_pane(-1, window, cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::{bot_color, c, first_line, fmt_secs, initials, note_summary, split_answer, split_context};

    #[test]
    fn durations_and_first_lines_read_naturally() {
        assert_eq!((fmt_secs(45), fmt_secs(185), fmt_secs(7_800)), ("45s".into(), "3m 05s".into(), "2h 10m".into()));
        // 出来事の依頼の行は、前に付いた共有コンテキストの更新と [shared_task …] の行を飛ばす
        let prompt = "[shared_context updates]\n#1 @qa fact: done\n\n[shared_task t-1]\nscope: game: kana\nbuild it";
        assert_eq!(first_line(&split_context(prompt, None).1), "game: kana");
        assert_eq!(first_line("\n  plain  \n"), "plain");
        // botness の注記は、要約した範囲やコンテキストの使用率を人の言葉にする
        assert_eq!(note_summary("[condensed turns 1..56 (seq 1..117); originals via read_history(seq)]\nsum"), "Condensed turns 1–56 into a summary");
        assert_eq!(note_summary("[context] Your context is about 51k of 200k tokens (25%). Condense now."), "Context is 25% full; asked to condense old turns");
        assert_eq!(note_summary("The human approved the approval step \"ship arcade\" (t-1) in your workflow."), "You approved the step \"ship arcade\"");
    }

    #[test]
    fn marks_point_at_human_messages_with_the_reply_after_them() {
        use super::{gist, human_marks, Mark};
        use serde_json::json;
        let e = |seq: u64, role: &str, payload: serde_json::Value| botness_protocol::TimelineEntry {
            seq,
            turn: 1,
            role: role.into(),
            payload,
            lifecycle: json!("Active"),
            created_at: 0,
        };
        let call = |id: &str| json!([{"id": id, "name": "bash", "arguments": "{}"}]);
        let tl = vec![
            e(1, "user", json!({"source": "user", "text": "[shared_context updates]\n#1 @qa fact: x\n\n## ゲームを4本作って\n- 日本語で"})),
            e(2, "assistant", json!({"text": "まず調べます", "tool_calls": call("c1")})),
            e(3, "tool_result", json!({"tool_call_id": "c1", "content": "ok"})),
            e(4, "assistant", json!({"text": "**4本**を手配しました。\n\n| a | b |"})),
            // Bot への依頼は目印にせず、その後の作業で前の発言の返答を上書きしない
            e(5, "user", json!({"source": "shared_task", "text": "[shared_task t-1]\nscope: build"})),
            e(6, "assistant", json!({"text": "built"})),
            e(7, "user", json!({"source": "answer", "text": "The human answered your question \"色\" (item-1a): 琥珀"})),
            e(8, "assistant", json!({"text": "", "tool_calls": call("c2")})),
            // 本文の無い発言と要約は目印にしない
            e(9, "user", json!({"source": "user", "text": "  "})),
            e(10, "user", json!({"source": "user", "text": "[condensed turns 1..2]\nsum", "after_seq": 3})),
            e(11, "user", json!({"source": "user", "text": "直して"})),
            e(12, "assistant", json!({"text": "見ます", "tool_calls": call("c3")})),
        ];
        let mut m = crate::model::Model::new();
        m.timelines.insert("b".into(), tl.clone());
        let mark = |row, said: &str, reply: &str| Mark { row, said: said.into(), reply: reply.into() };
        assert_eq!(
            human_marks(&m.rows_for("b"), &tl),
            vec![
                mark(0, "ゲームを4本作って 日本語で", "4本を手配しました。 | a | b |"),
                // ツールの呼び出しで終わった作業に文が無ければ、返答は空
                mark(4, "琥珀", ""),
                // 返答がまだ無ければ、作業の最初の文
                mark(8, "直して", "見ます"),
            ]
        );
        // 全角は 2、半角は 1 と数えて切る
        assert_eq!(gist(&"あ".repeat(60), 105), format!("{}…", "あ".repeat(52)));
        assert_eq!(gist(&"a".repeat(60), 105), "a".repeat(60));
        assert_eq!(gist(&format!("{}あい", "a".repeat(102)), 105), format!("{}あ…", "a".repeat(102)));
    }

    #[test]
    fn arrows_walk_through_sent_messages_without_eating_a_draft() {
        use super::recall;
        let h = ["a".to_string(), "b".into(), "c".into()];
        // 空なら ↑ で最後、そこから ↑ で前へ。最初より前は無い
        assert_eq!(recall(&h, "", true).as_deref(), Some("c"));
        assert_eq!(recall(&h, "c", true).as_deref(), Some("b"));
        assert_eq!(recall(&h, "a", true), None);
        // ↓ で後へ。最後の次は空に戻る
        assert_eq!(recall(&h, "b", false).as_deref(), Some("c"));
        assert_eq!(recall(&h, "c", false).as_deref(), Some(""));
        // 書きかけの文と、空の ↓ はそのまま
        assert_eq!(recall(&h, "draft", true), None);
        assert_eq!(recall(&h, "", false), None);
        assert_eq!(recall(&[], "", true), None);
    }

    #[test]
    fn a_bot_is_unread_after_a_reply_newer_than_what_was_seen() {
        use super::unseen_reply;
        let ev = |at: i64, bot: &str, kind: &str| botness_protocol::ActivityEvent {
            at,
            bot_id: bot.into(),
            kind: kind.into(),
            title: String::new(),
            text: String::new(),
            item_id: None,
            seq: None,
        };
        let events = vec![ev(30, "a", "woke:schedule"), ev(20, "a", "replied"), ev(10, "a", "replied"), ev(25, "b", "replied")];
        // 見た後の返答があれば、その時刻（返答以外の出来事は数えない）
        assert_eq!(unseen_reply(&events, "a", Some(15), 0), Some(20));
        assert_eq!(unseen_reply(&events, "a", Some(20), 0), None);
        // 見た記録の無い Bot は fallback（出来事のページを見た時刻）まで見たことにする
        assert_eq!(unseen_reply(&events, "b", None, 25), None);
        assert_eq!(unseen_reply(&events, "b", None, 24), Some(25));
        assert_eq!(unseen_reply(&events, "c", None, 0), None);
    }

    #[test]
    fn prepending_older_rows_is_told_apart_from_other_changes() {
        use super::prepended;
        use crate::model::Row;
        let g = |s: &[u64]| Row::Group { seqs: s.to_vec(), live: false };
        let old = vec![g(&[5, 6]), Row::Entry(7), g(&[8])];
        // 前に 2 行足した
        assert_eq!(prepended(&old, &[Row::Entry(3), g(&[4]), g(&[5, 6]), Row::Entry(7), g(&[8])]), Some(2));
        // 前の作業が先頭のまとまりに入った（先頭の行が変わり、行の数は増えないこともある）
        assert_eq!(prepended(&old, &[g(&[4, 5, 6]), Row::Entry(7), g(&[8])]), Some(0));
        assert_eq!(prepended(&old, &[Row::Entry(2), g(&[4, 5, 6]), Row::Entry(7), g(&[8])]), Some(1));
        // 末尾に足した・同じ・初めて読んだときは、足しただけではない
        assert_eq!(prepended(&old, &[g(&[5, 6]), Row::Entry(7), g(&[8, 9])]), None);
        assert_eq!(prepended(&old, &old), None);
        assert_eq!(prepended(&[], &old), None);
    }

    #[test]
    fn search_hits_land_on_the_row_that_holds_them() {
        use super::{row_of, typed_part};
        use crate::model::Row;
        let rows = vec![Row::Entry(1), Row::Group { seqs: vec![2, 5], live: false }, Row::Entry(9), Row::Group { seqs: vec![], live: true }];
        // 行に出る記録はその行、ツールの結果（3）などはその前の行
        assert_eq!((row_of(&rows, 1), row_of(&rows, 5), row_of(&rows, 3), row_of(&rows, 12)), (Some(0), Some(1), Some(1), Some(2)));
        assert_eq!(row_of(&rows[1..], 1), None);
        // 添えたファイルの中身は、人が書いた部分に入れない
        assert_eq!(typed_part("見て @a.rs\n\n<attached_file path=\"/workspace/a.rs\">\nfn a() {}\n</attached_file>"), "見て @a.rs");
        assert_eq!(typed_part("plain"), "plain");
    }

    #[test]
    fn model_picker_keeps_the_current_and_recent_models_first() {
        use super::pick_models;
        let recent = vec!["or/claude".to_string(), "m2".into()];
        let fetched = vec!["m1".to_string(), "m2".into(), "m2-flash".into()];
        assert_eq!(pick_models("m1", &recent, &fetched, ""), vec!["m1", "or/claude", "m2", "m2-flash"]);
        // 絞り込みは大文字小文字を区別しない。打った名前そのものが先頭（Enter でそれを選ぶ）
        assert_eq!(pick_models("m1", &recent, &fetched, "FLASH"), vec!["m2-flash"]);
        assert_eq!(pick_models("m2-flash", &recent, &fetched, "m2"), vec!["m2", "m2-flash"]);
        assert!(pick_models("", &[], &[], "x").is_empty());
    }

    #[test]
    fn edited_files_count_successful_writes_in_order() {
        use super::edited_files;
        use serde_json::json;
        let calls = vec![
            json!({"id": "1", "name": "fs_write", "arguments": {"path": "/workspace/b.js", "content": "x"}}),
            json!({"id": "2", "name": "fs_read", "arguments": {"path": "/workspace/a.js"}}),
            // 引数が JSON の文字列のまま残っている呼び出しも読む
            json!({"id": "3", "name": "fs_edit", "arguments": "{\"path\": \"/workspace/a.js\"}"}),
            json!({"id": "4", "name": "fs_edit", "arguments": {"path": "/workspace/b.js"}}),
            json!({"id": "5", "name": "fs_edit", "arguments": {"path": "/workspace/c.js"}}),
        ];
        // 失敗した呼び出し（5）は数えない
        assert_eq!(edited_files(&calls, |id| id == "5"), vec![("/workspace/b.js".to_string(), 2), ("/workspace/a.js".to_string(), 1)]);
        assert!(edited_files(&calls[1..2], |_| false).is_empty());
    }

    #[test]
    fn splits_question_and_answer() {
        assert_eq!(split_answer("The human answered your question \"色\" (item-1a): エメラルド: 濃いめ"), ("色", "エメラルド: 濃いめ"));
        assert_eq!(split_answer("plain"), ("", "plain"));
    }

    #[test]
    fn initials_take_two_letters() {
        assert_eq!(initials("botness"), "BO");
        assert_eq!(initials("bot ness"), "BN");
        assert_eq!(initials("memo-review"), "MR");
        assert_eq!(initials("q"), "Q");
    }

    #[test]
    fn bot_color_uses_hex_or_a_stable_palette_pick() {
        assert_eq!(bot_color("x", Some("#112233")), c(0x112233));
        assert_eq!(bot_color("x", Some("nope")), bot_color("x", None), "bad hex falls back");
        assert_eq!(bot_color("backend", None), bot_color("backend", None));
    }

    #[test]
    fn split_context_uses_recorded_length_even_with_blank_lines_inside() {
        let ctx = "[shared_context updates]\n#1 @qa fact: line\n\nmore of the same entry\n\n";
        let text = format!("{ctx}hello\n\nworld");
        let (c, body) = split_context(&text, Some(ctx.len() as u64));
        assert_eq!(c.as_deref(), Some("#1 @qa fact: line\n\nmore of the same entry"));
        assert_eq!(body, "hello\n\nworld");
        // 長さの無い古い記録は最後の空行で分ける
        let (c, body) = split_context(&format!("{ctx}hello"), None);
        assert_eq!((c.as_deref(), body.as_str()), (Some("#1 @qa fact: line\n\nmore of the same entry"), "hello"));
        assert_eq!(split_context("plain", None), (None, "plain".to_string()));
    }
}
