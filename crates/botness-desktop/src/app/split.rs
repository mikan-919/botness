//! 本物のタイリング・スプリットビュー（Zed / Ghostty / tmux 式の二分木ペイン分割）。
//!
//! - 左右（Horizontal）・上下（Vertical）の任意ネスト分割（2 列・上下 2 段・3 分割・2×2 グリッドなど）
//! - どのペインも「1 級市民」: クリックまたは `Alt+]` / `Alt+[` でフォーカスしたペインが `active_pane` になり、
//!   モデル切替・権限モード切替・`@` メンション・`/` スラッシュコマンド・`Ctrl+F` 検索・`Ctrl+\`` ターミナル・
//!   ファイルドロップ添付・判断待ちカードへの回答がすべてのペインで対等に動く（Swap ボタン不要）
//! - すべての分割境界をドラッグで無段階リサイズ（ダブルクリックで 50:50 にリセット）し、レイアウトを永続化する

use super::*;

pub(crate) type PaneId = u64;
pub(crate) type SplitId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SplitAxis {
    Horizontal,
    Vertical,
}

/// ペイン内でのドラッグ＆ドロップ領域（四辺 27% の台形リングで 4 方向分割、中央 46%×46% でそのペインへ開く／入れ替え）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DropZone {
    Center,
    Left,
    Right,
    Top,
    Bottom,
}

impl DropZone {
    pub(crate) fn from_point(bounds: Bounds<Pixels>, pos: Point<Pixels>) -> Self {
        let w = f32::from(bounds.size.width).max(1.);
        let h = f32::from(bounds.size.height).max(1.);
        let rx = (f32::from(pos.x - bounds.origin.x) / w).clamp(0., 1.);
        let ry = (f32::from(pos.y - bounds.origin.y) / h).clamp(0., 1.);
        const EDGE: f32 = 0.27;
        if rx < EDGE || rx > 1. - EDGE || ry < EDGE || ry > 1. - EDGE {
            let candidates = [(rx, Self::Left), (1. - rx, Self::Right), (ry, Self::Top), (1. - ry, Self::Bottom)];
            candidates.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).map_or(Self::Center, |(_, z)| z)
        } else {
            Self::Center
        }
    }

    pub(crate) fn split_placement(self) -> Option<(SplitAxis, bool)> {
        match self {
            Self::Center => None,
            Self::Left => Some((SplitAxis::Horizontal, true)),
            Self::Right => Some((SplitAxis::Horizontal, false)),
            Self::Top => Some((SplitAxis::Vertical, true)),
            Self::Bottom => Some((SplitAxis::Vertical, false)),
        }
    }
}

/// サイドバーの Bot 行・ワーカーグループ見出し・ペインのヘッダ・ADE ツールボタンからドラッグするペイロード
#[derive(Clone)]
pub(crate) struct DragBot {
    pub bots: Vec<String>,
    pub label: String,
    pub sublabel: Option<String>,
    pub color_id: String,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub from_pane: Option<PaneId>,
    pub tool: Option<AdeToolSpec>,
}

impl Render for DragBot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let accent = bot_color(&self.color_id, self.color.as_deref());
        if self.from_pane.is_some() {
            // ペイン上部バーを掴んでドラッグ中は、持ち上げたミニチュアペイン図形をカーソルに追従させる
            return v_flex()
                .id("drag-pane-ghost")
                .w(px(216.))
                .overflow_hidden()
                .rounded(px(10.))
                .bg(c(pal::BG))
                .border_1()
                .border_color(accent.opacity(0.72))
                .shadow_lg()
                .opacity(0.95)
                .child(
                    h_flex()
                        .h(px(28.))
                        .w_full()
                        .px_2p5()
                        .gap_1p5()
                        .items_center()
                        .bg(c(pal::SIDEBAR))
                        .border_b_1()
                        .border_color(c(pal::LINE))
                        .child(Icon::from(Ico::GripVertical).size_3().text_color(c(pal::FAINT)))
                        .when(!self.bots.is_empty(), |d| d.child(avatar(accent, self.icon.as_deref(), &self.label, 16.)))
                        .child(
                            div().flex_1().min_w_0().truncate().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::TEXT)).child(self.label.clone()),
                        ),
                )
                .child(
                    v_flex()
                        .px_3()
                        .py_2p5()
                        .gap_1p5()
                        .bg(accent.opacity(0.07))
                        .child(div().h(px(5.)).w(relative(0.74)).rounded_full().bg(gpui::white().opacity(0.12)))
                        .child(div().h(px(5.)).w(relative(0.46)).rounded_full().bg(accent.opacity(0.35))),
                )
                .into_any_element();
        }
        let is_group = self.bots.len() > 1;
        h_flex()
            .id("drag-bot-ghost")
            .px_3()
            .py_1p5()
            .gap_2()
            .items_center()
            .rounded(px(10.))
            .bg(c(pal::SIDEBAR))
            .border_1()
            .border_color(gpui::white().opacity(0.18))
            .shadow_lg()
            .opacity(0.94)
            .when(!is_group, |d| d.child(avatar(accent, self.icon.as_deref(), &self.label, 20.)))
            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::TEXT)).child(self.label.clone()))
            .when_some(self.sublabel.clone(), |d, sub| d.child(div().text_xs().text_color(c(pal::FAINT)).child(sub)))
            .into_any_element()
    }
}

/// ホバー中のペイン上に描画するドロップ予測ブループリントの状態
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DropPreview {
    pub pane_id: PaneId,
    pub zone: DropZone,
    pub will_swap: bool,
    pub self_split: bool,
    pub bots: Vec<String>,
    pub label: String,
    pub color_id: String,
    pub color: Option<String>,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SplitNode {
    Leaf(PaneId),
    Split { id: SplitId, axis: SplitAxis, ratio: f32, first: Box<SplitNode>, second: Box<SplitNode> },
}

impl SplitNode {
    /// 見た目順（左→右、上→下）の葉ペイン ID 一覧
    pub(crate) fn leaf_ids(&self) -> Vec<PaneId> {
        let mut out = Vec::new();
        self.collect_leaves(&mut out);
        out
    }

    fn collect_leaves(&self, out: &mut Vec<PaneId>) {
        match self {
            SplitNode::Leaf(id) => out.push(*id),
            SplitNode::Split { first, second, .. } => {
                first.collect_leaves(out);
                second.collect_leaves(out);
            }
        }
    }

    pub(crate) fn max_ids(&self) -> (PaneId, SplitId) {
        match self {
            SplitNode::Leaf(p) => (*p, 0),
            SplitNode::Split { id, first, second, .. } => {
                let (p1, s1) = first.max_ids();
                let (p2, s2) = second.max_ids();
                (p1.max(p2), (*id).max(s1).max(s2))
            }
        }
    }

    /// 指定した葉ペインを 2 つに割り、元のペインを first、新しいペインを second に置く
    #[cfg(test)]
    pub(crate) fn split_leaf(&mut self, target: PaneId, new_pane: PaneId, split_id: SplitId, axis: SplitAxis) -> bool {
        self.split_leaf_at(target, new_pane, split_id, axis, false)
    }

    /// 指定した葉ペインを 2 つに割る。`new_first` が true なら新規ペインを左/上（first）、false なら右/下（second）に置く
    pub(crate) fn split_leaf_at(&mut self, target: PaneId, new_pane: PaneId, split_id: SplitId, axis: SplitAxis, new_first: bool) -> bool {
        match self {
            SplitNode::Leaf(id) if *id == target => {
                let old = *id;
                let (a, b) = if new_first { (new_pane, old) } else { (old, new_pane) };
                *self = SplitNode::Split { id: split_id, axis, ratio: 0.5, first: Box::new(SplitNode::Leaf(a)), second: Box::new(SplitNode::Leaf(b)) };
                true
            }
            SplitNode::Leaf(_) => false,
            SplitNode::Split { first, second, .. } => {
                first.split_leaf_at(target, new_pane, split_id, axis, new_first) || second.split_leaf_at(target, new_pane, split_id, axis, new_first)
            }
        }
    }

    /// ツリー全体を片側にまとめ、外周に新しい全幅/全高ペインを差し込む（例: `[A | B]` → `[(A | B) / C]`）
    pub(crate) fn split_root(&mut self, new_pane: PaneId, split_id: SplitId, axis: SplitAxis, new_first: bool) {
        let old = std::mem::replace(self, SplitNode::Leaf(new_pane));
        let (first, second) =
            if new_first { (Box::new(SplitNode::Leaf(new_pane)), Box::new(old)) } else { (Box::new(old), Box::new(SplitNode::Leaf(new_pane))) };
        *self = SplitNode::Split { id: split_id, axis, ratio: 0.5, first, second };
    }

    /// 指定した葉ペインを取り除き、兄弟のサブツリーを親の位置に引き上げる。次にフォーカスすべき隣接葉 ID を返す
    pub(crate) fn remove_leaf(&mut self, target: PaneId) -> Option<PaneId> {
        match self {
            SplitNode::Leaf(_) => None,
            SplitNode::Split { first, second, .. } => {
                if matches!(first.as_ref(), SplitNode::Leaf(id) if *id == target) {
                    let next = second.leaf_ids().first().copied();
                    *self = (**second).clone();
                    return next;
                }
                if matches!(second.as_ref(), SplitNode::Leaf(id) if *id == target) {
                    let next = first.leaf_ids().last().copied();
                    *self = (**first).clone();
                    return next;
                }
                first.remove_leaf(target).or_else(|| second.remove_leaf(target))
            }
        }
    }

    pub(crate) fn set_ratio(&mut self, split_id: SplitId, ratio: f32) -> bool {
        match self {
            SplitNode::Leaf(_) => false,
            SplitNode::Split { id, ratio: r, first, second, .. } => {
                if *id == split_id {
                    *r = ratio.clamp(0.18, 0.82);
                    true
                } else {
                    first.set_ratio(split_id, ratio) || second.set_ratio(split_id, ratio)
                }
            }
        }
    }

    pub(crate) fn axis_of(&self, split_id: SplitId) -> Option<SplitAxis> {
        match self {
            SplitNode::Leaf(_) => None,
            SplitNode::Split { id, axis, first, second, .. } => {
                if *id == split_id {
                    Some(*axis)
                } else {
                    first.axis_of(split_id).or_else(|| second.axis_of(split_id))
                }
            }
        }
    }
    pub(crate) fn to_value(&self) -> serde_json::Value {
        match self {
            SplitNode::Leaf(id) => serde_json::json!({ "leaf": id }),
            SplitNode::Split { id, axis, ratio, first, second } => serde_json::json!({
                "id": id,
                "axis": match axis { SplitAxis::Horizontal => "h", SplitAxis::Vertical => "v" },
                "ratio": ratio,
                "first": first.to_value(),
                "second": second.to_value(),
            }),
        }
    }

    pub(crate) fn from_value(v: &serde_json::Value) -> Option<Self> {
        if let Some(leaf) = v.get("leaf").and_then(|x| x.as_u64()) {
            return Some(SplitNode::Leaf(leaf));
        }
        let id = v.get("id")?.as_u64()?;
        let axis = match v.get("axis")?.as_str()? {
            "h" => SplitAxis::Horizontal,
            "v" => SplitAxis::Vertical,
            _ => return None,
        };
        let ratio = (v.get("ratio")?.as_f64()? as f32).clamp(0.18, 0.82);
        let first = Box::new(Self::from_value(v.get("first")?)?);
        let second = Box::new(Self::from_value(v.get("second")?)?);
        Some(SplitNode::Split { id, axis, ratio, first, second })
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SavedSplitLayout {
    pub tree: SplitNode,
    pub active: PaneId,
    pub bots: Vec<(PaneId, Option<String>)>,
    pub tools: Vec<(PaneId, AdeToolSpec)>,
}

impl SavedSplitLayout {
    pub(crate) fn is_valid(&self) -> bool {
        let leaves = self.tree.leaf_ids();
        if leaves.is_empty() || !leaves.contains(&self.active) {
            return false;
        }
        let mut uniq = HashSet::new();
        leaves.into_iter().all(|id| id > 0 && uniq.insert(id))
    }

    pub(crate) fn to_json(&self) -> String {
        let bots: Vec<serde_json::Value> = self.bots.iter().map(|(id, b)| serde_json::json!([id, b])).collect();
        let tools: Vec<serde_json::Value> = self.tools.iter().map(|(id, t)| serde_json::json!([id, t.to_value()])).collect();
        serde_json::json!({
            "tree": self.tree.to_value(),
            "active": self.active,
            "bots": bots,
            "tools": tools,
        })
        .to_string()
    }

    pub(crate) fn from_json(s: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(s).ok()?;
        let tree = SplitNode::from_value(v.get("tree")?)?;
        let active = v.get("active")?.as_u64()?;
        let mut bots = Vec::new();
        for item in v.get("bots")?.as_array()? {
            let arr = item.as_array()?;
            if arr.len() != 2 {
                return None;
            }
            let id = arr[0].as_u64()?;
            let bot = arr[1].as_str().map(str::to_string);
            bots.push((id, bot));
        }
        let mut tools = Vec::new();
        if let Some(t_arr) = v.get("tools").and_then(|x| x.as_array()) {
            for item in t_arr {
                if let Some(arr) = item.as_array().filter(|a| a.len() == 2) {
                    if let (Some(id), Some(spec)) = (arr[0].as_u64(), AdeToolSpec::from_value(&arr[1])) {
                        tools.push((id, spec));
                    }
                }
            }
        }
        Some(Self { tree, active, bots, tools }).filter(Self::is_valid)
    }
}

/// 非アクティブなペインの状態（アクティブなペインの状態は BotnessApp 本体の selected / list / rows / prompt に直接入る）
pub(crate) struct ExtraPane {
    pub id: PaneId,
    pub bot_id: Option<String>,
    pub list: ListState,
    pub rows: Vec<Row>,
    pub prompt: Entity<InputState>,
    pub placeholder_for: Option<String>,
    pub _sub: Subscription,
}

impl BotnessApp {
    pub(super) fn is_split(&self) -> bool {
        !self.extra_panes.is_empty()
    }

    /// 指定した Bot の「会話ペイン」ID（ADE の Diff / Files / Terminal タイルは除く）
    pub(super) fn pane_of_bot(&self, bot_id: &str) -> Option<PaneId> {
        if !self.tool_panes.contains_key(&self.active_pane) && self.model.selected.as_deref() == Some(bot_id) {
            return Some(self.active_pane);
        }
        self.pane_tree.leaf_ids().into_iter().find(|&id| {
            id != self.active_pane && !self.tool_panes.contains_key(&id) && self.extra_panes.get(&id).and_then(|p| p.bot_id.as_deref()) == Some(bot_id)
        })
    }

    pub(super) fn first_chat_pane(&self) -> Option<PaneId> {
        if !self.tool_panes.contains_key(&self.active_pane) {
            return Some(self.active_pane);
        }
        self.pane_tree.leaf_ids().into_iter().find(|id| !self.tool_panes.contains_key(id))
    }

    /// 非アクティブな分割ペインのどれかに表示されている Bot か
    pub(super) fn is_bot_in_extra_pane(&self, bot_id: &str) -> bool {
        self.extra_panes.values().any(|p| p.bot_id.as_deref() == Some(bot_id))
    }

    /// 画面に見えている全ペインの Bot ID 一覧
    pub(super) fn visible_bot_ids(&self) -> Vec<String> {
        let mut out: Vec<String> = self.model.selected.iter().cloned().collect();
        for p in self.extra_panes.values() {
            if let Some(b) = &p.bot_id {
                if !out.contains(b) {
                    out.push(b.clone());
                }
            }
        }
        out
    }

    /// ペイン専用の入力欄を作る。アクティブなペインで文字が変わったら `@` / `/` 補完を更新する
    pub(super) fn make_pane_prompt(pane_id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> (Entity<InputState>, Subscription) {
        let input = cx.new(|cx| InputState::new(window, cx).auto_grow(1, 10).placeholder(t("Message a bot")));
        let sub = cx.subscribe_in(&input, window, move |this, _, ev: &InputEvent, _, cx| {
            if let InputEvent::Change = ev {
                if this.active_pane == pane_id {
                    this.update_mention(cx);
                } else {
                    cx.notify();
                }
            }
        });
        (input, sub)
    }

    pub(super) fn save_split_layout(&self) {
        let mut bots = Vec::new();
        let mut tools = Vec::new();
        for id in self.pane_tree.leaf_ids() {
            let b = if id == self.active_pane { self.model.selected.clone() } else { self.extra_panes.get(&id).and_then(|p| p.bot_id.clone()) };
            bots.push((id, b));
            if let Some(tp) = self.tool_panes.get(&id) {
                tools.push((id, tp.spec()));
            }
        }
        let layout = SavedSplitLayout { tree: self.pane_tree.clone(), active: self.active_pane, bots, tools };
        let _ = botness_client::save_setting("split_layout", &layout.to_json());
    }

    pub(super) fn save_active_draft(&mut self, cx: &App) {
        if self.tool_panes.contains_key(&self.active_pane) {
            return;
        }
        if let Some(bot) = self.model.selected.clone() {
            let draft = self.prompt.read(cx).value().to_string();
            if draft.is_empty() {
                self.drafts.remove(&bot);
            } else {
                self.drafts.insert(bot, draft);
            }
            self.persist_drafts();
        }
    }

    /// 指定ペインの入力欄（または Terminal タイルの PTY フォーカス）へキーボードフォーカスを移す
    fn focus_pane_target(&mut self, pane_id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        match self.tool_panes.get(&pane_id) {
            Some(ToolPane::Terminal(tt)) => {
                let bot = self.bot_of_pane(pane_id);
                let focus = tt
                    .active_term
                    .as_ref()
                    .and_then(|id| self.terms.iter().find(|t| &t.id == id))
                    .or_else(|| bot.as_deref().and_then(|b| self.cur_term(b)))
                    .map(|t| t.focus.clone());
                if let Some(f) = focus {
                    window.focus(&f);
                }
            }
            Some(_) => window.focus(&self.focus),
            None => {
                if pane_id == self.active_pane {
                    self.prompt.update(cx, |s, cx| s.focus(window, cx));
                } else if let Some(p) = self.extra_panes.get(&pane_id) {
                    let pr = p.prompt.clone();
                    pr.update(cx, |s, cx| s.focus(window, cx));
                }
            }
        }
    }

    /// 別のペインをアクティブにする（O(1) で list / rows / prompt / selected を入れ替え、全機能をそのペインに向ける）
    pub(super) fn activate_pane(&mut self, pane_id: PaneId, focus_input: bool, window: &mut Window, cx: &mut Context<Self>) {
        if pane_id == self.active_pane {
            if focus_input {
                self.focus_pane_target(pane_id, window, cx);
            }
            return;
        }
        self.save_active_draft(cx);
        let Some(mut target) = self.extra_panes.remove(&pane_id) else { return };
        let old_active = self.active_pane;

        std::mem::swap(&mut self.model.selected, &mut target.bot_id);
        std::mem::swap(&mut self.list, &mut target.list);
        std::mem::swap(&mut self.rows, &mut target.rows);
        std::mem::swap(&mut self.prompt, &mut target.prompt);
        std::mem::swap(&mut self.placeholder_for, &mut target.placeholder_for);

        target.id = old_active;
        self.extra_panes.insert(old_active, target);
        self.active_pane = pane_id;

        // 前のペインで開いていた一時ポップアップは閉じる
        self.mention = None;
        self.slash.clear();
        self.model_picker_open = false;
        self.stash_open = false;
        self.mark_hover = None;
        if self.find_open {
            self.find_update(cx);
        }

        if let Some(id) = self.model.selected.clone() {
            let _ = botness_client::save_setting("selected_bot", &id);
            self.send(TuiToDaemon::GetWorkspace { bot_id: id.clone() });
            self.send(TuiToDaemon::GetQueue { bot_id: id.clone() });
            if !self.model.timelines.contains_key(&id) {
                self.send(TuiToDaemon::GetBotTimeline { bot_id: id, before_seq: None, limit: 300, include_superseded: false });
            }
        }
        self.save_split_layout();
        if focus_input {
            self.focus_pane_target(pane_id, window, cx);
        }
        cx.notify();
    }

    /// 新しい分割ペインに既定で入れる Bot（まだどのペインにも出ていない Bot のうち、判断待ち > 作業中 > 未読 > 並び順）
    pub(super) fn pick_default_split_bot(&self) -> Option<String> {
        let shown = self.visible_bot_ids();
        let candidates: Vec<&botness_protocol::BotSummary> = self.model.bots.iter().filter(|b| !shown.contains(&b.bot_id)).collect();
        if candidates.is_empty() {
            return None;
        }
        candidates
            .iter()
            .find(|b| b.status == BotStatus::WaitingItem)
            .or_else(|| candidates.iter().find(|b| b.status == BotStatus::Running))
            .or_else(|| candidates.iter().find(|b| self.bot_unread(&b.bot_id)))
            .or_else(|| candidates.first())
            .map(|b| b.bot_id.clone())
    }

    /// 指定ペインを右または下に分割して新しいペインを作り、そちらにフォーカスを移す
    pub(super) fn split_pane(&mut self, from_pane: PaneId, axis: SplitAxis, bot_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let _ = self.split_pane_at(from_pane, axis, false, bot_id, window, cx);
    }

    /// 指定ペインを任意方向（左/右/上/下）に分割して新しいペインを作り、そちらにフォーカスを移す
    pub(super) fn split_pane_at(
        &mut self,
        from_pane: PaneId,
        axis: SplitAxis,
        new_first: bool,
        bot_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        // 分割中は浮遊ワークスペース欄を閉じてペインの幅を確保する
        self.ws_open = false;
        // すでに別の「会話ペイン」に出ている Bot が明示指定された場合は、重複させずに新規ペインへ移す（ADE ツールタイルはそのまま残す）
        if let Some(ref b) = bot_id {
            if !self.tool_panes.contains_key(&self.active_pane) && self.model.selected.as_deref() == Some(b.as_str()) && from_pane != self.active_pane {
                self.save_active_draft(cx);
                self.model.selected = None;
                self.rows.clear();
                self.list.reset(0);
                self.prompt.update(cx, |s, cx| s.set_value("", window, cx));
            }
            for (&pid, p) in self.extra_panes.iter_mut() {
                if !self.tool_panes.contains_key(&pid) && p.bot_id.as_deref() == Some(b.as_str()) {
                    p.bot_id = None;
                    p.rows.clear();
                    p.list.reset(0);
                    p.prompt.update(cx, |s, cx| s.set_value("", window, cx));
                }
            }
        }

        let new_pane = self.next_pane_id;
        self.next_pane_id += 1;
        let split_id = self.next_split_id;
        self.next_split_id += 1;

        if !self.pane_tree.split_leaf_at(from_pane, new_pane, split_id, axis, new_first) {
            return None;
        }
        let (prompt, sub) = Self::make_pane_prompt(new_pane, window, cx);
        if let Some(ref b) = bot_id {
            if let Some(d) = self.drafts.get(b).filter(|s| !s.is_empty()).cloned() {
                prompt.update(cx, |s, cx| set_text_end(s, d, window, cx));
            }
            self.send(TuiToDaemon::GetBotTimeline { bot_id: b.clone(), before_seq: None, limit: 300, include_superseded: false });
            self.send(TuiToDaemon::GetQueue { bot_id: b.clone() });
        }
        let list = ListState::new(0, ListAlignment::Bottom, px(2000.)).smooth_scroll();
        let rows = bot_id.as_deref().map(|b| self.model.rows_for(b)).unwrap_or_default();
        list.reset(rows.len());
        self.extra_panes.insert(new_pane, ExtraPane { id: new_pane, bot_id, list, rows, prompt, placeholder_for: None, _sub: sub });
        self.clear_overlay_pages();
        self.activate_pane(new_pane, true, window, cx);
        Some(new_pane)
    }

    pub(super) fn clear_overlay_pages(&mut self) {
        self.app_settings = false;
        self.inbox = false;
        self.usage_page = false;
        self.activity_page = false;
        self.tasks_page = false;
        self.settings = None;
        self.review = None;
    }

    pub(super) fn bot_of_pane(&self, pane_id: PaneId) -> Option<String> {
        if pane_id == self.active_pane {
            self.model.selected.clone()
        } else {
            self.extra_panes.get(&pane_id).and_then(|p| p.bot_id.clone())
        }
    }

    /// 2 つのペインの Bot・ADE ツール種別・スクロール位置・下書きを O(1) で入れ替え、`focus_pane` をアクティブにする
    pub(super) fn swap_panes(&mut self, focus_pane: PaneId, other_pane: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if focus_pane == other_pane {
            self.activate_pane(focus_pane, true, window, cx);
            return;
        }
        self.activate_pane(focus_pane, false, window, cx);
        self.save_active_draft(cx);
        let other_is_tool = self.tool_panes.contains_key(&other_pane);
        let Some(other) = self.extra_panes.get_mut(&other_pane) else { return };
        if !other_is_tool {
            if let Some(ref ob) = other.bot_id {
                let draft = other.prompt.read(cx).value().to_string();
                if draft.is_empty() {
                    self.drafts.remove(ob);
                } else {
                    self.drafts.insert(ob.clone(), draft);
                }
            }
        }
        std::mem::swap(&mut self.model.selected, &mut other.bot_id);
        std::mem::swap(&mut self.list, &mut other.list);
        std::mem::swap(&mut self.rows, &mut other.rows);
        self.placeholder_for = None;
        other.placeholder_for = None;
        let other_draft = other.bot_id.as_ref().and_then(|b| self.drafts.get(b)).cloned().unwrap_or_default();
        let other_prompt = other.prompt.clone();

        let tp_a = self.tool_panes.remove(&focus_pane);
        let tp_b = self.tool_panes.remove(&other_pane);
        if let Some(tp) = tp_a {
            self.tool_panes.insert(other_pane, tp);
        }
        if let Some(tp) = tp_b {
            self.tool_panes.insert(focus_pane, tp);
        }

        if !self.tool_panes.contains_key(&other_pane) {
            other_prompt.update(cx, |s, cx| set_text_end(s, other_draft, window, cx));
        }
        if !self.tool_panes.contains_key(&focus_pane) {
            let active_draft = self.model.selected.as_ref().and_then(|b| self.drafts.get(b)).cloned().unwrap_or_default();
            self.prompt.update(cx, |s, cx| {
                set_text_end(s, active_draft, window, cx);
                s.focus(window, cx);
            });
        }
        self.persist_drafts();
        if let Some(id) = self.model.selected.clone() {
            let _ = botness_client::save_setting("selected_bot", &id);
            self.send(TuiToDaemon::GetWorkspace { bot_id: id.clone() });
            self.send(TuiToDaemon::GetQueue { bot_id: id });
        }
        self.save_split_layout();
        cx.notify();
    }

    /// 現在の分割ワークスペース全体の外周に新しい全幅/全高ペインを追加する
    pub(super) fn split_workspace_root(
        &mut self,
        axis: SplitAxis,
        new_first: bool,
        bot_id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> PaneId {
        self.ws_open = false;
        let new_pane = self.next_pane_id;
        self.next_pane_id += 1;
        let split_id = self.next_split_id;
        self.next_split_id += 1;
        self.pane_tree.split_root(new_pane, split_id, axis, new_first);
        let (prompt, sub) = Self::make_pane_prompt(new_pane, window, cx);
        if let Some(ref b) = bot_id {
            if let Some(d) = self.drafts.get(b).filter(|s| !s.is_empty()).cloned() {
                prompt.update(cx, |s, cx| set_text_end(s, d, window, cx));
            }
            self.send(TuiToDaemon::GetBotTimeline { bot_id: b.clone(), before_seq: None, limit: 300, include_superseded: false });
            self.send(TuiToDaemon::GetQueue { bot_id: b.clone() });
        }
        let list = ListState::new(0, ListAlignment::Bottom, px(2000.)).smooth_scroll();
        let rows = bot_id.as_deref().map(|b| self.model.rows_for(b)).unwrap_or_default();
        list.reset(rows.len());
        self.extra_panes.insert(new_pane, ExtraPane { id: new_pane, bot_id, list, rows, prompt, placeholder_for: None, _sub: sub });
        self.clear_overlay_pages();
        self.activate_pane(new_pane, true, window, cx);
        new_pane
    }

    /// 複数ペイン分割中、ワークスペース全体の外周リムに乗せたときは全体分割プレビュー（例: `[(A | B) / C]`）を出す
    pub(super) fn on_workspace_root_drag_move(&mut self, ev: &DragMoveEvent<DragBot>, cx: &mut Context<Self>) {
        if !self.is_split() || !ev.bounds.contains(&ev.event.position) {
            if self.root_drop_preview.take().is_some() {
                cx.notify();
            }
            return;
        }
        let drag = ev.drag(cx);
        let leaves = self.pane_tree.leaf_ids();
        let in_tree = drag.from_pane.is_some() || (drag.tool.is_none() && drag.bots.len() == 1 && self.pane_of_bot(&drag.bots[0]).is_some());
        // 結果が 3 ペイン以上になるときだけ「全体外周分割」が個別ペイン分割と違う意味を持つ
        let resulting_panes = leaves.len() + if in_tree { 0 } else { 1 };
        if resulting_panes < 3 {
            if self.root_drop_preview.take().is_some() {
                cx.notify();
            }
            return;
        }
        let b = ev.bounds;
        let pos = ev.event.position;
        let dl = f32::from(pos.x - b.origin.x);
        let dr = f32::from(b.origin.x + b.size.width - pos.x);
        let dt = f32::from(pos.y - b.origin.y);
        let db = f32::from(b.origin.y + b.size.height - pos.y);
        // 上辺は 52px ヘッダバーの通常ドラッグ開始位置（y ≈ 14..45px）と干渉しないよう 10px に絞る
        let rim_zone = [(dl, 16., DropZone::Left), (dr, 16., DropZone::Right), (dt, 10., DropZone::Top), (db, 16., DropZone::Bottom)]
            .into_iter()
            .filter(|(d, lim, _)| *d >= 0. && *d <= *lim)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, _, z)| z);

        let Some(zone) = rim_zone else {
            if self.root_drop_preview.take().is_some() {
                cx.notify();
            }
            return;
        };
        let next = Some(DropPreview {
            pane_id: 0,
            zone,
            will_swap: false,
            self_split: false,
            bots: drag.bots.clone(),
            label: drag.label.clone(),
            color_id: drag.color_id.clone(),
            color: drag.color.clone(),
            icon: drag.icon.clone(),
        });
        if self.root_drop_preview != next || self.drop_preview.is_some() {
            self.root_drop_preview = next;
            self.drop_preview = None;
            cx.notify();
        }
    }

    pub(super) fn on_workspace_root_drop_bot(&mut self, drag: &DragBot, window: &mut Window, cx: &mut Context<Self>) {
        self.dragging_pane = None;
        let Some(preview) = self.root_drop_preview.take() else { return };
        let Some((axis, new_first)) = preview.zone.split_placement() else { return };
        self.drop_preview = None;
        self.clear_overlay_pages();

        if drag.bots.len() > 1 {
            let group_bots: Vec<String> = drag.bots.iter().take(4).cloned().collect();
            let p0 = self.split_workspace_root(axis, new_first, Some(group_bots[0].clone()), window, cx);
            let perp = match axis {
                SplitAxis::Horizontal => SplitAxis::Vertical,
                SplitAxis::Vertical => SplitAxis::Horizontal,
            };
            let mut anchor = p0;
            for b in group_bots.into_iter().skip(1) {
                if let Some(pn) = self.split_pane_at(anchor, perp, false, Some(b), window, cx) {
                    anchor = pn;
                }
            }
            return;
        }

        let bot_id = drag.bots.first().cloned();
        if let Some(ref spec) = drag.tool {
            if let Some(src) = drag.from_pane.filter(|p| self.pane_tree.leaf_ids().contains(p)) {
                if self.is_split() {
                    self.close_pane(src, window, cx);
                }
            }
            if let Some(b) = bot_id {
                let _ = self.split_workspace_root_tool(axis, new_first, b, spec.clone(), window, cx);
            }
            return;
        }
        let existing_pane = drag.from_pane.filter(|p| self.pane_tree.leaf_ids().contains(p)).or_else(|| bot_id.as_deref().and_then(|id| self.pane_of_bot(id)));
        if let Some(other_pane) = existing_pane {
            if self.is_split() {
                self.close_pane(other_pane, window, cx);
            }
        }
        let _ = self.split_workspace_root(axis, new_first, bot_id, window, cx);
    }

    /// ペイン上を Bot / ADE ツール ドラッグ中のホバー位置から、四辺分割 or 中央（開く／入れ替え）の予測図形情報を更新する
    pub(super) fn on_pane_drag_move(&mut self, pane_id: PaneId, ev: &DragMoveEvent<DragBot>, cx: &mut Context<Self>) {
        if self.root_drop_preview.is_some() {
            if self.drop_preview.take().is_some() {
                cx.notify();
            }
            return;
        }
        if !ev.bounds.contains(&ev.event.position) {
            if self.drop_preview.as_ref().is_some_and(|p| p.pane_id == pane_id) {
                self.drop_preview = None;
                cx.notify();
            }
            return;
        }
        let drag = ev.drag(cx);
        // 自分自身のペインを掴んで自分の上にいるとき（複数ペイン時、または中央ゾーン）はプレビューを出さない
        let cur_bot = self.bot_of_pane(pane_id);
        let is_same_pane = drag.from_pane == Some(pane_id);
        let is_same_bot =
            drag.tool.is_none() && !self.tool_panes.contains_key(&pane_id) && drag.bots.len() == 1 && cur_bot.as_deref() == Some(drag.bots[0].as_str());
        let zone = if cur_bot.is_none() && drag.bots.len() == 1 && drag.from_pane.is_none() && drag.tool.is_none() {
            // 空ペインへサイドバーから単一 Bot を持ち込んだときはどの位置でもそのまま割り当て
            DropZone::Center
        } else {
            DropZone::from_point(ev.bounds, ev.event.position)
        };
        if (is_same_pane || is_same_bot) && (zone == DropZone::Center || self.is_split()) {
            if self.drop_preview.as_ref().is_some_and(|p| p.pane_id == pane_id) {
                self.drop_preview = None;
                cx.notify();
            }
            return;
        }
        let self_split = (is_same_pane || is_same_bot) && !self.is_split() && zone != DropZone::Center;
        let will_swap = !self_split
            && zone == DropZone::Center
            && drag.bots.len() <= 1
            && (drag.from_pane.is_some_and(|p| p != pane_id)
                || (drag.tool.is_none() && drag.bots.len() == 1 && cur_bot.is_some() && self.pane_of_bot(&drag.bots[0]).is_some_and(|p| p != pane_id)));
        let next = Some(DropPreview {
            pane_id,
            zone,
            will_swap,
            self_split,
            bots: drag.bots.clone(),
            label: drag.label.clone(),
            color_id: drag.color_id.clone(),
            color: drag.color.clone(),
            icon: drag.icon.clone(),
        });
        if self.drop_preview != next {
            self.drop_preview = next;
            cx.notify();
        }
    }

    /// 設定やイベントなどのオーバーレイ画面上にサイドバーから Bot / グループをドロップしたとき
    pub(super) fn on_overlay_page_drop_bot(&mut self, drag: &DragBot, window: &mut Window, cx: &mut Context<Self>) {
        self.overlay_drop_hover = None;
        self.dragging_pane = None;
        self.clear_overlay_pages();
        let target = self.active_pane;
        self.drop_preview = Some(DropPreview {
            pane_id: target,
            zone: DropZone::Center,
            will_swap: false,
            self_split: false,
            bots: drag.bots.clone(),
            label: drag.label.clone(),
            color_id: drag.color_id.clone(),
            color: drag.color.clone(),
            icon: drag.icon.clone(),
        });
        self.on_pane_drop_bot(target, drag, window, cx);
    }

    /// ペイン上に Bot（または別ペイン・ワーカーグループ）をドロップしたときの分割・再ドッキング・入れ替え処理
    pub(super) fn on_pane_drop_bot(&mut self, target_pane: PaneId, drag: &DragBot, window: &mut Window, cx: &mut Context<Self>) {
        self.dragging_pane = None;
        self.root_drop_preview = None;
        let preview = self.drop_preview.take().filter(|p| p.pane_id == target_pane);
        let zone = preview.as_ref().map_or(DropZone::Center, |p| p.zone);
        let self_split = preview.as_ref().is_some_and(|p| p.self_split);
        if drag.bots.is_empty() && drag.from_pane.is_none() {
            return;
        }
        self.clear_overlay_pages();

        // 空の分割ペインの上部バーを掴んで別ペインへドラッグした場合（入れ替え or 再ドッキング）
        if drag.bots.is_empty() {
            let Some(src_pane) = drag.from_pane.filter(|p| *p != target_pane && self.pane_tree.leaf_ids().contains(p)) else {
                return;
            };
            if zone == DropZone::Center {
                self.swap_panes(target_pane, src_pane, window, cx);
            } else if let Some((axis, new_first)) = zone.split_placement() {
                if self.is_split() {
                    self.close_pane(src_pane, window, cx);
                }
                let _ = self.split_pane_at(target_pane, axis, new_first, None, window, cx);
            }
            return;
        }

        // ワーカーグループ見出しのドロップ: 最大 4 体をバランスよくタイル配置して持ち込む
        if drag.bots.len() > 1 {
            let group_bots: Vec<String> = drag.bots.iter().take(4).cloned().collect();
            if let Some((axis, new_first)) = zone.split_placement() {
                let Some(p0) = self.split_pane_at(target_pane, axis, new_first, Some(group_bots[0].clone()), window, cx) else { return };
                let perp = match axis {
                    SplitAxis::Horizontal => SplitAxis::Vertical,
                    SplitAxis::Vertical => SplitAxis::Horizontal,
                };
                let mut anchor = p0;
                for b in group_bots.into_iter().skip(1) {
                    if let Some(pn) = self.split_pane_at(anchor, perp, false, Some(b), window, cx) {
                        anchor = pn;
                    }
                }
            } else {
                self.activate_pane(target_pane, false, window, cx);
                self.select_bot(group_bots[0].clone(), window, cx);
                if group_bots.len() >= 2 {
                    if let Some(p1) = self.split_pane_at(target_pane, SplitAxis::Horizontal, false, Some(group_bots[1].clone()), window, cx) {
                        if group_bots.len() == 3 {
                            let _ = self.split_pane_at(p1, SplitAxis::Vertical, false, Some(group_bots[2].clone()), window, cx);
                        } else if group_bots.len() >= 4 {
                            let _ = self.split_pane_at(target_pane, SplitAxis::Vertical, false, Some(group_bots[2].clone()), window, cx);
                            let _ = self.split_pane_at(p1, SplitAxis::Vertical, false, Some(group_bots[3].clone()), window, cx);
                        }
                    }
                }
            }
            return;
        }

        let bot_id = drag.bots[0].clone();

        // ADE ツールタイル（Diff / Files / Terminal）またはヘッダのツールボタンをドロップした場合
        if let Some(ref spec) = drag.tool {
            if drag.from_pane == Some(target_pane) {
                if self_split {
                    if let Some((axis, new_first)) = zone.split_placement() {
                        let _ = self.split_pane_at(target_pane, axis, !new_first, Some(bot_id), window, cx);
                    }
                }
                return;
            }
            if let Some(src_pane) = drag.from_pane.filter(|p| self.pane_tree.leaf_ids().contains(p)) {
                if zone == DropZone::Center {
                    self.swap_panes(target_pane, src_pane, window, cx);
                } else if let Some(placement) = zone.split_placement() {
                    if self.is_split() {
                        self.close_pane(src_pane, window, cx);
                    }
                    let _ = self.split_tool_pane_at(target_pane, placement, bot_id, spec.clone(), window, cx);
                }
                return;
            }
            // ヘッダのツールボタンからの新規持ち込み（1 ペイン表示中の中央ドロップは会話を消さないよう右に割って開く）
            if let Some(placement) = zone.split_placement() {
                let _ = self.split_tool_pane_at(target_pane, placement, bot_id, spec.clone(), window, cx);
            } else if !self.is_split() {
                let _ = self.split_tool_pane_at(target_pane, (SplitAxis::Horizontal, false), bot_id, spec.clone(), window, cx);
            } else {
                self.activate_pane(target_pane, false, window, cx);
                self.model.selected = Some(bot_id.clone());
                let tp = self.create_tool_pane(target_pane, &bot_id, spec.clone(), window, cx);
                self.tool_panes.insert(target_pane, tp);
                self.save_split_layout();
                cx.notify();
            }
            return;
        }

        let existing_pane = drag.from_pane.filter(|p| self.pane_tree.leaf_ids().contains(p)).or_else(|| self.pane_of_bot(&bot_id));

        // 1 ペイン表示中に現在の Bot を四辺のどれかへドラッグしたときは、その辺に現在の Bot を寄せ、反対側へ別の Bot（またはピッカー）を開く
        if self_split {
            if let Some((axis, new_first)) = zone.split_placement() {
                let other_bot = self.pick_default_split_bot();
                let _ = self.split_pane_at(target_pane, axis, !new_first, other_bot, window, cx);
            }
            return;
        }

        // 自分自身のペイン中央へのドロップは何もしない
        if existing_pane == Some(target_pane) {
            self.activate_pane(target_pane, true, window, cx);
            return;
        }

        // 空ペインへのドロップ、または中央へのドロップ（差し替え or 2 ペイン入れ替え）
        if self.bot_of_pane(target_pane).is_none() || zone == DropZone::Center {
            if let Some(other_pane) = existing_pane {
                self.swap_panes(target_pane, other_pane, window, cx);
            } else {
                self.tool_panes.remove(&target_pane);
                self.activate_pane(target_pane, false, window, cx);
                self.select_bot(bot_id, window, cx);
            }
            return;
        }

        // 四辺（左・右・上・下）へのドロップ: 別ペインから来た場合は元のペインを畳んでから指定方向に再ドッキング
        if let Some((axis, new_first)) = zone.split_placement() {
            if let Some(other_pane) = existing_pane {
                if self.is_split() {
                    self.close_pane(other_pane, window, cx);
                }
            }
            let _ = self.split_pane_at(target_pane, axis, new_first, Some(bot_id), window, cx);
        }
    }

    /// サイドバーや `/split` からのトグル分割: すでに別ペインにあれば閉じ、無ければアクティブペインを指定方向に割って開く
    pub(super) fn toggle_split_bot_axis(&mut self, bot_id: String, axis: SplitAxis, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(existing) = self.pane_of_bot(&bot_id) {
            if self.is_split() && existing != self.active_pane {
                self.close_pane(existing, window, cx);
                return;
            }
            if !self.is_split() {
                let next = self.pick_default_split_bot();
                self.split_pane(self.active_pane, axis, next, window, cx);
                return;
            }
            self.activate_pane(existing, true, window, cx);
            return;
        }
        self.split_pane(self.active_pane, axis, Some(bot_id), window, cx);
    }

    /// 指定したペインを閉じ、残った兄弟ペインを引き上げる（最後の 1 ペインは閉じない）
    pub(super) fn close_pane(&mut self, pane_id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_split() {
            if self.tool_panes.remove(&pane_id).is_some() {
                self.save_split_layout();
                cx.notify();
            }
            return;
        }
        let was_tool = self.tool_panes.remove(&pane_id).is_some();
        if pane_id != self.active_pane {
            if let Some(removed) = self.extra_panes.remove(&pane_id) {
                if !was_tool {
                    if let Some(bot) = removed.bot_id {
                        let draft = removed.prompt.read(cx).value().to_string();
                        if draft.is_empty() {
                            self.drafts.remove(&bot);
                        } else {
                            self.drafts.insert(bot, draft);
                        }
                        self.persist_drafts();
                    }
                }
            }
            self.pane_tree.remove_leaf(pane_id);
            self.save_split_layout();
            cx.notify();
            return;
        }

        // アクティブなペイン自身を閉じるときは、隣接する生き残りペインの状態を本体へ引き継ぐ
        if !was_tool {
            self.save_active_draft(cx);
        }
        let Some(next_id) = self.pane_tree.remove_leaf(pane_id) else { return };
        let Some(next) = self.extra_panes.remove(&next_id) else { return };
        self.active_pane = next_id;
        self.model.selected = next.bot_id;
        self.list = next.list;
        self.rows = next.rows;
        self.prompt = next.prompt;
        self.placeholder_for = next.placeholder_for;
        self.mention = None;
        self.slash.clear();
        self.model_picker_open = false;
        self.stash_open = false;
        if let Some(id) = self.model.selected.clone() {
            let _ = botness_client::save_setting("selected_bot", &id);
            self.send(TuiToDaemon::GetWorkspace { bot_id: id.clone() });
            self.send(TuiToDaemon::GetQueue { bot_id: id });
        }
        self.save_split_layout();
        self.prompt.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    /// `Alt+]` / `Alt+[` でペイン間を順番に行き来する
    pub(super) fn cycle_pane(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let leaves = self.pane_tree.leaf_ids();
        if leaves.len() <= 1 {
            return;
        }
        let cur = leaves.iter().position(|id| *id == self.active_pane).unwrap_or(0) as isize;
        let next = leaves[(cur + delta).rem_euclid(leaves.len() as isize) as usize];
        self.activate_pane(next, true, window, cx);
    }

    /// 空のペイン（または指定ペイン）に Bot を割り当てる
    pub(super) fn assign_bot_to_pane(&mut self, pane_id: PaneId, bot_id: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(other) = self.pane_of_bot(&bot_id) {
            if other != pane_id {
                self.activate_pane(other, true, window, cx);
                return;
            }
        }
        self.activate_pane(pane_id, false, window, cx);
        self.select_bot(bot_id, window, cx);
    }

    /// 環境切替時などに分割をすべてリセットして 1 ペインに戻す
    pub(super) fn reset_splits(&mut self) {
        self.extra_panes.clear();
        self.tool_panes.clear();
        self.split_bounds.borrow_mut().clear();
        self.active_pane = 1;
        self.next_pane_id = 2;
        self.next_split_id = 1;
        self.pane_tree = SplitNode::Leaf(1);
        self.save_split_layout();
    }

    /// 非アクティブペインの 1 行を描画する（一時的に `model.selected` を差し替えて左と全く同じ描画・過去ログ読込を使う）
    pub(super) fn render_extra_pane_row(&mut self, pane_id: PaneId, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some((bot_id, row, len)) = self.extra_panes.get(&pane_id).and_then(|p| Some((p.bot_id.clone()?, p.rows.get(ix).cloned()?, p.rows.len()))) else {
            return div().into_any_element();
        };
        let mut target = Some(bot_id);
        std::mem::swap(&mut self.model.selected, &mut target);
        if ix == 0 {
            self.load_older();
        }
        let el = match row {
            Row::Entry(seq) => match self.model.entry(seq).cloned() {
                Some(e) => {
                    self.want_images(&e);
                    self.render_entry(&e, window, cx)
                }
                None => div().into_any_element(),
            },
            Row::Group { seqs, live } => self.render_group(&seqs, live, ix + 1 == len, window, cx),
        };
        std::mem::swap(&mut self.model.selected, &mut target);
        centered(div().w_full().min_w_0().child(el)).into_any_element()
    }

    /// 分割ワークスペース全体（複数ペイン時の外周 20px リム全体分割ドロップにも対応）を描画する
    pub(super) fn render_split_workspace(&mut self, at_top_right: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let tree = self.pane_tree.clone();
        let inner = self.render_pane_tree(&tree, at_top_right, window, cx);
        let root_overlay = self.render_root_drop_overlay(cx);
        div()
            .size_full()
            .relative()
            .on_drag_move(cx.listener(|this, ev: &DragMoveEvent<DragBot>, _, cx| {
                this.on_workspace_root_drag_move(ev, cx);
            }))
            .child(inner)
            .children(root_overlay)
            .into_any_element()
    }

    fn render_root_drop_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !cx.has_active_drag() || !self.is_split() {
            return None;
        }
        let p = self.root_drop_preview.as_ref()?;
        let action = match p.zone {
            DropZone::Left => t("Split workspace left"),
            DropZone::Right => t("Split workspace right"),
            DropZone::Top => t("Split workspace up"),
            DropZone::Bottom => t("Split workspace down"),
            DropZone::Center => return None,
        };
        let target_shape: AnyElement = if p.bots.len() > 1 {
            let edge_axis = p.zone.split_placement().map(|(a, _)| a);
            self.render_group_blueprint(&p.bots, edge_axis)
        } else {
            Self::render_blueprint_card(p.label.clone(), &p.color_id, p.color.as_deref(), p.icon.as_deref(), Some(action)).into_any_element()
        };
        let staying = || {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(12.))
                .border_1()
                .border_color(gpui::white().opacity(0.22))
                .bg(c(pal::BG).opacity(0.45))
                .child(
                    div()
                        .px_2p5()
                        .py_1()
                        .rounded_full()
                        .bg(c(pal::SIDEBAR).opacity(0.88))
                        .border_1()
                        .border_color(gpui::white().opacity(0.12))
                        .text_xs()
                        .text_color(c(pal::MUTED))
                        .child(t("Current layout")),
                )
        };
        let blueprint: AnyElement = match p.zone {
            DropZone::Left => h_flex()
                .size_full()
                .gap(px(7.))
                .child(div().w(relative(0.5)).h_full().min_w_0().child(target_shape))
                .child(div().flex_1().h_full().min_w_0().child(staying()))
                .into_any_element(),
            DropZone::Right => h_flex()
                .size_full()
                .gap(px(7.))
                .child(div().flex_1().h_full().min_w_0().child(staying()))
                .child(div().w(relative(0.5)).h_full().min_w_0().child(target_shape))
                .into_any_element(),
            DropZone::Top => v_flex()
                .size_full()
                .gap(px(7.))
                .child(div().h(relative(0.5)).w_full().min_h_0().child(target_shape))
                .child(div().flex_1().w_full().min_h_0().child(staying()))
                .into_any_element(),
            DropZone::Bottom => v_flex()
                .size_full()
                .gap(px(7.))
                .child(div().flex_1().w_full().min_h_0().child(staying()))
                .child(div().h(relative(0.5)).w_full().min_h_0().child(target_shape))
                .into_any_element(),
            DropZone::Center => return None,
        };
        Some(
            div()
                .id("root-drop-overlay")
                .occlude()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .p_2()
                .child(blueprint)
                .on_drop(cx.listener(|this, drag: &DragBot, window, cx| {
                    this.on_workspace_root_drop_bot(drag, window, cx);
                }))
                .into_any_element(),
        )
    }

    /// 二分木 `SplitNode` を再帰的に描画する（`at_top_right` は Windows の最小化・閉じるボタンと重なる右上端ペインだけ true）
    pub(super) fn render_pane_tree(&mut self, node: &SplitNode, at_top_right: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match node {
            SplitNode::Leaf(pane_id) => self.render_single_pane(*pane_id, at_top_right, window, cx),
            SplitNode::Split { id, axis, ratio, first, second } => {
                let split_id = *id;
                let axis_val = *axis;
                let ratio = (*ratio).clamp(0.18, 0.82);
                let (first_tr, second_tr) = match axis_val {
                    SplitAxis::Horizontal => (false, at_top_right),
                    SplitAxis::Vertical => (at_top_right, false),
                };
                let first_el = self.render_pane_tree(first, first_tr, window, cx);
                let second_el = self.render_pane_tree(second, second_tr, window, cx);
                let bounds_map = self.split_bounds.clone();
                let dragging = self.drag == Some(Drag::Split(split_id));

                match axis_val {
                    SplitAxis::Horizontal => {
                        let handle = h_flex()
                            .id(("split-h", split_id))
                            .occlude()
                            .w(px(7.))
                            .h_full()
                            .flex_none()
                            .justify_center()
                            .cursor_col_resize()
                            .group("split-bar")
                            .child(
                                div()
                                    .w(px(1.))
                                    .h_full()
                                    .bg(if dragging { c(pal::TEXT).opacity(0.35) } else { c(pal::LINE) })
                                    .group_hover("split-bar", |s| s.bg(c(pal::TEXT).opacity(0.28))),
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                    if ev.click_count >= 2 {
                                        this.pane_tree.set_ratio(split_id, 0.5);
                                        this.save_split_layout();
                                    } else {
                                        this.drag = Some(Drag::Split(split_id));
                                    }
                                    cx.notify();
                                    cx.stop_propagation();
                                }),
                            );
                        h_flex()
                            .size_full()
                            .min_w_0()
                            .min_h_0()
                            .relative()
                            .child(div().w(relative(ratio)).h_full().flex_none().min_w_0().min_h_0().overflow_hidden().child(first_el))
                            .child(handle)
                            .child(div().flex_1().h_full().min_w_0().min_h_0().overflow_hidden().child(second_el))
                            .child(
                                canvas(move |b, _, _| _ = bounds_map.borrow_mut().insert(split_id, b), |_, _, _, _| {}).absolute().top_0().left_0().size_full(),
                            )
                            .into_any_element()
                    }
                    SplitAxis::Vertical => {
                        let handle = v_flex()
                            .id(("split-v", split_id))
                            .occlude()
                            .h(px(7.))
                            .w_full()
                            .flex_none()
                            .justify_center()
                            .cursor_row_resize()
                            .group("split-bar")
                            .child(
                                div()
                                    .h(px(1.))
                                    .w_full()
                                    .bg(if dragging { c(pal::TEXT).opacity(0.35) } else { c(pal::LINE) })
                                    .group_hover("split-bar", |s| s.bg(c(pal::TEXT).opacity(0.28))),
                            )
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                    if ev.click_count >= 2 {
                                        this.pane_tree.set_ratio(split_id, 0.5);
                                        this.save_split_layout();
                                    } else {
                                        this.drag = Some(Drag::Split(split_id));
                                    }
                                    cx.notify();
                                    cx.stop_propagation();
                                }),
                            );
                        v_flex()
                            .size_full()
                            .min_w_0()
                            .min_h_0()
                            .relative()
                            .child(div().h(relative(ratio)).w_full().flex_none().min_w_0().min_h_0().overflow_hidden().child(first_el))
                            .child(handle)
                            .child(div().flex_1().w_full().min_w_0().min_h_0().overflow_hidden().child(second_el))
                            .child(
                                canvas(move |b, _, _| _ = bounds_map.borrow_mut().insert(split_id, b), |_, _, _, _| {}).absolute().top_0().left_0().size_full(),
                            )
                            .into_any_element()
                    }
                }
            }
        }
    }

    /// 1 ペイン分の完全な画面（ヘッダ＋ツールバー＋タイムライン＋稼働中表示＋送信待ち＋入力欄＋モデル/権限行＋端末）
    pub(super) fn render_single_pane(&mut self, pane_id: PaneId, at_top_right: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let is_active = pane_id == self.active_pane;
        let multi = self.is_split();
        let view = window.viewport_size();
        let wide = f32::from(view.width) >= WS_MIN_WINDOW;

        // このペインの Bot ID・入力欄・ListState を取り出す（非アクティブペインの placeholder もここで同期）
        let (bot_id, pane_prompt, pane_list, pane_rows_len) = if is_active {
            let valid_bot = self.model.selected_bot().map(|b| b.bot_id.clone());
            (valid_bot, self.prompt.clone(), self.list.clone(), self.rows.len())
        } else if let Some(p) = self.extra_panes.get_mut(&pane_id) {
            let valid_bot = p.bot_id.as_ref().and_then(|id| self.model.bots.iter().find(|b| &b.bot_id == id)).map(|b| b.bot_id.clone());
            if p.placeholder_for != valid_bot {
                p.placeholder_for = valid_bot.clone();
                let text = match &valid_bot {
                    Some(id) => tf("Message {id}", &[("id", id)]),
                    None => t("Message a bot").into(),
                };
                let input = p.prompt.clone();
                input.update(cx, |s, cx| s.set_placeholder(text, window, cx));
            }
            (valid_bot, p.prompt.clone(), p.list.clone(), p.rows.len())
        } else {
            return div().into_any_element();
        };

        let header = self.render_pane_header(pane_id, bot_id.as_deref(), is_active, multi, at_top_right, cx);
        let drop_overlay = self.render_drop_overlay(pane_id, cx);
        let is_lifted = cx.has_active_drag() && self.dragging_pane == Some(pane_id);

        // まだ Bot が割り当てられていないペイン（全 Bot が別ペインに表示中にさらに分割したとき等）はインライン選択リストを出す
        let Some(bot_id_str) = bot_id else {
            let body: AnyElement = if !is_active || !self.model.bots.is_empty() {
                self.render_pane_bot_picker(pane_id, cx)
            } else {
                v_flex().flex_1().children(self.render_distro_choice(cx).map(centered)).children(self.render_setup(cx).map(centered)).into_any_element()
            };
            return v_flex()
                .id(("pane", pane_id))
                .size_full()
                .relative()
                .bg(c(pal::BG))
                .when(is_lifted, |d| d.opacity(0.45))
                .when(!is_active, |d| {
                    d.capture_any_mouse_down(cx.listener(move |this, _, window, cx| {
                        this.activate_pane(pane_id, false, window, cx);
                    }))
                })
                .on_drag_move(cx.listener(move |this, ev: &DragMoveEvent<DragBot>, _, cx| {
                    this.on_pane_drag_move(pane_id, ev, cx);
                }))
                .on_drop(cx.listener(move |this, drag: &DragBot, window, cx| {
                    this.on_pane_drop_bot(pane_id, drag, window, cx);
                }))
                .child(header)
                .child(body)
                .children(drop_overlay)
                .into_any_element();
        };

        // ADE ツールタイル（Diff / Files / Terminal）が割り当てられているペインは専用ボディを描画する
        if self.tool_panes.contains_key(&pane_id) {
            let body = self.render_tool_pane_body(pane_id, &bot_id_str, is_active, window, cx);
            return v_flex()
                .id(("pane", pane_id))
                .size_full()
                .relative()
                .bg(c(pal::BG))
                .when(is_lifted, |d| d.opacity(0.45))
                .when(!is_active, |d| {
                    d.capture_any_mouse_down(cx.listener(move |this, _, window, cx| {
                        this.activate_pane(pane_id, false, window, cx);
                    }))
                })
                .on_drag_move(cx.listener(move |this, ev: &DragMoveEvent<DragBot>, _, cx| {
                    this.on_pane_drag_move(pane_id, ev, cx);
                }))
                .on_drop(cx.listener(move |this, drag: &DragBot, window, cx| {
                    this.on_pane_drop_bot(pane_id, drag, window, cx);
                }))
                .child(header)
                .child(body)
                .children(drop_overlay)
                .into_any_element();
        }

        // このペインの Bot の判断待ち項目・稼働スピナー・入力欄・モデル/モード行・ジャンプボタンを組み立てる
        let pending: Vec<(usize, BotItemSummary)> =
            self.model.items.iter().enumerate().filter(|(_, i)| i.bot_id == bot_id_str).map(|(ix, i)| (ix, i.clone())).collect();
        let more = pending.len().saturating_sub(1);
        let decision = pending.first().map(|(ix, i)| self.render_decision(*ix, i, false, window, cx));

        let is_running = self.model.bots.iter().any(|b| b.bot_id == bot_id_str && b.status == BotStatus::Running);
        let has_term_tile = self
            .pane_tree
            .leaf_ids()
            .into_iter()
            .any(|id| self.bot_of_pane(id).as_deref() == Some(bot_id_str.as_str()) && matches!(self.tool_panes.get(&id), Some(ToolPane::Terminal(_))));
        let term = if is_active && !has_term_tile { self.render_term(window, cx) } else { None };
        let popups: Vec<AnyElement> = if is_active {
            [self.render_mention(cx), self.render_slash(cx), self.render_model_picker(cx), self.render_stash_popover(cx)].into_iter().flatten().collect()
        } else {
            vec![]
        };

        let prompt_empty = pane_prompt.read(cx).value().trim().is_empty();
        let input_row = h_flex()
            .relative()
            .capture_action(cx.listener(move |this, _: &IndentInline, window, cx| {
                if this.active_pane == pane_id && this.mention.is_some() {
                    this.accept_mention(None, window, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(move |this, a: &Enter, window, cx| {
                if this.active_pane != pane_id {
                    this.activate_pane(pane_id, true, window, cx);
                }
                if this.mention.is_some() {
                    this.accept_mention(None, window, cx);
                } else if !this.slash.is_empty() {
                    this.accept_slash(None, window, cx);
                } else {
                    this.submit_prompt(a.secondary, window, cx);
                }
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|this, _: &crate::keys::NewLine, window, cx| this.prompt.update(cx, |s, cx| s.replace("\n", window, cx))))
            .capture_action(cx.listener(move |this, _: &Paste, _, cx| {
                if this.active_pane == pane_id && this.paste_image(cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(move |this, _: &MoveUp, window, cx| {
                if this.active_pane != pane_id {
                    return;
                }
                if this.mention.is_some() {
                    this.move_mention(-1, cx);
                    cx.stop_propagation();
                } else if !this.slash.is_empty() {
                    this.move_slash(-1, cx);
                    cx.stop_propagation();
                } else if this.recall_sent(true, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(move |this, _: &MoveDown, window, cx| {
                if this.active_pane != pane_id {
                    return;
                }
                if this.mention.is_some() {
                    this.move_mention(1, cx);
                    cx.stop_propagation();
                } else if !this.slash.is_empty() {
                    this.move_slash(1, cx);
                    cx.stop_propagation();
                } else if this.recall_sent(false, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(move |this, _: &Escape, _, cx| {
                if this.active_pane != pane_id {
                    return;
                }
                if this.mention.take().is_some() {
                    cx.notify();
                    cx.stop_propagation();
                } else if !this.slash.is_empty() {
                    this.slash.clear();
                    cx.notify();
                    cx.stop_propagation();
                } else if this.model_picker_open {
                    this.model_picker_open = false;
                    cx.notify();
                    cx.stop_propagation();
                } else if this.stash_open {
                    this.stash_open = false;
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .px_4()
            .pt_3()
            .pb_1()
            .items_end()
            .child(div().flex_1().min_w_0().child(Input::new(&pane_prompt).appearance(false)));

        // 非アクティブペインの稼働バー・Composer 下段フッターも一時的に selected を合わせて同じ描画を使う
        let (activity_el, footer_el) = if is_active {
            (self.render_activity(), self.render_composer_footer(pane_id, is_running, prompt_empty, &pane_prompt, cx))
        } else {
            let mut target = Some(bot_id_str.clone());
            std::mem::swap(&mut self.model.selected, &mut target);
            let act = self.render_activity();
            let foot = self.render_composer_footer(pane_id, is_running, prompt_empty, &pane_prompt, cx);
            std::mem::swap(&mut self.model.selected, &mut target);
            (act, foot)
        };

        let prompt_focused = pane_prompt.read(cx).focus_handle(cx).is_focused(window);
        let border_col = if decision.is_some() {
            c(pal::AMBER)
        } else if prompt_focused {
            c(pal::FAINT).opacity(0.65)
        } else if !multi || is_active {
            c(pal::LINE)
        } else {
            c(pal::LINE).opacity(0.6)
        };
        let composer = v_flex()
            .rounded(px(14.))
            .bg(c(pal::SURFACE).opacity(if !multi || is_active { 0.96 } else { 0.68 }))
            .border_1()
            .border_color(border_col)
            .shadow_md()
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
            .child(input_row)
            .child(footer_el);

        // 上にスクロールしているときの「最新へ戻る」丸ボタン（全ペイン対応）
        let jump_latest = (pane_list.logical_scroll_top().item_ix < pane_rows_len).then(|| {
            let jl_list = pane_list.clone();
            let btn = div()
                .id("jump-latest")
                .occlude()
                .size(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(c(pal::SURFACE))
                .border_1()
                .border_color(c(pal::LINE))
                .shadow_lg()
                .cursor_pointer()
                .text_color(c(pal::MUTED))
                .hover(|s| s.bg(c(pal::LINE)).text_color(c(pal::TEXT)))
                .child(Icon::new(IconName::ArrowDown).size_4())
                .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Jump to latest")).build(window, cx))
                .on_click(cx.listener(move |_, _, _, cx| {
                    jl_list.scroll_to(ListOffset { item_ix: pane_rows_len, offset_in_item: px(0.) });
                    cx.notify();
                }));
            h_flex().absolute().left_0().right_0().bottom(px(16.)).justify_center().child(btn).into_any_element()
        });

        let timeline_list = if pane_rows_len == 0 && !is_running {
            self.render_empty_conversation(pane_id, &bot_id_str, cx)
        } else if is_active {
            list(pane_list, cx.processor(Self::render_row)).size_full().pb_4().into_any_element()
        } else {
            list(pane_list, cx.processor(move |this, ix, window, cx| this.render_extra_pane_row(pane_id, ix, window, cx))).size_full().pb_4().into_any_element()
        };

        // 浮遊ワークスペース欄（1 ペイン表示中のみ）
        let ws_closing = self.ws_closed_at.filter(|at| !self.ws_open && at.elapsed() < MORPH);
        let card_shown = !multi && is_active && wide && (self.ws_open || ws_closing.is_some());
        let avoid = if !multi && is_active && wide && self.ws_open { DETAILS_W + DETAILS_GAP + DETAILS_CLEARANCE } else { 0. };
        let term_h = if is_active && self.term_shown.contains(&bot_id_str) { self.term_height } else { 0. };
        let card = card_shown.then(|| {
            let top = SIDE_TOP + DETAILS_GAP;
            div()
                .id("ws-card")
                .occlude()
                .absolute()
                .top(px(top))
                .right(px(DETAILS_GAP))
                .w(px(DETAILS_W))
                .max_h(px((f32::from(view.height) - STATUS_BAR_H - top - DETAILS_GAP - term_h).max(160.)))
                .flex()
                .flex_col()
                .overflow_hidden()
                .rounded(px(16.))
                .bg(c(pal::SIDEBAR))
                .border_1()
                .border_color(gpui::white().opacity(0.10))
                .shadow_lg()
                .child(self.render_ws_panel(&bot_id_str, cx))
                .with_animation(
                    SharedString::from(ws_closing.map_or("ws-in".to_string(), |at| format!("ws-out-{at:?}"))),
                    Animation::new(MORPH).with_easing(ease_out_quint()),
                    move |d, t| {
                        let k = if ws_closing.is_some() { 1. - t } else { t };
                        d.opacity(k).right(px(DETAILS_GAP - 8. * (1. - k)))
                    },
                )
                .into_any_element()
        });

        v_flex()
            .id(("pane", pane_id))
            .size_full()
            .relative()
            .bg(c(pal::BG))
            .when(is_lifted, |d| d.opacity(0.45))
            .when(!is_active, |d| {
                d.capture_any_mouse_down(cx.listener(move |this, _, window, cx| {
                    this.activate_pane(pane_id, false, window, cx);
                }))
            })
            .drag_over::<ExternalPaths>(|s, _, _, _| s.bg(c(pal::HOVER)))
            .on_drop(cx.listener(move |this, paths: &ExternalPaths, window, cx| {
                this.activate_pane(pane_id, true, window, cx);
                this.attach_paths(paths.paths().to_vec(), cx);
            }))
            .on_drag_move(cx.listener(move |this, ev: &DragMoveEvent<DragBot>, _, cx| {
                this.on_pane_drag_move(pane_id, ev, cx);
            }))
            .on_drop(cx.listener(move |this, drag: &DragBot, window, cx| {
                this.on_pane_drop_bot(pane_id, drag, window, cx);
            }))
            .child(header)
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .pr(px(avoid))
                    .when(is_active, |d| d.children(self.render_find(cx)))
                    .child(
                        div().flex_1().min_h_0().relative().child(timeline_list).when(is_active, |d| d.children(self.render_marks(cx))).children(jump_latest),
                    )
                    .children(activity_el.map(centered))
                    .children(self.render_queue(&bot_id_str, cx).map(centered))
                    .child(centered_unclipped(
                        v_flex()
                            .w_full()
                            .min_w_0()
                            .px(px(LANE_PAD))
                            .pb_4()
                            .pt_1p5()
                            .child(div().w_full().min_w_0().relative().child(composer).children(popups)),
                    )),
            )
            .children(term)
            .children(card)
            .children(drop_overlay)
            .into_any_element()
    }

    /// 1 枚の予測ペイン図形（Bot のアクセント色の枠＋ミニヘッダ＋アクションピル）を描く
    fn render_blueprint_card(label: String, color_id: &str, color: Option<&str>, icon: Option<&str>, action: Option<&'static str>) -> Div {
        let accent = bot_color(color_id, color);
        v_flex()
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(12.))
            .border_2()
            .border_color(accent.opacity(0.88))
            .bg(c(pal::BG).opacity(0.76))
            .child(
                v_flex()
                    .size_full()
                    .bg(accent.opacity(0.16))
                    .child(
                        h_flex()
                            .h(px(30.))
                            .w_full()
                            .flex_none()
                            .px_3()
                            .gap_2()
                            .items_center()
                            .border_b_1()
                            .border_color(accent.opacity(0.32))
                            .bg(accent.opacity(0.14))
                            .child(avatar(accent, icon, &label, 18.))
                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::TEXT)).truncate().child(label)),
                    )
                    .child(v_flex().flex_1().w_full().items_center().justify_center().when_some(action, |d, act| {
                        d.child(
                            div()
                                .px_3()
                                .py_1()
                                .rounded_full()
                                .bg(c(pal::SIDEBAR))
                                .border_1()
                                .border_color(accent.opacity(0.55))
                                .shadow_md()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c(pal::TEXT))
                                .child(act),
                        )
                    })),
            )
    }

    /// ワーカーグループ（2〜4 体）をドロップしたときの分割グリッド予測図形を描く
    fn render_group_blueprint(&self, bot_ids: &[String], edge_axis: Option<SplitAxis>) -> AnyElement {
        let cell = |id: &str| -> Div {
            let b = self.model.bots.iter().find(|b| b.bot_id == id);
            let name = b.map_or_else(|| id.to_string(), |b| b.name.clone());
            Self::render_blueprint_card(name, id, b.and_then(|b| b.color.as_deref()), b.and_then(|b| b.icon.as_deref()), None)
        };
        let ids: Vec<&str> = bot_ids.iter().take(4).map(String::as_str).collect();
        if let Some(axis) = edge_axis {
            // 辺へのドロップ時は直交方向に並べて展開される形をそのまま見せる
            let perp = match axis {
                SplitAxis::Horizontal => SplitAxis::Vertical,
                SplitAxis::Vertical => SplitAxis::Horizontal,
            };
            return match perp {
                SplitAxis::Vertical => {
                    v_flex().size_full().gap_1p5().children(ids.into_iter().map(|id| div().flex_1().min_h_0().w_full().child(cell(id)))).into_any_element()
                }
                SplitAxis::Horizontal => {
                    h_flex().size_full().gap_1p5().children(ids.into_iter().map(|id| div().flex_1().min_w_0().h_full().child(cell(id)))).into_any_element()
                }
            };
        }
        match ids.as_slice() {
            [a] => cell(a).into_any_element(),
            [a, b] => h_flex()
                .size_full()
                .gap_1p5()
                .child(div().flex_1().min_w_0().h_full().child(cell(a)))
                .child(div().flex_1().min_w_0().h_full().child(cell(b)))
                .into_any_element(),
            [a, b, c_id] => h_flex()
                .size_full()
                .gap_1p5()
                .child(div().flex_1().min_w_0().h_full().child(cell(a)))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .gap_1p5()
                        .child(div().flex_1().min_h_0().w_full().child(cell(b)))
                        .child(div().flex_1().min_h_0().w_full().child(cell(c_id))),
                )
                .into_any_element(),
            [a, b, c_id, d, ..] => h_flex()
                .size_full()
                .gap_1p5()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .gap_1p5()
                        .child(div().flex_1().min_h_0().w_full().child(cell(a)))
                        .child(div().flex_1().min_h_0().w_full().child(cell(c_id))),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .gap_1p5()
                        .child(div().flex_1().min_h_0().w_full().child(cell(b)))
                        .child(div().flex_1().min_h_0().w_full().child(cell(d))),
                )
                .into_any_element(),
            [] => div().into_any_element(),
        }
    }

    /// オーバーレイページ（設定・イベント・共有タスクなど）上でのドロップ予測図形
    pub(super) fn render_overlay_page_drop_preview(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (label, color_id, color, icon) = self.overlay_drop_hover.clone()?;
        let card = Self::render_blueprint_card(label, &color_id, color.as_deref(), icon.as_deref(), Some(t("Open in this pane")));
        Some(
            div()
                .id("overlay-drop-preview")
                .occlude()
                .absolute()
                .top(px(SIDE_TOP + 6.))
                .bottom(px(10.))
                .left(px(10.))
                .right(px(10.))
                .child(card)
                .on_drop(cx.listener(|this, drag: &DragBot, window, cx| this.on_overlay_page_drop_bot(drag, window, cx)))
                .into_any_element(),
        )
    }

    /// Bot / ペインをドラッグしてホバー中のペインに出す 5 ゾーン（左・右・上・下・中央）予測ブループリント図形
    fn render_drop_overlay(&self, pane_id: PaneId, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !cx.has_active_drag() {
            return None;
        }
        let p = self.drop_preview.as_ref().filter(|p| p.pane_id == pane_id)?;
        let action = match p.zone {
            DropZone::Left => t("Split left"),
            DropZone::Right => t("Split right"),
            DropZone::Top => t("Split up"),
            DropZone::Bottom => t("Split down"),
            DropZone::Center if p.will_swap => t("Swap"),
            DropZone::Center => t("Open in this pane"),
        };

        let target_shape: AnyElement = if p.bots.len() > 1 {
            let edge_axis = p.zone.split_placement().map(|(a, _)| a);
            self.render_group_blueprint(&p.bots, edge_axis)
        } else {
            Self::render_blueprint_card(p.label.clone(), &p.color_id, p.color.as_deref(), p.icon.as_deref(), Some(action)).into_any_element()
        };

        // 四辺分割のときは「残る側の 50% ペイン」のゴースト輪郭も並べて描き、分割後の 2 ペイン構成が一目でわかるようにする
        let staying_name = if p.self_split {
            self.pick_default_split_bot().map(|id| self.model.name_of(&id)).unwrap_or_else(|| t("Another bot").to_string())
        } else {
            self.bot_of_pane(pane_id).map(|id| self.model.name_of(&id)).unwrap_or_default()
        };
        let staying_ghost = || {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(12.))
                .border_1()
                .border_color(gpui::white().opacity(0.22))
                .bg(c(pal::BG).opacity(0.45))
                .when(!staying_name.is_empty(), |d| {
                    d.child(
                        div()
                            .px_2p5()
                            .py_1()
                            .rounded_full()
                            .bg(c(pal::SIDEBAR).opacity(0.88))
                            .border_1()
                            .border_color(gpui::white().opacity(0.12))
                            .text_xs()
                            .text_color(c(pal::MUTED))
                            .child(staying_name.clone()),
                    )
                })
        };

        let blueprint: AnyElement = match p.zone {
            DropZone::Center => target_shape,
            DropZone::Left => h_flex()
                .size_full()
                .gap(px(7.))
                .child(div().w(relative(0.5)).h_full().min_w_0().child(target_shape))
                .child(div().flex_1().h_full().min_w_0().child(staying_ghost()))
                .into_any_element(),
            DropZone::Right => h_flex()
                .size_full()
                .gap(px(7.))
                .child(div().flex_1().h_full().min_w_0().child(staying_ghost()))
                .child(div().w(relative(0.5)).h_full().min_w_0().child(target_shape))
                .into_any_element(),
            DropZone::Top => v_flex()
                .size_full()
                .gap(px(7.))
                .child(div().h(relative(0.5)).w_full().min_h_0().child(target_shape))
                .child(div().flex_1().w_full().min_h_0().child(staying_ghost()))
                .into_any_element(),
            DropZone::Bottom => v_flex()
                .size_full()
                .gap(px(7.))
                .child(div().flex_1().w_full().min_h_0().child(staying_ghost()))
                .child(div().h(relative(0.5)).w_full().min_h_0().child(target_shape))
                .into_any_element(),
        };

        Some(
            div()
                .id(("pane-drop-overlay", pane_id))
                .occlude()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .p_2()
                .child(blueprint)
                .on_drop(cx.listener(move |this, drag: &DragBot, window, cx| {
                    this.on_pane_drop_bot(pane_id, drag, window, cx);
                }))
                .into_any_element(),
        )
    }

    /// 各ペイン上部の 52px ヘッダ（上部バー全体を掴んでドラッグ移動可能）＋ペイン専用ツールバー
    fn render_pane_header(
        &self,
        pane_id: PaneId,
        bot_id: Option<&str>,
        is_active: bool,
        multi: bool,
        at_top_right: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let b = bot_id.and_then(|id| self.model.bots.iter().find(|b| b.bot_id == id)).cloned();
        let tool_spec = self.tool_panes.get(&pane_id).map(ToolPane::spec);
        let caption_pad = if at_top_right { 3. * CAPTION_W } else { 0. };
        let hdr_group = SharedString::from(format!("pane-hdr-{pane_id}"));
        let weak = cx.entity().downgrade();

        let (hdr_drag, content): (Option<DragBot>, AnyElement) = if let Some(ref b) = b {
            let status_color = match b.status {
                BotStatus::WaitingItem => c(pal::AMBER),
                BotStatus::Error => c(pal::ROSE),
                BotStatus::Running => c(pal::TEXT),
                _ => c(pal::MUTED),
            };
            if let Some(ref spec) = tool_spec {
                let tool_icon: Icon = match spec {
                    AdeToolSpec::Diff { .. } => Icon::new(Ico::FileDiff),
                    AdeToolSpec::Files { .. } => Icon::new(Ico::FileText),
                    AdeToolSpec::Terminal => Icon::new(IconName::SquareTerminal),
                };
                let kind_title = spec.kind_title();
                let drag = DragBot {
                    bots: vec![b.bot_id.clone()],
                    label: format!("{} · {}", b.name, kind_title),
                    sublabel: (b.name != b.bot_id).then(|| format!("@{}", b.bot_id)),
                    color_id: b.bot_id.clone(),
                    color: b.color.clone(),
                    icon: b.icon.clone(),
                    from_pane: Some(pane_id),
                    tool: Some(spec.clone()),
                };
                let row = h_flex()
                    .gap_2()
                    .items_center()
                    .min_w_0()
                    .when(multi && !is_active, |d| d.opacity(0.66))
                    .when(multi, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_color(c(pal::FAINT))
                                .opacity(0.55)
                                .group_hover(hdr_group.clone(), |s| s.opacity(1.).text_color(c(pal::MUTED)))
                                .child(Icon::from(Ico::GripVertical).size_3p5()),
                        )
                    })
                    .child(tool_icon.size_3p5().text_color(c(pal::MUTED)))
                    .child(avatar(bot_color(&b.bot_id, b.color.as_deref()), b.icon.as_deref(), &b.name, 18.))
                    .child(div().text_xs().text_color(c(pal::MUTED)).truncate().child(b.name.clone()))
                    .child(div().text_xs().text_color(c(pal::FAINT)).child("·"))
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::TEXT)).truncate().child(kind_title))
                    .when(!matches!(b.status, BotStatus::Idle | BotStatus::Stopped), |d| d.child(status_dot(("hdr-dot", pane_id), b.status)))
                    .into_any_element();
                (Some(drag), row)
            } else {
                let drag = DragBot {
                    bots: vec![b.bot_id.clone()],
                    label: b.name.clone(),
                    sublabel: (b.name != b.bot_id).then(|| format!("@{}", b.bot_id)),
                    color_id: b.bot_id.clone(),
                    color: b.color.clone(),
                    icon: b.icon.clone(),
                    from_pane: Some(pane_id),
                    tool: None,
                };
                let hdr_mono = cx.theme().mono_font_family.clone();
                let external_harness = b.harness.starts_with("acp:").then(|| b.harness.clone());
                let replica_tag = (!b.group.is_empty() && b.replica_index > 1).then(|| format!("#{}", b.replica_index));
                let primary_branch = self.bot_ws(&b.bot_id).and_then(|w| w.repos.first().map(|r| (r.branch.clone(), r.host_repo.is_some())));
                let id_hdr_repo = b.bot_id.clone();
                let row = h_flex()
                    .gap_2()
                    .items_center()
                    .min_w_0()
                    .when(multi && !is_active, |d| d.opacity(0.66))
                    .when(multi, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_color(c(pal::FAINT))
                                .opacity(0.55)
                                .group_hover(hdr_group.clone(), |s| s.opacity(1.).text_color(c(pal::MUTED)))
                                .child(Icon::from(Ico::GripVertical).size_3p5()),
                        )
                    })
                    .child(avatar(bot_color(&b.bot_id, b.color.as_deref()), b.icon.as_deref(), &b.name, 22.))
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).truncate().child(b.name.clone()))
                    .when_some(replica_tag, |d, rep| {
                        d.child(
                            div()
                                .flex_none()
                                .px_1p5()
                                .py_0p5()
                                .rounded(px(4.))
                                .bg(c(pal::BG))
                                .border_1()
                                .border_color(c(pal::LINE))
                                .font_family(hdr_mono.clone())
                                .text_size(px(10.5))
                                .text_color(c(pal::MUTED))
                                .child(rep),
                        )
                    })
                    .when_some(external_harness, |d, h_tag| {
                        d.child(
                            div()
                                .flex_none()
                                .px_1p5()
                                .py_0p5()
                                .rounded(px(4.))
                                .bg(c(pal::BG))
                                .border_1()
                                .border_color(c(pal::LINE))
                                .font_family(hdr_mono.clone())
                                .text_size(px(11.))
                                .text_color(c(pal::FAINT))
                                .child(h_tag),
                        )
                    })
                    .when_some(primary_branch, |d, (br, linked)| {
                        d.child(
                            h_flex()
                                .id(("hdr-branch-pill", pane_id))
                                .occlude()
                                .flex_none()
                                .px_1p5()
                                .py_0p5()
                                .gap_1()
                                .items_center()
                                .rounded(px(5.))
                                .bg(c(pal::BG))
                                .border_1()
                                .border_color(c(pal::LINE))
                                .font_family(hdr_mono)
                                .text_size(px(11.))
                                .text_color(c(pal::MUTED))
                                .cursor_pointer()
                                .hover(|s| s.border_color(c(pal::FAINT)).text_color(c(pal::TEXT)))
                                .child(Icon::from(Ico::GitBranch).size_3().text_color(c(pal::FAINT)))
                                .child(br)
                                .when(linked, |el| el.child(Icon::from(Ico::Refresh).size(px(10.)).text_color(c(pal::GREEN))))
                                .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Connect repository")).build(window, cx))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.activate_pane(pane_id, false, window, cx);
                                    if this.model.selected.as_deref() != Some(id_hdr_repo.as_str()) {
                                        this.select_bot(id_hdr_repo.clone(), window, cx);
                                    }
                                    this.open_repo_modal(false, None, window, cx);
                                })),
                        )
                    })
                    .when(!matches!(b.status, BotStatus::Idle), |d| {
                        d.child(
                            h_flex()
                                .flex_none()
                                .gap_1()
                                .items_center()
                                .text_xs()
                                .text_color(status_color)
                                .when(!matches!(b.status, BotStatus::Idle | BotStatus::Stopped), |el| el.child(status_dot(("hdr-dot", pane_id), b.status)))
                                .child(status_word(b.status)),
                        )
                    })
                    .into_any_element();
                (Some(drag), row)
            }
        } else {
            let msg = if self.model.conn == Conn::Connected && self.model.bots.is_empty() {
                t("Welcome to botness.")
            } else if self.model.conn == Conn::Connected {
                t("Pick a bot for this pane")
            } else {
                t("Connecting to botnessd…")
            };
            let drag = multi.then(|| DragBot {
                bots: vec![],
                label: t("Empty pane").to_string(),
                sublabel: None,
                color_id: format!("pane-{pane_id}"),
                color: None,
                icon: None,
                from_pane: Some(pane_id),
                tool: None,
            });
            let row = h_flex()
                .gap_2()
                .items_center()
                .min_w_0()
                .when(multi, |d| {
                    d.child(
                        div()
                            .flex_none()
                            .text_color(c(pal::FAINT))
                            .opacity(0.5)
                            .group_hover(hdr_group.clone(), |s| s.opacity(1.).text_color(c(pal::MUTED)))
                            .child(Icon::from(Ico::GripVertical).size_3p5()),
                    )
                })
                .child(div().text_sm().text_color(c(pal::MUTED)).truncate().child(msg))
                .into_any_element();
            (drag, row)
        };

        // 複数ペイン時はペイン上部バー全体（左端から右ツールバー手前まで丸ごと）を掴んでドラッグ移動できるハンドルにする。
        // 1 ペイン時は左側の Bot ハンドルを掴んで分割ドラッグでき、右側の余白はそのまま OS ウィンドウ移動に残す。
        let grab_bar: AnyElement = if let Some(drag_payload) = hdr_drag {
            let bar = h_flex()
                .id(("pane-hdr-bar", pane_id))
                .group(hdr_group)
                .occlude()
                .items_center()
                .min_w_0()
                .cursor_grab()
                .when(multi, |d| d.flex_1().h_full().pl_3().pr_3().hover(|s| s.bg(gpui::white().opacity(0.035))))
                .when(!multi, |d| d.h(px(34.)).px_2p5().ml(px(-8.)).rounded(px(8.)).hover(|s| s.bg(c(pal::HOVER))))
                .child(content)
                .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Drag to move or swap pane")).build(window, cx))
                .on_drag(drag_payload, move |drag, _, _, cx| {
                    cx.stop_propagation();
                    let _ = weak.update(cx, |this, cx| {
                        this.dragging_pane = Some(pane_id);
                        cx.notify();
                    });
                    cx.new(|_| drag.clone())
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.activate_pane(pane_id, true, window, cx);
                }));
            if multi {
                bar.into_any_element()
            } else {
                h_flex().flex_1().h_full().min_w_0().items_center().child(bar).into_any_element()
            }
        } else {
            h_flex().flex_1().h_full().min_w_0().items_center().child(content).into_any_element()
        };

        let tool = |key: (&'static str, u64), icon: Icon, tip: &'static str, active: bool| {
            div()
                .id(key)
                .occlude()
                .size(px(27.))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .cursor_pointer()
                .when(active, |d| d.bg(c(pal::LINE)).text_color(c(pal::TEXT)))
                .when(!active, |d| d.text_color(c(pal::FAINT)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                .child(icon.size_3p5())
                .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(tip).build(window, cx))
        };

        let mut actions = h_flex().occlude().gap_0p5().items_center();

        if let Some(ref b) = b {
            if tool_spec.is_some() {
                if self.pane_of_bot(&b.bot_id).is_none() {
                    let bot_chat = b.bot_id.clone();
                    actions = actions.child(tool(("tb-open-chat", pane_id), Icon::new(IconName::Bot), t("Open chat"), false).on_click(cx.listener(
                        move |this, _, window, cx| {
                            let _ = this.split_pane_at(pane_id, SplitAxis::Horizontal, true, Some(bot_chat.clone()), window, cx);
                        },
                    )));
                }
                let id_run = b.bot_id.clone();
                match b.status {
                    BotStatus::Running => {
                        actions = actions.child(tool(("tb-stop", pane_id), Icon::new(Ico::Stop), t("Interrupt"), false).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.send(TuiToDaemon::CancelBot { bot_id: id_run.clone() });
                                cx.notify();
                            },
                        )));
                    }
                    BotStatus::Stopped | BotStatus::Sleeping | BotStatus::Error => {
                        actions =
                            actions.child(tool(("tb-start", pane_id), Icon::new(Ico::Play), t("Start"), false).on_click(cx.listener(move |this, _, _, cx| {
                                this.send(TuiToDaemon::StartBot { bot_id: id_run.clone() });
                                cx.notify();
                            })));
                    }
                    _ => {}
                }
            } else {
                let mono = cx.theme().mono_font_family.clone();
                let ws = self.bot_ws(&b.bot_id);
                let dirty = ws.and_then(|w| {
                    w.repos.iter().find_map(|r| {
                        let (a, d) = r.files.iter().fold((0, 0), |(a, d), f| (a + f.added, d + f.removed));
                        (!r.files.is_empty()).then(|| (r.path.clone(), a, d))
                    })
                });
                let ahead = if dirty.is_none() {
                    ws.and_then(|w| w.repos.iter().find_map(|r| (r.base_ahead > 0).then(|| (r.path.clone(), r.base_ahead, r.branch_added, r.branch_removed))))
                } else {
                    None
                };
                let repo_hint = dirty.as_ref().map(|x| x.0.clone()).or_else(|| ahead.as_ref().map(|x| x.0.clone()));
                let diff_spec = self.default_diff_spec(&b.bot_id, repo_hint);
                let diff_open = self
                    .pane_tree
                    .leaf_ids()
                    .into_iter()
                    .any(|id| self.bot_of_pane(id).as_deref() == Some(b.bot_id.as_str()) && matches!(self.tool_panes.get(&id), Some(ToolPane::Diff(_))));
                let diff_drag = DragBot {
                    bots: vec![b.bot_id.clone()],
                    label: format!("{} · {}", b.name, t("Changes")),
                    sublabel: None,
                    color_id: b.bot_id.clone(),
                    color: b.color.clone(),
                    icon: b.icon.clone(),
                    from_pane: None,
                    tool: Some(diff_spec.clone()),
                };
                let bot_diff = b.bot_id.clone();
                let spec_diff = diff_spec.clone();
                if let Some(ports) = ws.map(|w| w.ports.clone()).filter(|v| !v.is_empty()) {
                    for p in ports.into_iter().take(3) {
                        let url = format!("http://localhost:{}", p.host_port);
                        let tip = if p.host_port == p.container_port {
                            format!("http://localhost:{}", p.host_port)
                        } else {
                            format!("http://localhost:{} → :{}", p.host_port, p.container_port)
                        };
                        actions = actions.child(
                            h_flex()
                                .id(("tb-port", (pane_id as usize) * 65536 + p.container_port as usize))
                                .occlude()
                                .h(px(26.))
                                .px_2()
                                .gap_1()
                                .rounded(px(6.))
                                .items_center()
                                .cursor_pointer()
                                .bg(c(pal::ADD_BG))
                                .border_1()
                                .border_color(c(pal::GREEN).opacity(0.32))
                                .font_family(mono.clone())
                                .text_xs()
                                .text_color(c(pal::GREEN))
                                .hover(|s| s.border_color(c(pal::GREEN)).text_color(c(pal::TEXT)))
                                .child(Icon::new(IconName::Globe).size_3())
                                .child(format!(":{}", p.host_port))
                                .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(tip.clone()).build(window, cx))
                                .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))),
                        );
                    }
                }

                // Orca 流の彫り込みドックポッド（Changes / Files / Terminal / Connect Repo）
                let mut dock = h_flex().occlude().p_0p5().gap_0p5().rounded(px(8.)).bg(c(pal::BG)).border_1().border_color(c(pal::LINE)).items_center();

                if let Some((_, a, d)) = dirty {
                    dock = dock.child(
                        h_flex()
                            .id(("tb-diff", pane_id))
                            .occlude()
                            .h(px(25.))
                            .px_2()
                            .gap_1()
                            .rounded(px(6.))
                            .items_center()
                            .cursor_pointer()
                            .font_family(mono.clone())
                            .text_xs()
                            .when(diff_open, |el| el.bg(c(pal::SURFACE)))
                            .when(!diff_open, |el| el.hover(|s| s.bg(c(pal::HOVER))))
                            .child(Icon::from(Ico::FileDiff).size_3().text_color(c(pal::MUTED)))
                            .child(div().text_color(c(pal::GREEN)).child(format!("+{a}")))
                            .child(div().text_color(c(pal::ROSE)).child(format!("-{d}")))
                            .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Changes")).build(window, cx))
                            .on_drag(diff_drag, |drag, _, _, cx| {
                                cx.stop_propagation();
                                cx.new(|_| drag.clone())
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_or_focus_tool_pane(Some(pane_id), bot_diff.clone(), spec_diff.clone(), SplitAxis::Horizontal, window, cx);
                            })),
                    );
                } else if let Some((_, n, ba, br)) = ahead {
                    dock = dock.child(
                        h_flex()
                            .id(("tb-diff", pane_id))
                            .occlude()
                            .h(px(25.))
                            .px_2()
                            .gap_1()
                            .rounded(px(6.))
                            .items_center()
                            .cursor_pointer()
                            .font_family(mono)
                            .text_xs()
                            .when(diff_open, |el| el.bg(c(pal::SURFACE)))
                            .when(!diff_open, |el| el.hover(|s| s.bg(c(pal::HOVER))))
                            .child(Icon::from(Ico::FileDiff).size_3().text_color(c(pal::MUTED)))
                            .child(div().text_color(c(pal::MUTED)).child(format!("↑{n}")))
                            .when(ba > 0 || br > 0, |el| {
                                el.child(div().text_color(c(pal::GREEN)).child(format!("+{ba}"))).child(div().text_color(c(pal::ROSE)).child(format!("-{br}")))
                            })
                            .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Changes")).build(window, cx))
                            .on_drag(diff_drag, |drag, _, _, cx| {
                                cx.stop_propagation();
                                cx.new(|_| drag.clone())
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_or_focus_tool_pane(Some(pane_id), bot_diff.clone(), spec_diff.clone(), SplitAxis::Horizontal, window, cx);
                            })),
                    );
                } else {
                    dock = dock.child(
                        tool(("tb-diff", pane_id), Icon::new(Ico::FileDiff), t("Changes"), diff_open)
                            .size(px(25.))
                            .rounded(px(6.))
                            .on_drag(diff_drag, |drag, _, _, cx| {
                                cx.stop_propagation();
                                cx.new(|_| drag.clone())
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_or_focus_tool_pane(Some(pane_id), bot_diff.clone(), spec_diff.clone(), SplitAxis::Horizontal, window, cx);
                            })),
                    );
                }

                let files_open = self
                    .pane_tree
                    .leaf_ids()
                    .into_iter()
                    .any(|id| self.bot_of_pane(id).as_deref() == Some(b.bot_id.as_str()) && matches!(self.tool_panes.get(&id), Some(ToolPane::Files(_))));
                let files_drag = DragBot {
                    bots: vec![b.bot_id.clone()],
                    label: format!("{} · {}", b.name, t("Files")),
                    sublabel: None,
                    color_id: b.bot_id.clone(),
                    color: b.color.clone(),
                    icon: b.icon.clone(),
                    from_pane: None,
                    tool: Some(AdeToolSpec::Files { path: None }),
                };
                let bot_files = b.bot_id.clone();
                dock = dock.child(
                    tool(("tb-files", pane_id), Icon::new(Ico::FileText), t("Files"), files_open)
                        .size(px(25.))
                        .rounded(px(6.))
                        .on_drag(files_drag, |drag, _, _, cx| {
                            cx.stop_propagation();
                            cx.new(|_| drag.clone())
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_or_focus_tool_pane(
                                Some(pane_id),
                                bot_files.clone(),
                                AdeToolSpec::Files { path: None },
                                SplitAxis::Horizontal,
                                window,
                                cx,
                            );
                        })),
                );

                let term_tile =
                    self.pane_tree.leaf_ids().into_iter().find(|&id| {
                        self.bot_of_pane(id).as_deref() == Some(b.bot_id.as_str()) && matches!(self.tool_panes.get(&id), Some(ToolPane::Terminal(_)))
                    });
                let term_on = term_tile.is_some() || (is_active && self.term_shown.contains(&b.bot_id));
                let term_drag = DragBot {
                    bots: vec![b.bot_id.clone()],
                    label: format!("{} · {}", b.name, t("Terminal")),
                    sublabel: None,
                    color_id: b.bot_id.clone(),
                    color: b.color.clone(),
                    icon: b.icon.clone(),
                    from_pane: None,
                    tool: Some(AdeToolSpec::Terminal),
                };
                let live_terms = self.terms.iter().filter(|t| t.bot_id == b.bot_id && !t.exited).count();
                let term_tip = if live_terms > 0 { tf("Terminal ({n} running)", &[("n", &live_terms)]) } else { t("Terminal").to_string() };
                dock = dock.child(
                    div()
                        .id(("tb-term", pane_id))
                        .occlude()
                        .relative()
                        .size(px(25.))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .rounded(px(6.))
                        .cursor_pointer()
                        .when(term_on, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                        .when(!term_on, |d| d.text_color(c(pal::FAINT)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                        .child(Icon::new(IconName::SquareTerminal).size_3p5())
                        .when(!term_on && live_terms > 0, |d| {
                            d.child(div().absolute().bottom(px(3.)).right(px(3.)).size(px(5.)).rounded_full().bg(c(pal::GREEN)))
                        })
                        .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(term_tip.clone()).build(window, cx))
                        .on_drag(term_drag, |drag, _, _, cx| {
                            cx.stop_propagation();
                            cx.new(|_| drag.clone())
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if let Some(tp) = term_tile {
                                this.activate_pane(tp, true, window, cx);
                            } else {
                                this.activate_pane(pane_id, false, window, cx);
                                this.toggle_term(window, cx);
                            }
                        })),
                );

                actions = actions.child(dock);

                if multi && self.active_race_bots.len() >= 2 && self.active_race_bots.contains(&b.bot_id) && !self.tool_panes.contains_key(&pane_id) {
                    let id_adopt = b.bot_id.clone();
                    actions = actions.child(
                        h_flex()
                            .id(("tb-adopt", pane_id))
                            .occlude()
                            .h(px(24.))
                            .px_2()
                            .gap_1()
                            .items_center()
                            .rounded(px(6.))
                            .bg(c(pal::GREEN).opacity(0.16))
                            .border_1()
                            .border_color(c(pal::GREEN).opacity(0.45))
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(pal::GREEN))
                            .cursor_pointer()
                            .hover(|s| s.bg(c(pal::GREEN).opacity(0.28)))
                            .child(Icon::new(IconName::Star).size_3())
                            .child(t("Adopt"))
                            .tooltip(|window, cx| {
                                gpui_component::tooltip::Tooltip::new(t("Adopt this bot's result: stop rivals, close their panes & open Changes"))
                                    .build(window, cx)
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.adopt_race_winner(pane_id, id_adopt.clone(), window, cx);
                            })),
                    );
                }

                let id_run = b.bot_id.clone();
                match b.status {
                    BotStatus::Running => {
                        actions = actions.child(tool(("tb-stop", pane_id), Icon::new(Ico::Stop), t("Interrupt"), false).on_click(cx.listener(
                            move |this, _, _, cx| {
                                this.send(TuiToDaemon::CancelBot { bot_id: id_run.clone() });
                                cx.notify();
                            },
                        )));
                    }
                    BotStatus::Stopped | BotStatus::Sleeping | BotStatus::Error => {
                        actions =
                            actions.child(tool(("tb-start", pane_id), Icon::new(Ico::Play), t("Start"), false).on_click(cx.listener(move |this, _, _, cx| {
                                this.send(TuiToDaemon::StartBot { bot_id: id_run.clone() });
                                cx.notify();
                            })));
                    }
                    _ => {}
                }

                let id_set = b.bot_id.clone();
                let id_set_menu = b.bot_id.clone();
                let weak_studio = cx.entity().downgrade();
                actions = actions.child(
                    tool(("tb-settings", pane_id), Icon::new(IconName::Settings2), t("Edit settings"), false)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.activate_pane(pane_id, false, window, cx);
                            this.open_settings(id_set.clone(), window, cx);
                        }))
                        .context_menu(move |mut menu, _, _| {
                            for (tab_ix, lbl, icon) in [
                                (0u8, "bot.toml", Icon::new(IconName::Settings2)),
                                (1u8, "SOUL.md", Icon::from(Ico::Brain)),
                                (2u8, "MEMORY.md", Icon::from(Ico::FileText)),
                                (3u8, "AGENTS.md", Icon::from(Ico::Code)),
                                (4u8, t("Routines"), Icon::from(Ico::Refresh)),
                                (5u8, t("Skills"), Icon::new(IconName::BookOpen)),
                                (6u8, t("Triggers"), Icon::new(IconName::Globe)),
                            ] {
                                let w = weak_studio.clone();
                                let bid = id_set_menu.clone();
                                menu = menu.item(PopupMenuItem::new(lbl).icon(icon).on_click(move |_, window, cx| {
                                    let _ = w.update(cx, |this, cx| {
                                        this.activate_pane(pane_id, false, window, cx);
                                        this.open_settings_tab(bid.clone(), tab_ix, window, cx);
                                    });
                                }));
                            }
                            menu
                        }),
                );

                if !multi {
                    actions = actions.child(
                        tool(("tb-ws", pane_id), Icon::new(IconName::PanelRight), t("Workspace"), self.ws_open)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_ws(cx))),
                    );
                }
            }
        }

        if multi {
            actions = actions.child(
                div()
                    .id(("tb-close-pane", pane_id))
                    .occlude()
                    .size(px(27.))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded(px(7.))
                    .cursor_pointer()
                    .text_color(c(pal::FAINT))
                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                    .child(Icon::new(IconName::Close).size_3p5())
                    .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Close pane")).build(window, cx))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.close_pane(pane_id, window, cx);
                        }),
                    ),
            );
        }

        // アクティブペインの上端に Bot のアクセント色（判断待ちは琥珀）の 2px ラインを引き、外周ヘッダに SIDEBAR トーンの重厚な面を持たせる
        let accent = is_active && (multi || b.is_some());
        let accent_col = match b.as_ref() {
            Some(b) if b.status == BotStatus::WaitingItem => c(pal::AMBER),
            Some(b) => bot_color(&b.bot_id, b.color.as_deref()).opacity(if multi { 0.9 } else { 0.55 }),
            None => c(pal::TEXT).opacity(0.42),
        };

        v_flex()
            .flex_none()
            .w_full()
            .relative()
            .bg(c(pal::SIDEBAR))
            .child(
                h_flex()
                    .h(px(SIDE_TOP))
                    .w_full()
                    .when(!multi, |d| d.pl_5())
                    .pr(px(14. + caption_pad))
                    .gap_2()
                    .items_center()
                    .border_b_1()
                    .border_color(c(pal::LINE))
                    .child(grab_bar)
                    .child(actions),
            )
            .when(accent, |d| d.child(div().absolute().top_0().left_0().right_0().h(px(2.)).bg(accent_col)))
            .into_any_element()
    }

    /// Bot 未選択の分割ペイン内に表示するコンパクトな Bot ピッカー
    fn render_pane_bot_picker(&self, pane_id: PaneId, cx: &mut Context<Self>) -> AnyElement {
        let shown = self.visible_bot_ids();
        let rows = self.model.bots.iter().enumerate().map(|(ix, b)| {
            let id = b.bot_id.clone();
            let already = shown.contains(&id);
            h_flex()
                .id(("pane-pick", (pane_id as usize) * 1024 + ix))
                .h(px(38.))
                .px_3()
                .gap_2p5()
                .rounded(px(8.))
                .items_center()
                .cursor_pointer()
                .hover(|s| s.bg(c(pal::HOVER)))
                .when(already, |d| d.opacity(0.55))
                .child(avatar(bot_color(&b.bot_id, b.color.as_deref()), b.icon.as_deref(), &b.name, 20.))
                .child(div().flex_1().min_w_0().truncate().text_sm().text_color(c(pal::TEXT)).child(b.name.clone()))
                .child(div().text_xs().text_color(c(pal::FAINT)).child(status_word(b.status)))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.assign_bot_to_pane(pane_id, id.clone(), window, cx);
                }))
        });
        v_flex()
            .flex_1()
            .w_full()
            .items_center()
            .justify_center()
            .px_6()
            .child(
                v_flex()
                    .w_full()
                    .max_w(px(340.))
                    .p_2()
                    .gap_0p5()
                    .rounded(px(12.))
                    .bg(c(pal::SIDEBAR))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .child(div().px_3().py_1p5().text_xs().text_color(c(pal::FAINT)).child(t("Pick a bot for this pane")))
                    .children(rows),
            )
            .into_any_element()
    }

    /// まだ会話が始まっていない Bot ペイン中央に出す静かなウェルカム＆クイックスタートカード
    fn render_empty_conversation(&self, pane_id: PaneId, bot_id: &str, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let Some(b) = self.model.bots.iter().find(|x| x.bot_id == bot_id).cloned() else {
            return div().size_full().into_any_element();
        };
        let ws = self.bot_ws(bot_id);
        let branch = ws.and_then(|w| w.repos.first().map(|r| r.branch.clone()));
        let accent = bot_color(&b.bot_id, b.color.as_deref());
        let is_secondary = !b.group.is_empty() && b.bot_id != b.group;

        let chip = |id: (&'static str, u64), icon: Icon, label: String| {
            h_flex()
                .id(id)
                .h(px(28.))
                .px_2p5()
                .gap_1p5()
                .items_center()
                .rounded(px(7.))
                .bg(c(pal::SIDEBAR))
                .border_1()
                .border_color(c(pal::LINE))
                .text_xs()
                .text_color(c(pal::MUTED))
                .cursor_pointer()
                .hover(|s| s.bg(c(pal::HOVER)).border_color(c(pal::FAINT).opacity(0.6)).text_color(c(pal::TEXT)))
                .child(icon.size_3p5().text_color(c(pal::FAINT)))
                .child(label)
        };

        let (b_repo, b_files, b_studio) = (b.bot_id.clone(), b.bot_id.clone(), b.bot_id.clone());
        let repo_lbl = branch.unwrap_or_else(|| t("Connect repository").to_string());
        let chips = h_flex()
            .flex_wrap()
            .justify_center()
            .gap_2()
            .child(chip(("empty-repo", pane_id), Icon::from(Ico::GitBranch), repo_lbl).on_click(cx.listener(move |this, _, window, cx| {
                this.activate_pane(pane_id, false, window, cx);
                if this.model.selected.as_deref() != Some(b_repo.as_str()) {
                    this.select_bot(b_repo.clone(), window, cx);
                }
                this.open_repo_modal(false, None, window, cx);
            })))
            .child(chip(("empty-files", pane_id), Icon::from(Ico::FileText), t("Files").to_string()).on_click(cx.listener(move |this, _, window, cx| {
                this.open_or_focus_tool_pane(Some(pane_id), b_files.clone(), AdeToolSpec::Files { path: None }, SplitAxis::Horizontal, window, cx);
            })))
            .child(chip(("empty-term", pane_id), Icon::new(IconName::SquareTerminal), t("Terminal").to_string()).on_click(cx.listener(
                move |this, _, window, cx| {
                    this.activate_pane(pane_id, false, window, cx);
                    this.toggle_term(window, cx);
                },
            )))
            .child(chip(("empty-soul", pane_id), Icon::from(Ico::Brain), "SOUL.md".to_string()).on_click(cx.listener(move |this, _, window, cx| {
                this.activate_pane(pane_id, false, window, cx);
                this.open_settings_tab(b_studio.clone(), 1, window, cx);
            })));

        let kbd = |s: &'static str| {
            div()
                .px_1p5()
                .py(px(1.))
                .rounded(px(4.))
                .bg(c(pal::SIDEBAR))
                .border_1()
                .border_color(c(pal::LINE))
                .font_family(mono.clone())
                .text_size(px(10.5))
                .text_color(c(pal::MUTED))
                .child(s)
        };

        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .px_6()
            .pb_4()
            .child(
                v_flex()
                    .max_w(px(460.))
                    .items_center()
                    .gap_3p5()
                    .child(avatar(accent, b.icon.as_deref(), &b.name, 40.))
                    .child(
                        v_flex()
                            .items_center()
                            .gap_1()
                            .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::TEXT)).child(b.name.clone()))
                            .child(div().font_family(mono.clone()).text_xs().text_color(c(pal::FAINT)).child(b.model_label()))
                            .when(is_secondary, |d| {
                                d.child(
                                    div()
                                        .mt_0p5()
                                        .px_2()
                                        .py_0p5()
                                        .rounded_full()
                                        .bg(c(pal::SIDEBAR))
                                        .border_1()
                                        .border_color(c(pal::LINE))
                                        .text_size(px(11.))
                                        .text_color(c(pal::MUTED))
                                        .child(tf("Replica #{n} of @{base}", &[("n", &b.replica_index.max(2)), ("base", &b.group)])),
                                )
                            }),
                    )
                    .child(chips)
                    .child(
                        h_flex()
                            .pt_1()
                            .gap_3()
                            .flex_wrap()
                            .justify_center()
                            .items_center()
                            .text_size(px(11.))
                            .text_color(c(pal::FAINT))
                            .child(h_flex().gap_1().items_center().child(kbd("@")).child(t("mention file / skill")))
                            .child(h_flex().gap_1().items_center().child(kbd("/")).child(t("commands")))
                            .child(h_flex().gap_1().items_center().child(kbd("Ctrl+K")).child(t("palette"))),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{AdeToolSpec, DropZone, SavedSplitLayout, SplitAxis, SplitNode};
    use gpui::{point, px, size, Bounds};

    #[test]
    fn binary_split_tree_splits_nests_resizes_and_collapses_cleanly() {
        let mut tree = SplitNode::Leaf(1);
        assert_eq!(tree.leaf_ids(), vec![1]);

        // 1 を左右に割って [1 | 2]
        assert!(tree.split_leaf(1, 2, 10, SplitAxis::Horizontal));
        assert_eq!(tree.leaf_ids(), vec![1, 2]);
        assert_eq!(tree.axis_of(10), Some(SplitAxis::Horizontal));

        // 右の 2 をさらに上下に割って [1 | (2 / 3)]
        assert!(tree.split_leaf(2, 3, 11, SplitAxis::Vertical));
        assert_eq!(tree.leaf_ids(), vec![1, 2, 3]);
        assert_eq!(tree.axis_of(11), Some(SplitAxis::Vertical));
        assert_eq!(tree.max_ids(), (3, 11));

        // 比率変更（クランプ付き）
        assert!(tree.set_ratio(10, 0.35));
        assert!(tree.set_ratio(11, 0.99)); // 0.82 にクランプされる
        let tools = vec![(2, AdeToolSpec::Files { path: Some("src/main.rs".into()) }), (3, AdeToolSpec::Terminal)];
        let json = SavedSplitLayout {
            tree: tree.clone(),
            active: 3,
            bots: vec![(1, Some("alice".into())), (2, Some("alice".into())), (3, Some("alice".into()))],
            tools: tools.clone(),
        }
        .to_json();
        let loaded = SavedSplitLayout::from_json(&json).unwrap();
        assert!(loaded.is_valid());
        assert_eq!(loaded.tree, tree);
        assert_eq!(loaded.active, 3);
        assert_eq!(loaded.tools, tools);

        // 真ん中の 2 を閉じると [1 | 3] に縮退し、隣接の 3 が返る
        assert_eq!(tree.remove_leaf(2), Some(3));
        assert_eq!(tree.leaf_ids(), vec![1, 3]);

        // 3 を閉じると Leaf(1) に戻り、1 が返る
        assert_eq!(tree.remove_leaf(3), Some(1));
        assert_eq!(tree, SplitNode::Leaf(1));
        assert_eq!(tree.remove_leaf(1), None);
    }

    #[test]
    fn drop_zone_and_directional_redock_place_panes_on_any_side() {
        let b = Bounds { origin: point(px(100.), px(50.)), size: size(px(400.), px(300.)) };
        assert_eq!(DropZone::from_point(b, point(px(300.), px(200.))), DropZone::Center);
        assert_eq!(DropZone::from_point(b, point(px(120.), px(200.))), DropZone::Left);
        assert_eq!(DropZone::from_point(b, point(px(480.), px(200.))), DropZone::Right);
        assert_eq!(DropZone::from_point(b, point(px(300.), px(70.))), DropZone::Top);
        assert_eq!(DropZone::from_point(b, point(px(300.), px(335.))), DropZone::Bottom);
        // 対角コーナー付近はより近い辺（上端 5px vs 左端 30px → Top）を選ぶ
        assert_eq!(DropZone::from_point(b, point(px(130.), px(55.))), DropZone::Top);

        // [1 | 2] から 2 を抜いて 1 の左に再ドッキング → [3 | 1]
        let mut tree = SplitNode::Leaf(1);
        assert!(tree.split_leaf_at(1, 2, 10, SplitAxis::Horizontal, false));
        assert_eq!(tree.leaf_ids(), vec![1, 2]);
        assert_eq!(tree.remove_leaf(2), Some(1));
        assert!(tree.split_leaf_at(1, 3, 11, SplitAxis::Horizontal, true));
        assert_eq!(tree.leaf_ids(), vec![3, 1]);

        // さらに 1 の上に割る → [3 | (4 / 1)]
        assert!(tree.split_leaf_at(1, 4, 12, SplitAxis::Vertical, true));
        assert_eq!(tree.leaf_ids(), vec![3, 4, 1]);

        // ワークスペース全体の外周下に全幅ペイン 5 を差し込む → [([3 | (4 / 1)]) / 5]
        tree.split_root(5, 13, SplitAxis::Vertical, false);
        assert_eq!(tree.leaf_ids(), vec![3, 4, 1, 5]);
    }
}
