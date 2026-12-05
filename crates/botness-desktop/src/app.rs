//! メイン画面。左のサイドバー（あなた待ち・Bot・共有タスク）と、右の会話の列（タイムライン、
//! 判断待ちの帯、入力欄）の 2 列。差し色の琥珀は「人間の判断待ち」にだけ使う。

use crate::bridge::Incoming;
use crate::i18n::{t, tf};
use crate::model::{usage_by, Conn, Model, Row, UsageSum};
use crate::settings;
use botness_client::{parse_diff, request_id, short, superseded_reason, DiffLine};
use botness_protocol::{BotItemSummary, BotStatus, DaemonToTui, DiffLineComment, ItemDecision, TimelineEntry, TuiToDaemon};
use futures::StreamExt;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::input::{Enter, Escape, IndentInline, Input, InputEvent, InputState, MoveDown, MoveUp, RopeExt};
use gpui_component::scroll::ScrollableElement;
use gpui_component::select::{SearchableVec, Select, SelectEvent, SelectState};
use gpui_component::text::{TextView, TextViewStyle};
use gpui_component::{Icon, IconName};
use crate::assets::Ico;
use gpui_component::{h_flex, v_flex, ActiveTheme};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::time::Duration;
use tokio::sync::mpsc::UnboundedSender;

/// 色。地はグラファイト、文字は陶器色、琥珀は判断待ちだけ
pub mod pal {
    pub const BG: u32 = 0x000000;
    pub const SIDEBAR: u32 = 0x0F0F0F;
    pub const SURFACE: u32 = 0x1C1C1C;
    pub const HOVER: u32 = 0x171717;
    pub const LINE: u32 = 0x232323;
    pub const TEXT: u32 = 0xF5F5F5;
    pub const MUTED: u32 = 0xA3A3A3;
    pub const FAINT: u32 = 0x737373;
    pub const AMBER: u32 = 0xE2A54A;
    pub const AMBER_BG: u32 = 0x1C170E;
    pub const ROSE: u32 = 0xD7727C;
    pub const ADD_BG: u32 = 0x0F1D13;
    pub const DEL_BG: u32 = 0x221316;
    /// 差分の追加行数（削除は ROSE）
    pub const GREEN: u32 = 0x8FBF8A;
}

pub fn c(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// 本文の列の最大幅（1 行が長くなりすぎないように）
const COLUMN: f32 = 820.;
/// 通し番号の溝と間隔の幅。見出し・判断の帯・入力欄を本文の左端にそろえる
const GUTTER: f32 = 44.;
/// 本文の列（最大 COLUMN 幅）を中央に置く。子の幅が決まるので長い文も折り返す
fn centered(child: impl IntoElement) -> Div {
    h_flex().w_full().justify_center().child(div().w_full().max_w(px(COLUMN)).min_w_0().child(child))
}

/// ツールの出力を開いたときに見せる最大行数
const OUTPUT_LINES: usize = 400;

/// 差分の欄の幅
const DIFF_WIDTH: f32 = 560.;
/// 差分の欄で 1 ファイルに出す最大の行数
const DIFF_FILE_LINES: usize = 400;
/// サイドバーの下の共有タスクの欄の最大の高さ（超えた分は中でスクロール）
const DOCK_MAX_HEIGHT: f32 = 420.;
/// 処理中の表示で「何も届いていない」と出すまでの秒数
const QUIET_SECS: u64 = 20;
/// 右上の操作ボタンの位置と、その下に右の欄を始める高さ
const TOOLBAR_TOP: f32 = 12.;
/// 全 Bot の出来事を取る件数
const ACTIVITY_LIMIT: u32 = 150;
/// Workspace のカード（T3 Code の詳細の欄）の幅、右と上の間、会話の列との間
const DETAILS_W: f32 = 280.;
const DETAILS_GAP: f32 = 12.;
const DETAILS_CLEARANCE: f32 = 32.;
/// Workspace 欄の行の高さ（T3 Code の h-8）
const WS_ROW: f32 = 32.;
const SIDE_TOP: f32 = 52.;
/// ワークスペース欄のカードの周りの余白
const WS_MARGIN: f32 = 16.;
const WS_REFRESH_SECS: u64 = 8;
/// これより狭い窓ではワークスペース欄を出さない（会話の列を狭めないため）
const WS_MIN_WINDOW: f32 = 1100.;

/// ストリーム出力のうち持っておく末尾の行数
const LIVE_KEEP_LINES: usize = 200;
/// 開閉の矢印の回転と、開いた中身が現れるまでの時間
const MORPH: Duration = Duration::from_millis(220);
/// サイドバーの Bot の行の高さ（選んだ行の背景を行の番号から置くので揃える）
const BOT_ROW: f32 = 32.;
/// 伸ばしながら出す中身の高さが分からないときの仮の値
const GROW_GUESS: f32 = 240.;
/// 端末の文字の大きさ・行の高さ・枠の高さ・内側の余白・遡れる行数
const TERM_FONT: f32 = 13.;
const TERM_LINE: f32 = 18.;
const TERM_HEIGHT: f32 = 300.;
const TERM_PAD: f32 = 16.;
const TERM_SCROLLBACK: usize = 2000;

/// ドラッグで大きさを変えている境目
#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    Panel,
    Term,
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
    /// 前のフレームで描いた枠。ここから桁数と行数を出す
    bounds: std::rc::Rc<std::cell::Cell<Bounds<Pixels>>>,
    exited: bool,
}

pub struct WsView {
    pub bot_id: String,
    pub host_root: String,
    pub repos: Vec<botness_protocol::RepoStatus>,
    pub artifacts_root: String,
    pub artifacts: Vec<botness_protocol::ArtifactDir>,
    pub subagents: Vec<botness_protocol::SubagentRun>,
    /// Bot の作業場所（/focuson で変わる）
    pub focus: String,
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
    review: Option<Review>,
    /// bot.toml を編集中の Bot と、保存の返事待ちか
    settings: Option<String>,
    saving: bool,
    settings_input: Entity<InputState>,
    /// 全体の設定画面の config.toml 欄
    global_input: Entity<InputState>,
    /// 全体の設定画面で config.toml を開いている
    app_config: bool,
    /// 会話の右にワークスペース欄を出している
    ws_open: bool,
    /// Workspace 欄を閉じた時刻。閉じる動きの間だけ描き続ける
    ws_closed_at: Option<std::time::Instant>,
    /// 右の欄の幅と端末の高さ。境目をドラッグして変える（drag はドラッグ中か）
    ws_width: f32,
    term_height: f32,
    drag: Option<Drag>,
    /// 選択中の Bot のワークスペースの状態（最後に受け取ったもの）
    ws: Option<WsView>,
    /// ワークスペース欄の Changes から開いた差分（開いている間はワークスペース欄の代わりに右に出す）
    diff_pane: Option<DiffPane>,
    /// サイドバーで開いた共有タスクのプレビュー（task_id と、受け取った中身）
    task_preview: Option<String>,
    task_detail: Option<botness_protocol::SharedTaskDetail>,
    /// 外を押してプレビューを閉じた時刻と項目。同じ項目の行を押して閉じたときに、続く click で開き直さないため
    task_closed: Option<(String, std::time::Instant)>,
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
    /// 全 Bot の出来事のページを出しているか。activity は最後に受け取った出来事、activity_seen はページを最後に見た時点（これより新しいものが未読）
    activity_page: bool,
    activity: Vec<botness_protocol::ActivityEvent>,
    activity_seen: i64,
    /// コマンドパレット（Ctrl+K）。開いているか、打った語、選んでいる行
    /// 画面全体のフォーカス。何も選んでいないときもキーの割り当てが効くように、一番外の要素に持たせる
    focus: FocusHandle,
    palette_open: bool,
    palette_input: Entity<InputState>,
    palette_sel: usize,
    /// 会話の中の検索（Ctrl+F）。当たった行（list の番号）と、今見ている当たり
    find_open: bool,
    find_input: Entity<InputState>,
    find_hits: Vec<usize>,
    find_cur: usize,
    confirm_delete: Option<String>,
    creating: Option<String>,
    new_bot_input: Entity<InputState>,
    /// Bot が 1 つも無いときに出す最初の設定画面
    setup: Setup,
    /// 出力を全部見せているツール呼び出し（tool_call_id）、開いている思考や要約
    expanded: HashSet<String>,
    /// 開閉を切り替えた時刻。押した直後だけ矢印の回転と中身の現れ方を補間する
    toggled: HashMap<String, std::time::Instant>,
    /// 開いている端末（選んでいる Bot のもの）
    term: Option<TermView>,
    /// 閉じたばかりの端末と閉じた時刻（閉じる動きの間だけ描く）
    term_closing: Option<(TermView, std::time::Instant)>,
    /// サイドバーで選んでいる Bot の行と、前に選んでいた行・切り替えた時刻（背景を滑らせる）
    sel_ix: Option<usize>,
    sel_from: Option<(Option<usize>, std::time::Instant)>,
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
    &[("anthropic", "Anthropic", "claude-sonnet-5-5"), ("openai", "OpenAI", "gpt-5"), ("gemini", "Gemini", ""), ("custom", "OpenAI compatible", "")];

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

/// 12.3k / 1.23M
fn fmt_tokens(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..1_000_000 => format!("{:.1}k", n as f64 / 1e3),
        _ => format!("{:.2}M", n as f64 / 1e6),
    }
}

fn fmt_cost(c: Option<f64>) -> String {
    c.map(|c| format!("${c:.2}")).unwrap_or_default()
}

/// サイドバーに出す一言。値段が分かれば費用、無ければトークン数（入力 + 出力）
fn usage_short(s: &UsageSum) -> String {
    match s.cost {
        Some(_) => fmt_cost(s.cost),
        None => fmt_tokens(s.input + s.output),
    }
}

/// 使用量の表。1 列目は head、残りは呼び出し数・トークン数・費用
fn usage_table(head: &'static str, rows: Vec<(String, UsageSum)>) -> Div {
    let line = |cells: [String; 6], strong: bool| {
        let [name, rest @ ..] = cells;
        h_flex()
            .mx_3()
            .py_1()
            .gap_3()
            .text_sm()
            .border_b_1()
            .border_color(c(pal::LINE))
            .text_color(if strong { c(pal::TEXT) } else { c(pal::MUTED) })
            .child(div().flex_1().min_w_0().truncate().child(name))
            .children(rest.into_iter().map(|v| div().w(px(84.)).flex_none().text_right().child(v)))
    };
    v_flex()
        .child(line([head.into(), t("Calls").into(), t("Input").into(), t("Output").into(), t("Cache read").into(), t("Cost").into()], false).text_xs())
        .children(rows.into_iter().map(|(k, s)| {
            line([k, s.calls.to_string(), fmt_tokens(s.input), fmt_tokens(s.output), fmt_tokens(s.cache_read), fmt_cost(s.cost)], true)
        }))
}

/// 文字だけの控えめなボタン。主操作だけ琥珀で塗る
fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, kind: Kind) -> Stateful<Div> {
    let base = div().id(id).px_3().py_1().rounded(px(6.)).text_sm().cursor_pointer().whitespace_nowrap();
    match kind {
        Kind::Primary => base.bg(c(pal::AMBER)).text_color(c(pal::BG)).font_weight(FontWeight::MEDIUM).hover(|s| s.opacity(0.88)),
        Kind::Quiet => base.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))),
        Kind::Danger => base.text_color(c(pal::ROSE)).hover(|s| s.bg(c(pal::DEL_BG))),
    }
    .child(label.into())
}

/// 状態の印。処理中は回るアイコン、判断待ちは挙手、エラーは警告。待機中と停止中は何も出さない（幅だけ取る）
fn status_dot(id: impl Into<ElementId>, s: BotStatus) -> AnyElement {
    let slot = div().w(px(16.)).flex_none().flex().justify_center();
    match s {
        BotStatus::Running => slot
            .child(Icon::new(IconName::LoaderCircle).size_3p5().text_color(c(pal::MUTED)).with_animation(
                id,
                Animation::new(Duration::from_millis(900)).repeat(),
                |i, t| i.transform(Transformation::rotate(percentage(t))),
            ))
            .into_any_element(),
        BotStatus::WaitingItem => slot.child(ico(Ico::Hand, c(pal::AMBER))).into_any_element(),
        BotStatus::Error => slot.child(ico(IconName::TriangleAlert, c(pal::ROSE))).into_any_element(),
        BotStatus::Idle | BotStatus::Stopped => slot.into_any_element(),
    }
}

fn status_word(s: BotStatus) -> &'static str {
    match s {
        BotStatus::Running => t("Working"),
        BotStatus::WaitingItem => t("Waiting on you"),
        BotStatus::Error => t("Stopped on an error"),
        BotStatus::Idle => t("Idle"),
        BotStatus::Stopped => t("Container stopped"),
    }
}

/// Supersede の理由を人の言葉に
fn cleared_reason(r: &str) -> &'static str {
    match r {
        "re_read" => t("Output cleared from context: the file was read again later"),
        "mutated" => t("Output cleared from context: the file changed afterwards"),
        "ttl_expired" => t("Output trimmed from context after a few turns"),
        "task_completed" => t("Unloaded from context when the task finished"),
        _ => t("Cleared from context"),
    }
}

/// Markdown として描く文（Bot の発言や人の発言）。選択してコピーできる
fn md(id: String, text: &str, window: &mut Window, cx: &mut App) -> TextView {
    let style = TextViewStyle { is_dark: true, highlight_theme: cx.theme().highlight_theme.clone(), ..Default::default() }.paragraph_gap(rems(0.6));
    TextView::markdown(SharedString::from(id), text.to_string(), window, cx).style(style).selectable(true)
}

/// Bot に渡した文を、botness が前に付けた共有コンテキストの更新と、依頼の本文に分ける。
/// context_len は daemon が記録した前置きの長さ。無い古い記録は最後の空行で分ける
/// （更新の中身にも空行があるので、最初の空行では分けられない）
fn split_context(text: &str, context_len: Option<u64>) -> (Option<String>, String) {
    let Some(rest) = text.strip_prefix("[shared_context updates]\n") else { return (None, text.to_string()) };
    let at = match context_len.map(|n| n as usize).filter(|&n| text.is_char_boundary(n)) {
        Some(n) => n,
        None => match rest.rfind("\n\n") {
            Some(i) => text.len() - rest.len() + i + 2,
            None => text.len(),
        },
    };
    let ctx = text[..at].trim_start_matches("[shared_context updates]\n").trim_end().to_string();
    (Some(ctx), text[at..].to_string())
}

/// bot.toml に color が無い Bot の色。bot_id から決め、同じ Bot はいつも同じ色になる
const BOT_COLORS: [u32; 8] = [0x6CA0DC, 0x8FBF8A, 0xB48EDB, 0x5FB8B0, 0xD7727C, 0xD99A62, 0xD9C26C, 0x9AA7B8];

/// Bot の色: bot.toml の "#rrggbb"、無ければ bot_id のハッシュで BOT_COLORS から選ぶ
pub fn bot_color(id: &str, color: Option<&str>) -> Hsla {
    if let Some(hex) = color.map(|s| s.trim().trim_start_matches('#')).filter(|s| s.len() == 6).and_then(|s| u32::from_str_radix(s, 16).ok()) {
        return c(hex);
    }
    // FNV-1a（Rust のバージョンをまたいでも値が変わらない）
    let h = id.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    c(BOT_COLORS[(h % BOT_COLORS.len() as u64) as usize])
}

/// アイコンが無いときの 2 文字。単語に分かれる名前（空白・- ・_）は最初の 2 語の頭文字、1 語なら最初の 2 文字
fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split([' ', '-', '_']).filter(|w| !w.is_empty()).collect();
    let s: String = match words.as_slice() {
        [a, b, ..] => a.chars().take(1).chain(b.chars().take(1)).collect(),
        [a] => a.chars().take(2).collect(),
        [] => String::new(),
    };
    s.to_uppercase()
}

/// Bot のアバター。その Bot の色で塗った角の丸い四角に、アイコン（絵文字など）か名前の 2 文字を置く
fn avatar(color: Hsla, icon: Option<&str>, name: &str, size: f32) -> Div {
    let mark = match icon.map(str::trim).filter(|s| !s.is_empty()) {
        Some(i) => i.to_string(),
        None => initials(name),
    };
    // 2 文字なら少し小さくする
    let scale = if mark.chars().count() >= 2 { 0.42 } else { 0.56 };
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size * 0.24))
        .bg(color)
        .text_color(c(pal::BG))
        .text_size(px(size * scale))
        .font_weight(FontWeight::BOLD)
        .child(mark)
}

/// 行の頭に置く小さいアイコン（Lucide、文字と同じ高さ）
fn ico(i: impl Into<Icon>, color: Hsla) -> Icon {
    Icon::new(i).size_3p5().text_color(color)
}

/// ツールの種類ごとのアイコン
fn tool_icon(name: &str) -> Icon {
    match name {
        "bash" => IconName::SquareTerminal.into(),
        "fs_read" | "expand" => Ico::FileText.into(),
        "fs_write" | "fs_edit" | "apply" => Ico::FilePen.into(),
        "load_skill" => IconName::BookOpen.into(),
        "search_history" | "read_history" | "condense" | "web_search" => IconName::Search.into(),
        "read_memory" | "update_memory" => Ico::Brain.into(),
        "mention" => Ico::AtSign.into(),
        "create_shared_task" => Ico::Package.into(),
        "finish_task" => IconName::CircleCheck.into(),
        "ask_user" | "suggest" => IconName::Inbox.into(),
        "publish_fact" | "publish_correction" => IconName::Globe.into(),
        "submit_deliverable" => IconName::Star.into(),
        _ => Ico::Wrench.into(),
    }
}

/// botness の注記を 1 行で言うと何か
fn note_summary(text: &str) -> &str {
    if text.contains("not called `finish_task`") || text.contains("You replied without calling a tool") {
        t("Stopped without a tool call; asked to continue or call finish_task")
    } else if text.contains("cut off by the output token limit") {
        t("Reply was cut off by the output limit; asked to continue")
    } else {
        text.lines().map(|l| l.trim().trim_start_matches("[botness]").trim()).find(|l| !l.is_empty()).unwrap_or("")
    }
}

/// 会話の左に出す時刻（ローカル時刻の分:秒）。created_at はミリ秒
fn clock(ms: i64) -> String {
    use chrono::TimeZone;
    chrono::Local.timestamp_millis_opt(ms).single().map(|t| t.format("%M:%S").to_string()).unwrap_or_default()
}

/// ツールの結果の画像（mime と base64）を描ける形にする。同じ画像は 1 回だけ読み解く
fn decode_image(v: &Value) -> Option<std::sync::Arc<gpui::Image>> {
    use base64::Engine as _;
    thread_local! {
        static CACHE: std::cell::RefCell<HashMap<u64, std::sync::Arc<gpui::Image>>> = Default::default();
    }
    let data = v["data"].as_str()?;
    let key = { use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); data.len().hash(&mut h); data.get(..256).hash(&mut h); h.finish() };
    if let Some(i) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return Some(i);
    }
    let format = match v["mime"].as_str()? {
        "image/png" => gpui::ImageFormat::Png,
        "image/jpeg" => gpui::ImageFormat::Jpeg,
        "image/gif" => gpui::ImageFormat::Gif,
        "image/webp" => gpui::ImageFormat::Webp,
        _ => return None,
    };
    let bytes = base64::engine::general_purpose::STANDARD.decode(data).ok()?;
    let image = std::sync::Arc::new(gpui::Image::from_bytes(format, bytes));
    CACHE.with(|c| c.borrow_mut().insert(key, image.clone()));
    Some(image)
}

/// 前に保存した画面の状態（設定の値）
fn saved(name: &str) -> Option<String> {
    botness_client::setting(name).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// 出来事の時刻。今日なら時:分、それより前なら月/日
fn clock_hm(ms: i64) -> String {
    use chrono::TimeZone;
    let Some(t) = chrono::Local.timestamp_millis_opt(ms).single() else { return String::new() };
    if t.date_naive() == chrono::Local::now().date_naive() { t.format("%H:%M").to_string() } else { t.format("%m/%d").to_string() }
}

/// 受信箱の項目の閉じ方
fn status_word_item(status: &str) -> &'static str {
    match status {
        "approved" => t("approved"),
        "denied" => t("denied"),
        "commented" => t("commented"),
        _ => t("dismissed"),
    }
}

/// 受信箱の項目の種類
fn item_label(kind: &str) -> &'static str {
    match kind {
        "approval" => t("Approval needed"),
        "ask" => t("Question"),
        "deliverable" => t("Deliverable"),
        "suggestion" => t("Suggestion"),
        "secret" => t("Secret"),
        "gate" => t("Approval step"),
        "guest" => t("Guest message"),
        _ => t("Waiting on you"),
    }
}

/// OS の通知を出す。通知の仕組みが応えるまで待つことがあるので、別のスレッドで出す
fn notify(title: String, body: String) {
    std::thread::spawn(move || {
        let _ = notify_rust::Notification::new().appname("botness").summary(&title).body(&body).show();
    });
}

fn source_label(source: &str) -> &'static str {
    match source {
        "mention" => t("Mention"),
        "schedule" => t("Scheduled"),
        "shared_task" => t("Shared task"),
        "deliverable_changes" => t("Changes requested"),
        "answer" => t("Answer"),
        "background" => t("Background task"),
        "webhook" => "Webhook",
        "guest" => t("Guest message"),
        "system" | "item_decision" => "botness",
        _ => t("You"),
    }
}

/// engine が書く `The human answered your question "{title}" ({item_id}): {answer}` を問いと答えに分ける
fn split_answer(text: &str) -> (&str, &str) {
    text.strip_prefix("The human answered your question \"")
        .and_then(|r| r.split_once("\" (item-"))
        .and_then(|(q, r)| r.split_once("): ").map(|(_, a)| (q, a)))
        .unwrap_or(("", text))
}

/// ツール呼び出しで一番知りたい引数（パス、コマンド、名前など）
/// 畳んだ行の動詞（`Ran ls -la` のように key_arg の前に付ける）
/// 処理中の表示の動詞（今していること）
fn active_verb(name: &str) -> String {
    match name {
        "bash" => t("Running").into(),
        "fs_read" => t("Reading").into(),
        "view_image" => t("Looking at an image").into(),
        "fs_edit" => t("Editing").into(),
        "fs_write" => t("Writing").into(),
        "subagent" => t("Waiting for a subagent").into(),
        "web_search" => t("Searching the web").into(),
        "ask_user" => t("Asking you").into(),
        _ => tf("Using {tool}", &[("tool", &name.strip_prefix("mcp__").map(|n| n.replacen("__", " · ", 1)).unwrap_or_else(|| name.to_string()))]),
    }
}

fn call_verb(name: &str) -> String {
    match name {
        "bash" => t("Ran"),
        "fs_read" => t("Read"),
        "view_image" => t("Viewed image"),
        "fs_edit" => t("Edited"),
        "fs_write" => t("Wrote"),
        "load_skill" => t("Loaded skill"),
        "search_history" => t("Searched history for"),
        "web_search" => t("Searched the web for"),
        "read_history" => t("Read history"),
        "read_memory" => t("Read memory"),
        "update_memory" => t("Updated memory"),
        "condense" => t("Condensed turns"),
        "subagent" => t("Asked a subagent"),
        "create_shared_task" => t("Queued a task for"),
        "publish_fact" => t("Shared a fact"),
        "publish_correction" => t("Posted a correction"),
        "submit_deliverable" => t("Submitted"),
        "ask_user" => t("Asked you"),
        "mention" => t("Mentioned"),
        "expand" => t("Opened artifacts of"),
        "apply" => t("Applied artifact"),
        _ => return name.strip_prefix("mcp__").map(|n| n.replacen("__", " · ", 1)).unwrap_or_else(|| name.to_string()),
    }
    .to_string()
}

fn key_arg(args: &Value) -> String {
    for k in ["path", "cmd", "name", "query", "objective", "prompt", "task_id", "target_bot", "title", "content"] {
        if let Some(v) = args[k].as_str() {
            return short(v, 140);
        }
    }
    match args {
        Value::String(s) => short(s, 140),
        Value::Object(m) if m.is_empty() => String::new(),
        v => short(&v.to_string(), 140),
    }
}

impl BotnessApp {
    pub fn new(
        cmd: UnboundedSender<TuiToDaemon>,
        distro_tx: std::sync::mpsc::Sender<String>,
        mut events: futures::channel::mpsc::UnboundedReceiver<Incoming>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let prompt = cx.new(|cx| InputState::new(window, cx).placeholder(t("Message a bot")));
        let action_input = cx.new(|cx| InputState::new(window, cx));
        let summary_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("What should change overall? (optional)")));
        let settings_input = cx.new(|cx| InputState::new(window, cx).multi_line(true));
        let global_input = cx.new(|cx| InputState::new(window, cx).multi_line(true));
        let form_inputs = settings::fields().map(|f| cx.new(|cx| InputState::new(window, cx).placeholder(t(f.hint)))).collect();
        let form_vals = settings::fields().map(|_| String::new()).collect();
        let new_bot_input = cx.new(|cx| InputState::new(window, cx).placeholder("bot id (a-z 0-9 _ -)"));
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
        let subs = vec![
            // API キーや URL を打ち終えたら、モデルの一覧を取りに行く
            cx.subscribe_in(&setup.key, window, |this, _, ev: &InputEvent, window, cx| this.typed_setup(ev, window, cx)),
            cx.subscribe_in(&setup.url, window, |this, _, ev: &InputEvent, window, cx| this.typed_setup(ev, window, cx)),
            cx.subscribe_in(&prompt, window, |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { secondary } => this.submit_prompt(*secondary, window, cx),
                InputEvent::Change => this.update_mention(cx),
                _ => {}
            }),
            cx.subscribe_in(&action_input, window, |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.submit_action(window, cx);
                }
            }),
            cx.subscribe_in(&palette_input, window, |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => this.run_palette(None, window, cx),
                InputEvent::Change => {
                    this.palette_sel = 0;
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
            cx.subscribe_in(&summary_input, window, |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.request_changes(window, cx);
                }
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
                // 送信待ちは人の送信と Bot の取り込みで知らせが来る。ほかの経路（メンションなど）の分をここで拾う
                if let Some(id) = this.model.selected.clone() {
                    this.send(TuiToDaemon::GetQueue { bot_id: id });
                }
                if let (true, Some(id)) = (this.ws_open, this.model.selected.clone()) {
                    this.send(TuiToDaemon::GetWorkspace { bot_id: id.clone() });
                    // 差分を開いていれば、それも取り直す
                    if let Some(p) = this.diff_pane.as_ref().filter(|p| p.bot_id == id) {
                        this.send(TuiToDaemon::GetRepoDiff { bot_id: id, repo: p.repo.clone() });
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
        BotnessApp {
            // 前に開いていた Bot（一覧に残っていれば、接続したときにそのまま選ぶ）
            model: Model { selected: saved("selected_bot"), ..Model::new() },
            cmd,
            distro_tx,
            list: ListState::new(0, ListAlignment::Bottom, px(2000.)).smooth_scroll(),
            rows: vec![],
            prompt,
            action_input,
            summary_input,
            action: None,
            picked: HashMap::new(),
            review: None,
            settings: None,
            saving: false,
            settings_input,
            global_input,
            app_config: false,
            ws_open: saved("ws_open").map_or(true, |s| s != "false"),
            ws_closed_at: None,
            ws_width: saved("panel_width").and_then(|s| s.parse().ok()).unwrap_or(DIFF_WIDTH),
            term_height: saved("term_height").and_then(|s| s.parse().ok()).unwrap_or(TERM_HEIGHT),
            drag: None,
            ws: None,
            diff_pane: None,
            task_preview: None,
            task_detail: None,
            task_closed: None,
            settings_raw: false,
            settings_src: String::new(),
            form_inputs,
            form_vals,
            adding_bot: false,
            app_settings: false,
            inbox: false,
            usage_page: false,
            activity_page: false,
            activity: vec![],
            activity_seen: botness_client::setting("activity_seen").and_then(|s| s.trim().parse().ok()).unwrap_or(0),
            focus: cx.focus_handle(),
            palette_open: false,
            palette_input,
            palette_sel: 0,
            find_open: false,
            find_input,
            find_hits: vec![],
            find_cur: 0,
            confirm_delete: None,
            creating: None,
            new_bot_input,
            setup,
            expanded: HashSet::new(),
            toggled: HashMap::new(),
            term: None,
            term_closing: None,
            sel_ix: None,
            sel_from: None,
            heights: Default::default(),
            placeholder_for: None,
            mention: None,
            last_sent: None,
            _subs: subs,
        }
    }

    fn send(&self, m: TuiToDaemon) {
        let _ = self.cmd.send(m);
    }

    fn on_incoming(&mut self, msg: Incoming, window: &mut Window, cx: &mut Context<Self>) {
        match msg {
            Incoming::Event(DaemonToTui::BotConfig { bot_id, toml }) => {
                if self.creating.as_ref() == Some(&bot_id) {
                    // 作ったばかりの Bot を選び、そのまま設定を開く
                    self.creating = None;
                    self.select_bot(bot_id.clone(), window, cx);
                    self.settings = Some(bot_id.clone());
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
            Incoming::Event(DaemonToTui::GlobalConfig { toml }) => {
                if std::mem::take(&mut self.saving) {
                    self.model.set_status(t("Saved config.toml. All bots reloaded their settings.").into());
                }
                self.global_input.update(cx, |s, cx| s.set_value(toml, window, cx));
            }
            Incoming::Event(DaemonToTui::Models { request_id, models, error }) => {
                if self.setup.models_req.as_ref().is_some_and(|(id, _)| *id == request_id) {
                    match error {
                        Some(e) => self.setup.models_note = Some(tf("Couldn't list models ({e}). Check the API key, or type the model id.", &[("e", &e)])),
                        None => self.show_models(models, window, cx),
                    }
                }
            }
            Incoming::Event(ev @ DaemonToTui::Error { .. }) if self.saving || self.creating.is_some() || self.setup.busy => {
                // 保存や作成に失敗した。編集中の内容はそのまま残す
                self.saving = false;
                self.creating = None;
                self.setup.busy = false;
                for m in self.model.apply(ev) {
                    self.send(m);
                }
            }
            Incoming::Connected(route) => {
                self.model.conn = Conn::Connected;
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
            }
            Incoming::Disconnected(why) => self.model.conn = Conn::Disconnected(why),
            Incoming::Notice(s) => self.model.set_status(s),
            Incoming::ChooseDistro(list) => self.model.distros = Some(list),
            Incoming::Event(DaemonToTui::Workspace { bot_id, host_root, repos, artifacts_root, artifacts, focus, subagents }) => {
                if self.model.selected.as_ref() == Some(&bot_id) {
                    let focus = if focus.is_empty() { "/workspace".into() } else { focus };
                    self.ws = Some(WsView { bot_id, host_root, repos, artifacts_root, artifacts, subagents, focus });
                }
            }
            Incoming::Event(DaemonToTui::SharedTaskDetail { detail }) => {
                if self.task_preview.as_ref() == Some(&detail.task_id) {
                    self.task_detail = Some(detail);
                }
            }
            Incoming::Event(DaemonToTui::TermOutput { term_id, data }) => {
                use base64::Engine as _;
                if let (Some(t), Ok(b)) = (self.term.as_mut().filter(|t| t.id == term_id), base64::engine::general_purpose::STANDARD.decode(data.as_bytes())) {
                    t.parser.process(&b);
                }
            }
            Incoming::Event(DaemonToTui::TermExit { term_id }) => {
                if let Some(t) = self.term.as_mut().filter(|t| t.id == term_id) {
                    t.exited = true;
                }
            }
            Incoming::Event(DaemonToTui::RepoDiff { bot_id, repo, diff }) => {
                if self.model.selected.as_ref() == Some(&bot_id) {
                    self.diff_pane = Some(DiffPane { bot_id, repo, files: crate::model::split_diff(&diff) });
                }
            }
            Incoming::Event(DaemonToTui::Attached { bot_id, path, .. }) => {
                if self.model.selected.as_ref() == Some(&bot_id) {
                    self.insert_attachment(&path, window, cx);
                }
            }
            // ゲスト用のリンク（コマンドパレットの「共有する」）を写す
            Incoming::Event(DaemonToTui::PairLink { url }) => {
                cx.write_to_clipboard(ClipboardItem::new_string(url));
                self.model.set_status(t("Copied a guest link (valid 10 minutes, once)").into());
            }
            Incoming::Event(DaemonToTui::Activity { events }) => {
                self.activity = events;
                // 見ている間に届いたものは、そのまま既読にする
                if self.activity_page && window.is_window_active() {
                    self.mark_activity_seen();
                }
            }
            Incoming::Event(ev) => {
                let files = matches!(ev, DaemonToTui::WorkspaceFiles { .. });
                // 出来事が増えうる知らせが来たら、全 Bot の出来事を取り直す
                if matches!(ev, DaemonToTui::Snapshot { .. } | DaemonToTui::ItemCreated { .. } | DaemonToTui::ItemResolved { .. })
                    || matches!(ev, DaemonToTui::BotStatusChanged { status, .. } if status != BotStatus::Running)
                {
                    self.send(TuiToDaemon::GetActivity { limit: ACTIVITY_LIMIT });
                }
                // アプリが前に出ていないときは、人の判断が要ることと作業が終わったことを OS の通知で知らせる
                if !window.is_window_active() {
                    match &ev {
                        DaemonToTui::ItemCreated { item } => {
                            let who = self.model.name_of(&item.bot_id);
                            let body = item.payload_json["question"].as_str().unwrap_or("").to_string();
                            notify(tf("{who} is waiting on you: {title}", &[("who", &who), ("title", &item.title)]), body);
                        }
                        DaemonToTui::BotStatusChanged { bot_id, status: BotStatus::Idle }
                            if self.model.bots.iter().any(|b| &b.bot_id == bot_id && b.status == BotStatus::Running) =>
                        {
                            notify(tf("{who} finished", &[("who", &self.model.name_of(bot_id))]), String::new());
                        }
                        _ => {}
                    }
                }
                for m in self.model.apply(ev) {
                    self.send(m);
                }
                // 判断待ちの数をウィンドウの題名にも出す（タスクバーで見える）
                let n = self.model.items.len();
                window.set_window_title(&if n > 0 { format!("botness ({n})") } else { "botness".into() });
                // 候補を出している最中に一覧が届いたら並べ直す
                if files {
                    self.update_mention(cx);
                }
            }
        }
        self.sync_rows();
        cx.notify();
    }

    /// 行の構成が変わったときだけ list の計測をやり直す。末尾への追加なら差分だけ伝える
    fn sync_rows(&mut self) {
        let new = self.model.rows();
        let touched = std::mem::take(&mut self.model.touched);
        let live = |rows: &[Row]| matches!(rows.last(), Some(Row::Group { live: true, .. }));
        if new == self.rows {
            let n = new.len();
            if touched {
                self.list.splice(0..n, n);
            } else if live(&new) {
                // ストリーム出力が伸びた最後の行だけ測り直す
                self.list.splice(n - 1..n, 1);
            }
            return;
        }
        let old = std::mem::replace(&mut self.rows, new);
        let keep = old.iter().zip(&self.rows).take_while(|(a, b)| a == b).count();
        if keep == 0 {
            self.list.reset(self.rows.len());
        } else if touched {
            // 既存の行の中身も変わった（ツールの結果が届いた）ので全体を測り直す
            self.list.splice(0..old.len(), self.rows.len());
        } else {
            // 末尾のまとまりに手順が増えた、または行が足された
            self.list.splice(keep..old.len(), self.rows.len() - keep);
        }
    }

    fn select_bot(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let _ = botness_client::save_setting("selected_bot", &id);
        // 別の Bot に移ったら、前の Bot の端末は閉じる
        if self.term.as_ref().is_some_and(|t| t.bot_id != id) {
            self.close_term();
        }
        // Bot を選んだら全体の設定画面から会話に戻る
        self.app_settings = false;
        self.inbox = false;
        self.usage_page = false;
        self.activity_page = false;
        self.ws = None;
        self.diff_pane = None;
        if self.ws_open {
            self.send(TuiToDaemon::GetWorkspace { bot_id: id.clone() });
        }
        self.send(TuiToDaemon::GetQueue { bot_id: id.clone() });
        self.confirm_delete = None;
        if self.model.selected.as_deref() != Some(id.as_str()) {
            for m in self.model.select(&id) {
                self.send(m);
            }
            self.review = None;
            self.action = None;
            self.settings = None;
            self.expanded.clear();
            self.sync_rows();
        }
        let _ = window;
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
    /// 例 `palette:work,find:hello,events,steer:text`（steer は入力欄に text を入れて Ctrl+Enter と同じ送り方をする）
    fn run_demo(&mut self, demo: &str, window: &mut Window, cx: &mut Context<Self>) {
        for step in demo.split(',') {
            let (cmd, arg) = step.split_once(':').unwrap_or((step, ""));
            match cmd {
                "palette" => {
                    self.open_palette(window, cx);
                    self.palette_input.update(cx, |s, cx| s.set_value(arg.to_string(), window, cx));
                }
                "find" => {
                    self.open_find(window, cx);
                    self.find_input.update(cx, |s, cx| s.set_value(arg.to_string(), window, cx));
                    self.find_update(cx);
                }
                "events" => self.open_activity(cx),
                "steer" => {
                    self.prompt.update(cx, |s, cx| s.set_value(arg.to_string(), window, cx));
                    self.submit_prompt(true, window, cx);
                }
                _ => {}
            }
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
        // /focuson <場所> と /focusoff で Bot の作業場所を変える（大文字小文字は問わない）
        let (cmd, arg) = text.split_once(' ').map_or((text.as_str(), ""), |(c, a)| (c, a.trim()));
        let focus = match cmd.to_ascii_lowercase().as_str() {
            "/focuson" if !arg.is_empty() => Some(Some(arg.to_string())),
            "/focusoff" => Some(None),
            _ => None,
        };
        if let Some(path) = focus {
            let Some(bot) = self.model.selected.clone() else { return };
            self.send(TuiToDaemon::SetFocus { bot_id: bot.clone(), path });
            self.send(TuiToDaemon::GetWorkspace { bot_id: bot });
        } else if let Some(rest) = text.strip_prefix("/group ") {
            self.send(TuiToDaemon::PostGroupMessage { request_id: request_id(), content: rest.into() });
        } else if let Some(bot) = self.model.selected.clone() {
            self.send(TuiToDaemon::SendPrompt { bot_id: bot, request_id: request_id(), content: text });
        } else {
            return;
        }
        self.prompt.update(cx, |s, cx| s.set_value("", window, cx));
        self.mention = None;
        cx.notify();
    }

    fn update_mention(&mut self, cx: &mut Context<Self>) {
        let s = self.prompt.read(cx);
        let text = s.value();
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
        self.mention = found.and_then(|(at, q)| {
            // 話しかけている Bot 自身は出さない
            let candidates = crate::model::mention_candidates(&self.model.bots, files, &q, sel.as_deref());
            // 打ち切った名前そのものだけが残ったなら出さない
            if candidates.is_empty() || (candidates.len() == 1 && candidates[0].text == q) {
                return None;
            }
            let selected = prev.and_then(|p| candidates.iter().position(|c| *c == p)).unwrap_or(0);
            Some(Mention { at, candidates, selected })
        });
        cx.notify();
    }

    /// 手元のファイルを daemon に送り、Bot のワークスペースの .attachments/ に置かせる
    fn attach_paths(&mut self, paths: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        use base64::Engine as _;
        let Some(bot) = self.model.selected.clone() else { return };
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
                Ok(data) => {
                    let data_base64 = base64::engine::general_purpose::STANDARD.encode(data);
                    self.send(TuiToDaemon::AttachFile { bot_id: bot.clone(), request_id: request_id(), name: name.clone(), data_base64 });
                    self.model.set_status(tf("Attaching {name}…", &[("name", &name)]));
                }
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
            let row = if cand.is_file {
                let (dir, name) = cand.text.rsplit_once('/').map(|(d, n)| (format!("{d}/"), n.to_string())).unwrap_or((String::new(), cand.text.clone()));
                row.child(ico(IconName::File, c(pal::FAINT)))
                    .child(div().font_family(mono.clone()).text_sm().child(name))
                    .child(div().min_w_0().truncate().font_family(mono.clone()).text_xs().text_color(c(pal::FAINT)).child(dir))
            } else {
                let status = self.model.bots.iter().find(|b| b.bot_id == cand.text).map(|b| b.status).unwrap_or(BotStatus::Stopped);
                row.child(self.bot_avatar(&cand.text, 18.)).child(status_dot(("mention-dot", i), status))
                    .child(div().text_sm().child(self.model.name_of(&cand.text)))
                    .child(div().text_xs().text_color(c(pal::FAINT)).child(format!("@{} · {}", cand.text, status_word(status))))
            };
            row.on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| this.accept_mention(Some(i), window, cx)))
        });
        Some(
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
                .children(rows)
                .into_any_element(),
        )
    }

    fn start_action(&mut self, action: Action, prefill: String, window: &mut Window, cx: &mut Context<Self>) {
        // 秘密を求める項目への返事は伏せ字で打つ
        let secret = matches!(&action, Action::Reply(id) if self.model.items.iter().any(|i| &i.item_id == id && i.kind == "secret"));
        let placeholder = match &action {
            Action::Reply(_) => t("Write a reply").to_string(),
            Action::Deny(_) => t("Why not? The bot sees this (optional)").into(),
            Action::Edit(_) => t("Arguments as JSON").into(),
            Action::Comment { path, line } => tf("Comment on {path}, line {line}", &[("path", &path), ("line", &line)]),
        };
        self.action_input.update(cx, |s, cx| {
            s.set_placeholder(placeholder, window, cx);
            s.set_masked(secret, window, cx);
            s.set_value(prefill, window, cx);
        });
        self.action = Some(action);
        window.focus(&self.action_input.focus_handle(cx));
        cx.notify();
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

    /// 選んでいる Bot の端末を開く。開いていれば閉じる
    fn toggle_term(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.close_term() {
            cx.notify();
            return;
        }
        let Some(bot_id) = self.model.selected.clone() else { return };
        let id = format!("term-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
        let (cols, rows) = (100, 16);
        self.send(TuiToDaemon::TermOpen { bot_id: bot_id.clone(), term_id: id.clone(), cols, rows });
        let focus = cx.focus_handle();
        window.focus(&focus);
        self.term_closing = None;
        self.term = Some(TermView {
            id,
            bot_id,
            parser: vt100::Parser::new(rows, cols, TERM_SCROLLBACK),
            size: (cols, rows),
            focus,
            bounds: Default::default(),
            exited: false,
        });
        cx.notify();
    }

    /// 端末を閉じる。開いていなければ false
    fn close_term(&mut self) -> bool {
        match self.term.take() {
            Some(t) => {
                if !t.exited {
                    self.send(TuiToDaemon::TermClose { term_id: t.id.clone() });
                }
                // 閉じる動きの間だけ描き続ける
                self.term_closing = Some((t, std::time::Instant::now()));
                true
            }
            None => false,
        }
    }

    fn term_send(&mut self, bytes: &[u8]) {
        use base64::Engine as _;
        if let Some(t) = self.term.as_mut().filter(|t| !t.exited) {
            // 入力したら最新の画面に戻す
            t.parser.set_scrollback(0);
            let msg = TuiToDaemon::TermInput { term_id: t.id.clone(), data: base64::engine::general_purpose::STANDARD.encode(bytes) };
            self.send(msg);
        }
    }

    /// サイドバーで選んだ Bot の行の背景。選び直した直後は前の行の位置から補間して動かす
    fn sel_highlight(&self) -> Option<AnyElement> {
        let to = self.sel_ix? as f32 * BOT_ROW;
        let hl = div().absolute().left(px(8.)).right(px(8.)).h(px(BOT_ROW)).rounded(px(6.)).bg(c(pal::SURFACE));
        Some(match self.sel_from {
            Some((Some(from), at)) if at.elapsed() < MORPH => {
                let from = from as f32 * BOT_ROW;
                hl.with_animation(SharedString::from(format!("sel-{at:?}")), Animation::new(MORPH).with_easing(ease_out_quint()), move |d, t| {
                    d.top(px(from + (to - from) * t))
                })
                .into_any_element()
            }
            _ => hl.top(px(to)).into_any_element(),
        })
    }

    /// 判断待ちの一覧のページを開く
    fn open_inbox(&mut self, cx: &mut Context<Self>) {
        self.inbox = true;
        self.usage_page = false;
        self.activity_page = false;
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
            v.push((format!("{}  @{}", b.name, b.bot_id), status_word(b.status).to_string(), Cmd::Bot(b.bot_id.clone())));
        }
        v.push((t("Events").into(), format!("{m}+Shift+E"), Cmd::Events));
        v.push((t("Waiting on you").into(), format!("{m}+Shift+I"), Cmd::Inbox));
        v.push((t("Usage").into(), String::new(), Cmd::Usage));
        v.push((t("Settings").into(), String::new(), Cmd::Settings));
        if let Some(b) = self.model.selected_bot() {
            v.push(("Workspace".into(), format!("{m}+B"), Cmd::ToggleWorkspace));
            v.push((t("Terminal").into(), format!("{m}+`"), Cmd::ToggleTerminal));
            v.push((t("Find in conversation").into(), format!("{m}+F"), Cmd::Find));
            v.push((t("Edit settings").into(), String::new(), Cmd::BotSettings));
            match b.status {
                BotStatus::Running => v.push((t("Interrupt").into(), String::new(), Cmd::Interrupt)),
                BotStatus::Stopped | BotStatus::Error => v.push((t("Start").into(), String::new(), Cmd::Start)),
                _ => {}
            }
            if b.status != BotStatus::Stopped {
                v.push((t("Stop container").into(), String::new(), Cmd::Stop));
            }
            v.push((t("Reload settings").into(), String::new(), Cmd::Reload));
            v.push((t("Share this bot (guest link)").into(), String::new(), Cmd::Share));
        }
        let q = self.palette_input.read(cx).value().to_string();
        v.into_iter().filter(|(l, _, _)| crate::keys::matches(l, &q)).collect()
    }

    fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.palette_open = true;
        self.palette_sel = 0;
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
            Cmd::Settings => {
                self.app_settings = true;
                self.inbox = false;
                self.usage_page = false;
                self.activity_page = false;
                self.send(TuiToDaemon::GetGlobalConfig);
            }
            Cmd::ToggleWorkspace => self.toggle_ws(cx),
            Cmd::ToggleTerminal => self.toggle_term(window, cx),
            Cmd::Find => self.open_find(window, cx),
            Cmd::BotSettings => self.open_settings(bot, window, cx),
            Cmd::Interrupt => self.send(TuiToDaemon::CancelBot { bot_id: bot }),
            Cmd::Start => self.send(TuiToDaemon::StartBot { bot_id: bot }),
            Cmd::Stop => self.send(TuiToDaemon::StopBot { bot_id: bot }),
            Cmd::Reload => self.send(TuiToDaemon::ReloadBot { bot_id: bot }),
            Cmd::Share => self.send(TuiToDaemon::CreateGuestLink { bot_id: bot }),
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

    /// 使用量のページを開く
    fn open_usage(&mut self, cx: &mut Context<Self>) {
        self.usage_page = true;
        self.inbox = false;
        self.activity_page = false;
        self.app_settings = false;
        self.review = None;
        self.settings = None;
        self.action = None;
        self.send(crate::model::usage_request());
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
        let inner = div()
            .flex_none()
            .relative()
            .child(el)
            .child(canvas(move |b, _, _| _ = cache.borrow_mut().insert(k, f32::from(b.size.height)), |_, _, _, _| {}).absolute().top_0().left_0().size_full());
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

    /// サイドバーの共有タスクを押したとき。同じ項目をもう一度押したら閉じる
    /// （押した瞬間に外の押下でプレビューが閉じていれば、開き直さない）
    fn pick_task(&mut self, id: String, cx: &mut Context<Self>) {
        let just_closed = self.task_closed.take().is_some_and(|(c, at)| c == id && at.elapsed() < std::time::Duration::from_millis(500));
        if just_closed {
        } else if self.task_preview.as_ref() == Some(&id) {
            self.task_preview = None;
        } else {
            self.task_preview = Some(id.clone());
            self.task_detail = None;
            self.send(TuiToDaemon::GetSharedTask { task_id: id });
        }
        cx.notify();
    }

    /// サイドバーの下に張り付ける共有タスク。終わっていないものは「In progress」にカードで並べ、
    /// 終わったものは「Done」の行に畳んでおく
    fn render_task_dock(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.model.tasks.is_empty() {
            return None;
        }
        let (done, active): (Vec<_>, Vec<_>) = self.model.tasks.iter().rev().partition(|t| t.status == "done");
        let active_closed = self.expanded.contains("dock-active-closed");
        let done_open = self.expanded.contains("dock-done-open");
        let header = |id: &'static str, label: &'static str, count: usize, open: bool, key: &'static str| {
            h_flex()
                .id(id)
                .h(px(30.))
                .mx_2()
                .px_2()
                .gap_2()
                .items_center()
                .rounded(px(6.))
                .cursor_pointer()
                .text_sm()
                .text_color(c(pal::MUTED))
                .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                .child(div().flex_1().child(label))
                .child(div().text_xs().text_color(c(pal::FAINT)).child(count.to_string()))
                .child(self.chevron(key, open, IconName::ChevronRight, 0.25, c(pal::FAINT)))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle(key.to_string(), cx)))
        };
        let mut list = v_flex().gap_1();
        if !active.is_empty() {
            list = list.child(header("dock-active", t("In progress"), active.len(), !active_closed, "dock-active-closed"));
        }
        if !active_closed {
            for (ix, t) in active.iter().enumerate() {
                let picked = self.task_preview.as_ref() == Some(&t.task_id);
                let (icon, word, color): (AnyElement, &str, Hsla) = match t.status.as_str() {
                    "claimed" => (
                        Icon::new(IconName::LoaderCircle)
                            .size_3p5()
                            .text_color(c(pal::AMBER))
                            .with_animation(SharedString::from(format!("dock-spin-{ix}")), Animation::new(Duration::from_millis(900)).repeat(), |i, t| {
                                i.transform(Transformation::rotate(percentage(t)))
                            })
                            .into_any_element(),
                        crate::i18n::t("in progress"),
                        c(pal::AMBER),
                    ),
                    "failed" => (ico(IconName::CircleX, c(pal::ROSE)).into_any_element(), crate::i18n::t("failed"), c(pal::ROSE)),
                    _ => (ico(IconName::Ellipsis, c(pal::FAINT)).into_any_element(), crate::i18n::t("queued"), c(pal::FAINT)),
                };
                let id = t.task_id.clone();
                list = list.child(
                    v_flex()
                        .id(("dock-task", ix))
                        .mx_2()
                        .px_3()
                        .py_2()
                        .gap_1()
                        .rounded(px(8.))
                        .border_1()
                        .cursor_pointer()
                        .when(picked, |d| d.bg(c(pal::SURFACE)).border_color(c(pal::LINE)))
                        .when(!picked, |d| d.border_color(gpui::transparent_black()).hover(|s| s.bg(c(pal::HOVER))))
                        .on_click(cx.listener(move |this, _, _, cx| this.pick_task(id.clone(), cx)))
                        .child(
                            h_flex()
                                .gap_1p5()
                                .items_center()
                                .text_xs()
                                .child(self.bot_avatar(&t.target_bot, 14.))
                                .child(div().flex_1().min_w_0().truncate().text_color(c(pal::MUTED)).child(self.model.name_of(&t.target_bot)))
                                .child(icon)
                                .child(div().text_color(color).child(word)),
                        )
                        .child(div().text_sm().text_color(c(pal::TEXT)).truncate().child(t.scope.clone())),
                );
            }
        }
        if !done.is_empty() {
            list = list.child(header("dock-done", t("Done"), done.len(), done_open, "dock-done-open"));
            if done_open {
                for (ix, t) in done.iter().enumerate() {
                    let picked = self.task_preview.as_ref() == Some(&t.task_id);
                    let id = t.task_id.clone();
                    list = list.child(
                        h_flex()
                            .id(("dock-done-task", ix))
                            .mx_2()
                            .px_3()
                            .py_1()
                            .gap_2()
                            .items_center()
                            .rounded(px(6.))
                            .cursor_pointer()
                            .text_sm()
                            .when(picked, |d| d.bg(c(pal::SURFACE)))
                            .when(!picked, |d| d.hover(|s| s.bg(c(pal::HOVER))))
                            .on_click(cx.listener(move |this, _, _, cx| this.pick_task(id.clone(), cx)))
                            .child(ico(IconName::Check, c(pal::FAINT)))
                            .child(div().flex_1().min_w_0().truncate().text_color(c(pal::MUTED)).child(t.scope.clone()))
                            .child(div().flex_none().text_xs().text_color(c(pal::FAINT)).child(self.model.name_of(&t.target_bot))),
                    );
                }
            }
        }
        Some(
            div()
                .flex_none()
                .max_h(px(DOCK_MAX_HEIGHT))
                .border_t_1()
                .border_color(c(pal::LINE))
                .child(list.py_2().overflow_y_scrollbar())
                .into_any_element(),
        )
    }

    /// bot_id の Bot のアバター（一覧に無ければ bot_id から色と頭文字を決める）
    fn bot_avatar(&self, id: &str, size: f32) -> Div {
        let b = self.model.bots.iter().find(|b| b.bot_id == id);
        avatar(bot_color(id, b.and_then(|b| b.color.as_deref())), b.and_then(|b| b.icon.as_deref()), &self.model.name_of(id), size)
    }

    /// タイムラインの発言者: 小さいアバターと名前（名前もその Bot の色）
    fn section(title: &'static str) -> Div {


        div().px_4().pt_5().pb_1p5().text_xs().text_color(c(pal::FAINT)).child(title)
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dock = self.render_task_dock(cx);
        let selected = self.model.selected.clone();
        let waiting = self.model.items.iter().enumerate().map(|(ix, i)| {
            v_flex()
                .id(("waiting", ix))
                .mx_2()
                .px_2()
                .py_1p5()
                .gap_0p5()
                .rounded(px(6.))
                .cursor_pointer()
                .hover(|s| s.bg(c(pal::HOVER)))
                .child(
                    h_flex()
                        .gap_2()
                        .child(div().size(px(6.)).rounded_full().flex_none().bg(c(pal::AMBER)))
                        .child(div().text_sm().truncate().child(i.title.clone())),
                )
                .child(div().pl(px(14.)).text_xs().text_color(c(pal::MUTED)).child(tf("from {who}", &[("who", &self.model.name_of(&i.bot_id))])))
                .on_click(cx.listener(|this, _, _, cx| this.open_inbox(cx)))
        });
        let bots = self.model.bots.iter().enumerate().map(|(ix, b)| {
            let id = b.bot_id.clone();
            let is_sel = selected.as_deref() == Some(id.as_str());
            h_flex()
                .id(("bot", ix))
                .mx_2()
                .px_2()
                .h(px(BOT_ROW))
                .gap_2p5()
                .rounded(px(6.))
                .cursor_pointer()
                .when(!is_sel, |d| d.hover(|s| s.bg(c(pal::HOVER))))
                .child(avatar(bot_color(&b.bot_id, b.color.as_deref()), b.icon.as_deref(), &b.name, 20.))
                .child(div().flex_1().min_w_0().truncate().text_sm().text_color(if is_sel { c(pal::TEXT) } else { c(pal::MUTED) }).child(b.name.clone()))
                .when(b.open_blocking_items > 0, |d| d.child(div().text_xs().text_color(c(pal::AMBER)).child(format!("{}", b.open_blocking_items))))
                .child(status_dot(("dot", ix), b.status))
                .on_click(cx.listener(move |this, _, window, cx| this.select_bot(id.clone(), window, cx)))
        });
        let conn = match &self.model.conn {
            Conn::Connected => None,
            Conn::Connecting => Some(t("Connecting to botnessd…").to_string()),
            Conn::Disconnected(_) => Some(t("Can't reach botnessd. Retrying every 2 seconds.").to_string()),
        };
        v_flex()
            .w(px(232.))
            .h_full()
            .flex_none()
            .bg(c(pal::SIDEBAR))
            .border_r_1()
            .border_color(c(pal::LINE))
            .child(div().px_4().pt_5().pb_1().text_lg().font_weight(FontWeight::SEMIBOLD).child("botness"))
            .when_some(self.model.daemon_host.clone().filter(|_| matches!(self.model.conn, Conn::Connected)), |d, host| {
                d.child(div().px_4().pb_1().text_xs().text_color(c(pal::FAINT)).truncate().child(format!("{host} · {}", self.model.route)))
            })
            .when_some(conn, |d, msg| d.child(div().px_4().text_xs().text_color(c(pal::ROSE)).child(msg)))
            .child(
                div().flex_1().min_h_0().child(
                    v_flex()
                        .pb_4()
                        .child(
                            // 全 Bot の出来事のページを開く。未読の数を出す
                            h_flex()
                                .id("activity")
                                .mx_2()
                                .mt_3()
                                .px_2()
                                .py_1p5()
                                .gap_2()
                                .rounded(px(6.))
                                .text_sm()
                                .cursor_pointer()
                                .when(self.activity_page, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                                .when(!self.activity_page, |d| d.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                                .child(div().flex_1().child(t("Events")))
                                .when(self.activity_unread() > 0, |d| d.child(div().text_xs().text_color(c(pal::TEXT)).child(self.activity_unread().to_string())))
                                .on_click(cx.listener(|this, _, _, cx| this.open_activity(cx))),
                        )
                        .child(
                            // 判断待ちの一覧のページを開く
                            h_flex()
                                .id("inbox")
                                .mx_2()
                                .px_2()
                                .py_1p5()
                                .gap_2()
                                .rounded(px(6.))
                                .text_sm()
                                .cursor_pointer()
                                .when(self.inbox, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                                .when(!self.inbox, |d| d.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                                .child(div().flex_1().child(t("Waiting on you")))
                                .when(!self.model.items.is_empty(), |d| d.child(div().text_xs().text_color(c(pal::AMBER)).child(self.model.items.len().to_string())))
                                .on_click(cx.listener(|this, _, _, cx| this.open_inbox(cx))),
                        )
                        .children(waiting)
                        .child(Self::section(t("Bots")))
                        // 選んだ行の背景は 1 枚だけ置き、選び直したら前の行から滑らせる
                        .child(div().relative().children(self.sel_highlight()).children(bots))
                        .child(if self.adding_bot {
                            h_flex()
                                .mx_2()
                                .px_2()
                                .py_1()
                                .gap_1()
                                .child(div().flex_1().min_w_0().child(Input::new(&self.new_bot_input)))
                                .child(button("new-bot-cancel", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, window, cx| {
                                    this.adding_bot = false;
                                    this.new_bot_input.update(cx, |s, cx| s.set_value("", window, cx));
                                    cx.notify();
                                })))
                                .into_any_element()
                        } else {
                            h_flex()
                                .id("new-bot")
                                .items_center()
                                .mx_2()
                                .px_2()
                                .py_1p5()
                                .rounded(px(6.))
                                .text_sm()
                                .text_color(c(pal::FAINT))
                                .cursor_pointer()
                                .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                .gap_2().child(ico(IconName::Plus, c(pal::FAINT))).child(t("New bot"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.adding_bot = true;
                                    window.focus(&this.new_bot_input.focus_handle(cx));
                                    cx.notify();
                                }))
                                .into_any_element()
                        })
                        .overflow_y_scrollbar(),
                ),
            )
            // 共有タスクはサイドバーの下に張り付ける
            .children(dock)
            .when(!self.model.status.is_empty(), |d| {
                d.child(div().px_4().py_3().border_t_1().border_color(c(pal::LINE)).text_xs().text_color(c(pal::MUTED)).child(self.model.status.clone()))
            })
            .child(
                div().px_2().py_2().border_t_1().border_color(c(pal::LINE)).child(
                    // 今日の使用量。押すと使用量のページ
                    h_flex()
                        .id("usage")
                        .px_2()
                        .py_1p5()
                        .gap_2()
                        .rounded(px(6.))
                        .text_sm()
                        .cursor_pointer()
                        .when(self.usage_page, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                        .when(!self.usage_page, |d| d.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                        .child(div().flex_1().child(t("Usage")))
                        .child(div().text_xs().text_color(c(pal::FAINT)).child(usage_short(&self.today_usage())))
                        .on_click(cx.listener(|this, _, _, cx| this.open_usage(cx))),
                ).child(
                    div()
                        .id("app-settings")
                        .px_2()
                        .py_1p5()
                        .rounded(px(6.))
                        .text_sm()
                        .cursor_pointer()
                        .when(self.app_settings, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                        .when(!self.app_settings, |d| d.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                        .child(t("Settings"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.app_settings = true;
                            this.inbox = false;
                            this.usage_page = false;
                            this.activity_page = false;
                            this.send(TuiToDaemon::GetGlobalConfig);
                            this.confirm_delete = None;
                            this.review = None;
                            this.settings = None;
                            this.action = None;
                            cx.notify();
                        })),
                ),
            )
    }

    /// 判断待ちの一覧。全 Bot の未処理の項目を Bot ごとにまとめ、その場で答えられる
    fn render_inbox(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut body = v_flex().px_5().pb_8();
        for b in &self.model.bots {
            let items: Vec<AnyElement> =
                self.model.items.iter().enumerate().filter(|(_, i)| i.bot_id == b.bot_id).map(|(ix, i)| self.render_decision(ix, i, true, cx)).collect();
            if items.is_empty() {
                continue;
            }
            let id = b.bot_id.clone();
            body = body
                .child(
                    h_flex()
                        .id(SharedString::from(format!("inbox-{}", b.bot_id)))
                        .mx_3()
                        .pt_5()
                        .pb_2()
                        .gap_2()
                        .items_center()
                        .cursor_pointer()
                        .child(avatar(bot_color(&b.bot_id, b.color.as_deref()), b.icon.as_deref(), &b.name, 20.))
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).hover(|s| s.underline()).child(b.name.clone()))
                        .child(div().text_xs().text_color(c(pal::MUTED)).child(items.len().to_string()))
                        .on_click(cx.listener(move |this, _, window, cx| this.select_bot(id.clone(), window, cx))),
                )
                .children(items);
        }
        if self.model.items.is_empty() {
            body = body.child(div().mx_3().pt_4().text_sm().text_color(c(pal::MUTED)).child(t("Nothing is waiting on you.")));
        }
        v_flex()
            .size_full()
            .child(div().px_8().pt_8().pb_2().text_2xl().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.9)).child(t("Waiting on you")))
            .child(div().id("inbox-list").flex_1().min_h_0().child(body).overflow_y_scrollbar())
            .into_any_element()
    }

    /// 全 Bot の出来事。新しい順に 1 行ずつ（時刻、Bot、何が起きたか、本文の書き出し）。動いている Bot は上にまとめて出す。
    /// 押すとその Bot を開く。開いた時点より新しいものに印を付ける
    fn render_activity_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let running: Vec<&botness_protocol::BotSummary> = self.model.bots.iter().filter(|b| b.status == BotStatus::Running).collect();
        let row = |key: String, bot: &str, icon: Icon, label: String, text: String, at: Option<i64>, unread: bool| {
            let id = bot.to_string();
            let b = self.model.bots.iter().find(|b| b.bot_id == bot);
            h_flex()
                .id(SharedString::from(key))
                .mx_3()
                .px(px(10.))
                .h(px(36.))
                .gap(px(10.))
                .rounded(px(8.))
                .items_center()
                .text_size(px(13.))
                .cursor_pointer()
                .hover(|s| s.bg(c(pal::HOVER)))
                .child(div().w(px(6.)).flex_none().when(unread, |d| d.child(div().size(px(6.)).rounded_full().bg(c(pal::AMBER)))))
                .child(div().w(px(44.)).flex_none().text_xs().text_color(c(pal::FAINT)).child(at.map(clock_hm).unwrap_or_default()))
                .child(avatar(bot_color(bot, b.and_then(|b| b.color.as_deref())), b.and_then(|b| b.icon.as_deref()), &self.model.name_of(bot), 18.))
                .child(div().w(px(120.)).flex_none().truncate().font_weight(FontWeight::MEDIUM).child(self.model.name_of(bot)))
                .child(icon.size_4().text_color(c(pal::MUTED)))
                .child(div().flex_none().text_color(c(pal::MUTED)).child(label))
                .child(div().flex_1().min_w_0().truncate().text_color(c(pal::TEXT).opacity(0.8)).child(text))
                .on_click(cx.listener(move |this, _, window, cx| this.select_bot(id.clone(), window, cx)))
                .into_any_element()
        };
        let mut body = v_flex().px_5().pb_8().gap_0p5();
        if !running.is_empty() {
            body = body.child(div().mx_3().px(px(10.)).pt_4().pb_1().text_xs().text_color(c(pal::FAINT)).child(t("Working now")));
            for b in &running {
                let what = self.model.live.get(&b.bot_id).and_then(|s| s.lines().rev().map(str::trim).find(|l| !l.is_empty())).unwrap_or("").to_string();
                body = body.child(row(format!("act-run-{}", b.bot_id), &b.bot_id, Icon::new(IconName::LoaderCircle), t("Working").into(), what, None, false));
            }
        }
        body = body.child(div().mx_3().px(px(10.)).pt_4().pb_1().text_xs().text_color(c(pal::FAINT)).child(t("Recent")));
        for (ix, e) in self.activity.iter().enumerate() {
            let (icon, label): (Icon, String) = match e.kind.as_str() {
                "replied" => (Icon::new(IconName::Bot), t("Replied").into()),
                k if k.starts_with("woke:") => (Icon::new(IconName::Bell), source_label(&k[5..]).to_string()),
                k if k.starts_with("item:") => (Icon::new(IconName::Inbox), item_label(&k[5..]).to_string()),
                k if k.starts_with("resolved:") => (Icon::new(IconName::Check), tf("Closed ({status})", &[("status", &status_word_item(&k[9..]))])),
                k => (Icon::new(IconName::Info), k.to_string()),
            };
            let text = if e.title.is_empty() { e.text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string() } else { e.title.clone() };
            body = body.child(row(format!("act-{ix}"), &e.bot_id, icon, label, text, Some(e.at), e.at > self.activity_seen && (e.kind == "replied" || e.kind.starts_with("item:"))));
        }
        if self.activity.is_empty() {
            body = body.child(div().mx_3().px(px(10.)).pt_2().text_sm().text_color(c(pal::MUTED)).child(t("Nothing has happened yet.")));
        }
        v_flex()
            .size_full()
            .child(div().px_8().pt_8().pb_2().text_2xl().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.9)).child(t("Events")))
            .child(div().id("activity-list").flex_1().min_h_0().child(body).overflow_y_scrollbar())
            .into_any_element()
    }

    /// この端末の暦日で今日の使用量
    fn today_usage(&self) -> UsageSum {
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        usage_by(&self.model.usage, |r| r.day.clone()).into_iter().find(|(d, _)| *d == today).map(|(_, s)| s).unwrap_or_default()
    }

    /// 使用量のページ。今日の合計、直近の Bot ごと・日ごとの合計
    fn render_usage(&self) -> AnyElement {
        let mut by_bot = usage_by(&self.model.usage, |r| r.bot_name.clone());
        by_bot.sort_by(|a, b| b.1.cost.unwrap_or(0.).total_cmp(&a.1.cost.unwrap_or(0.)).then((b.1.input + b.1.output).cmp(&(a.1.input + a.1.output))));
        let by_day = usage_by(&self.model.usage, |r| r.day.clone());
        let body = v_flex()
            .px_5()
            .pb_8()
            .child(Self::section(t("Today")))
            .child(usage_table(t("Day"), vec![(chrono::Local::now().format("%Y-%m-%d").to_string(), self.today_usage())]))
            .child(Self::section(t("By bot, last 30 days")))
            .child(usage_table(t("Bot"), by_bot))
            .child(Self::section(t("By day")))
            .child(usage_table(t("Day"), by_day));
        v_flex()
            .size_full()
            .child(div().px_8().pt_8().pb_2().text_2xl().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.9)).child(t("Usage")))
            .child(div().id("usage-list").flex_1().min_h_0().child(body).overflow_y_scrollbar())
            .into_any_element()
    }

    /// 全体の設定画面。Bot の一覧と削除、config.toml の編集
    fn render_app_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        let rows = self.model.bots.iter().enumerate().map(|(ix, b)| {
            let id = b.bot_id.clone();
            let confirming = self.confirm_delete.as_deref() == Some(id.as_str());
            let row = h_flex()
                .px_4()
                .py_3()
                .gap_3()
                .child(status_dot(("settings-dot", ix), b.status))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(h_flex().gap_2().child(div().text_sm().child(b.name.clone())).when(b.name != b.bot_id, |d| d.child(div().text_xs().text_color(c(pal::FAINT)).child(format!("@{}", b.bot_id)))))
                        .child(div().text_xs().text_color(c(pal::FAINT)).truncate().child(format!("{} · {}", b.model_id, status_word(b.status)))),
                );
            let row = if confirming {
                let del = id.clone();
                row.child(
                    button(("delete-confirm", ix), t("Delete"), Kind::Primary).bg(c(pal::ROSE)).on_click(cx.listener(move |this, _, _, cx| {
                        this.send(TuiToDaemon::DeleteBot { bot_id: del.clone() });
                        this.model.set_status(tf("Deleting {del}…", &[("del", &del)]));
                        this.confirm_delete = None;
                        cx.notify();
                    })),
                )
                .child(button(("delete-cancel", ix), t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                    this.confirm_delete = None;
                    cx.notify();
                })))
            } else {
                row.child(button(("delete", ix), t("Delete"), Kind::Danger).on_click(cx.listener(move |this, _, _, cx| {
                    this.confirm_delete = Some(id.clone());
                    cx.notify();
                })))
            };
            v_flex()
                .when(ix > 0, |d| d.border_t_1().border_color(c(pal::LINE)))
                .child(row)
                .when(confirming, |d| {
                    d.child(div().px_4().pb_3().pl(px(36.)).text_xs().text_color(c(pal::ROSE)).child(format!(
                        "Delete {}? Its conversation, memory and container are removed, and unfinished shared tasks for it are dropped. \
                         Its settings and workspace are moved to ~/.botness/trash/.",
                        b.bot_id
                    )))
                })
        });
        let tab = |id: &'static str, label: &'static str, on: bool, config: bool| {
            button(id, label, Kind::Quiet).when(on, |b| b.bg(c(pal::SURFACE)).text_color(c(pal::TEXT))).on_click(cx.listener(move |this, _, _, cx| {
                this.app_config = config;
                cx.notify();
            }))
        };
        let head = v_flex()
            .px_8()
            .pt_8()
            .pb_4()
            .gap_4()
            .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.9)).child(t("Settings")))
            .child(h_flex().gap_3().items_center().child(div().text_sm().text_color(c(pal::MUTED)).child(t("Language"))).child(h_flex().gap_1().children(
                crate::i18n::Lang::ALL.into_iter().map(|l| {
                    button(SharedString::from(format!("lang-{l:?}")), l.label(), Kind::Quiet)
                        .when(crate::i18n::chosen() == l, |b| b.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                        .on_click(cx.listener(move |this, _, window, cx| this.set_language(l, window, cx)))
                }),
            )))
            .child(h_flex().gap_1().child(tab("tab-bots", t("Bots"), !self.app_config, false)).child(tab("tab-config", "config.toml", self.app_config, true)));
        if self.app_config {
            let mono = cx.theme().mono_font_family.clone();
            return v_flex()
                .size_full()
                .child(head)
                .child(div().px_8().pb_3().text_sm().text_color(c(pal::MUTED)).child(
                    "~/.botness/config.toml: providers, [defaults] and [profiles.*] for every bot. Saving reloads all bots; \
                     settings any bot cannot read are rolled back. daemon_tcp and runner_path apply after restarting botnessd.",
                ))
                .child(div().flex_1().min_h_0().px_8().pb_4().child(Input::new(&self.global_input).font_family(mono).text_sm().h_full()))
                .child(h_flex().px_8().py_4().border_t_1().border_color(c(pal::LINE)).child(div().flex_1()).child(
                    button("save-global", if self.saving { t("Saving…") } else { t("Save and reload all") }, Kind::Primary).on_click(cx.listener(|this, _, _, cx| {
                        let toml = this.global_input.read(cx).value().to_string();
                        this.send(TuiToDaemon::SaveGlobalConfig { toml });
                        this.saving = true;
                        cx.notify();
                    })),
                ))
                .into_any_element();
        }
        v_flex()
            .size_full()
            .child(head)
            .child(
                v_flex()
                    .px_8()
                    .gap_2()
                    .child(v_flex().rounded(px(12.)).bg(c(pal::SIDEBAR)).border_1().border_color(c(pal::LINE)).children(rows))
                    .when(self.model.bots.is_empty(), |d| d.child(div().text_sm().text_color(c(pal::MUTED)).child(t("No bots.")))),
            )
            .into_any_element()
    }

    // ------------------------------------------------------------------
    // 会話の列
    // ------------------------------------------------------------------

    /// 初回の設定で、botnessd を置く WSL のディストリビューションを選ぶ
    fn render_distro_choice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let list = self.model.distros.as_ref()?;
        let rows = list.iter().enumerate().map(|(ix, d)| {
            let name = d.name.clone();
            h_flex()
                .id(("distro", ix))
                .px_3()
                .py_2()
                .gap_2()
                .cursor_pointer()
                .hover(|s| s.bg(c(pal::HOVER)))
                .when(ix > 0, |d| d.border_t_1().border_color(c(pal::LINE)))
                .child(div().text_color(c(pal::TEXT)).child(d.name.clone()))
                .when(d.default, |r| r.child(div().text_xs().text_color(c(pal::FAINT)).child("default")))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let _ = this.distro_tx.send(name.clone());
                    this.model.distros = None;
                    this.model.set_status(tf("Setting up botnessd in {name}…", &[("name", &name)]));
                    cx.notify();
                }))
        });
        Some(
            v_flex()
                .px_8()
                .pl(px(32. + GUTTER))
                .gap_3()
                .max_w(px(560. + 32. + GUTTER))
                .child(div().text_color(c(pal::TEXT)).child(t("Which WSL distribution should run botnessd?")))
                .child(div().text_sm().text_color(c(pal::MUTED)).child("botness installs botnessd into ~/.botness/bin of the distribution you pick and starts it there. Docker must work inside it."))
                .child(v_flex().rounded(px(12.)).bg(c(pal::SIDEBAR)).border_1().border_color(c(pal::LINE)).children(rows))
                .into_any_element(),
        )
    }

    /// Bot が 1 つも無いとき、プロバイダと API キーを入れて最初の Bot を作る
    fn render_setup(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !(self.model.conn == Conn::Connected && self.model.bots.is_empty() && self.model.distros.is_none()) {
            return None;
        }
        let s = &self.setup;
        let row = |label: &'static str, control: AnyElement| {
            h_flex().gap_6().items_center().child(div().w(px(140.)).flex_none().text_sm().child(label)).child(div().flex_1().min_w_0().child(control))
        };
        let providers = h_flex().gap_1().flex_wrap().children(SETUP_PROVIDERS.iter().map(|&(id, label, model)| {
            button(SharedString::from(format!("setup-{id}")), t(label), Kind::Quiet).when(s.provider == id, |b| b.bg(c(pal::SURFACE)).text_color(c(pal::TEXT))).on_click(cx.listener(
                move |this, _, window, cx| {
                    this.setup.provider = id;
                    this.setup.model.update(cx, |m, cx| m.set_value(model, window, cx));
                    this.fetch_models(window, cx);
                },
            ))
        }));
        let submit = button("setup-submit", if s.busy { t("Setting up…") } else { t("Create bot") }, Kind::Primary).on_click(cx.listener(|this, _, _, cx| {
            if this.setup.busy {
                return;
            }
            let v = |e: &Entity<InputState>, cx: &mut Context<Self>| e.read(cx).value().trim().to_string();
            let msg = TuiToDaemon::Setup {
                provider: this.setup.provider.into(),
                base_url: Some(v(&this.setup.url, cx)).filter(|_| this.setup.provider == "custom"),
                model_id: v(&this.setup.model, cx),
                api_key: v(&this.setup.key, cx),
                bot_id: v(&this.setup.bot, cx),
                name: v(&this.setup.name, cx),
            };
            this.send(msg);
            this.setup.busy = true;
            cx.notify();
        }));
        Some(
            v_flex()
                .px_8()
                .pl(px(32. + GUTTER))
                .gap_4()
                .max_w(px(640. + 32. + GUTTER))
                .child(div().text_color(c(pal::TEXT)).child(t("Set up your first bot")))
                .child(div().text_sm().text_color(c(pal::MUTED)).child(
                    "Pick the model provider and paste its API key. The key is saved to ~/.botness/.env on the machine running botnessd, \
                     and the provider becomes the default for every bot in config.toml.",
                ))
                .child(row(t("Provider"), providers.into_any_element()))
                .when(s.provider == "custom", |d| d.child(row(t("Base URL"), Input::new(&s.url).into_any_element())))
                .child(row(t("API key"), Input::new(&s.key).into_any_element()))
                .child(row(
                    t("Model"),
                    match &s.models {
                        Some(sel) => Select::new(sel).placeholder(t("Pick a model")).search_placeholder(t("Search models")).into_any_element(),
                        None => Input::new(&s.model).into_any_element(),
                    },
                ))
                .children(s.models_note.clone().map(|n| div().pl(px(140. + 24.)).text_xs().text_color(c(pal::FAINT)).child(n)))
                .child(row(t("Name"), Input::new(&s.name).into_any_element()))
                .child(row(t("Bot id"), Input::new(&s.bot).into_any_element()))
                .child(div().pl(px(140. + 24.)).text_xs().text_color(c(pal::FAINT)).child(t("The id names its folders and is used to @mention it: a-z, 0-9, _ and -. The name is what you see.")))
                .child(h_flex().child(div().flex_1()).child(submit))
                .into_any_element(),
        )
    }

    fn render_header(&self) -> impl IntoElement {
        let Some(b) = self.model.selected_bot().cloned() else {
            let msg = match self.model.conn {
                Conn::Connected if self.model.bots.is_empty() => t("Welcome to botness."),
                Conn::Connected => t("Pick a bot on the left to see what it is doing."),
                _ => t("Waiting for botnessd. Start it with `botnessd` and this window connects on its own."),
            };
            return h_flex().px_8().pl(px(32. + GUTTER)).pt_8().pb_4().child(div().text_color(c(pal::MUTED)).child(msg));
        };
        let status_color = match b.status {
            BotStatus::WaitingItem => c(pal::AMBER),
            BotStatus::Error => c(pal::ROSE),
            BotStatus::Running => c(pal::TEXT),
            _ => c(pal::MUTED),
        };
        // 右上の操作ボタンと同じ高さ・同じ段に 1 行で並べ、会話の列の左端に寄せる（右のボタンと同じ余白）
        h_flex()
            .px(px(WS_MARGIN))
            .pt(px(TOOLBAR_TOP))
            .pb(px(TOOLBAR_TOP))
            .child(
                h_flex()
                    .h(px(28.))
                    .gap_3()
                    .items_center()
                    .min_w_0()
                    .child(avatar(bot_color(&b.bot_id, b.color.as_deref()), b.icon.as_deref(), &b.name, 24.))
                    .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child(b.name.clone()))
                    .child(div().text_sm().text_color(c(pal::FAINT)).child(format!("@{}", b.bot_id)))
                    // 状態が変わったら新しい語を浮かび上がらせる
                    .child(div().text_sm().text_color(status_color).child(status_word(b.status)).with_animation(
                        SharedString::from(format!("status-{}-{:?}", b.bot_id, b.status)),
                        Animation::new(MORPH).with_easing(ease_out_quint()),
                        |d, t| d.opacity(t).relative().top(px(4. * (1. - t))),
                    )),
            )
    }

    /// 入力欄の下の細い行。モデル、作業場所、git のブランチ（Workspace を読んでいれば）
    fn render_info_row(&self) -> Option<AnyElement> {
        let b = self.model.selected_bot()?;
        let ws = self.ws.as_ref().filter(|w| w.bot_id == b.bot_id);
        let item = |icon: Icon, s: String| h_flex().gap_1().min_w_0().items_center().child(icon.size_3p5().text_color(c(pal::FAINT))).child(div().min_w_0().truncate().child(s));
        let mut row = h_flex().px_4().gap_4().items_center().text_xs().text_color(c(pal::FAINT)).child(item(Icon::new(Ico::Brain), b.model_id.clone()));
        if let Some(w) = ws {
            row = row.child(item(Icon::new(IconName::Folder), w.focus.clone()));
            if let Some(r) = w.repos.first() {
                let name = if r.path == "." { r.branch.clone() } else { format!("{} · {}", r.path, r.branch) };
                row = row.child(item(Icon::new(Ico::GitBranch), name));
            }
        }
        Some(row.into_any_element())
    }

    /// 人が使う端末。会話の列の一番下に出す。押すとキー入力を受け取り、ホイールで過去の行を遡る
    fn render_term(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sel = self.model.selected.clone();
        let mono = cx.theme().mono_font_family.clone();
        // 閉じたばかりなら、閉じる動きの間だけ前の端末を描く
        let closing = if self.term.is_some() { None } else { self.term_closing.as_ref().map(|(_, at)| *at).filter(|at| at.elapsed() < MORPH) };
        let tv = match closing {
            None => self.term.as_mut(),
            Some(_) => self.term_closing.as_mut().map(|(t, _)| t),
        }
        .filter(|tv| Some(&tv.bot_id) == sel.as_ref())?;
        // 前のフレームで描いた枠から桁数と行数を出し、変わったら botnessd に伝える
        let b = tv.bounds.get();
        let mut resize = None;
        if f32::from(b.size.width) > 0. {
            let font_id = window.text_system().resolve_font(&font(mono.clone()));
            let cw = window.text_system().advance(font_id, px(TERM_FONT), 'm').map_or(7.8, |s| f32::from(s.width));
            let cols = ((f32::from(b.size.width) - 2. * TERM_PAD) / cw).floor().max(2.) as u16;
            let rows = ((f32::from(b.size.height) - 2. * TERM_PAD) / TERM_LINE).floor().max(2.) as u16;
            if (cols, rows) != tv.size {
                tv.size = (cols, rows);
                tv.parser.set_size(rows, cols);
                resize = Some(TuiToDaemon::TermResize { term_id: tv.id.clone(), cols, rows });
            }
        }
        let screen = tv.parser.screen();
        let (rows, cols) = screen.size();
        let (cr, cc) = screen.cursor_position();
        let show_cursor = tv.focus.is_focused(window) && !screen.hide_cursor() && screen.scrollback() == 0 && !tv.exited;
        let (fg, bg) = (c(pal::TEXT), c(pal::SIDEBAR));
        let height = self.term_height;
        let lines: Vec<AnyElement> = (0..rows)
            .map(|r| {
                let (text, runs) = crate::term::row(screen, r, cols, (show_cursor && r == cr).then_some(cc), fg, bg);
                div().h(px(TERM_LINE)).whitespace_nowrap().child(StyledText::new(text).with_highlights(runs)).into_any_element()
            })
            .collect();
        let app_cursor = screen.application_cursor();
        let (bounds, focus, exited) = (tv.bounds.clone(), tv.focus.clone(), tv.exited);
        if let Some(m) = resize {
            self.send(m);
        }
        let click_focus = focus.clone();
        Some(
            div().flex_none().overflow_hidden().child(
            div()
                .id("terminal")
                .key_context("Terminal")
                .track_focus(&focus)
                .relative()
                // 会話の列の下に付けた引き出し。上の線をドラッグして高さを変える
                .h(px(height))
                .flex_none()
                .p(px(TERM_PAD))
                .overflow_hidden()
                .bg(bg)
                .border_t_1()
                .border_color(c(pal::LINE))
                .font_family(mono)
                .text_size(px(TERM_FONT))
                .line_height(px(TERM_LINE))
                .text_color(fg)
                .cursor_text()
                .on_mouse_down(MouseButton::Left, move |_, window, _| window.focus(&click_focus))
                .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, _, cx| {
                    let k = &ev.keystroke;
                    // 貼り付けは Ctrl+Shift+V（mac は Cmd+V）
                    if k.key == "v" && ((k.modifiers.control && k.modifiers.shift) || k.modifiers.platform) {
                        if let Some(s) = cx.read_from_clipboard().and_then(|c| c.text()) {
                            this.term_send(s.as_bytes());
                        }
                    } else if let Some(b) = crate::term::key_bytes(k, app_cursor) {
                        this.term_send(&b);
                    }
                    cx.stop_propagation();
                }))
                .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, window, cx| {
                    if let Some(tv) = this.term.as_mut() {
                        let n = (f32::from(ev.delta.pixel_delta(window.line_height()).y) / TERM_LINE).round() as isize;
                        let cur = tv.parser.screen().scrollback() as isize;
                        tv.parser.set_scrollback((cur + n).max(0) as usize);
                        cx.notify();
                    }
                }))
                .children(lines)
                .when(exited, |d| d.child(div().text_color(c(pal::FAINT)).child(t("[exited]"))))
                .child(canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
                .child(
                    div()
                        .id("term-resize")
                        .absolute()
                        .top(px(-3.))
                        .left_0()
                        .w_full()
                        .h(px(6.))
                        .cursor_row_resize()
                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                            this.drag = Some(Drag::Term);
                            cx.stop_propagation();
                        })),
                )
            )
            // 開いたときは高さを 0 から伸ばし、会話もそれに合わせて押し上がる（中の端末の大きさは変えない）
            .with_animation(
                SharedString::from(closing.map_or("term-in".to_string(), |at| format!("term-out-{at:?}"))),
                Animation::new(MORPH).with_easing(ease_out_quint()),
                move |d, t| {
                    // 閉じるときは開くときの逆に縮める
                    let k = if closing.is_some() { 1. - t } else { t };
                    d.h(px(height * k)).opacity(k)
                },
            )
                .into_any_element(),
        )
    }

    /// 送信待ち。Bot が作業中で、まだ読んでいないメッセージを入力欄の上に並べる
    fn render_queue(&self, bot: &str) -> Option<AnyElement> {
        let q = self.model.queue.get(bot).filter(|q| !q.is_empty())?;
        let rows = q.iter().map(|m| {
            let line = m.content.lines().map(|l| l.trim().trim_start_matches("[botness]").trim()).find(|l| !l.is_empty()).unwrap_or("").to_string();
            h_flex()
                .gap_3()
                .h(px(28.))
                .px_3()
                .items_center()
                .text_sm()
                .child(div().flex_none().text_xs().text_color(c(pal::FAINT)).child(source_label(&m.source)))
                .child(div().flex_1().min_w_0().truncate().text_color(c(pal::MUTED)).child(line))
                .overflow_hidden()
                .with_animation(("queue", m.msg_id as usize), Animation::new(MORPH).with_easing(ease_out_quint()), |d, t| d.opacity(t).h(px(28. * t)))
        });
        Some(
            div()
                .pr_8()
                .pl(px(32. + GUTTER))
                .pb_2()
                .child(
                    v_flex()
                        .py_1()
                        .rounded(px(10.))
                        .border_1()
                        .border_color(c(pal::LINE))
                        .child(div().px_3().pt_1().text_xs().text_color(c(pal::MUTED)).child(tf("Queued ({n})", &[("n", &q.len())])))
                        .children(rows),
                )
                .into_any_element(),
        )
    }

    /// 処理中の表示。入力欄の上に、回るアイコン・今していること・経過時間を出す。
    /// しばらく何も届いていなければ、それも出す（送信の順番待ちや再試行で止まって見えるとき）
    fn render_activity(&self) -> Option<AnyElement> {
        let b = self.model.selected_bot().filter(|b| b.status == BotStatus::Running)?;
        let id = b.bot_id.as_str();
        let what = match self.model.activity(id) {
            crate::model::Activity::Tool(call) => {
                let name = call["name"].as_str().unwrap_or("").to_string();
                let args = match &call["arguments"] {
                    Value::String(s) => serde_json::from_str(s).unwrap_or(Value::String(s.clone())),
                    v => v.clone(),
                };
                let arg = key_arg(&args);
                let arg = arg.lines().next().unwrap_or("").to_string();
                format!("{} {arg}", active_verb(&name))
            }
            crate::model::Activity::Thinking => t("Thinking").to_string(),
            crate::model::Activity::Writing => t("Writing a reply").to_string(),
            crate::model::Activity::Calling => t("Preparing a tool call").to_string(),
            crate::model::Activity::Waiting => t("Waiting for the model").to_string(),
        };
        let since = |m: &HashMap<String, std::time::Instant>| m.get(id).map(|t| t.elapsed().as_secs()).unwrap_or(0);
        let fmt = |s: u64| if s < 60 { format!("{s}s") } else { format!("{}m {:02}s", s / 60, s % 60) };
        let total = since(&self.model.running_since);
        let quiet = since(&self.model.last_output);
        let spinner = Icon::new(IconName::LoaderCircle).size_4().text_color(c(pal::AMBER)).with_animation(
            "activity-spin",
            Animation::new(Duration::from_millis(900)).repeat(),
            |icon, t| icon.transform(Transformation::rotate(percentage(t))),
        );
        Some(
            h_flex()
                .pl(px(32. + GUTTER))
                .pr_8()
                .pb_2()
                .gap_2()
                .items_center()
                .text_sm()
                .child(spinner)
                .child(div().text_color(c(pal::TEXT)).child(tf("{who} is working", &[("who", &self.model.name_of(id))])))
                .child(div().min_w_0().truncate().text_color(c(pal::MUTED)).child(what))
                .child(div().flex_none().text_color(c(pal::FAINT)).child(fmt(total)))
                .when(quiet >= QUIET_SECS, |d| d.child(div().flex_none().text_xs().text_color(c(pal::FAINT)).child(tf("· no output for {time}", &[("time", &fmt(quiet))]))))
                .into_any_element(),
        )
    }

    /// 右上のアイコンのボタンの並び（選んでいる Bot の操作）。名前は吹き出しで出す
    fn render_toolbar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let b = self.model.selected_bot().cloned()?;
        let tool = |key: &'static str, icon: Icon, tip: &'static str, active: bool| {
            div()
                .id(key)
                .size(px(28.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .cursor_pointer()
                .when(active, |d| d.bg(c(pal::LINE)).text_color(c(pal::TEXT)))
                .when(!active, |d| d.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                .child(icon.size_4())
                .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(tip).build(window, cx))
        };
        let send = |msg: fn(String) -> TuiToDaemon| {
            let id = b.bot_id.clone();
            cx.listener(move |this: &mut Self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>| {
                this.send(msg(id.clone()));
                cx.notify();
            })
        };
        let ws = tool("tb-workspace", Icon::new(IconName::PanelRight), "Workspace", self.ws_open).on_click(cx.listener(|this, _, _, cx| this.toggle_ws(cx)));
        let term = tool("tb-terminal", Icon::new(IconName::SquareTerminal), t("Terminal"), self.term.is_some()).on_click(cx.listener(|this, _, window, cx| this.toggle_term(window, cx)));
        let id = b.bot_id.clone();
        let settings = tool("tb-settings", Icon::new(IconName::Settings), "Edit settings", self.settings.is_some())
            .on_click(cx.listener(move |this, _, window, cx| {
                // 設定を開いていればもう一度押して閉じる
                if this.settings.is_some() {
                    this.settings = None;
                    this.saving = false;
                    cx.notify();
                } else {
                    this.open_settings(id.clone(), window, cx)
                }
            }));
        Some(
            h_flex()
                .gap_1()
                .when(b.status == BotStatus::Running, |d| d.child(tool("tb-interrupt", Icon::new(Ico::Stop), t("Interrupt"), false).on_click(send(|b| TuiToDaemon::CancelBot { bot_id: b }))))
                .when(matches!(b.status, BotStatus::Stopped | BotStatus::Error), |d| {
                    d.child(tool("tb-start", Icon::new(Ico::Play), t("Start"), false).on_click(send(|b| TuiToDaemon::StartBot { bot_id: b })))
                })
                .when(!matches!(b.status, BotStatus::Stopped), |d| {
                    d.child(tool("tb-stop", Icon::new(Ico::Power), t("Stop container"), false).on_click(send(|b| TuiToDaemon::StopBot { bot_id: b })))
                })
                .child(tool("tb-reload", Icon::new(Ico::Refresh), t("Reload settings"), false).on_click(send(|b| TuiToDaemon::ReloadBot { bot_id: b })))
                .child(term)
                .child(settings)
                .child(ws)
                .into_any_element(),
        )
    }

    /// Workspace 欄の 1 行の土台（T3 Code の詳細の欄の行: 高さ 32、角丸 8、左右 10、間 10、13px の中太、本文の 80% の明るさ）
    fn ws_row(id: impl Into<ElementId>) -> Stateful<Div> {
        h_flex()
            .id(id)
            .h(px(WS_ROW))
            .px(px(10.))
            .gap(px(10.))
            .rounded(px(8.))
            .items_center()
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(c(pal::TEXT).opacity(0.8))
    }

    /// ワークスペース欄。アイコン・見出し・右の補足の行を、細い線で区切った節に並べたカード
    fn render_ws_panel(&self, bot: &str, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        // 1 行: 左にアイコン、見出し、右に補足（矢印や数）。T3 Code の詳細の欄の行と同じ寸法
        let row = |id: SharedString, icon: Icon, label: AnyElement, right: Option<AnyElement>| {
            Self::ws_row(id).child(div().w(px(16.)).flex_none().flex().justify_center().child(icon.size_4())).child(div().flex_1().min_w_0().flex().items_center().gap_2().child(label)).children(right)
        };
        let muted = |s: String| div().min_w_0().truncate().text_color(c(pal::MUTED)).child(s).into_any_element();
        let strong = |s: String| div().min_w_0().truncate().child(s).into_any_element();
        // 節: 左右 8、上 8、下 10。節の間は薄い線（T3 Code の border-border/65）
        let section = || v_flex().px_2().pt_2().pb(px(10.)).border_t_1().border_color(c(pal::LINE).opacity(0.65));
        let card = v_flex().w_full().max_h_full();
        let ws = self.ws.as_ref().filter(|w| w.bot_id == bot);

        // 場所と取り直し
        let copy = ws.map(|w| w.host_root.clone()).unwrap_or_default();
        let id = bot.to_string();
        // 行の右の操作は T3 Code の詳細の欄のアイコンボタン（24px、角丸 6、乗せると白 8%）
        let action = |key: &'static str, icon: Icon, tip: &'static str| {
            div()
                .id(key)
                .size(px(24.))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .cursor_pointer()
                .text_color(c(pal::MUTED))
                .hover(|s| s.bg(c(pal::LINE)).text_color(c(pal::TEXT)))
                .child(icon.size_4())
                .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(tip).build(window, cx))
        };
        let actions = h_flex()
            .gap_0p5()
            .child(action("ws-copy", Icon::new(IconName::Folder), t("Copy path")).on_click(cx.listener(move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                this.model.set_status(tf("Copied {copy}", &[("copy", &copy)]));
                cx.notify();
            })))
            .child(action("ws-refresh", Icon::from(Ico::Refresh), t("Refresh")).on_click(cx.listener(move |this, _, _, cx| {
                this.send(TuiToDaemon::GetWorkspace { bot_id: id.clone() });
                cx.notify();
            })));
        let top = v_flex().px_2().pt_2().pb(px(10.)).child(row(
            "ws-loc".into(),
            ico(IconName::Bot, c(pal::MUTED)),
            strong(format!("{} · {}", self.model.name_of(bot), ws.map_or("/workspace", |w| w.focus.as_str()))),
            Some(actions.into_any_element()),
        ));
        let mut card = card.child(top);
        let Some(ws) = ws else {
            let spin = Icon::new(IconName::LoaderCircle)
                .size_4()
                .text_color(c(pal::FAINT))
                .with_animation("ws-spin", Animation::new(Duration::from_millis(900)).repeat(), |i, t| i.transform(Transformation::rotate(percentage(t))));
            let loading = h_flex()
                .h(px(WS_ROW))
                .px(px(10.))
                .gap(px(10.))
                .rounded(px(8.))
                .items_center()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c(pal::TEXT).opacity(0.8))
                .child(div().w(px(16.)).flex_none().flex().justify_center().child(spin))
                .child(muted(t("Loading…").into()));
            return card.child(section().child(loading)).into_any_element();
        };

        // リポジトリごとに 1 節: ブランチ、最新のコミット、コミットしていない変更
        if ws.repos.is_empty() {
            card = card.child(section().child(row("ws-norepo".into(), ico(Ico::GitBranch, c(pal::FAINT)), muted(t("No git repository").into()), None)));
        }
        for (ix, r) in ws.repos.iter().enumerate() {
            let (a, d) = r.files.iter().fold((0, 0), |(a, d), f| (a + f.added, d + f.removed));
            let key = format!("ws-files-{}", r.path);
            let open = self.expanded.contains(&key);
            let mut right = h_flex().gap_2().items_center().text_xs().text_color(c(pal::MUTED));
            if r.path != "." {
                right = right.child(div().text_color(c(pal::FAINT)).child(r.path.clone()));
            }
            if let Some((up, down)) = r.ahead_behind.filter(|(u, d)| u + d > 0) {
                right = right.child(format!("↑{up} ↓{down}"));
            }
            let toggle_key = key.clone();
            // ドロップダウン: ブランチの一覧（今のブランチも含む。1 つだけでも出す）。ブランチの行のすぐ下に出す
            let branch_list: Vec<AnyElement> = if open {
                let names = if r.branches.is_empty() { vec![r.branch.clone()] } else { r.branches.clone() };
                names
                    .into_iter()
                    .map(|b| {
                        let current = b == r.branch;
                        h_flex()
                            .h(px(28.))
                            .pl(px(36.))
                            .pr(px(10.))
                            .gap_2()
                            .items_center()
                            .text_sm()
                            .child(div().w(px(14.)).flex_none().when(current, |d| d.child(ico(IconName::Check, c(pal::TEXT)))))
                            .child(div().flex_1().min_w_0().truncate().text_color(if current { c(pal::TEXT) } else { c(pal::MUTED) }).child(b))
                            .into_any_element()
                    })
                    .collect()
            } else {
                vec![]
            };
            let mut sec = section()
                .child(
                    row(SharedString::from(format!("ws-branch-{ix}")), ico(Ico::GitBranch, c(pal::MUTED)), strong(r.branch.clone()), Some(
                        right.child(self.chevron(&toggle_key, open, IconName::ChevronDown, 0.5, c(pal::MUTED))).into_any_element(),
                    ))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal::LINE)))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(toggle_key.clone(), cx))),
                )
                .children(branch_list)
                .child(row(
                    SharedString::from(format!("ws-head-{ix}")),
                    ico(Ico::GitCommit, c(pal::MUTED)),
                    if r.head.is_empty() { muted(t("No commits yet").into()) } else { muted(r.head.clone()) },
                    None,
                ));
            let counts = h_flex()
                .gap_2()
                .text_xs()
                .font_family(mono.clone())
                .child(div().text_color(if a > 0 { c(pal::GREEN) } else { c(pal::FAINT) }).child(format!("+{a}")))
                .child(div().text_color(if d > 0 { c(pal::ROSE) } else { c(pal::FAINT) }).child(format!("-{d}")))
                .into_any_element();
            let label = h_flex()
                .gap_2()
                .child(div().text_color(c(pal::TEXT)).child(t("Changes")))
                .child(div().text_color(c(pal::FAINT)).child(if r.files.is_empty() { "clean".to_string() } else { format!("{} uncommitted", r.files.len()) }))
                .into_any_element();
            let changes = row(SharedString::from(format!("ws-changes-{ix}")), ico(Ico::FileDiff, c(pal::MUTED)), label, Some(counts));
            let changes = if r.files.is_empty() {
                changes
            } else {
                let (bot, repo) = (bot.to_string(), r.path.clone());
                changes.cursor_pointer().hover(|s| s.bg(c(pal::LINE))).on_click(cx.listener(move |this, _, _, cx| {
                    this.send(TuiToDaemon::GetRepoDiff { bot_id: bot.clone(), repo: repo.clone() });
                    cx.notify();
                }))
            };
            sec = sec.child(changes);
            // 開いているときは、Changes の下に変わったファイルを並べる
            if open {
                for f in r.files.iter().take(12) {
                    sec = sec.child(
                        h_flex()
                            .h(px(26.))
                            .pl(px(36.))
                            .pr(px(10.))
                            .gap_2()
                            .items_center()
                            .font_family(mono.clone())
                            .text_xs()
                            .text_color(c(pal::MUTED))
                            .child(div().w(px(10.)).flex_none().text_color(c(pal::FAINT)).child(f.status.clone()))
                            .child(div().flex_1().min_w_0().truncate().child(f.path.clone()))
                            .child(div().text_color(c(pal::GREEN)).child(format!("+{}", f.added)))
                            .child(div().text_color(c(pal::ROSE)).child(format!("-{}", f.removed))),
                    );
                }
                if r.files.len() > 12 {
                    sec = sec.child(div().pl(px(36.)).pb_1().text_xs().text_color(c(pal::FAINT)).child(format!("… {} more", r.files.len() - 12)));
                }
            }
            card = card.child(sec);
        }

        // この Bot が走らせたサブエージェント（新しい順）。行を押すと、頼んだ内容・使ったツール・最終報告を開く
        let bot_running = self.model.bots.iter().any(|b| b.bot_id == bot && b.status == BotStatus::Running);
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        let ago = |ms: i64| {
            let s = ((now_ms - ms).max(0) / 1000) as u64;
            if s < 60 {
                tf("{n}s ago", &[("n", &s)])
            } else if s < 3600 {
                tf("{n}m ago", &[("n", &(s / 60))])
            } else if s < 86_400 {
                tf("{n}h ago", &[("n", &(s / 3600))])
            } else {
                tf("{n}d ago", &[("n", &(s / 86_400))])
            }
        };
        let mut subs = section();
        if ws.subagents.is_empty() {
            subs = subs.child(row("ws-nosub".into(), ico(IconName::Bot, c(pal::FAINT)), muted(t("No subagents yet").into()), None));
        }
        // 終わったもの（中断を含む）は畳んだ行の下にまとめる
        let (mut done, mut n_done) = (v_flex(), 0);
        for (ix, s) in ws.subagents.iter().enumerate() {
            // 走っている記録でも、Bot が止まっていれば中断されたもの
            let live = s.status == "running" && bot_running;
            let mut els: Vec<AnyElement> = vec![];
            let icon: AnyElement = match s.status.as_str() {
                "running" if live => Icon::new(IconName::LoaderCircle)
                    .size_4()
                    .text_color(c(pal::AMBER))
                    .with_animation(SharedString::from(format!("sub-spin-{ix}")), Animation::new(Duration::from_millis(900)).repeat(), |i, t| {
                        i.transform(Transformation::rotate(percentage(t)))
                    })
                    .into_any_element(),
                "running" => ico(IconName::TriangleAlert, c(pal::FAINT)).size_4().into_any_element(),
                "completed" => ico(IconName::CircleCheck, c(pal::GREEN)).size_4().into_any_element(),
                _ => ico(IconName::CircleX, c(pal::ROSE)).size_4().into_any_element(),
            };
            let key = format!("ws-sub-{}", s.run_id);
            let open = self.expanded.contains(&key);
            let state = match s.status.as_str() {
                "running" if live => crate::i18n::t("running").to_string(),
                "running" => "interrupted".to_string(),
                st => st.to_string(),
            };
            let right = div().flex_none().text_size(px(11.)).font_weight(FontWeight::NORMAL).text_color(c(pal::MUTED)).child(tf("{n} steps · {state}", &[("n", &s.steps), ("state", &if live { state.clone() } else { ago(s.updated_at) })]));
            let first = s.prompt.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string();
            let k = key.clone();
            els.push(
                h_flex()
                    .id(SharedString::from(key.clone()))
                    .h(px(WS_ROW))
                    .px(px(10.))
                    .gap(px(10.))
                    .rounded(px(8.))
                    .items_center()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c(pal::TEXT).opacity(0.8))
                    .cursor_pointer()
                    .hover(|st| st.bg(c(pal::LINE)))
                    .child(div().w(px(16.)).flex_none().flex().justify_center().child(icon))
                    .child(div().flex_1().min_w_0().truncate().text_sm().text_color(c(pal::TEXT).opacity(0.85)).child(first))
                    .child(right)
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(k.clone(), cx)))
                    .into_any_element(),
            );
            if open {
                // 使ったツールを数でまとめる（bash ×5, fs_read ×3）
                let mut counts: Vec<(String, usize)> = vec![];
                for t in &s.tools {
                    match counts.iter_mut().find(|(n, _)| n == t) {
                        Some((_, c)) => *c += 1,
                        None => counts.push((t.clone(), 1)),
                    }
                }
                let tools = counts.iter().map(|(n, c)| format!("{n} ×{c}")).collect::<Vec<_>>().join(", ");
                let mut detail = v_flex()
                    .pl(px(36.))
                    .pr(px(10.))
                    .pb_2()
                    .gap_1p5()
                    .text_xs()
                    .text_color(c(pal::MUTED))
                    .child(div().text_color(c(pal::FAINT)).child(format!("{state} · {}", s.run_id)))
                    .child(div().line_height(relative(1.5)).child(s.prompt.clone()));
                if !tools.is_empty() {
                    detail = detail.child(div().font_family(mono.clone()).text_color(c(pal::FAINT)).child(tools));
                }
                if let Some(sum) = &s.summary {
                    detail = detail.child(div().pt_1().border_t_1().border_color(c(pal::LINE)).text_color(c(pal::TEXT)).line_height(relative(1.5)).child(sum.clone()));
                }
                els.push(self.appear(&key, detail));
            }
            if live {
                subs = subs.children(els);
            } else {
                done = done.children(els);
                n_done += 1;
            }
        }
        if n_done > 0 {
            let key = "ws-subs-done".to_string();
            let open = self.expanded.contains(&key);
            let k = key.clone();
            subs = subs.child(
                h_flex()
                    .id("ws-subs-done")
                    .h(px(WS_ROW))
                    .px(px(10.))
                    .gap(px(10.))
                    .rounded(px(8.))
                    .items_center()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c(pal::TEXT).opacity(0.8))
                    .cursor_pointer()
                    .hover(|st| st.bg(c(pal::LINE)))
                    .child(div().w(px(16.)).flex_none().flex().justify_center().child(self.chevron(&key, open, IconName::ChevronRight, 0.25, c(pal::FAINT))))
                    .child(div().flex_1().text_color(c(pal::MUTED)).child(tf("Finished subagents ({n})", &[("n", &n_done)])))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(k.clone(), cx))),
            );
            if open {
                subs = subs.child(self.appear(&key, done));
            }
        }
        card = card.child(subs);

        // この Bot の shared task の受け渡し場所。押すと場所を写す
        let mut arts = section();
        if ws.artifacts.is_empty() {
            arts = arts.child(row("ws-noart".into(), ico(Ico::Package, c(pal::FAINT)), muted(t("No shared tasks yet").into()), None));
        }
        for (ix, a) in ws.artifacts.iter().take(5).enumerate() {
            let path = format!("{}/{}", ws.artifacts_root, a.task_id);
            let right = div().text_size(px(11.)).font_weight(FontWeight::NORMAL).text_color(c(pal::MUTED)).child(if a.files.is_empty() { a.status.clone() } else { format!("{} · {}", a.files.len(), a.status) });
            arts = arts.child(
                row(SharedString::from(format!("ws-art-{ix}")), ico(Ico::Package, c(pal::MUTED)), muted(a.scope.clone()), Some(right.into_any_element()))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal::LINE)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(path.clone()));
                        this.model.set_status(tf("Copied {path}", &[("path", &path)]));
                        cx.notify();
                    })),
            );
        }
        card.child(arts).overflow_y_scrollbar().into_any_element()
    }

    /// ワークスペース欄の Changes から開く差分。ファイルごとの行を押すと、その差分を開閉する
    fn render_diff_pane(&self, p: &DiffPane, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let (a, d) = p.files.iter().fold((0, 0), |(a, d), f| (a + f.added, d + f.removed));
        let counts = |a: usize, d: usize| {
            h_flex()
                .gap_2()
                .text_xs()
                .font_family(mono.clone())
                .child(div().text_color(if a > 0 { c(pal::GREEN) } else { c(pal::FAINT) }).child(format!("+{a}")))
                .child(div().text_color(if d > 0 { c(pal::ROSE) } else { c(pal::FAINT) }).child(format!("-{d}")))
        };
        let icon_button = |id: &'static str, icon: Icon| {
            div().id(id).p_1().rounded(px(6.)).cursor_pointer().text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))).child(icon.size_4())
        };
        let (bot, repo) = (p.bot_id.clone(), p.repo.clone());
        let head = h_flex()
            .h(px(44.))
            .pl_5()
            .pr_3()
            .gap_3()
            .items_center()
            .border_b_1()
            .border_color(c(pal::LINE))
            .child(Icon::new(Ico::FileDiff).size_4().text_color(c(pal::MUTED)))
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(t("Changes")))
            .child(div().flex_1().min_w_0().truncate().text_sm().text_color(c(pal::FAINT)).child(if repo == "." { self.ws.as_ref().map_or("/workspace".to_string(), |w| w.focus.clone()) } else { repo.clone() }))
            .child(counts(a, d))
            .child(icon_button("diff-refresh", Icon::new(Ico::Refresh)).on_click(cx.listener(move |this, _, _, cx| {
                this.send(TuiToDaemon::GetRepoDiff { bot_id: bot.clone(), repo: repo.clone() });
                cx.notify();
            })))
            .child(icon_button("diff-close", Icon::new(IconName::Close)).on_click(cx.listener(|this, _, _, cx| {
                this.diff_pane = None;
                cx.notify();
            })));
        let mut body = v_flex().py_1();
        if p.files.is_empty() {
            body = body.child(div().px_5().py_3().text_sm().text_color(c(pal::MUTED)).child(t("No uncommitted changes.")));
        }
        for (ix, f) in p.files.iter().enumerate() {
            let key = format!("diff-{}-{}-{}", p.bot_id, p.repo, f.path);
            // 1 ファイルだけなら最初から開いておく
            let open = self.expanded.contains(&key) != (p.files.len() == 1);
            let (status_color, k) = (
                match f.status {
                    "A" => c(pal::GREEN),
                    "D" => c(pal::ROSE),
                    _ => c(pal::AMBER),
                },
                key.clone(),
            );
            body = body.child(
                h_flex()
                    .id(("diff-file", ix))
                    .h(px(32.))
                    .px_3()
                    .gap_2()
                    .items_center()
                    .text_sm()
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal::HOVER)))
                    .child(self.chevron(&key, open, IconName::ChevronRight, 0.25, c(pal::FAINT)))
                    .child(div().w(px(12.)).flex_none().text_xs().font_family(mono.clone()).text_color(status_color).child(f.status))
                    .child(div().flex_1().min_w_0().truncate().child(f.path.clone()))
                    .child(counts(f.added, f.removed))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(k.clone(), cx))),
            );
            if open {
                let mut lines = v_flex().mx_3().mb_2().py_1().rounded(px(6.)).border_1().border_color(c(pal::LINE)).font_family(mono.clone()).text_xs();
                for l in f.lines.iter().take(DIFF_FILE_LINES) {
                    let add = l.starts_with('+');
                    let del = l.starts_with('-');
                    let hunk = l.starts_with("@@");
                    lines = lines.child(
                        div()
                            .px_2()
                            .line_height(relative(1.7))
                            .truncate()
                            .when(add, |d| d.bg(c(pal::ADD_BG)).text_color(c(pal::TEXT)))
                            .when(del, |d| d.bg(c(pal::DEL_BG)).text_color(c(pal::TEXT)))
                            .when(hunk, |d| d.text_color(c(pal::FAINT)))
                            .when(!add && !del && !hunk, |d| d.text_color(c(pal::MUTED)))
                            .child(if l.is_empty() { " ".to_string() } else { l.clone() }),
                    );
                }
                if f.lines.len() > DIFF_FILE_LINES {
                    lines = lines.child(div().px_2().text_color(c(pal::FAINT)).child(tf("… {n} more lines", &[("n", &(f.lines.len() - DIFF_FILE_LINES))])));
                }
                body = body.child(self.appear(&key, lines));
            }
        }
        v_flex()
            .size_full()
            .child(head)
            .child(div().flex_1().min_h_0().child(body.overflow_y_scrollbar()))
            .into_any_element()
    }

    /// サイドバーで押した共有タスクを、サイドバーの右に重ねたカードで見せる。外を押すか × で閉じる
    fn render_task_preview(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = self.task_preview.clone()?;
        let height = f32::from(window.viewport_size().height) - 2. * WS_MARGIN;
        let status_of = |s: &str| match s {
            "done" => (crate::i18n::t("done"), c(pal::GREEN)),
            "failed" => (crate::i18n::t("failed"), c(pal::ROSE)),
            "claimed" => (crate::i18n::t("in progress"), c(pal::AMBER)),
            _ => (crate::i18n::t("queued"), c(pal::FAINT)),
        };
        let heading = |s: &'static str| div().px_5().pt_3().pb_1().text_xs().text_color(c(pal::FAINT)).child(s);
        let section = || v_flex().pb_3().border_t_1().border_color(c(pal::LINE));
        let mut card = v_flex()
            .id("task-preview")
            // 重なっている下の要素（タイムラインなど）にホイールやクリックを渡さない
            .occlude()
            .w(px(460.))
            .max_h(px(height))
            .bg(c(pal::SURFACE))
            .border_1()
            .border_color(c(pal::LINE))
            .rounded(px(14.))
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                if let Some(id) = this.task_preview.take() {
                    this.task_closed = Some((id, std::time::Instant::now()));
                }
                cx.notify();
            }));
        let Some(t) = self.task_detail.as_ref().filter(|t| t.task_id == id) else {
            card = card.child(div().px_5().py_4().text_sm().text_color(c(pal::MUTED)).child(t("Loading…")));
            return Some(deferred(anchored().position(point(px(240.), px(WS_MARGIN))).child(card)).with_priority(2).into_any_element());
        };
        let (word, color) = status_of(&t.status);
        let head = v_flex()
            .px_5()
            .pt_4()
            .pb_3()
            .gap_1p5()
            .child(
                h_flex()
                    .gap_3()
                    .items_start()
                    .child(div().flex_1().min_w_0().text_base().font_weight(FontWeight::SEMIBOLD).child(t.scope.clone()))
                    .child(
                        div()
                            .id("task-preview-close")
                            .p_1()
                            .rounded(px(6.))
                            .cursor_pointer()
                            .text_color(c(pal::MUTED))
                            .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                            .child(Icon::new(IconName::Close).size_4())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.task_preview = None;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .child(div().text_color(color).child(word))
                    .child(div().text_color(c(pal::FAINT)).child("·"))
                    .child(self.bot_avatar(&t.target_bot, 14.))
                    .child(div().text_color(c(pal::MUTED)).child(self.model.name_of(&t.target_bot)))
                    .child(div().text_color(c(pal::FAINT)).child("·"))
                    .child(div().min_w_0().truncate().font_family(cx.theme().mono_font_family.clone()).text_color(c(pal::FAINT)).child(t.task_id.clone())),
            );
        // 待っているタスク・待たれているタスク
        let link_rows = |list: &[botness_protocol::SharedTaskSummary]| -> Vec<AnyElement> {
            list.iter()
                .map(|d| {
                    let (w, col) = status_of(&d.status);
                    h_flex()
                        .h(px(28.))
                        .px_5()
                        .gap_3()
                        .items_center()
                        .text_sm()
                        .child(div().size(px(7.)).flex_none().rounded_full().bg(col))
                        .child(div().flex_1().min_w_0().truncate().text_color(c(pal::MUTED)).child(d.scope.clone()))
                        .child(div().text_xs().text_color(c(pal::FAINT)).child(format!("{} · {w}", self.model.name_of(&d.target_bot))))
                        .into_any_element()
                })
                .collect()
        };
        let mut body = v_flex();
        if !t.depends_on.is_empty() {
            body = body.child(section().child(heading(crate::i18n::t("Waits for"))).children(link_rows(&t.depends_on)));
        }
        if !t.dependents.is_empty() {
            body = body.child(section().child(heading(crate::i18n::t("Unblocks"))).children(link_rows(&t.dependents)));
        }
        body = body.child(
            section()
                .child(heading(crate::i18n::t("Request")))
                .child(div().px_5().text_sm().text_color(c(pal::MUTED)).child(md(format!("task-prompt-{}", t.task_id), &t.prompt, window, cx))),
        );
        if let Some(s) = &t.summary {
            body = body.child(section().child(heading("SUMMARY.md")).child(div().px_5().text_sm().child(md(format!("task-summary-{}", t.task_id), s, window, cx))));
        }
        if !t.artifacts.is_empty() {
            let files = t.artifacts.iter().map(|f| {
                div().px_2().py_0p5().rounded(px(5.)).bg(c(pal::HOVER)).text_xs().font_family(cx.theme().mono_font_family.clone()).text_color(c(pal::MUTED)).child(f.clone())
            });
            body = body.child(
                section()
                    .child(heading(crate::i18n::t("Artifacts")))
                    .child(h_flex().px_5().gap_1p5().flex_wrap().child(ico(Ico::Package, c(pal::FAINT))).children(files)),
            );
        }
        if !t.events.is_empty() {
            let rows = t.events.iter().rev().take(10).map(|e| {
                let first: String = e.content.lines().take(3).collect::<Vec<_>>().join("\n");
                v_flex()
                    .px_5()
                    .py_1()
                    .gap_0p5()
                    .child(h_flex().gap_2().text_xs().child(div().text_color(c(pal::TEXT)).child(format!("@{}", e.author_bot))).child(div().text_color(c(pal::FAINT)).child(e.kind.clone())))
                    .child(div().text_xs().text_color(c(pal::MUTED)).line_height(relative(1.5)).child(first))
            });
            body = body.child(section().child(heading(crate::i18n::t("Activity"))).children(rows));
        }
        card = card.child(head).child(div().flex_1().min_h_0().child(body.overflow_y_scrollbar()));
        Some(deferred(anchored().position(point(px(240.), px(WS_MARGIN))).child(card)).with_priority(2).into_any_element())
    }

    /// 発言者名と本文を、左の通し番号の溝とそろえて並べる
    fn turn(at: Option<i64>, who: Option<impl IntoElement>, body: impl IntoElement) -> Div {
        h_flex()
            .items_start()
            .px_8()
            .py_2p5()
            .gap_3()
            .child(
                div().w(px(32.)).flex_none().pt(px(2.)).text_xs().text_color(c(pal::FAINT)).text_right().whitespace_nowrap().child(at.map(clock).unwrap_or_default()),
            )
            .child(v_flex().flex_1().min_w_0().gap_1().children(who).child(body))
    }

    /// 1 行に畳んだ行（アイコン・見出しの部品・›）。クリックで key を開閉し、開いていれば body を下に出す
    #[allow(clippy::too_many_arguments)]
    fn fold_row(
        &self,
        key: String,
        icon: AnyElement,
        parts: Vec<AnyElement>,
        color: Hsla,
        pulse: bool,
        body: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.expanded.contains(&key);
        let k = key.clone();
        // 部品をこの行の flex に直接並べる。間に箱を挟むと長いコマンドが省略されずに列からはみ出す
        let row = h_flex()
            .id(SharedString::from(format!("fold-{key}")))
            .w_full()
            .min_w_0()
            .gap_1p5()
            .py_0p5()
            .text_sm()
            .text_color(color)
            .cursor_pointer()
            .hover(|s| s.text_color(c(pal::TEXT)))
            .child(div().w(px(16.)).mr_0p5().flex_none().flex().justify_center().child(icon))
            .children(parts)
            .child(self.chevron(&key, open, IconName::ChevronRight, 0.25, c(pal::FAINT)))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(k.clone(), cx)));
        let row = if pulse {
            row.with_animation(
                SharedString::from(format!("pulse-{key}")),
                Animation::new(Duration::from_millis(1400)).repeat().with_easing(pulsating_between(0.35, 1.0)),
                |d, t| d.opacity(t),
            )
            .into_any_element()
        } else {
            row.into_any_element()
        };
        v_flex()
            .w_full()
            .min_w_0()
            .child(row)
            .when_some(body.filter(|_| open), |d, b| d.child(self.appear(&key, div().pl(px(26.)).pt_1().pb_1p5().child(b))))
            .into_any_element()
    }

    fn render_call(&self, call: &Value, cx: &mut Context<Self>) -> AnyElement {
        let id = call["id"].as_str().unwrap_or("").to_string();
        let name = call["name"].as_str().unwrap_or("").to_string();
        let args = match &call["arguments"] {
            Value::String(s) => serde_json::from_str(s).unwrap_or(Value::String(s.clone())),
            v => v.clone(),
        };
        let mono = cx.theme().mono_font_family.clone();
        let result = self.model.result_for(&id).cloned();
        let waiting = self.model.selected_bot().is_some_and(|b| b.status == BotStatus::WaitingItem);
        let err = result.as_ref().is_some_and(|r| r.payload["is_error"].as_bool() == Some(true));
        let icon = ico(tool_icon(&name), if err { c(pal::ROSE) } else { c(pal::FAINT) }).into_any_element();
        // 複数行のコマンドでも 1 行に収める
        let what = key_arg(&args);
        let what = match what.split_once('\n') {
            Some((first, _)) => format!("{first} …"),
            None => what,
        };
        let mut parts = vec![div().flex_none().child(call_verb(&name)).into_any_element()];
        if !what.is_empty() {
            parts.push(div().min_w_0().truncate().child(what).into_any_element());
        }
        let pending = result.is_none();
        if pending && waiting {
            parts.push(div().flex_none().text_color(c(pal::AMBER)).child(format!("· {}", t("Waiting on you"))).into_any_element());
        }
        let color = if err { c(pal::ROSE) } else { c(pal::MUTED) };
        let body: Option<AnyElement> = result.map(|r| match superseded_reason(&r) {
            Some(reason) => div().text_xs().italic().text_color(c(pal::FAINT)).child(cleared_reason(&reason)).into_any_element(),
            None => {
                let content = r.payload["content"].as_str().unwrap_or("").trim_end();
                // 巨大な出力で描画が重くならないように行数を抑える
                let lines: Vec<&str> = content.lines().collect();
                let mut text = lines[..lines.len().min(OUTPUT_LINES)].join("\n");
                if lines.len() > OUTPUT_LINES {
                    text.push_str(&format!("\n{}", tf("… {n} more lines", &[("n", &(lines.len() - OUTPUT_LINES))])));
                }
                div()
                    .pl_3()
                    .border_l_1()
                    .border_color(if err { c(pal::ROSE) } else { c(pal::LINE) })
                    .font_family(mono)
                    .text_xs()
                    .line_height(relative(1.55))
                    .text_color(if err { c(pal::ROSE) } else { c(pal::MUTED) })
                    .child(if text.is_empty() { "(no output)".to_string() } else { text })
                    .into_any_element()
            }
        });
        let row = self.fold_row(id.clone(), icon, parts, color, pending && !waiting, body, cx);
        // view_image の結果は、人にも画像をそのまま見せる（Bot が描いた図など）
        match self.model.result_for(&id).and_then(|r| r.payload.get("image").cloned()).and_then(|i| decode_image(&i)) {
            Some(image) => v_flex().gap_1().child(row).child(div().pl(px(26.)).child(img(image).max_w(px(560.)).max_h(px(420.)).rounded(px(8.)))).into_any_element(),
            None => row,
        }
    }

    fn render_entry(&self, e: &TimelineEntry, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match e.role.as_str() {
            "user" => {
                let text = e.payload["text"].as_str().unwrap_or("").to_string();
                if e.payload.get("after_seq").is_some() {
                    // 要約: 区切り線の上に小さく。クリックで中身を開く
                    let summary = text.split_once('\n').map(|(_, rest)| rest.to_string()).unwrap_or_default();
                    let key = format!("summary-{}", e.seq);
                    let open = self.expanded.contains(&key);
                    return v_flex()
                        .px_8()
                        .py_3()
                        .child(
                            h_flex()
                                .id(SharedString::from(key.clone()))
                                .gap_3()
                                .cursor_pointer()
                                .child(div().flex_1().h(px(1.)).bg(c(pal::LINE)))
                                .child(div().text_xs().text_color(c(pal::FAINT)).hover(|s| s.text_color(c(pal::TEXT))).child(if open {
                                    t("Hide summary")
                                } else {
                                    t("Earlier turns were summarized")
                                }))
                                .child(div().flex_1().h(px(1.)).bg(c(pal::LINE)))
                                .on_click(cx.listener(move |this, _, _, cx| this.toggle(key.clone(), cx))),
                        )
                        .when(open, |d| d.child(div().pt_3().pl(px(44.)).text_sm().text_color(c(pal::MUTED)).child(summary)))
                        .into_any_element();
                }
                let source = e.payload["source"].as_str().unwrap_or("user");
                // 前に付いた共有コンテキストの更新は、発言と分けて畳んだ 1 行にする
                let (ctx, body) = split_context(&text, e.payload["context_len"].as_u64());
                let ctx_row = ctx.map(|c| {
                    let n = c.lines().filter(|l| l.strip_prefix('#').is_some_and(|r| r.starts_with(|ch: char| ch.is_ascii_digit()) && r.contains(" @"))).count();
                    self.system_row(format!("ctx-{}", e.seq), t("Shared context"), &tf("{n} update(s) from other bots", &[("n", &n)]), &c, cx)
                });
                if source == "answer" {
                    // async の質問への答え: 問いを小さく、答えを吹き出しで
                    let (q, a) = split_answer(&body);
                    // 人の答えなので、人の発言と同じ右寄せの吹き出し。上に何への答えかを小さく
                    let head = if q.is_empty() { source_label(source).to_string() } else { format!("{} · {q}", source_label(source)) };
                    let col = v_flex()
                        .w_full()
                        .items_end()
                        .gap_1()
                        .child(div().max_w(relative(0.8)).truncate().text_xs().text_color(c(pal::FAINT)).child(head))
                        .child(div().max_w(relative(0.8)).px_4().py_2p5().rounded(px(16.)).bg(c(pal::SURFACE)).text_color(c(pal::TEXT)).child(md(format!("md-ans-{}", e.seq), a, window, cx)));
                    return Self::turn(Some(e.created_at), None::<Div>, v_flex().gap_2().children(ctx_row).child(col)).into_any_element();
                }
                if matches!(source, "user" | "deliverable_changes") {
                    // 人の発言は右寄せの吹き出し（見出しは付けない）
                    let bubble = (!body.trim().is_empty()).then(|| {
                        h_flex().w_full().justify_end().child(
                            div().max_w(relative(0.8)).px_4().py_2p5().rounded(px(16.)).bg(c(pal::SURFACE)).text_color(c(pal::TEXT)).child(md(format!("md-user-{}", e.seq), &body, window, cx)),
                        )
                    });
                    let who = (source != "user").then(|| div().text_xs().text_color(c(pal::MUTED)).child(source_label(source)));
                    return Self::turn(Some(e.created_at), who, v_flex().gap_2().children(ctx_row).children(bubble)).into_any_element();
                }
                // Bot への依頼や botness の注記は、小さく畳んだ 1 行にする（開くと全文）
                let preview = if source == "system" {
                    note_summary(&body).to_string()
                } else {
                    body.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('[')).unwrap_or("").to_string()
                };
                let main = self.system_row(format!("sys-{}", e.seq), source_label(source), &preview, &body, cx);
                Self::compact(Some(e.created_at), v_flex().children(ctx_row).child(main)).into_any_element()
            }
            _ => div().into_any_element(),
        }
    }

    /// 番号の列だけ揃えた、見出しの無い詰めた行
    fn compact(at: Option<i64>, body: impl IntoElement) -> Div {
        h_flex()
            .items_start()
            .px_8()
            .py_1()
            .gap_3()
            .child(
                div().w(px(32.)).flex_none().pt(px(2.)).text_xs().text_color(c(pal::FAINT)).text_right().whitespace_nowrap().child(at.map(clock).unwrap_or_default()),
            )
            .child(div().flex_1().min_w_0().child(body))
    }

    /// Bot や人ではない文（botness の注記、shared task の依頼、共有コンテキスト）を畳んだ 1 行
    fn system_row(&self, key: String, kind: &str, preview: &str, full: &str, cx: &mut Context<Self>) -> AnyElement {
        let icon = ico(IconName::Info, c(pal::FAINT)).into_any_element();
        let parts = vec![
            div().flex_none().text_xs().child(kind.to_string()).into_any_element(),
            div().min_w_0().truncate().text_xs().text_color(c(pal::FAINT)).child(preview.trim_start_matches("[botness] ").to_string()).into_any_element(),
        ];
        let body = div().text_xs().line_height(relative(1.55)).text_color(c(pal::MUTED)).child(full.trim().to_string()).into_any_element();
        self.fold_row(key, icon, parts, c(pal::MUTED), false, Some(body), cx)
    }

    /// 思考 1 つを畳んだ 1 行（開くと全文）
    fn thought_row(&self, seq: u64, thinking: &str, cx: &mut Context<Self>) -> AnyElement {
        let icon = ico(Ico::Brain, c(pal::FAINT)).into_any_element();
        let body = div().text_sm().italic().text_color(c(pal::FAINT)).child(thinking.to_string()).into_any_element();
        // 何を考えたかの書き出しを薄く添える
        let first = thinking.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string();
        let parts = vec![
            div().flex_none().child(t("Thought")).into_any_element(),
            div().min_w_0().truncate().text_color(c(pal::FAINT)).child(first).into_any_element(),
        ];
        self.fold_row(format!("think-{seq}"), icon, parts, c(pal::MUTED), false, Some(body), cx)
    }

    /// 続けて呼んだツールをまとめた 1 行（「3 個のコマンドを実行しました」）。開くと 1 つずつの行が並ぶ
    fn calls_row(&self, calls: &[Value], cx: &mut Context<Self>) -> AnyElement {
        let name = |c: &Value| c["name"].as_str().unwrap_or("").to_string();
        let (mut ran, mut changed) = (0, 0);
        for c in calls {
            match name(c).as_str() {
                "bash" => ran += 1,
                "fs_edit" | "fs_write" | "apply" => changed += 1,
                _ => {}
            }
        }
        let other = calls.len() - ran - changed;
        let mut label = vec![];
        if ran > 0 {
            label.push(tf("Ran {n} command(s)", &[("n", &ran)]));
        }
        if changed > 0 {
            label.push(tf("Changed {n} file(s)", &[("n", &changed)]));
        }
        if other > 0 {
            label.push(tf("{n} other action(s)", &[("n", &other)]));
        }
        let results: Vec<Option<&TimelineEntry>> = calls.iter().map(|c| self.model.result_for(c["id"].as_str().unwrap_or(""))).collect();
        let pending = results.iter().any(Option::is_none);
        let err = results.iter().flatten().any(|r| r.payload["is_error"].as_bool() == Some(true));
        let waiting = self.model.selected_bot().is_some_and(|b| b.status == BotStatus::WaitingItem);
        let icon = if ran == calls.len() { IconName::SquareTerminal.into() } else { Icon::from(Ico::Wrench) };
        let icon = icon.size_4().text_color(if err { c(pal::ROSE) } else { c(pal::FAINT) }).into_any_element();
        let parts = vec![div().min_w_0().truncate().child(label.join(t(", "))).into_any_element()];
        let body = v_flex().gap_1().children(calls.iter().map(|c| self.render_call(c, cx))).into_any_element();
        let key = format!("calls-{}", calls[0]["id"].as_str().unwrap_or(""));
        self.fold_row(key, icon, parts, c(pal::MUTED), pending && !waiting, Some(body), cx)
    }

    /// 続けて動いた Bot の応答 1 まとまり。途中の発言はそのまま並べ、続けて呼んだツールは 1 行にまとめる。
    /// ツールを呼ばずに返答して終えたら、その返答だけを出し、ほかは「作業の記録」に畳む
    fn render_group(&mut self, seqs: &[u64], live: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        enum Seg {
            Calls(Vec<Value>),
            Other(AnyElement),
        }
        let bot = self.model.selected.clone().unwrap_or_default();
        let entries: Vec<TimelineEntry> = seqs.iter().filter_map(|s| self.model.entry(*s).cloned()).collect();
        let answer = entries
            .last()
            .filter(|e| !live && e.role == "assistant" && e.payload["tool_calls"].as_array().is_none_or(|a| a.is_empty()))
            .map(|e| e.payload["text"].as_str().unwrap_or("").trim().to_string())
            .filter(|t| !t.is_empty());
        let mut segs: Vec<Seg> = vec![];
        for (i, e) in entries.iter().enumerate() {
            if e.role == "user" {
                // 作業の途中に botness が入れた注記
                let text = e.payload["text"].as_str().unwrap_or("");
                segs.push(Seg::Other(self.system_row(format!("sys-{}", e.seq), "botness", note_summary(text), text, cx)));
                continue;
            }
            let thinking = e.payload["thinking"].as_str().unwrap_or("").trim();
            if !thinking.is_empty() {
                segs.push(Seg::Other(self.thought_row(e.seq, thinking, cx)));
            }
            let text = e.payload["text"].as_str().unwrap_or("").trim();
            if !text.is_empty() && !(answer.is_some() && i + 1 == entries.len()) {
                let el = div().py_0p5().text_sm().text_color(c(pal::MUTED)).child(md(format!("md-step-{}", e.seq), text, window, cx));
                segs.push(Seg::Other(el.into_any_element()));
            }
            let calls = e.payload["tool_calls"].as_array().cloned().unwrap_or_default();
            if !calls.is_empty() {
                match segs.last_mut() {
                    Some(Seg::Calls(v)) => v.extend(calls),
                    _ => segs.push(Seg::Calls(calls)),
                }
            }
        }
        let n_calls: usize = segs.iter().map(|s| if let Seg::Calls(v) = s { v.len() } else { 0 }).sum();
        let mut items: Vec<AnyElement> = segs
            .into_iter()
            .map(|s| match s {
                Seg::Calls(v) if v.len() == 1 => self.render_call(&v[0], cx),
                Seg::Calls(v) => self.calls_row(&v, cx),
                Seg::Other(el) => el,
            })
            .collect();
        if live {
            // 描画が重くならないように末尾だけ持つ
            let live_text = self.model.live.get(&bot).cloned().unwrap_or_default();
            let tail: Vec<&str> = live_text.lines().rev().take(LIVE_KEEP_LINES).collect::<Vec<_>>().into_iter().rev().collect();
            let caret = div().w(px(7.)).h(px(15.)).flex_none().bg(c(pal::TEXT)).with_animation(
                "caret",
                Animation::new(Duration::from_millis(1000)).repeat().with_easing(pulsating_between(0.0, 0.9)),
                |d, t| d.opacity(t),
            );
            // min_w_0 がないと、改行のない長い行が列の幅を押し広げて右にはみ出す
            items.push(
                h_flex().items_end().gap_1().child(div().min_w_0().text_sm().text_color(c(pal::MUTED)).child(tail.join("\n"))).child(caret).into_any_element(),
            );
        }
        let key = seqs.first().copied().unwrap_or(u64::MAX);
        let work = (!items.is_empty()).then(|| v_flex().gap_1().children(items).into_any_element());
        let body = match answer {
            Some(a) => {
                let answer = div().pt_1().text_color(c(pal::TEXT)).child(md(format!("md-answer-{key}"), &a, window, cx));
                let log = work.map(|w| {
                    let icon = ico(IconName::Menu, c(pal::FAINT)).into_any_element();
                    let label = if n_calls > 0 { tf("Work log ({n} tool calls)", &[("n", &n_calls)]) } else { t("Work log").to_string() };
                    let parts = vec![div().min_w_0().truncate().child(label).into_any_element()];
                    self.fold_row(format!("log-{key}"), icon, parts, c(pal::MUTED), false, Some(w), cx)
                });
                // 作業の中で見た画像は、記録を畳んでも返答の下に出す
                let shots: Vec<AnyElement> = seqs
                    .iter()
                    .filter_map(|s| self.model.entry(*s))
                    .flat_map(|e| e.payload["tool_calls"].as_array().cloned().unwrap_or_default())
                    .filter(|c| c["name"] == "view_image")
                    .filter_map(|c| self.model.result_for(c["id"].as_str().unwrap_or("")).and_then(|r| r.payload.get("image").cloned()))
                    .filter_map(|i| decode_image(&i))
                    .map(|image| img(image).max_w(px(560.)).max_h(px(420.)).rounded(px(8.)).into_any_element())
                    .collect();
                v_flex().gap_1().children(log).child(answer).children(shots)
            }
            None => v_flex().gap_1().children(work),
        };
        Self::turn(seqs.first().and_then(|s| self.model.entry(*s)).map(|e| e.created_at), None::<Div>, body).into_any_element()
    }

    fn render_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let row = match self.rows.get(ix).cloned() {
            Some(Row::Entry(seq)) => match self.model.entry(seq).cloned() {
                Some(e) => self.render_entry(&e, window, cx),
                None => div().into_any_element(),
            },
            Some(Row::Group { seqs, live }) => self.render_group(&seqs, live, window, cx),
            None => div().into_any_element(),
        };
        // 検索で今見ている当たりの行は、背景を少し上げる
        let hit = self.find_open && self.find_hits.get(self.find_cur) == Some(&ix);
        centered(div().when(hit, |d| d.rounded(px(12.)).bg(c(pal::HOVER))).child(row)).into_any_element()
    }

    /// 判断待ちの帯（選択中の Bot の項目だけ、入力欄の直上に出す）
    fn render_decision(&self, ix: usize, i: &BotItemSummary, in_panel: bool, cx: &mut Context<Self>) -> AnyElement {
        let id = i.item_id.clone();
        let p = &i.payload_json;
        let tool = p["tool_name"].as_str().map(String::from);
        let is_fuse = i.kind == "ask" && tool.is_none() && i.blocks_bot && p["question"].as_str().is_some_and(|q| q.contains("steps"));
        // 失敗した shared task の知らせ（Approve でやり直す）
        let failed = i.kind == "ask" && p["failed_task"].is_string();
        let mono = cx.theme().mono_font_family.clone();
        let who = self.model.name_of(&i.bot_id);
        let (lead, main): (String, String) = match i.kind.as_str() {
            "ask" if failed => (tf("{who}'s shared work failed", &[("who", &who)]), i.title.clone()),
            "approval" if tool.as_deref() == Some("propose_soul_edit") => {
                (tf("{who} wants to change its role (SOUL.md)", &[("who", &who)]), p["args"]["reason"].as_str().unwrap_or("").to_string())
            }
            "approval" => (tf("{who} wants to run", &[("who", &who)]), tool.clone().unwrap_or_default()),
            "ask" if is_fuse => (tf("{who} paused after many steps", &[("who", &who)]), p["question"].as_str().unwrap_or("").to_string()),
            "ask" if i.blocks_bot => (tf("{who} asks and waits", &[("who", &who)]), p["question"].as_str().unwrap_or(&i.title).to_string()),
            "ask" => (tf("{who} asks", &[("who", &who)]), p["question"].as_str().unwrap_or(&i.title).to_string()),
            "deliverable" => (tf("{who} submitted work for review", &[("who", &who)]), i.title.clone()),
            "gate" => (tf("{who}'s workflow is waiting for your approval", &[("who", &who)]), p["question"].as_str().unwrap_or(&i.title).to_string()),
            "secret" => (tf("{who} asks for a secret", &[("who", &who)]), p["name"].as_str().unwrap_or("").to_string()),
            "guest" => (tf("Guest {guest} wants to send this to {who}", &[("guest", &p["guest"].as_str().unwrap_or("")), ("who", &who)]), p["text"].as_str().unwrap_or("").to_string()),
            _ => (tf("{who} suggests", &[("who", &who)]), i.title.clone()),
        };
        let detail: Option<String> = match i.kind.as_str() {
            "approval" => p.get("args").filter(|a| a.as_object().is_some_and(|o| !o.is_empty())).map(|a| {
                let s = serde_json::to_string_pretty(a).unwrap_or_default();
                s.lines().take(8).collect::<Vec<_>>().join("\n")
            }),
            "deliverable" => p["summary"].as_str().map(String::from),
            "suggestion" => p["body"].as_str().map(String::from),
            "secret" => p["reason"].as_str().map(String::from),
            "ask" if failed => p["question"].as_str().map(String::from),
            _ => None,
        };
        let editing = matches!(&self.action, Some(Action::Reply(x) | Action::Deny(x) | Action::Edit(x)) if *x == id);
        let decide = |d: ItemDecision| {
            let id = id.clone();
            cx.listener(move |this, _, _, cx| this.resolve(id.clone(), d.clone(), cx))
        };
        let act = |mk: fn(String) -> Action, prefill: String| {
            let id = id.clone();
            cx.listener(move |this, _, window, cx| this.start_action(mk(id.clone()), prefill.clone(), window, cx))
        };
        let k = |s: &str| SharedString::from(format!("{s}-{ix}"));
        // 質問の選択肢。multiple ならチェックボックス、そうでなければラジオボタン。選ぶと自由回答の欄も開く
        let multiple = p["multiple"].as_bool().unwrap_or(false);
        let picked = self.picked.get(&id).cloned().unwrap_or_default();
        let options: Vec<AnyElement> = (i.kind == "ask" && !failed && !is_fuse)
            .then(|| p["options"].as_array())
            .flatten()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .enumerate()
            .map(|(n, label)| {
                let oid = id.clone();
                let click = cx.listener(move |this, _, window, cx| {
                    let sel = this.picked.entry(oid.clone()).or_default();
                    match sel.iter().position(|x| *x == n) {
                        Some(at) if multiple => _ = sel.remove(at),
                        _ if multiple => sel.push(n),
                        _ => *sel = vec![n],
                    }
                    if !matches!(&this.action, Some(Action::Reply(x)) if *x == oid) {
                        this.start_action(Action::Reply(oid.clone()), String::new(), window, cx);
                    }
                    cx.notify();
                });
                let (eid, on) = (k(&format!("opt{n}")), picked.contains(&n));
                // 選択肢は枠のない行。選んだ行は印を琥珀色にし、行の背景を少し上げる
                let mark = div()
                    .size(px(16.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(c(if on { pal::AMBER } else { pal::MUTED }))
                    .when(on, |d| d.bg(c(pal::AMBER)))
                    .when(!multiple, |d| d.rounded_full())
                    .when(multiple, |d| d.rounded(px(4.)))
                    .when(on && multiple, |d| d.child(Icon::new(IconName::Check).size_3().text_color(c(pal::BG))))
                    .when(on && !multiple, |d| d.child(div().size(px(6.)).rounded_full().bg(c(pal::BG))));
                h_flex()
                    .id(eid)
                    .gap_2p5()
                    .px_3()
                    // 印を題の左端に揃え、押せる範囲（背景）だけ左右にはみ出させる
                    .mx(px(-12.))
                    .h(px(32.))
                    .items_center()
                    .rounded(px(8.))
                    .when(on, |d| d.bg(c(pal::SURFACE)))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal::HOVER)))
                    .text_sm()
                    .text_color(c(pal::TEXT))
                    .child(mark)
                    .child(label.to_string())
                    .on_click(click)
                    .into_any_element()
            })
            .collect();
        let mut actions = h_flex().gap_1().flex_wrap().justify_end();
        match i.kind.as_str() {
            "approval" => {
                let args = p.get("args").map(|a| serde_json::to_string_pretty(a).unwrap_or_default()).unwrap_or_default();
                actions = actions
                    .child(button(k("approve"), t("Approve"), Kind::Primary).on_click(decide(ItemDecision::Approve)))
                    .child(button(k("edit"), t("Edit arguments"), Kind::Quiet).on_click(act(Action::Edit, args)))
                    .child(button(k("deny"), t("Deny"), Kind::Danger).on_click(act(Action::Deny, String::new())));
            }
            "ask" if failed => actions = actions.child(button(k("retry"), t("Retry"), Kind::Primary).on_click(decide(ItemDecision::Approve))),
            "ask" if is_fuse => {
                actions = actions
                    .child(button(k("continue"), t("Continue"), Kind::Primary).on_click(decide(ItemDecision::Approve)))
                    .child(button(k("reply"), t("Give new instructions"), Kind::Quiet).on_click(act(Action::Reply, String::new())))
                    .child(button(k("stop"), t("Stop here"), Kind::Danger).on_click(decide(ItemDecision::Deny { reason: None })));
            }
            // 質問は自由回答の欄をいつも出すので、返信のボタンは要らない
            "ask" => {}
            // 秘密は伏せ字の欄にだけ入れる（返信の欄を下に出す）
            "secret" => {}
            "gate" => {
                actions = actions
                    .child(button(k("pass"), t("Approve"), Kind::Primary).on_click(decide(ItemDecision::Approve)))
                    .child(button(k("stop"), t("Stop here"), Kind::Danger).on_click(decide(ItemDecision::Deny { reason: None })));
            }
            "guest" => actions = actions.child(button(k("pass"), t("Pass to the bot"), Kind::Primary).on_click(decide(ItemDecision::Approve))),
            "deliverable" => {
                actions = actions.child(button(k("accept"), t("Approve"), Kind::Primary).on_click(decide(ItemDecision::Approve)));
                if let Some(diff) = p["diff"].as_str().filter(|d| !d.is_empty()) {
                    let (rid, title, diff) = (id.clone(), i.title.clone(), diff.to_string());
                    actions = actions.child(button(k("review"), t("Review changes"), Kind::Quiet).on_click(cx.listener(move |this, _, _, cx| {
                        this.review = Some(Review { item_id: rid.clone(), title: title.clone(), lines: parse_diff(&diff), comments: vec![] });
                        this.action = None;
                        cx.notify();
                    })));
                }
                actions = actions.child(button(k("reply"), t("Reply"), Kind::Quiet).on_click(act(Action::Reply, String::new())));
            }
            _ => {
                actions = actions
                    .child(button(k("accept"), t("Go ahead"), Kind::Primary).on_click(decide(ItemDecision::Approve)))
                    .child(button(k("reply"), t("Reply"), Kind::Quiet).on_click(act(Action::Reply, String::new())))
            }
        }
        actions = actions.child(button(k("dismiss"), t("Dismiss"), Kind::Quiet).on_click(decide(ItemDecision::Dismiss)));

        let card = v_flex()
            // 入力欄の中では、入力の上の区切られた段として出す
            .when(in_panel, |d| d.mx_3().mb_2().rounded(px(12.)).bg(c(pal::SIDEBAR)).border_1().border_color(c(pal::LINE)))
            .when(!in_panel, |d| d.border_b_1().border_color(c(pal::LINE)))
            .p_4()
            .gap_2()
            .child(div().text_xs().text_color(c(pal::AMBER)).child(lead))
            .child(div().text_color(c(pal::TEXT)).when(main.chars().count() < 120, |d| d.font_weight(FontWeight::MEDIUM)).child(main))
            .when_some(detail, |d, text| {
                let is_code = i.kind == "approval";
                d.child(div().when(is_code, |d| d.font_family(mono.clone()).text_xs()).when(!is_code, |d| d.text_sm()).text_color(c(pal::MUTED)).child(text))
            })
            .when(!options.is_empty(), |d| d.child(v_flex().gap_0p5().children(options)))
            // 入力欄は 1 つを使い回すので、書いていない質問には同じ見た目の欄を置き、押すと本物に替える
            .when((i.kind == "ask" && !failed && !is_fuse || i.kind == "secret") && !editing, |d| {
                d.child(
                    div()
                        .id(k("reply"))
                        .px_3()
                        .h(px(34.))
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .border_1()
                        .border_color(c(pal::LINE))
                        .bg(c(pal::BG))
                        .text_sm()
                        .text_color(c(pal::FAINT))
                        .cursor_text()
                        .child(t("Write a reply"))
                        .on_click(act(Action::Reply, String::new())),
                )
            })
            .when(editing, |d| {
                let label = match &self.action {
                    Some(Action::Deny(_)) => t("Deny"),
                    Some(Action::Edit(_)) => t("Approve with these arguments"),
                    _ => t("Send reply"),
                };
                // 入力欄は選択肢の行と同じ枠で 1 行使い、ボタンは普段のボタンと同じ位置に置く
                d.child(
                    div()
                        .rounded(px(6.))
                        .border_1()
                        .border_color(c(pal::LINE))
                        .bg(c(pal::BG))
                        .text_sm()
                        .child(Input::new(&self.action_input).appearance(false)),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .justify_end()
                        .child(button(k("submit"), label, Kind::Primary).on_click(cx.listener(|this, _, window, cx| this.submit_action(window, cx))))
                        .child(button(k("cancel"), t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                            this.action = None;
                            cx.notify();
                        }))),
                )
            })
            .when(!editing, |d| d.child(actions))
            .into_any_element();
        // 現れるときは高さを伸ばしながら（上の会話もそれに合わせて押し上がる）
        self.grow(SharedString::from(format!("card-{id}-{in_panel}")), &format!("card-{id}-{in_panel}"), card)
    }

    /// 最初の設定画面で、選んだプロバイダのモデル一覧を daemon に頼む。API キー（custom は URL も）が無ければ頼まない
    fn fetch_models(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let s = &mut self.setup;
        let key = s.key.read(cx).value().trim().to_string();
        let url = s.url.read(cx).value().trim().to_string();
        let custom = s.provider == "custom";
        let what = format!("{}\n{}\n{key}", s.provider, if custom { url.as_str() } else { "" });
        if s.models_req.as_ref().is_some_and(|(_, w)| *w == what) {
            return; // 同じ条件で頼んだばかり
        }
        s.models = None;
        s.models_sub = None;
        s.models_note = None;
        s.models_req = None;
        if key.is_empty() || (custom && url.is_empty()) {
            cx.notify();
            return;
        }
        let id = request_id();
        let msg = TuiToDaemon::ListModels { request_id: id.clone(), provider: s.provider.into(), base_url: Some(url).filter(|_| custom), api_key: key };
        s.models_req = Some((id, what));
        s.models_note = Some(t("Loading models…").into());
        self.send(msg);
        cx.notify();
    }

    /// API キーや URL の欄が変わったら、打つのが 0.6 秒止まってからモデル一覧を頼む
    fn typed_setup(&mut self, ev: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(ev, InputEvent::Change) {
            return;
        }
        self.setup.typed += 1;
        let n = self.setup.typed;
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(600)).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.setup.typed == n {
                    this.fetch_models(window, cx);
                }
            });
        })
        .detach();
    }

    /// 取れたモデル一覧を選択式の欄にする。今の Model の値が一覧にあれば、それを選んでおく
    fn show_models(&mut self, models: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.setup.models_note = None;
        if models.is_empty() {
            self.setup.models_note = Some(t("The provider returned no models. Type the model id.").into());
            return;
        }
        let cur = self.setup.model.read(cx).value().to_string();
        let ix = models.iter().position(|m| *m == cur);
        let sel = cx.new(|cx| SelectState::new(SearchableVec::new(models), ix.map(|i| gpui_component::IndexPath::default().row(i)), window, cx).searchable(true));
        self.setup.models_sub = Some(cx.subscribe_in(&sel, window, |this, _, ev: &SelectEvent<SearchableVec<String>>, window, cx| {
            let SelectEvent::Confirm(Some(v)) = ev else { return };
            this.setup.model.update(cx, |m, cx| m.set_value(v.clone(), window, cx));
        }));
        self.setup.models = Some(sel);
    }

    /// 画面の言語を変えて覚える。作ってある入力欄の placeholder も付け直す
    fn set_language(&mut self, l: crate::i18n::Lang, window: &mut Window, cx: &mut Context<Self>) {
        crate::i18n::save(l);
        // 次の描画で、メッセージ欄の placeholder を付け直させる
        self.placeholder_for = Some(String::new());
        self.summary_input.update(cx, |s, cx| s.set_placeholder(t("What should change overall? (optional)"), window, cx));
        for (f, input) in settings::fields().zip(&self.form_inputs) {
            input.update(cx, |s, cx| s.set_placeholder(t(f.hint), window, cx));
        }
        cx.notify();
    }

    /// 空のまま Enter で入力をやめる。id の検査は daemon に任せる
    fn create_bot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.new_bot_input.read(cx).value().trim().to_string();
        self.adding_bot = false;
        self.new_bot_input.update(cx, |s, cx| s.set_value("", window, cx));
        if !id.is_empty() {
            self.send(TuiToDaemon::CreateBot { bot_id: id.clone() });
            self.creating = Some(id);
        }
        cx.notify();
    }

    fn open_settings(&mut self, bot: String, window: &mut Window, cx: &mut Context<Self>) {
        self.fill_settings(String::new(), window, cx);
        self.send(TuiToDaemon::GetBotConfig { bot_id: bot.clone() });
        self.settings = Some(bot);
        self.settings_raw = false;
        self.saving = false;
        self.review = None;
        self.action = None;
        cx.notify();
    }

    /// 読んだ bot.toml をフォームと TOML 欄の両方に入れる。フォームで読めない内容なら TOML 欄で開く
    fn fill_settings(&mut self, toml: String, window: &mut Window, cx: &mut Context<Self>) {
        match toml.parse::<toml_edit::DocumentMut>() {
            Ok(doc) => {
                for (i, f) in settings::fields().enumerate() {
                    let v = settings::read(&doc, f);
                    match f.kind {
                        settings::Kind::Choice(_) => self.form_vals[i] = v,
                        _ => self.form_inputs[i].update(cx, |s, cx| s.set_value(v, window, cx)),
                    }
                }
            }
            Err(_) => self.settings_raw = true,
        }
        self.settings_input.update(cx, |s, cx| s.set_value(toml.clone(), window, cx));
        self.settings_src = toml;
    }

    /// 今の画面の内容から作った bot.toml
    fn settings_toml(&self, cx: &App) -> Result<String, String> {
        if self.settings_raw {
            return Ok(self.settings_input.read(cx).value().to_string());
        }
        let values: Vec<(&'static settings::Field, String)> = settings::fields()
            .enumerate()
            .map(|(i, f)| {
                let v = match f.kind {
                    settings::Kind::Choice(_) => self.form_vals[i].clone(),
                    _ => self.form_inputs[i].read(cx).value().to_string(),
                };
                (f, v)
            })
            .collect();
        settings::apply(&self.settings_src, &values)
    }

    fn toggle_settings_raw(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.settings_toml(cx) {
            Ok(toml) if self.settings_raw => {
                if let Err(e) = toml.parse::<toml_edit::DocumentMut>() {
                    self.model.set_status(tf("Fix the TOML before going back to the form: {e}", &[("e", &e)]));
                } else {
                    self.settings_raw = false;
                    self.fill_settings(toml, window, cx);
                }
            }
            Ok(toml) => {
                self.settings_input.update(cx, |s, cx| s.set_value(toml.clone(), window, cx));
                self.settings_src = toml;
                self.settings_raw = true;
            }
            Err(e) => self.model.set_status(e),
        }
        cx.notify();
    }

    fn save_settings(&mut self, cx: &mut Context<Self>) {
        let Some(bot) = self.settings.clone() else { return };
        match self.settings_toml(cx) {
            Ok(toml) => {
                self.send(TuiToDaemon::SaveBotConfig { bot_id: bot, toml });
                self.saving = true;
            }
            Err(e) => self.model.set_status(e),
        }
        cx.notify();
    }

    fn render_form(&self, cx: &mut Context<Self>) -> Div {
        let mut i = 0;
        let mut col = v_flex().gap_6().pb_6();
        for (title, fields) in settings::SECTIONS {
            let mut sec = v_flex().gap_3().child(div().text_xs().text_color(c(pal::FAINT)).child(t(title)));
            for f in fields.iter() {
                let ix = i;
                i += 1;
                let control: AnyElement = match f.kind {
                    settings::Kind::Choice(opts) => h_flex()
                        .gap_1()
                        .children(opts.iter().enumerate().map(|(oi, o)| {
                            let on = self.form_vals[ix] == *o;
                            let o = o.to_string();
                            button(SharedString::from(format!("form-choice-{ix}-{oi}")), o.clone(), Kind::Quiet)
                                .when(on, |b| b.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.form_vals[ix] = o.clone();
                                    cx.notify();
                                }))
                        }))
                        .into_any_element(),
                    _ => Input::new(&self.form_inputs[ix]).into_any_element(),
                };
                sec = sec.child(
                    h_flex()
                        .gap_6()
                        .items_start()
                        .child(
                            v_flex()
                                .w(px(220.))
                                .flex_none()
                                .gap_0p5()
                                .child(div().text_sm().child(t(f.label)))
                                .when(matches!(f.kind, settings::Kind::Choice(_)), |d| {
                                    d.child(div().text_xs().text_color(c(pal::FAINT)).child(t(f.hint)))
                                }),
                        )
                        .child(div().flex_1().min_w_0().child(control)),
                );
            }
            col = col.child(sec);
        }
        col.child(div().text_xs().text_color(c(pal::FAINT)).child(t("Anything not shown here: use Edit as TOML. Scheduled routines are files in routines/ next to bot.toml.")))
    }

    /// bot.toml をフォームか TOML のまま編集する。保存すると daemon が読み直し、読めなければ元に戻す
    fn render_settings(&self, bot: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let mono = cx.theme().mono_font_family.clone();
        let body: AnyElement = if self.settings_raw {
            div().size_full().child(Input::new(&self.settings_input).font_family(mono).text_sm().h_full()).into_any_element()
        } else {
            div().size_full().child(self.render_form(cx).overflow_y_scrollbar()).into_any_element()
        };
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .px_8()
                    .pt(px(SIDE_TOP))
                    .pb_4()
                    .gap_4()
                    .items_end()
                    .child(
                        v_flex()
                            .flex_1()
                            .gap_1()
                            .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.9)).child(format!("{} settings", self.model.name_of(bot))))
                            .child(div().text_sm().text_color(c(pal::MUTED)).child(tf("~/.botness/bots/{bot}/bot.toml. Saving reloads the bot; invalid settings are rolled back.", &[("bot", &bot)]))),
                    )
                    .child(button("close-settings", t("Back to conversation"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                        this.settings = None;
                        this.saving = false;
                        cx.notify();
                    }))),
            )
            .child(div().flex_1().min_h_0().px_8().pb_4().child(body))
            .child(
                h_flex()
                    .px_8()
                    .py_4()
                    .gap_3()
                    .border_t_1()
                    .border_color(c(pal::LINE))
                    .child(
                        button("settings-mode", if self.settings_raw { t("Back to the form") } else { t("Edit as TOML") }, Kind::Quiet)
                            .on_click(cx.listener(|this, _, window, cx| this.toggle_settings_raw(window, cx))),
                    )
                    .child(div().flex_1())
                    .child(
                        button("save-settings", if self.saving { t("Saving…") } else { t("Save and reload") }, Kind::Primary)
                            .on_click(cx.listener(|this, _, _, cx| this.save_settings(cx))),
                    ),
            )
    }

    fn render_review(&self, r: &Review, cx: &mut Context<Self>) -> impl IntoElement {
        let mono = cx.theme().mono_font_family.clone();
        let current = match &self.action {
            Some(Action::Comment { path, line }) => Some((path.clone(), *line)),
            _ => None,
        };
        let lines =
            r.lines.iter().enumerate().map(|(ix, l)| {
                let add = l.text.starts_with('+') && !l.text.starts_with("+++");
                let del = l.text.starts_with('-') && !l.text.starts_with("---");
                let meta = l.text.starts_with("@@") || l.text.starts_with("+++") || l.text.starts_with("---") || l.text.starts_with("diff ");
                let target = l.target.clone();
                let note = target.as_ref().and_then(|(p, n)| r.comments.iter().find(|c| &c.path == p && c.line == *n)).map(|c| c.comment.clone());
                let editing_here = target.is_some() && target == current;
                let gutter = match &target {
                    Some((_, n)) if !meta && !del => n.to_string(),
                    _ => String::new(),
                };
                v_flex()
                    .child(
                        h_flex()
                            .id(("diff", ix))
                            .font_family(mono.clone())
                            .text_xs()
                            .line_height(relative(1.8))
                            .when(add, |d| d.bg(c(pal::ADD_BG)))
                            .when(del, |d| d.bg(c(pal::DEL_BG)))
                            .when(meta, |d| d.text_color(c(pal::FAINT)))
                            .when(!meta, |d| d.text_color(c(pal::TEXT)))
                            .child(div().w(px(44.)).flex_none().pr_3().text_right().text_color(c(pal::FAINT)).child(gutter))
                            .child(div().flex_1().min_w_0().pr_3().child(l.text.clone()))
                            .when_some(target.clone(), |d, (path, line)| {
                                let prefill = note.clone().unwrap_or_default();
                                d.cursor_pointer().hover(|s| s.bg(c(pal::HOVER))).on_click(cx.listener(move |this, _, window, cx| {
                                    this.start_action(Action::Comment { path: path.clone(), line }, prefill.clone(), window, cx)
                                }))
                            }),
                    )
                    .when_some(note.filter(|_| !editing_here), |d, n| {
                        d.child(div().ml(px(44.)).my_1().px_3().py_1p5().border_l_2().border_color(c(pal::AMBER)).bg(c(pal::AMBER_BG)).text_sm().child(n))
                    })
                    .when(editing_here, |d| {
                        d.child(h_flex().ml(px(44.)).my_1p5().mr_3().gap_2().child(div().flex_1().child(Input::new(&self.action_input))).child(
                            button("comment-save", t("Save comment"), Kind::Quiet).on_click(cx.listener(|this, _, window, cx| this.submit_action(window, cx))),
                        ))
                    })
            });
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .px_8()
                    .pt(px(SIDE_TOP))
                    .pb_4()
                    .gap_4()
                    .items_end()
                    .child(
                        v_flex()
                            .flex_1()
                            .gap_1()
                            .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.9)).child(r.title.clone()))
                            .child(div().text_sm().text_color(c(pal::MUTED)).child(match r.comments.len() {
                                0 => t("Click a line to leave a comment.").to_string(),
                                1 => "1 comment".to_string(),
                                n => format!("{n} comments"),
                            })),
                    )
                    .child(button("close-review", t("Back to conversation"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                        this.review = None;
                        this.action = None;
                        cx.notify();
                    }))),
            )
            .child(div().flex_1().min_h_0().child(
                v_flex().px_8().pb_4().child(v_flex().rounded(px(12.)).bg(c(pal::SIDEBAR)).border_1().border_color(c(pal::LINE)).py_2().children(lines)).overflow_y_scrollbar(),
            ))
            .child(h_flex().px_8().py_4().gap_3().border_t_1().border_color(c(pal::LINE)).child(div().flex_1().child(Input::new(&self.summary_input))).child(
                button("request-changes", t("Request changes"), Kind::Primary).on_click(cx.listener(|this, _, window, cx| this.request_changes(window, cx))),
            ))
    }
}

impl Render for BotnessApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // 自動で選ばれた場合も含め、入力欄の placeholder を選択中の Bot に合わせる
        // 開閉の途中は会話の行の高さが毎フレーム変わる。一覧は行の高さを覚えて描くので、その間は測り直させる
        if self.toggled.values().any(|t| t.elapsed() < MORPH + Duration::from_millis(60)) {
            let n = self.rows.len();
            self.list.splice(0..n, n);
        }
        if self.placeholder_for != self.model.selected {
            self.placeholder_for = self.model.selected.clone();
            let text = match &self.placeholder_for {
                Some(id) => tf("Message {id}", &[("id", &id)]),
                None => t("Message a bot").into(),
            };
            self.prompt.update(cx, |s, cx| s.set_placeholder(text, window, cx));
        }
        // 右の欄の幅（操作ボタンを会話の列の右端に置くのに使う）
        let mut side_w = 0.;
        let column: AnyElement = match &self.review {
            _ if self.app_settings => h_flex()
                .size_full()
                .justify_center()
                .child(div().h_full().w_full().max_w(px(COLUMN)).min_w_0().child(self.render_app_settings(cx)))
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
                .child(div().h_full().w_full().max_w(px(COLUMN)).min_w_0().child(self.render_inbox(cx)))
                .into_any_element(),
            _ if self.usage_page => h_flex()
                .size_full()
                .justify_center()
                .child(div().h_full().w_full().max_w(px(COLUMN)).min_w_0().child(self.render_usage()))
                .into_any_element(),
            None if self.settings.is_some() => {
                let bot = self.settings.clone().unwrap_or_default();
                h_flex()
                    .size_full()
                    .justify_center()
                    .child(div().h_full().w_full().max_w(px(COLUMN + 120.)).min_w_0().child(self.render_settings(&bot, cx)))
                    .into_any_element()
            }
            None => {
                let sel = self.model.selected.clone();
                // 判断待ち（質問・承認など）は入力欄の中、入力の上に出す。2 件目からは数だけ出して判断待ちのページへ
                let pending: Vec<(usize, &BotItemSummary)> = self.model.items.iter().enumerate().filter(|(_, i)| Some(&i.bot_id) == sel.as_ref()).collect();
                let decision = pending.first().map(|(ix, i)| self.render_decision(*ix, i, false, cx));
                let more = pending.len().saturating_sub(1);
                let term = self.render_term(window, cx);
                let input_row = h_flex()
                    .relative()
                    .when_some(self.render_mention(cx), |d, pop| d.child(pop))
                    // 候補を出している間は Tab / Enter / ↑↓ / Esc を入力欄より先に受け取る
                    .capture_action(cx.listener(|this, _: &IndentInline, window, cx| {
                        if this.mention.is_some() {
                            this.accept_mention(None, window, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .capture_action(cx.listener(|this, _: &Enter, window, cx| {
                        if this.mention.is_some() {
                            this.accept_mention(None, window, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                        if this.mention.is_some() {
                            this.move_mention(-1, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                        if this.mention.is_some() {
                            this.move_mention(1, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .capture_action(cx.listener(|this, _: &Escape, _, cx| {
                        if this.mention.take().is_some() {
                            cx.notify();
                            cx.stop_propagation();
                        }
                    }))
                    .px_4()
                    .py_2()
                    .gap_3()
                    .child(div().flex_1().child(Input::new(&self.prompt).appearance(false)))
                    // ファイルを入力欄に落としても添付できる
                    .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| this.attach_paths(paths.paths().to_vec(), cx)))
                    .child(button("attach", t("Attach"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| this.pick_attachments(cx))))
                    .child(button("send", t("Send"), Kind::Quiet).on_click(cx.listener(|this, _, window, cx| this.send_prompt(window, cx))));
                let composer = v_flex()
                    .rounded(px(16.))
                    .bg(c(pal::SIDEBAR))
                    .border_1()
                    .border_color(c(if decision.is_some() { pal::AMBER } else { pal::LINE }))
                    .overflow_hidden()
                    .children(decision)
                    .when(more > 0, |d| {
                        d.child(
                            div()
                                .id("composer-more")
                                .px_4()
                                .py_1p5()
                                .border_b_1()
                                .border_color(c(pal::LINE))
                                .text_xs()
                                .text_color(c(pal::AMBER))
                                .cursor_pointer()
                                .hover(|s| s.bg(c(pal::HOVER)))
                                .child(tf("{n} more waiting", &[("n", &more)]))
                                .on_click(cx.listener(|this, _, _, cx| this.open_inbox(cx))),
                        )
                    })
                    .child(input_row);
                // Workspace は T3 Code の詳細の欄と同じく、会話の領域の右上に浮かせたカード（幅 280、右と上から 12、角丸 16、白 10% の縁）。
                // 会話の列はカードの左端から 32 離して避ける。差分は画面の右端に付けた欄（タブ付き、左の境目で幅を変える）に出す
                let view = window.viewport_size();
                let wide = f32::from(view.width) >= WS_MIN_WINDOW;
                let ws_closing = self.ws_closed_at.filter(|at| !self.ws_open && at.elapsed() < MORPH);
                let card_shown = sel.is_some() && wide && (self.ws_open || ws_closing.is_some());
                let avoid = if sel.is_some() && wide && self.ws_open { DETAILS_W + DETAILS_GAP + DETAILS_CLEARANCE } else { 0. };
                let term_h = if self.term.is_some() { self.term_height } else { 0. };
                let card = sel.clone().filter(|_| card_shown).map(|bot| {
                    let top = SIDE_TOP + DETAILS_GAP;
                    div()
                        .id("ws-card")
                        .occlude()
                        .absolute()
                        .top(px(top))
                        .right(px(DETAILS_GAP))
                        .w(px(DETAILS_W))
                        .max_h(px((f32::from(view.height) - top - DETAILS_GAP - term_h).max(160.)))
                        .flex()
                        .flex_col()
                        .overflow_hidden()
                        .rounded(px(16.))
                        .bg(c(pal::SIDEBAR))
                        .border_1()
                        .border_color(gpui::white().opacity(0.10))
                        .shadow_lg()
                        .child(self.render_ws_panel(&bot, cx))
                        .with_animation(
                            SharedString::from(ws_closing.map_or("ws-in".to_string(), |at| format!("ws-out-{at:?}"))),
                            Animation::new(MORPH).with_easing(ease_out_quint()),
                            move |d, t| {
                                // 閉じるときは開くときの逆に、右へ少し滑らせながら消す
                                let k = if ws_closing.is_some() { 1. - t } else { t };
                                d.opacity(k).right(px(DETAILS_GAP - 8. * (1. - k)))
                            },
                        )
                        .into_any_element()
                });
                let convo = v_flex()
                    .size_full()
                    .relative()
                    .child(self.render_header())
                    .when(sel.is_none(), |d| d.children(self.render_distro_choice(cx)))
                    .when(sel.is_none(), |d| d.children(self.render_setup(cx)))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_h_0()
                            .pr(px(avoid))
                            .children(self.render_find(cx))
                            .child(div().flex_1().min_h_0().child(list(self.list.clone(), cx.processor(Self::render_row)).size_full().pb_4()))
                            .children(self.render_activity().map(centered))
                            .children(sel.as_ref().and_then(|b| self.render_queue(b)).map(centered))
                            .when(sel.is_some(), |d| {
                                d.child(centered(v_flex().pr_8().pl(px(32. + GUTTER)).pb_3().pt_1().gap_1p5().child(composer).children(self.render_info_row())))
                            }),
                    )
                    .children(term)
                    .children(card);
                let handle = div()
                    .id("panel-resize")
                    .absolute()
                    .left(px(-3.))
                    .top_0()
                    .h_full()
                    .w(px(6.))
                    .cursor_col_resize()
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                        this.drag = Some(Drag::Panel);
                        cx.stop_propagation();
                    }));
                let panel_w = self.ws_width;
                let side = self.diff_pane.as_ref().filter(|p| wide && sel.as_ref() == Some(&p.bot_id)).map(|p| {
                    // T3 Code の右の欄: 52px の帯にタブ（h-6、角丸 6、左 6 右 8、12px、選んでいるタブは白 4% の背景）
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
                side_w = if side.is_some() { panel_w } else { 0. };
                h_flex().size_full().child(div().flex_1().min_w_0().h_full().child(convo)).children(side).into_any_element()
            }
        };
        // 画面を切り替えたら、新しい中身を浮かび上がらせる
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
        } else {
            format!("bot-{}-{}", self.model.selected.clone().unwrap_or_default(), self.settings.is_some())
        };
        let column = div()
            .size_full()
            .child(column)
            .with_animation(SharedString::from(format!("page-{page}")), Animation::new(MORPH).with_easing(ease_out_quint()), |d, t| {
                d.opacity(t).relative().top(px(6. * (1. - t)))
            })
            .into_any_element();
        // サイドバーで選んだ Bot が変わったら、背景を前の行から滑らせる
        let sel_ix = self.model.selected.as_ref().and_then(|s| self.model.bots.iter().position(|b| &b.bot_id == s));
        if sel_ix != self.sel_ix {
            self.sel_from = Some((self.sel_ix, std::time::Instant::now()));
            self.sel_ix = sel_ix;
        }
        let preview = self.render_task_preview(window, cx);
        // 右上の操作ボタン（全体の設定画面では出さない）
        let toolbar = if self.app_settings || self.inbox || self.usage_page || self.activity_page { None } else { self.render_toolbar(cx) };
        h_flex()
            .size_full()
            .bg(c(pal::BG))
            .text_color(c(pal::TEXT))
            .child(self.render_sidebar(cx))
            .child(div().flex_1().h_full().min_w_0().child(column))
            .relative()
            .when_some(toolbar, |d, t| d.child(div().id("toolbar").occlude().absolute().top(px(TOOLBAR_TOP)).right(px(side_w + WS_MARGIN)).child(t)))
            // 右の欄の幅と端末の高さを、境目のドラッグに合わせて変える
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                let Some(drag) = this.drag else { return };
                if ev.pressed_button != Some(MouseButton::Left) {
                    this.drag = None;
                    return;
                }
                let view = window.viewport_size();
                match drag {
                    Drag::Panel => this.ws_width = (f32::from(view.width) - f32::from(ev.position.x)).clamp(320., 960.),
                    Drag::Term => this.term_height = (f32::from(view.height) - f32::from(ev.position.y)).clamp(120., f32::from(view.height) * 0.7),
                }
                cx.notify();
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, _| {
                // ドラッグで変えた大きさは、次に開いたときも使う
                if this.drag.take().is_some() {
                    let _ = botness_client::save_setting("panel_width", &this.ws_width.to_string());
                    let _ = botness_client::save_setting("term_height", &this.term_height.to_string());
                }
            }))
            .children(preview)
            .children(self.palette_open.then(|| self.render_palette(cx)))
            // キーボードの操作（割り当ては keys.rs）
            .key_context("BotnessApp")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &crate::keys::CommandPalette, window, cx| {
                if this.palette_open { this.close_palette(window, cx) } else { this.open_palette(window, cx) }
            }))
            .on_action(cx.listener(|this, _: &crate::keys::FindInConversation, window, cx| this.open_find(window, cx)))
            .on_action(cx.listener(|this, _: &crate::keys::OpenEvents, _, cx| this.open_activity(cx)))
            .on_action(cx.listener(|this, _: &crate::keys::OpenInbox, _, cx| this.open_inbox(cx)))
            .on_action(cx.listener(|this, _: &crate::keys::ToggleTerminal, window, cx| this.toggle_term(window, cx)))
            .on_action(cx.listener(|this, _: &crate::keys::ToggleWorkspace, _, cx| this.toggle_ws(cx)))
            .on_action(cx.listener(|this, _: &crate::keys::NextBot, window, cx| this.step_bot(1, window, cx)))
            .on_action(cx.listener(|this, _: &crate::keys::PrevBot, window, cx| this.step_bot(-1, window, cx)))
    }
}

impl BotnessApp {
    /// サイドバーの並びで次（1）か前（-1）の Bot を開く
    fn step_bot(&mut self, dir: isize, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.model.bots.len() as isize;
        if n == 0 {
            return;
        }
        let cur = self.model.selected.as_ref().and_then(|s| self.model.bots.iter().position(|b| &b.bot_id == s)).map_or(-1, |i| i as isize);
        let next = (cur + dir).rem_euclid(n) as usize;
        let id = self.model.bots[next].bot_id.clone();
        self.select_bot(id, window, cx);
    }

    /// コマンドパレット。画面の上の中央に重ね、打った語で絞った項目を並べる。↑↓ で選び、Enter で実行、Esc か外を押すと閉じる
    fn render_palette(&self, cx: &mut Context<Self>) -> AnyElement {
        let entries = self.palette_entries(cx);
        let sel = self.palette_sel.min(entries.len().saturating_sub(1));
        let rows = entries.iter().take(14).enumerate().map(|(ix, (label, hint, _))| {
            h_flex()
                .id(("palette", ix))
                .h(px(32.))
                .px(px(10.))
                .gap(px(10.))
                .rounded(px(8.))
                .items_center()
                .text_size(px(13.))
                .cursor_pointer()
                .when(ix == sel, |d| d.bg(c(pal::LINE)))
                .hover(|s| s.bg(c(pal::LINE)))
                .child(div().flex_1().min_w_0().truncate().child(label.clone()))
                .child(div().flex_none().text_xs().text_color(c(pal::FAINT)).child(hint.clone()))
                .on_click(cx.listener(move |this, _, window, cx| this.run_palette(Some(ix), window, cx)))
        });
        let n = entries.len().min(14);
        deferred(
            div()
                .absolute()
                .size_full()
                .top_0()
                .left_0()
                .flex()
                .justify_center()
                .items_start()
                .pt(px(96.))
                .child(
                    v_flex()
                        .id("palette")
                        .occlude()
                        .w(px(560.))
                        .max_h(px(520.))
                        .rounded(px(16.))
                        .bg(c(pal::SIDEBAR))
                        .border_1()
                        .border_color(gpui::white().opacity(0.10))
                        .shadow_lg()
                        .overflow_hidden()
                        .capture_action(cx.listener(move |this, _: &MoveUp, _, cx| {
                            this.palette_sel = this.palette_sel.checked_sub(1).unwrap_or(n.saturating_sub(1));
                            cx.notify();
                            cx.stop_propagation();
                        }))
                        .capture_action(cx.listener(move |this, _: &MoveDown, _, cx| {
                            this.palette_sel = if this.palette_sel + 1 >= n { 0 } else { this.palette_sel + 1 };
                            cx.notify();
                            cx.stop_propagation();
                        }))
                        .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                            this.close_palette(window, cx);
                            cx.stop_propagation();
                        }))
                        .on_mouse_down_out(cx.listener(|this, _, window, cx| this.close_palette(window, cx)))
                        .child(div().px_4().py_2p5().border_b_1().border_color(c(pal::LINE)).child(Input::new(&self.palette_input).appearance(false)))
                        .child(v_flex().p_1p5().children(rows)),
                ),
        )
        .with_priority(3)
        .into_any_element()
    }

    /// 会話の中の検索の帯。見出しの下に出し、当たりの数と今の位置、前後へ動くボタン
    fn render_find(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.find_open {
            return None;
        }
        let n = self.find_hits.len();
        let pos = if n == 0 { "0/0".to_string() } else { format!("{}/{}", n - self.find_cur, n) };
        let step = |key: &'static str, icon: IconName, dir: isize| {
            div()
                .id(key)
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .cursor_pointer()
                .text_color(c(pal::MUTED))
                .hover(|s| s.bg(c(pal::LINE)).text_color(c(pal::TEXT)))
                .child(Icon::new(icon).size_4())
                .on_click(cx.listener(move |this, _, _, cx| this.find_step(dir, cx)))
        };
        Some(
            centered(
                h_flex()
                    .mx_8()
                    .mb_1()
                    .px_3()
                    .h(px(36.))
                    .gap_2()
                    .items_center()
                    .rounded(px(10.))
                    .bg(c(pal::SIDEBAR))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                        this.close_find(window, cx);
                        cx.stop_propagation();
                    }))
                    .child(Icon::new(IconName::Search).size_4().text_color(c(pal::FAINT)))
                    .child(div().flex_1().child(Input::new(&self.find_input).appearance(false)))
                    .child(div().flex_none().text_xs().text_color(c(pal::FAINT)).child(pos))
                    .child(step("find-prev", IconName::ChevronUp, 1))
                    .child(step("find-next", IconName::ChevronDown, -1))
                    .child(step("find-close", IconName::Close, 0).on_click(cx.listener(|this, _, window, cx| this.close_find(window, cx)))),
            )
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{bot_color, c, initials, split_answer, split_context};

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
