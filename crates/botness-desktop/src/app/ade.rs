//! ADE（Agentic Development Environment）の異種ペインタイル実装。
//!
//! スプリットビューの任意の葉ペインに「Bot 会話」だけでなく以下を 1 級市民として配置・ドラッグ移動・永続化できる:
//! 1. **Live Diff & Ship (`ToolPane::Diff`)**: 未コミット差分・基準ブランチ累積差分（`base...Working`）・個別コミット差分の切替、
//!    行内コメントレビュー、ファイル単位の 2 段階変更破棄（Discard）、インライン Commit / Commit & Push 導線
//! 2. **Files & Code Viewer (`ToolPane::Files`)**: ファイル絞り込み・変更ファイルフィルタ・Git 状態バッジ付きのツリーと、
//!    行番号クリック（Shift+クリックで範囲選択）から `@path:Lstart-Lend` を会話欄へ 1 クリック引用できるコードビューア
//! 3. **Terminal (`ToolPane::Terminal`)**: Bot の永続コンテナ内で動くフルサイズ PTY ターミナル＋ `.botness/project.toml` スクリプト実行

use super::*;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DiffScope {
    Working,
    Base(String),
    Commit(String),
    Checkpoint(String),
}

impl DiffScope {
    pub(crate) fn to_wire(&self) -> String {
        match self {
            Self::Working => "working".into(),
            Self::Base(r) => format!("base:{r}"),
            Self::Commit(sha) => format!("commit:{sha}"),
            Self::Checkpoint(id) => format!("checkpoint:{id}"),
        }
    }

    pub(crate) fn from_wire(s: &str) -> Self {
        if let Some(r) = s.strip_prefix("base:") {
            if !r.is_empty() {
                return Self::Base(r.to_string());
            }
        }
        if let Some(sha) = s.strip_prefix("commit:") {
            if !sha.is_empty() {
                return Self::Commit(sha.to_string());
            }
        }
        if let Some(cp) = s.strip_prefix("checkpoint:") {
            if !cp.is_empty() {
                return Self::Checkpoint(cp.to_string());
            }
        }
        Self::Working
    }
}

pub(crate) fn is_markdown_path(path: &str) -> bool {
    let lc = path.to_ascii_lowercase();
    lc.ends_with(".md") || lc.ends_with(".markdown") || lc.ends_with(".mdx")
}

/// ドラッグペイロードやレイアウト保存に使う軽量な ADE ツール種別指定
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AdeToolSpec {
    Diff { repo: String, scope: DiffScope },
    Files { path: Option<String> },
    Terminal,
}

impl AdeToolSpec {
    pub(crate) fn kind_title(&self) -> &'static str {
        match self {
            Self::Diff { .. } => t("Changes"),
            Self::Files { .. } => t("Files"),
            Self::Terminal => t("Terminal"),
        }
    }

    pub(crate) fn to_value(&self) -> Value {
        match self {
            Self::Diff { repo, scope } => serde_json::json!({ "kind": "diff", "repo": repo, "scope": scope.to_wire() }),
            Self::Files { path } => serde_json::json!({ "kind": "files", "path": path }),
            Self::Terminal => serde_json::json!({ "kind": "terminal" }),
        }
    }

    pub(crate) fn from_value(v: &Value) -> Option<Self> {
        match v.get("kind")?.as_str()? {
            "diff" => Some(Self::Diff {
                repo: v.get("repo").and_then(Value::as_str).unwrap_or(".").to_string(),
                scope: v.get("scope").and_then(Value::as_str).map_or(DiffScope::Working, DiffScope::from_wire),
            }),
            "files" => Some(Self::Files { path: v.get("path").and_then(Value::as_str).map(str::to_string) }),
            "terminal" => Some(Self::Terminal),
            _ => None,
        }
    }
}

pub(crate) struct DiffTile {
    pub repo: String,
    pub scope: DiffScope,
    pub files: Vec<crate::model::DiffFile>,
    pub loading: bool,
    pub commits_open: bool,
    pub turns_open: bool,
    pub confirm_discard: Option<String>,
    pub commit_input: Entity<InputState>,
    pub _sub: Subscription,
}

pub(crate) struct FilesTile {
    pub filter_input: Entity<InputState>,
    pub _sub: Subscription,
    pub edit_input: Entity<InputState>,
    pub _edit_sub: Subscription,
    pub editing: bool,
    pub md_preview: bool,
    pub raw_content: String,
    pub changed_only: bool,
    pub tree_open: bool,
    pub current_path: Option<String>,
    pub request_id: Option<String>,
    pub lines: Vec<String>,
    pub total_lines: usize,
    pub binary: bool,
    pub loading: bool,
    pub sel_range: Option<(usize, usize)>,
    pub pending_jump_line: Option<usize>,
    pub code_list: ListState,
}

pub(crate) struct RepoModal {
    pub open: bool,
    pub race_tab: bool,
    pub filter_input: Entity<InputState>,
    pub branch_input: Entity<InputState>,
    pub race_prompt_input: Entity<InputState>,
    pub host_repos: Vec<botness_protocol::HostRepoSummary>,
    pub selected_repo: Option<String>,
    pub selected_bots: Vec<String>,
    pub _subs: Vec<Subscription>,
}

pub(crate) struct NewBotModal {
    pub open: bool,
    pub template: &'static str,
    pub provider: Option<String>,
    pub replicas: u32,
    pub max_replicas: u32,
    pub id_input: Entity<InputState>,
    pub name_input: Entity<InputState>,
    pub _subs: Vec<Subscription>,
}

pub(crate) struct RemoveReplicasModal {
    pub open: bool,
    pub base_id: String,
    pub checked: HashSet<String>,
    pub delete_data: bool,
}

pub(crate) const BOT_TEMPLATES: &[(&str, &str, &str, &str, u32)] = &[
    ("builder", "builder", "Feature Builder", "Implements features end-to-end, runs tests & linters, and commits cleanly.", 0x5E9EFF),
    ("reviewer", "reviewer", "Code Reviewer (Read-only)", "Audits diffs, invariants, edge cases, and security in kernel read-only mode.", 0xE2A54A),
    ("hunter", "hunter", "Bug & Test Hunter", "Writes failing reproductions, fixes flaky tests, and adds a nightly sweep routine.", 0xEB6F7D),
    ("orchestrator", "lead", "Lead Orchestrator", "Splits large goals into shared tasks and coordinates worker bots.", 0xA985FF),
    ("briefing", "briefing", "Daily Briefing", "Summarizes repo status & open tasks; includes a morning briefing routine.", 0x7EE09B),
    ("blank", "assistant", "Blank Bot", "Empty container bot with no preset SOUL.md or routines.", 0x9C9CA6),
];

pub(crate) struct TermTile {
    pub active_term: Option<String>,
}

pub(crate) enum ToolPane {
    Diff(DiffTile),
    Files(FilesTile),
    Terminal(TermTile),
}

impl ToolPane {
    pub(crate) fn spec(&self) -> AdeToolSpec {
        match self {
            Self::Diff(d) => AdeToolSpec::Diff { repo: d.repo.clone(), scope: d.scope.clone() },
            Self::Files(f) => AdeToolSpec::Files { path: f.current_path.clone() },
            Self::Terminal(_) => AdeToolSpec::Terminal,
        }
    }

    pub(crate) fn same_category(&self, spec: &AdeToolSpec) -> bool {
        matches!(
            (self, spec),
            (Self::Diff(_), AdeToolSpec::Diff { .. }) | (Self::Files(_), AdeToolSpec::Files { .. }) | (Self::Terminal(_), AdeToolSpec::Terminal)
        )
    }
}

pub(crate) fn format_file_quote(path: &str, range: Option<(usize, usize)>) -> String {
    match range {
        None => format!("@{path} "),
        Some((s, e)) if s == e => format!("@{path}:{s} "),
        Some((s, e)) => format!("@{path}:{}-{} ", s.min(e), s.max(e)),
    }
}

impl BotnessApp {
    /// 指定した Bot の最新の WsView（`ws_by_bot` キャッシュ、無ければ `self.ws`）
    pub(super) fn bot_ws(&self, bot_id: &str) -> Option<&WsView> {
        self.ws_by_bot.get(bot_id).or_else(|| self.ws.as_ref().filter(|w| w.bot_id == bot_id))
    }

    /// 指定した Bot の主リポジトリに対する初期 Diff スコープ（未コミットが空でブランチ先行コミットがあるときは自動で `Base` を選ぶ）
    pub(super) fn default_diff_spec(&self, bot_id: &str, repo_hint: Option<String>) -> AdeToolSpec {
        let ws = self.bot_ws(bot_id);
        let repo = repo_hint.or_else(|| ws.and_then(|w| w.repos.first().map(|r| r.path.clone()))).unwrap_or_else(|| ".".into());
        let scope = ws
            .and_then(|w| w.repos.iter().find(|r| r.path == repo))
            .and_then(|r| (r.files.is_empty() && r.base_ahead > 0).then(|| r.default_base.clone()).flatten())
            .map_or(DiffScope::Working, DiffScope::Base);
        AdeToolSpec::Diff { repo, scope }
    }

    /// ADE ツールペインの初期状態を生成し、daemon に必要な初期データ取得要求を送る
    pub(super) fn create_tool_pane(&mut self, pane_id: PaneId, bot_id: &str, spec: AdeToolSpec, window: &mut Window, cx: &mut Context<Self>) -> ToolPane {
        self.send(TuiToDaemon::GetWorkspace { bot_id: bot_id.to_string() });
        match spec {
            AdeToolSpec::Diff { repo, scope } => {
                let commit_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Commit message…")));
                let sub = cx.subscribe_in(&commit_input, window, move |this, _, ev, window, cx| {
                    if let InputEvent::PressEnter { .. } = ev {
                        this.submit_tile_commit(pane_id, false, window, cx);
                    }
                });
                self.send(TuiToDaemon::GetRepoDiff { bot_id: bot_id.to_string(), repo: repo.clone(), scope: Some(scope.to_wire()) });
                ToolPane::Diff(DiffTile {
                    repo,
                    scope,
                    files: vec![],
                    loading: true,
                    commits_open: false,
                    turns_open: false,
                    confirm_discard: None,
                    commit_input,
                    _sub: sub,
                })
            }
            AdeToolSpec::Files { path } => {
                let filter_input = cx.new(|cx| InputState::new(window, cx).placeholder(t("Filter files…")));
                let sub = cx.subscribe_in(&filter_input, window, |_, _, ev, _, cx| {
                    if let InputEvent::Change = ev {
                        cx.notify();
                    }
                });
                let edit_input = cx.new(|cx| InputState::new(window, cx).multi_line(true));
                let edit_sub = cx.subscribe_in(&edit_input, window, |_, _, _: &InputEvent, _, _| {});
                self.send(TuiToDaemon::ListWorkspaceFiles { bot_id: bot_id.to_string() });
                let mut req_id = None;
                let mut loading = false;
                let initial_path = path.or_else(|| self.pick_initial_file(bot_id));
                let md_preview = initial_path.as_deref().is_some_and(is_markdown_path);
                if let Some(ref p) = initial_path {
                    let rid = request_id();
                    self.send(TuiToDaemon::ReadWorkspaceFile { bot_id: bot_id.to_string(), request_id: rid.clone(), path: p.clone() });
                    req_id = Some(rid);
                    loading = true;
                }
                ToolPane::Files(FilesTile {
                    filter_input,
                    _sub: sub,
                    edit_input,
                    _edit_sub: edit_sub,
                    editing: false,
                    md_preview,
                    raw_content: String::new(),
                    changed_only: false,
                    tree_open: true,
                    current_path: initial_path,
                    request_id: req_id,
                    lines: vec![],
                    total_lines: 0,
                    binary: false,
                    loading,
                    sel_range: None,
                    pending_jump_line: None,
                    code_list: ListState::new(0, ListAlignment::Top, px(800.)),
                })
            }
            AdeToolSpec::Terminal => {
                let tid = self.ensure_bot_term(bot_id, window, cx);
                ToolPane::Terminal(TermTile { active_term: Some(tid) })
            }
        }
    }

    fn pick_initial_file(&self, bot_id: &str) -> Option<String> {
        if let Some(ws) = self.bot_ws(bot_id) {
            for r in &ws.repos {
                if let Some(f) = r.files.first() {
                    let prefix = if r.path == "." { String::new() } else { format!("{}/", r.path) };
                    return Some(format!("{prefix}{}", f.path));
                }
            }
        }
        let paths = &self.model.files.get(bot_id)?.1;
        for preferred in ["README.md", "Cargo.toml", "package.json", "pyproject.toml", "src/main.rs", "src/lib.rs"] {
            if let Some(p) = paths.iter().find(|p| p.as_str() == preferred) {
                return Some(p.clone());
            }
        }
        paths.first().cloned()
    }

    /// 指定 Bot 用の PTY ターミナルがまだ無ければ新しく開いてその `term_id` を返す（引き出し `term_shown` は勝手に開かない）
    pub(super) fn ensure_bot_term(&mut self, bot_id: &str, window: &mut Window, cx: &mut Context<Self>) -> String {
        if let Some(existing) = self.term_tab.get(bot_id).cloned().filter(|id| self.terms.iter().any(|t| &t.id == id && !t.exited)) {
            return existing;
        }
        if let Some(existing) = self.terms.iter().find(|t| t.bot_id == bot_id && !t.exited).map(|t| t.id.clone()) {
            self.term_tab.insert(bot_id.to_string(), existing.clone());
            self.save_term_ui_state();
            return existing;
        }
        self.spawn_bot_term(bot_id.to_string(), false, window, cx)
    }

    pub(super) fn spawn_bot_term(&mut self, bot_id: String, show_drawer: bool, window: &mut Window, cx: &mut Context<Self>) -> String {
        let id = format!("term-{}-{}", self.terms.len() + 1, std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
        let (cols, rows) = (100, 24);
        self.send(TuiToDaemon::TermOpen { bot_id: bot_id.clone(), term_id: id.clone(), cols, rows });
        let focus = cx.focus_handle();
        window.focus(&focus);
        let tid_ime = id.clone();
        let tx_ime = self.cmd.clone();
        let ime = cx.new(|_| crate::term::TermIme::new(tid_ime, tx_ime));
        cx.observe(&ime, |_, _, cx| cx.notify()).detach();
        self.term_closing = None;
        self.term_hidden_at = None;
        self.term_tab.insert(bot_id.clone(), id.clone());
        if show_drawer {
            self.term_shown.insert(bot_id.clone());
        }
        self.terms.push(TermView {
            id: id.clone(),
            bot_id,
            parser: vt100::Parser::new(rows, cols, TERM_SCROLLBACK),
            size: (cols, rows),
            focus,
            ime,
            last_sent_counter: 0,
            bounds: Default::default(),
            exited: false,
        });
        self.save_term_ui_state();
        cx.notify();
        id
    }

    /// 同じ Bot・同種別の ADE タイルがすでに開いていればそこにフォーカス／更新し、無ければ指定方向に分割して開く
    pub(super) fn open_or_focus_tool_pane(
        &mut self,
        from_pane: Option<PaneId>,
        bot_id: String,
        spec: AdeToolSpec,
        axis: SplitAxis,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let existing = self
            .pane_tree
            .leaf_ids()
            .into_iter()
            .find(|&id| self.bot_of_pane(id).as_deref() == Some(bot_id.as_str()) && self.tool_panes.get(&id).is_some_and(|tp| tp.same_category(&spec)));
        if let Some(pid) = existing {
            match (&spec, self.tool_panes.get_mut(&pid)) {
                (AdeToolSpec::Files { path: Some(p) }, Some(ToolPane::Files(tile))) => {
                    let rid = request_id();
                    tile.editing = false;
                    tile.md_preview = is_markdown_path(p);
                    tile.current_path = Some(p.clone());
                    tile.request_id = Some(rid.clone());
                    tile.loading = true;
                    tile.sel_range = None;
                    self.send(TuiToDaemon::ReadWorkspaceFile { bot_id, request_id: rid, path: p.clone() });
                }
                (AdeToolSpec::Diff { repo, scope }, Some(ToolPane::Diff(tile))) => {
                    tile.repo = repo.clone();
                    tile.scope = scope.clone();
                    tile.commits_open = false;
                    tile.turns_open = false;
                    tile.loading = true;
                    self.send(TuiToDaemon::GetRepoDiff { bot_id, repo: repo.clone(), scope: Some(scope.to_wire()) });
                }
                _ => {}
            }
            self.clear_overlay_pages();
            self.activate_pane(pid, false, window, cx);
            return;
        }
        let anchor = from_pane.filter(|p| self.pane_tree.leaf_ids().contains(p)).unwrap_or(self.active_pane);
        let _ = self.split_tool_pane_at(anchor, (axis, false), bot_id, spec, window, cx);
    }

    /// 指定ペインを割って ADE ツールペインを差し込む（元の Bot 会話ペインを消さずに同じ Bot のツールタイルを並べる）
    pub(super) fn split_tool_pane_at(
        &mut self,
        from_pane: PaneId,
        (axis, new_first): (SplitAxis, bool),
        bot_id: String,
        spec: AdeToolSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<PaneId> {
        self.ws_open = false;
        let new_pane = self.next_pane_id;
        self.next_pane_id += 1;
        let split_id = self.next_split_id;
        self.next_split_id += 1;
        if !self.pane_tree.split_leaf_at(from_pane, new_pane, split_id, axis, new_first) {
            return None;
        }
        let (prompt, sub) = Self::make_pane_prompt(new_pane, window, cx);
        let list = ListState::new(0, ListAlignment::Bottom, px(2000.)).smooth_scroll();
        self.extra_panes
            .insert(new_pane, ExtraPane { id: new_pane, bot_id: Some(bot_id.clone()), list, rows: vec![], prompt, placeholder_for: None, _sub: sub });
        let tp = self.create_tool_pane(new_pane, &bot_id, spec, window, cx);
        self.tool_panes.insert(new_pane, tp);
        self.clear_overlay_pages();
        self.activate_pane(new_pane, false, window, cx);
        Some(new_pane)
    }

    /// ワークスペース全体の外周に ADE ツールペインを差し込む
    pub(super) fn split_workspace_root_tool(
        &mut self,
        axis: SplitAxis,
        new_first: bool,
        bot_id: String,
        spec: AdeToolSpec,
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
        let list = ListState::new(0, ListAlignment::Bottom, px(2000.)).smooth_scroll();
        self.extra_panes
            .insert(new_pane, ExtraPane { id: new_pane, bot_id: Some(bot_id.clone()), list, rows: vec![], prompt, placeholder_for: None, _sub: sub });
        let tp = self.create_tool_pane(new_pane, &bot_id, spec, window, cx);
        self.tool_panes.insert(new_pane, tp);
        self.clear_overlay_pages();
        self.activate_pane(new_pane, false, window, cx);
        new_pane
    }

    /// Bot の作業更新や定期ポーリング時に、開いている Diff / Files タイルを自動追従更新する
    pub(super) fn refresh_bot_ade_panes(&mut self, bot_id: &str) {
        let mut msgs = Vec::new();
        for id in self.pane_tree.leaf_ids() {
            if self.bot_of_pane(id).as_deref() != Some(bot_id) {
                continue;
            }
            match self.tool_panes.get_mut(&id) {
                Some(ToolPane::Diff(d)) => {
                    msgs.push(TuiToDaemon::GetRepoDiff { bot_id: bot_id.to_string(), repo: d.repo.clone(), scope: Some(d.scope.to_wire()) });
                }
                Some(ToolPane::Files(f)) => {
                    msgs.push(TuiToDaemon::ListWorkspaceFiles { bot_id: bot_id.to_string() });
                    if !f.editing {
                        if let Some(ref p) = f.current_path {
                            let rid = request_id();
                            f.request_id = Some(rid.clone());
                            msgs.push(TuiToDaemon::ReadWorkspaceFile { bot_id: bot_id.to_string(), request_id: rid, path: p.clone() });
                        }
                    }
                }
                _ => {}
            }
        }
        for m in msgs {
            self.send(m);
        }
    }

    /// `DaemonToTui::WorkspaceFiles` 到着時、まだファイルを選んでいない `Files` タイルがあれば最初のファイルを自動で開く
    pub(super) fn on_workspace_files_updated(&mut self, bot_id: &str) {
        let initial = self.pick_initial_file(bot_id);
        let Some(path) = initial else { return };
        let mut reqs = Vec::new();
        for id in self.pane_tree.leaf_ids() {
            if self.bot_of_pane(id).as_deref() != Some(bot_id) {
                continue;
            }
            if let Some(ToolPane::Files(f)) = self.tool_panes.get_mut(&id) {
                if f.current_path.is_none() {
                    let rid = request_id();
                    f.md_preview = is_markdown_path(&path);
                    f.current_path = Some(path.clone());
                    f.request_id = Some(rid.clone());
                    f.loading = true;
                    reqs.push(TuiToDaemon::ReadWorkspaceFile { bot_id: bot_id.to_string(), request_id: rid, path: path.clone() });
                }
            }
        }
        for r in reqs {
            self.send(r);
        }
    }

    /// `DaemonToTui::RepoDiff` 到着時、該当するすべての Diff タイルを更新する
    pub(super) fn on_repo_diff_event(&mut self, bot_id: &str, repo: &str, scope: &str, diff: &str) {
        let parsed = crate::model::split_diff(diff);
        let wire = if scope.is_empty() { "working" } else { scope };
        for id in self.pane_tree.leaf_ids() {
            if self.bot_of_pane(id).as_deref() != Some(bot_id) {
                continue;
            }
            if let Some(ToolPane::Diff(tile)) = self.tool_panes.get_mut(&id) {
                if tile.repo == repo && tile.scope.to_wire() == wire {
                    tile.files = parsed.clone();
                    tile.loading = false;
                    tile.confirm_discard = None;
                }
            }
        }
    }

    /// `DaemonToTui::WorkspaceFile` 到着時、該当する Files タイルを更新する
    pub(super) fn on_workspace_file_event(&mut self, bot_id: &str, req_id: &str, path: String, content: String, total_lines: usize, binary: bool) {
        for id in self.pane_tree.leaf_ids() {
            if self.bot_of_pane(id).as_deref() != Some(bot_id) {
                continue;
            }
            if let Some(ToolPane::Files(tile)) = self.tool_panes.get_mut(&id) {
                if tile.editing && req_id != "saved" {
                    continue;
                }
                if tile.request_id.as_deref() == Some(req_id) || tile.current_path.as_deref() == Some(path.as_str()) {
                    let path_changed = tile.current_path.as_deref() != Some(path.as_str());
                    let prev_len = tile.lines.len();
                    tile.current_path = Some(path.clone());
                    if path_changed {
                        tile.md_preview = is_markdown_path(&path);
                    }
                    tile.raw_content = if binary { String::new() } else { content.clone() };
                    tile.lines = if binary { vec![] } else { content.lines().map(str::to_string).collect() };
                    tile.total_lines = total_lines;
                    tile.binary = binary;
                    tile.loading = false;
                    if req_id == "saved" {
                        tile.editing = false;
                    }
                    if tile.lines.len() != prev_len {
                        tile.code_list.reset(tile.lines.len());
                    }
                    if let Some(target_ln) = tile.pending_jump_line.take() {
                        if !tile.lines.is_empty() {
                            let clamped = target_ln.clamp(1, tile.lines.len());
                            tile.md_preview = false;
                            tile.sel_range = Some((clamped, clamped));
                            tile.code_list.scroll_to_reveal_item(clamped - 1);
                        }
                    }
                }
            }
        }
    }

    /// ターミナル出力中の `path/to/file.rs:42` をクリックしたとき、Files タイルを開いて該当行へスクロール＆ハイライトする
    pub(super) fn open_terminal_path(
        &mut self,
        from_pane: Option<PaneId>,
        bot_id: String,
        raw_path: String,
        line: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let focus_dir =
            self.bot_ws(&bot_id).map(|w| w.focus.trim_end_matches('/').to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| "/workspace".into());
        let rel_path = if let Some(rest) = raw_path.strip_prefix(&format!("{focus_dir}/")) {
            rest.to_string()
        } else if let Some(rest) = raw_path.strip_prefix("/workspace/") {
            rest.to_string()
        } else {
            raw_path.trim_start_matches('/').to_string()
        };
        if rel_path.is_empty() {
            return;
        }
        self.open_or_focus_tool_pane(from_pane, bot_id.clone(), AdeToolSpec::Files { path: Some(rel_path.clone()) }, SplitAxis::Horizontal, window, cx);
        for pid in self.pane_tree.leaf_ids() {
            if self.bot_of_pane(pid).as_deref() != Some(bot_id.as_str()) {
                continue;
            }
            if let Some(ToolPane::Files(tile)) = self.tool_panes.get_mut(&pid) {
                if tile.current_path.as_deref() == Some(rel_path.as_str()) {
                    if let Some(ln) = line {
                        tile.md_preview = false;
                        if !tile.loading && !tile.lines.is_empty() {
                            let clamped = ln.clamp(1, tile.lines.len());
                            tile.sel_range = Some((clamped, clamped));
                            tile.code_list.scroll_to_reveal_item(clamped - 1);
                            tile.pending_jump_line = None;
                        } else {
                            tile.pending_jump_line = Some(ln);
                        }
                    }
                    break;
                }
            }
        }
        cx.notify();
    }

    /// `/race` 並列競走で選んだ勝者 Bot の結果を採用する（他 Bot の実行を止めてペインを閉じ、勝者の Changes 差分を横に開く）
    pub(super) fn adopt_race_winner(&mut self, winner_pane: PaneId, winner_bot: String, window: &mut Window, cx: &mut Context<Self>) {
        let rivals: Vec<String> = std::mem::take(&mut self.active_race_bots).into_iter().filter(|b| b != &winner_bot).collect();
        for rb in &rivals {
            if self.model.bots.iter().any(|b| &b.bot_id == rb && b.status == BotStatus::Running) {
                self.send(TuiToDaemon::CancelBot { bot_id: rb.clone() });
            }
        }
        let rival_panes: Vec<PaneId> =
            self.pane_tree.leaf_ids().into_iter().filter(|&pid| pid != winner_pane && self.bot_of_pane(pid).is_some_and(|b| rivals.contains(&b))).collect();
        for pid in rival_panes {
            if self.pane_tree.leaf_ids().len() > 1 {
                self.close_pane(pid, window, cx);
            }
        }
        if self.pane_tree.leaf_ids().contains(&winner_pane) {
            self.activate_pane(winner_pane, false, window, cx);
        } else {
            self.select_bot(winner_bot.clone(), window, cx);
        }
        let spec = self.default_diff_spec(&winner_bot, None);
        self.open_or_focus_tool_pane(Some(self.active_pane), winner_bot.clone(), spec, SplitAxis::Horizontal, window, cx);
        let who = self.model.name_of(&winner_bot);
        self.model.set_status(tf("Adopted {bot}'s changes", &[("bot", &who)]));
        cx.notify();
    }

    /// ターミナルの 1 行を描画する（`src/foo.rs:42` などのパスが含まれていれば下線付きのクリックリンクにする）
    pub(super) fn build_terminal_row_el(
        row_id: String,
        text: String,
        runs: Vec<(std::ops::Range<usize>, HighlightStyle)>,
        from_pane: Option<PaneId>,
        bot_id: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let spans = crate::term::find_path_spans(&text);
        if spans.is_empty() {
            return div().h(px(TERM_LINE)).whitespace_nowrap().child(StyledText::new(text).with_highlights(runs)).into_any_element();
        }
        let underlines: Vec<(std::ops::Range<usize>, HighlightStyle)> = spans
            .iter()
            .map(|sp| {
                (
                    sp.byte_range.clone(),
                    HighlightStyle {
                        underline: Some(UnderlineStyle { thickness: px(1.), color: Some(c(pal::MUTED).opacity(0.75)), wavy: false }),
                        ..Default::default()
                    },
                )
            })
            .collect();
        let merged: Vec<(std::ops::Range<usize>, HighlightStyle)> = gpui::combine_highlights(runs, underlines).collect();
        let ranges: Vec<std::ops::Range<usize>> = spans.iter().map(|s| s.byte_range.clone()).collect();
        let targets: Vec<(String, Option<usize>)> = spans.into_iter().map(|s| (s.path, s.line)).collect();
        let weak = cx.entity().downgrade();
        let bot = bot_id.to_string();
        div()
            .h(px(TERM_LINE))
            .whitespace_nowrap()
            .child(InteractiveText::new(SharedString::from(row_id), StyledText::new(text).with_highlights(merged)).on_click(
                ranges,
                move |range_ix, window, cx| {
                    if let Some((path, line)) = targets.get(range_ix).cloned() {
                        let bot_cl = bot.clone();
                        let _ = weak.update(cx, |this, cx| {
                            this.open_terminal_path(from_pane, bot_cl, path, line, window, cx);
                        });
                    }
                },
            ))
            .into_any_element()
    }

    fn save_files_tile_edit(&mut self, pane_id: PaneId, cx: &mut Context<Self>) {
        let Some(bot_id) = self.bot_of_pane(pane_id) else { return };
        let Some((path, content)) = self.tool_panes.get(&pane_id).and_then(|tp| match tp {
            ToolPane::Files(f) if f.editing => Some((f.current_path.clone()?, f.edit_input.read(cx).value().to_string())),
            _ => None,
        }) else {
            return;
        };
        if let Some(ToolPane::Files(f)) = self.tool_panes.get_mut(&pane_id) {
            f.editing = false;
            f.loading = true;
        }
        self.send(TuiToDaemon::WriteWorkspaceFile { bot_id, path, content });
        cx.notify();
    }

    fn submit_tile_commit(&mut self, pane_id: PaneId, push: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bot_id) = self.bot_of_pane(pane_id) else { return };
        let Some((repo, msg, input)) = self.tool_panes.get(&pane_id).and_then(|tp| match tp {
            ToolPane::Diff(d) => {
                let m = d.commit_input.read(cx).value().trim().to_string();
                (!m.is_empty()).then(|| (d.repo.clone(), m, d.commit_input.clone()))
            }
            _ => None,
        }) else {
            return;
        };
        input.update(cx, |s, cx| s.set_value("", window, cx));
        self.send(TuiToDaemon::GitCommit { bot_id, repo, message: msg, push });
        cx.notify();
    }

    fn submit_tile_pr(&mut self, pane_id: PaneId, require_msg: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bot_id) = self.bot_of_pane(pane_id) else { return };
        let Some((repo, title, input)) = self.tool_panes.get(&pane_id).and_then(|tp| match tp {
            ToolPane::Diff(d) => {
                let m = d.commit_input.read(cx).value().trim().to_string();
                if require_msg && m.is_empty() {
                    None
                } else {
                    Some((d.repo.clone(), (!m.is_empty()).then_some(m), d.commit_input.clone()))
                }
            }
            _ => None,
        }) else {
            return;
        };
        input.update(cx, |s, cx| s.set_value("", window, cx));
        self.model.set_status(t("Pushing branch & preparing pull request…").into());
        self.send(TuiToDaemon::CreatePullRequest { bot_id, repo, title, body: None, draft: false });
        cx.notify();
    }

    /// Files タイルのファイル（＋選択行範囲）を Bot の会話コンポーザーへ `@path:L10-20 ` 形式で引用挿入し、会話ペインへフォーカスする
    pub(super) fn quote_file_to_chat(
        &mut self,
        bot_id: String,
        path: String,
        range: Option<(usize, usize)>,
        from_pane: PaneId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let token = format_file_quote(&path, range);
        let chat_pane = match self.pane_of_bot(&bot_id) {
            Some(pid) => pid,
            None => match self.split_pane_at(from_pane, SplitAxis::Horizontal, true, Some(bot_id.clone()), window, cx) {
                Some(pid) => pid,
                None => return,
            },
        };
        self.activate_pane(chat_pane, true, window, cx);
        self.prompt.update(cx, |s, cx| {
            let cur = s.value().to_string();
            let sep = if cur.is_empty() || cur.ends_with(char::is_whitespace) { "" } else { " " };
            let next = format!("{cur}{sep}{token}");
            set_text_end(s, next, window, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    /// ADE ツールペイン（Diff / Files / Terminal）の本体を描画する
    pub(super) fn render_tool_pane_body(&mut self, pane_id: PaneId, bot_id: &str, is_active: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.tool_panes.get(&pane_id) {
            Some(ToolPane::Diff(_)) => self.render_diff_tile(pane_id, bot_id, cx),
            Some(ToolPane::Files(_)) => self.render_files_tile(pane_id, bot_id, window, cx),
            Some(ToolPane::Terminal(_)) => self.render_terminal_tile(pane_id, bot_id, is_active, window, cx),
            None => div().into_any_element(),
        }
    }

    fn render_diff_tile(&self, pane_id: PaneId, bot_id: &str, cx: &mut Context<Self>) -> AnyElement {
        let Some(ToolPane::Diff(tile)) = self.tool_panes.get(&pane_id) else {
            return div().into_any_element();
        };
        let mono = cx.theme().mono_font_family.clone();
        let ws = self.bot_ws(bot_id);
        let repos: Vec<botness_protocol::RepoStatus> = ws.map(|w| w.repos.clone()).unwrap_or_default();
        let checkpoints: Vec<botness_protocol::CheckpointSummary> = ws.map(|w| w.checkpoints.clone()).unwrap_or_default();
        let repo_st = repos.iter().find(|r| r.path == tile.repo).or_else(|| repos.first()).cloned();
        let repo = tile.repo.clone();
        let scope = tile.scope.clone();
        let commits_open = tile.commits_open;
        let turns_open = tile.turns_open;
        let confirm_discard = tile.confirm_discard.clone();
        let commit_input = tile.commit_input.clone();
        let commit_ready = !commit_input.read(cx).value().trim().is_empty();
        let bot = bot_id.to_string();

        let (a, d) = tile.files.iter().fold((0, 0), |(a, d), f| (a + f.added, d + f.removed));
        let counts = |a: usize, d: usize| {
            h_flex()
                .gap_1p5()
                .text_xs()
                .font_family(mono.clone())
                .child(div().text_color(if a > 0 { c(pal::GREEN) } else { c(pal::FAINT) }).child(format!("+{a}")))
                .child(div().text_color(if d > 0 { c(pal::ROSE) } else { c(pal::FAINT) }).child(format!("-{d}")))
        };

        // スコープ切替ピル: 未コミット / vs base（ブランチ累積差分）/ コミット履歴 / ターン差分
        let is_working = matches!(scope, DiffScope::Working);
        let default_base = repo_st.as_ref().and_then(|r| r.default_base.clone());
        let base_ahead = repo_st.as_ref().map_or(0, |r| r.base_ahead);
        let recent_commits = repo_st.as_ref().map(|r| r.recent_commits.clone()).unwrap_or_default();
        let working_dirty = repo_st.as_ref().map_or(0, |r| r.files.len());
        let host_link = repo_st.as_ref().and_then(|r| Some((r.host_repo.clone()?, r.host_base.clone().unwrap_or_else(|| "main".into()))));

        let scope_pill = |id: SharedString, label: String, active: bool, target_scope: DiffScope| {
            let (b_cl, r_cl) = (bot.clone(), repo.clone());
            div()
                .id(id)
                .px_2()
                .py_0p5()
                .rounded(px(5.))
                .text_xs()
                .cursor_pointer()
                .when(active, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)).font_weight(FontWeight::MEDIUM))
                .when(!active, |el| el.text_color(c(pal::FAINT)).hover(|s| s.text_color(c(pal::TEXT))))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(ToolPane::Diff(t)) = this.tool_panes.get_mut(&pane_id) {
                        t.scope = target_scope.clone();
                        t.loading = true;
                        t.commits_open = false;
                        t.turns_open = false;
                        t.confirm_discard = None;
                    }
                    this.send(TuiToDaemon::GetRepoDiff { bot_id: b_cl.clone(), repo: r_cl.clone(), scope: Some(target_scope.to_wire()) });
                    cx.notify();
                }))
        };

        let work_label = if working_dirty > 0 { format!("{} ({working_dirty})", t("Uncommitted")) } else { t("Uncommitted").to_string() };
        let mut scope_bar = h_flex().p_0p5().gap_0p5().rounded(px(6.)).bg(c(pal::BG)).border_1().border_color(c(pal::LINE)).child(scope_pill(
            SharedString::from(format!("ds-work-{pane_id}")),
            work_label,
            is_working,
            DiffScope::Working,
        ));

        if let Some(ref base_ref) = default_base {
            let is_base = matches!(&scope, DiffScope::Base(b) if b == base_ref);
            let short_base = base_ref.strip_prefix("origin/").unwrap_or(base_ref);
            let lbl = if base_ahead > 0 { format!("vs {short_base} ↑{base_ahead}") } else { format!("vs {short_base}") };
            scope_bar = scope_bar.child(scope_pill(SharedString::from(format!("ds-base-{pane_id}")), lbl, is_base, DiffScope::Base(base_ref.clone())));
        }

        if !recent_commits.is_empty() {
            let commit_lbl = match &scope {
                DiffScope::Commit(sha) => sha[..sha.len().min(7)].to_string(),
                _ => t("Commits").to_string(),
            };
            let is_commit = matches!(scope, DiffScope::Commit(_));
            scope_bar = scope_bar.child(
                h_flex()
                    .id(("ds-commits", pane_id))
                    .px_2()
                    .py_0p5()
                    .gap_1()
                    .items_center()
                    .rounded(px(5.))
                    .text_xs()
                    .cursor_pointer()
                    .when(is_commit || commits_open, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(!is_commit && !commits_open, |el| el.text_color(c(pal::FAINT)).hover(|s| s.text_color(c(pal::TEXT))))
                    .child(commit_lbl)
                    .child(Icon::new(IconName::ChevronDown).size_3())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(ToolPane::Diff(t)) = this.tool_panes.get_mut(&pane_id) {
                            t.commits_open = !t.commits_open;
                            t.turns_open = false;
                        }
                        cx.notify();
                    })),
            );
        }

        if !checkpoints.is_empty() {
            let is_turn = matches!(scope, DiffScope::Checkpoint(_));
            let turn_lbl = match &scope {
                DiffScope::Checkpoint(cid) => {
                    checkpoints.iter().find(|c| &c.checkpoint_id == cid).map(|c| format!("#{}", c.turn)).unwrap_or_else(|| t("Turns").to_string())
                }
                _ => t("Turns").to_string(),
            };
            scope_bar = scope_bar.child(
                h_flex()
                    .id(("ds-turns", pane_id))
                    .px_2()
                    .py_0p5()
                    .gap_1()
                    .items_center()
                    .rounded(px(5.))
                    .text_xs()
                    .cursor_pointer()
                    .when(is_turn || turns_open, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(!is_turn && !turns_open, |el| el.text_color(c(pal::FAINT)).hover(|s| s.text_color(c(pal::TEXT))))
                    .child(turn_lbl)
                    .child(Icon::new(IconName::ChevronDown).size_3())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(ToolPane::Diff(t)) = this.tool_panes.get_mut(&pane_id) {
                            t.turns_open = !t.turns_open;
                            t.commits_open = false;
                        }
                        cx.notify();
                    })),
            );
        }

        let mode_btn = |key: (&'static str, u64), label: &'static str, on: bool, split: bool| {
            div()
                .id(key)
                .px_2()
                .py_0p5()
                .rounded(px(5.))
                .text_xs()
                .cursor_pointer()
                .when(on, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                .when(!on, |el| el.text_color(c(pal::FAINT)).hover(|s| s.text_color(c(pal::TEXT))))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.diff_split = split;
                    cx.notify();
                }))
        };

        let draft_n = self.diff_draft_comments.len();
        let keys: Vec<String> = tile.files.iter().map(|f| format!("diff-{pane_id}-{}-{}", tile.repo, f.path)).collect();
        let all_open = keys.iter().all(|k| self.expanded.contains(k));
        let fold_all = (keys.len() > 1).then(|| {
            let ks = keys.clone();
            div()
                .id(("diff-fold-all", pane_id))
                .px_2()
                .py_0p5()
                .rounded(px(5.))
                .text_xs()
                .cursor_pointer()
                .text_color(c(pal::FAINT))
                .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                .child(if all_open { t("Collapse all") } else { t("Expand all") })
                .on_click(cx.listener(move |this, _, _, cx| {
                    for k in &ks {
                        if all_open {
                            this.expanded.remove(k);
                        } else {
                            this.expanded.insert(k.clone());
                        }
                    }
                    cx.notify();
                }))
        });

        let branch_badge = repo_st.as_ref().map(|r| {
            h_flex()
                .gap_1()
                .items_center()
                .text_xs()
                .text_color(c(pal::MUTED))
                .child(Icon::from(Ico::GitBranch).size_3().text_color(c(pal::FAINT)))
                .child(r.branch.clone())
        });

        let (b_ref, r_ref, sc_wire) = (bot.clone(), repo.clone(), scope.to_wire());
        let b_send_comments = bot.clone();
        let subhead = h_flex()
            .h(px(38.))
            .px_3()
            .gap_2()
            .items_center()
            .bg(c(pal::SIDEBAR).opacity(0.45))
            .border_b_1()
            .border_color(c(pal::LINE))
            .children(branch_badge)
            .child(scope_bar)
            .child(div().flex_1())
            .child(counts(a, d))
            .children(fold_all)
            .child(
                h_flex()
                    .p_0p5()
                    .rounded(px(6.))
                    .bg(c(pal::BG))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .child(mode_btn(("dm-uni", pane_id), t("Unified"), !self.diff_split, false))
                    .child(mode_btn(("dm-spl", pane_id), t("Split"), self.diff_split, true)),
            )
            .when(matches!(scope, DiffScope::Base(_)) && base_ahead > 0 && working_dirty == 0, |el| {
                el.child(
                    button(SharedString::from(format!("diff-head-pr-{pane_id}")), t("Create PR"), Kind::Primary)
                        .on_click(cx.listener(move |this, _, window, cx| this.submit_tile_pr(pane_id, false, window, cx))),
                )
            })
            .when(draft_n > 0, |el| {
                el.child(
                    button(SharedString::from(format!("diff-send-{pane_id}")), tf("Send {n}", &[("n", &draft_n)]), Kind::Primary)
                        .on_click(cx.listener(move |this, _, window, cx| this.submit_diff_review(&b_send_comments, window, cx))),
                )
            })
            .child(
                div()
                    .id(("diff-ref", pane_id))
                    .p_1()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .text_color(c(pal::FAINT))
                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                    .child(Icon::from(Ico::Refresh).size_3p5())
                    .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Refresh")).build(window, cx))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.send(TuiToDaemon::GetWorkspace { bot_id: b_ref.clone() });
                        this.send(TuiToDaemon::GetRepoDiff { bot_id: b_ref.clone(), repo: r_ref.clone(), scope: Some(sc_wire.clone()) });
                        cx.notify();
                    })),
            );

        // コミット履歴ドロップダウン（開いているとき）
        let commit_list = (commits_open && !recent_commits.is_empty()).then(|| {
            let rows = recent_commits.iter().enumerate().map(|(ci, cm)| {
                let active = matches!(&scope, DiffScope::Commit(s) if s == &cm.sha);
                let (b_cl, r_cl, sha) = (bot.clone(), repo.clone(), cm.sha.clone());
                h_flex()
                    .id(("diff-cm", (pane_id as usize) * 256 + ci))
                    .h(px(28.))
                    .px_3()
                    .gap_2p5()
                    .items_center()
                    .rounded(px(6.))
                    .text_xs()
                    .cursor_pointer()
                    .when(active, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(!active, |el| el.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                    .child(div().font_family(mono.clone()).text_color(c(pal::FAINT)).child(cm.short_sha.clone()))
                    .child(div().flex_1().min_w_0().truncate().child(cm.subject.clone()))
                    .child(div().flex_none().text_color(c(pal::FAINT)).child(cm.rel_time.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let next = DiffScope::Commit(sha.clone());
                        if let Some(ToolPane::Diff(t)) = this.tool_panes.get_mut(&pane_id) {
                            t.scope = next.clone();
                            t.commits_open = false;
                            t.loading = true;
                        }
                        this.send(TuiToDaemon::GetRepoDiff { bot_id: b_cl.clone(), repo: r_cl.clone(), scope: Some(next.to_wire()) });
                        cx.notify();
                    }))
            });
            v_flex().p_2().gap_0p5().bg(c(pal::SIDEBAR)).border_b_1().border_color(c(pal::LINE)).max_h(px(210.)).overflow_y_scrollbar().children(rows)
        });

        // ターン別チェックポイント差分ドロップダウン（開いているとき）
        let turn_list = (turns_open && !checkpoints.is_empty()).then(|| {
            let rows = checkpoints.iter().enumerate().map(|(ti, cp)| {
                let active = matches!(&scope, DiffScope::Checkpoint(cid) if cid == &cp.checkpoint_id);
                let (b_cl, r_cl, cid) = (bot.clone(), repo.clone(), cp.checkpoint_id.clone());
                h_flex()
                    .id(("diff-turn", (pane_id as usize) * 256 + ti))
                    .h(px(28.))
                    .px_3()
                    .gap_2p5()
                    .items_center()
                    .rounded(px(6.))
                    .text_xs()
                    .cursor_pointer()
                    .when(active, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(!active, |el| el.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                    .child(div().font_family(mono.clone()).text_color(c(pal::FAINT)).child(format!("#{}", cp.turn)))
                    .child(div().flex_1().min_w_0().truncate().child(cp.label.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let next = DiffScope::Checkpoint(cid.clone());
                        if let Some(ToolPane::Diff(t)) = this.tool_panes.get_mut(&pane_id) {
                            t.scope = next.clone();
                            t.turns_open = false;
                            t.loading = true;
                        }
                        this.send(TuiToDaemon::GetRepoDiff { bot_id: b_cl.clone(), repo: r_cl.clone(), scope: Some(next.to_wire()) });
                        cx.notify();
                    }))
            });
            v_flex().p_2().gap_0p5().bg(c(pal::SIDEBAR)).border_b_1().border_color(c(pal::LINE)).max_h(px(210.)).overflow_y_scrollbar().children(rows)
        });

        // ホスト側の既存リポジトリから隔離クローンされた場合は、1 クリックでホストへ回収・マージできるバーを出す
        let host_bar = host_link.map(|(host_path, host_base)| {
            let host_short = host_path.rsplit('/').next().unwrap_or(&host_path).to_string();
            let (b_fetch, r_fetch) = (bot.clone(), repo.clone());
            let (b_merge, r_merge) = (bot.clone(), repo.clone());
            let merge_ok = working_dirty == 0;
            h_flex()
                .px_3()
                .py_1p5()
                .gap_2()
                .items_center()
                .bg(c(pal::SIDEBAR).opacity(0.6))
                .border_b_1()
                .border_color(c(pal::LINE))
                .text_xs()
                .child(Icon::from(Ico::FolderOpen).size_3p5().text_color(c(pal::FAINT)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(c(pal::MUTED))
                        .child(tf("Linked to {host} ({base})", &[("host", &host_short), ("base", &host_base)])),
                )
                .child(button(SharedString::from(format!("host-fetch-{pane_id}")), t("Fetch to host"), Kind::Quiet).on_click(cx.listener(
                    move |this, _, _, _| {
                        this.send(TuiToDaemon::SyncToHostRepo { bot_id: b_fetch.clone(), repo: r_fetch.clone(), merge_into_base: false });
                    },
                )))
                .child(
                    button(SharedString::from(format!("host-pr-{pane_id}")), t("Create PR"), Kind::Quiet)
                        .when(!merge_ok && !commit_ready, |el| el.opacity(0.45))
                        .on_click(cx.listener(move |this, _, window, cx| this.submit_tile_pr(pane_id, !merge_ok, window, cx))),
                )
                .child(
                    button(SharedString::from(format!("host-merge-{pane_id}")), tf("Merge into {base}", &[("base", &host_base)]), Kind::Primary)
                        .when(!merge_ok, |el| el.opacity(0.45))
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.send(TuiToDaemon::SyncToHostRepo { bot_id: b_merge.clone(), repo: r_merge.clone(), merge_into_base: true });
                        })),
                )
        });

        let base_bot_for_rep = self.bot_base_scope(&bot);
        let replica_bar = (base_bot_for_rep != bot).then(|| {
            let (b_m1, r_m1) = (bot.clone(), repo.clone());
            let (b_m2, r_m2) = (bot.clone(), repo.clone());
            h_flex()
                .px_3()
                .py_1p5()
                .gap_2()
                .items_center()
                .bg(c(pal::SIDEBAR).opacity(0.6))
                .border_b_1()
                .border_color(c(pal::LINE))
                .text_xs()
                .child(Icon::from(Ico::GitBranch).size_3p5().text_color(c(pal::GREEN)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(c(pal::MUTED))
                        .child(tf("Replica @{rep} → primary @{base}", &[("rep", &bot), ("base", &base_bot_for_rep)])),
                )
                .child(
                    button(SharedString::from(format!("rep-merge-{pane_id}")), t("Merge into #1"), Kind::Quiet).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.merge_replica_to_base(&b_m1, &r_m1, false, cx);
                        },
                    )),
                )
                .child(
                    button(SharedString::from(format!("rep-merge-retire-{pane_id}")), t("Merge & remove replica"), Kind::Primary).on_click(cx.listener(
                        move |this, _, _, cx| {
                            this.merge_replica_to_base(&b_m2, &r_m2, true, cx);
                        },
                    )),
                )
        });

        // 未コミット変更があるときのインライン Commit / Commit & Push バー
        let ship_bar = (is_working && working_dirty > 0).then(|| {
            h_flex()
                .px_3()
                .py_2()
                .gap_2()
                .items_center()
                .bg(c(pal::SIDEBAR).opacity(0.65))
                .border_b_1()
                .border_color(c(pal::LINE))
                .child(Icon::from(Ico::GitCommit).size_3p5().text_color(c(pal::FAINT)))
                .child(div().flex_1().min_w_0().child(Input::new(&commit_input).text_xs().appearance(false)))
                .child(
                    button(SharedString::from(format!("git-commit-{pane_id}")), t("Commit"), Kind::Primary)
                        .when(!commit_ready, |el| el.opacity(0.4))
                        .on_click(cx.listener(move |this, _, window, cx| this.submit_tile_commit(pane_id, false, window, cx))),
                )
                .child(
                    button(SharedString::from(format!("git-push-{pane_id}")), t("Commit & Push"), Kind::Quiet)
                        .when(!commit_ready, |el| el.opacity(0.4))
                        .on_click(cx.listener(move |this, _, window, cx| this.submit_tile_commit(pane_id, true, window, cx))),
                )
                .child(
                    button(SharedString::from(format!("git-pr-{pane_id}")), t("Create PR"), Kind::Quiet)
                        .when(!commit_ready, |el| el.opacity(0.4))
                        .on_click(cx.listener(move |this, _, window, cx| this.submit_tile_pr(pane_id, true, window, cx))),
                )
        });

        // 複数ファイル・複数行のレビューコメントが溜まっているときの一括送信バー
        let b_rev_submit = bot.clone();
        let review_bar = (draft_n > 0).then(|| {
            h_flex()
                .px_3()
                .py_2()
                .gap_2()
                .items_center()
                .bg(c(pal::SIDEBAR))
                .border_b_1()
                .border_color(c(pal::AMBER).opacity(0.5))
                .child(div().size(px(7.)).rounded_full().flex_none().bg(c(pal::AMBER)))
                .child(
                    div()
                        .flex_none()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(pal::AMBER))
                        .child(tf("{n} review comments", &[("n", &draft_n)])),
                )
                .child(div().flex_1().min_w_0().child(Input::new(&self.diff_review_note_input).text_xs().appearance(false)))
                .child(button(SharedString::from(format!("rev-clear-{pane_id}")), t("Clear"), Kind::Quiet).on_click(cx.listener(
                    |this, _, window, cx| {
                        this.diff_draft_comments.clear();
                        this.diff_review_note_input.update(cx, |s, cx| s.set_value("", window, cx));
                        cx.notify();
                    },
                )))
                .child(
                    button(SharedString::from(format!("rev-submit-{pane_id}")), t("Submit review"), Kind::Primary)
                        .on_click(cx.listener(move |this, _, window, cx| this.submit_diff_review(&b_rev_submit, window, cx))),
                )
        });

        let styled_code = |line: &diff::ParsedLine| -> AnyElement {
            let txt = if line.text.is_empty() { " ".to_string() } else { line.text.clone() };
            if line.highlights.is_empty() {
                return div().flex_1().min_w_0().truncate().child(txt).into_any_element();
            }
            let hl_bg = match line.kind {
                diff::LineKind::Add => c(pal::ADD_WORD_BG),
                diff::LineKind::Del => c(pal::DEL_WORD_BG),
                _ => c(pal::SURFACE),
            };
            let runs: Vec<(std::ops::Range<usize>, HighlightStyle)> =
                line.highlights.iter().cloned().map(|r| (r, HighlightStyle { background_color: Some(hl_bg), ..Default::default() })).collect();
            div().flex_1().min_w_0().truncate().child(StyledText::new(txt).with_highlights(runs)).into_any_element()
        };

        let mut body = v_flex().p_3().gap_3();
        if tile.loading && tile.files.is_empty() {
            body = body.child(div().px_2().py_3().text_sm().text_color(c(pal::MUTED)).child(t("Loading…")));
        } else if tile.files.is_empty() {
            if is_working && base_ahead > 0 {
                if let Some(ref base_ref) = default_base {
                    let (b_cl, r_cl, base_cl) = (bot.clone(), repo.clone(), base_ref.clone());
                    let short_base = base_ref.strip_prefix("origin/").unwrap_or(base_ref);
                    let ba = repo_st.as_ref().map_or(0, |r| r.branch_added);
                    let br = repo_st.as_ref().map_or(0, |r| r.branch_removed);
                    body =
                        body.child(
                            h_flex()
                                .p_3()
                                .gap_3()
                                .items_center()
                                .rounded(px(10.))
                                .bg(c(pal::SIDEBAR))
                                .border_1()
                                .border_color(c(pal::LINE))
                                .child(v_flex().flex_1().gap_0p5().child(div().text_sm().text_color(c(pal::TEXT)).child(t("Working tree is clean."))).child(
                                    div().text_xs().text_color(c(pal::MUTED)).child(tf(
                                        "{n} commits ahead of {base} (+{a} -{d})",
                                        &[("n", &base_ahead), ("base", &short_base), ("a", &ba), ("d", &br)],
                                    )),
                                ))
                                .child(
                                    button(SharedString::from(format!("clean-branch-pr-{pane_id}")), t("Create PR"), Kind::Quiet)
                                        .on_click(cx.listener(move |this, _, window, cx| this.submit_tile_pr(pane_id, false, window, cx))),
                                )
                                .child(button(SharedString::from(format!("show-branch-diff-{pane_id}")), t("View branch diff"), Kind::Primary).on_click(
                                    cx.listener(move |this, _, _, cx| {
                                        let next = DiffScope::Base(base_cl.clone());
                                        if let Some(ToolPane::Diff(t)) = this.tool_panes.get_mut(&pane_id) {
                                            t.scope = next.clone();
                                            t.loading = true;
                                        }
                                        this.send(TuiToDaemon::GetRepoDiff { bot_id: b_cl.clone(), repo: r_cl.clone(), scope: Some(next.to_wire()) });
                                        cx.notify();
                                    }),
                                )),
                        );
                }
            } else {
                body = body.child(div().px_2().py_3().text_sm().text_color(c(pal::MUTED)).child(t("No uncommitted changes.")));
            }
        }

        for (ix, f) in tile.files.iter().enumerate() {
            let key = format!("diff-{pane_id}-{}-{}", tile.repo, f.path);
            let open = self.expanded.contains(&key) != (tile.files.len() == 1);
            let status_color = match f.status {
                "A" => c(pal::GREEN),
                "D" => c(pal::ROSE),
                _ => c(pal::AMBER),
            };
            let k = key.clone();
            let full_rel_path = if repo == "." { f.path.clone() } else { format!("{repo}/{}", f.path) };
            let (b_open_file, p_open_file) = (bot.clone(), full_rel_path);
            let is_confirming = confirm_discard.as_deref() == Some(f.path.as_str());
            let (b_disc, r_disc, p_disc) = (bot.clone(), repo.clone(), f.path.clone());
            let hdr_group = SharedString::from(format!("df-hdr-{pane_id}-{ix}"));

            let file_hdr = h_flex()
                .id(("diff-file", (pane_id as usize) * 2048 + ix))
                .group(hdr_group.clone())
                .h(px(34.))
                .px_3()
                .gap_2()
                .items_center()
                .bg(c(pal::SURFACE))
                .text_xs()
                .cursor_pointer()
                .hover(|s| s.bg(c(pal::HOVER)))
                .child(self.chevron(&key, open, IconName::ChevronRight, 0.25, c(pal::FAINT)))
                .child(div().w(px(14.)).flex_none().font_family(mono.clone()).font_weight(FontWeight::SEMIBOLD).text_color(status_color).child(f.status))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(mono.clone())
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c(pal::TEXT))
                        .child(f.path.clone()),
                )
                .when(f.status != "D", |el| {
                    el.child(
                        div()
                            .id(("diff-open-f", (pane_id as usize) * 2048 + ix))
                            .px_1p5()
                            .py_0p5()
                            .rounded(px(4.))
                            .text_color(c(pal::FAINT))
                            .opacity(0.)
                            .group_hover(hdr_group.clone(), |s| s.opacity(1.))
                            .hover(|s| s.bg(c(pal::LINE)).text_color(c(pal::TEXT)))
                            .child(t("Open file"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.open_or_focus_tool_pane(
                                    Some(pane_id),
                                    b_open_file.clone(),
                                    AdeToolSpec::Files { path: Some(p_open_file.clone()) },
                                    SplitAxis::Vertical,
                                    window,
                                    cx,
                                );
                            })),
                    )
                })
                .when(is_working, |el| {
                    el.child(
                        div()
                            .id(("diff-disc", (pane_id as usize) * 2048 + ix))
                            .px_1p5()
                            .py_0p5()
                            .rounded(px(4.))
                            .when(is_confirming, |d| d.bg(c(pal::DEL_BG)).text_color(c(pal::ROSE)).font_weight(FontWeight::SEMIBOLD))
                            .when(!is_confirming, |d| {
                                d.text_color(c(pal::FAINT)).opacity(0.).group_hover(hdr_group.clone(), |s| s.opacity(1.)).hover(|s| s.text_color(c(pal::ROSE)))
                            })
                            .child(if is_confirming { t("Confirm discard") } else { t("Discard") })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(ToolPane::Diff(t)) = this.tool_panes.get_mut(&pane_id) {
                                    if t.confirm_discard.as_deref() == Some(p_disc.as_str()) {
                                        t.confirm_discard = None;
                                        this.send(TuiToDaemon::GitDiscardFile { bot_id: b_disc.clone(), repo: r_disc.clone(), path: p_disc.clone() });
                                    } else {
                                        t.confirm_discard = Some(p_disc.clone());
                                    }
                                }
                                cx.notify();
                            })),
                    )
                })
                .child(copy_button(format!("copy-diff-path-{pane_id}-{ix}"), f.path.clone(), hdr_group))
                .child(counts(f.added, f.removed))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle(k.clone(), cx)));

            let mut card = v_flex().rounded(px(8.)).border_1().border_color(c(pal::LINE)).bg(c(pal::BG)).overflow_hidden().child(file_hdr);
            if open {
                let parsed = diff::parse_unified(&f.lines[..f.lines.len().min(DIFF_FILE_LINES)]);
                let mut lines_el = v_flex().border_t_1().border_color(c(pal::LINE)).font_family(mono.clone()).text_xs();
                let can_discard_hunk = is_working && f.status == "M";

                let render_hunk_row = |hdr_text: String, hunk_ix: Option<usize>, cx: &mut Context<Self>| -> AnyElement {
                    let Some(hix) = hunk_ix.filter(|_| can_discard_hunk) else {
                        return div().px_3().py_1().bg(c(pal::HUNK_BG)).text_color(c(pal::FAINT)).truncate().child(hdr_text).into_any_element();
                    };
                    let hunk_key = format!("{}#hunk-{hix}", f.path);
                    let confirming = confirm_discard.as_deref() == Some(hunk_key.as_str());
                    let grp = SharedString::from(format!("df-hunk-{pane_id}-{ix}-{hix}"));
                    let (b_hk, r_hk, p_hk, raw_hk) = (bot.clone(), repo.clone(), f.path.clone(), f.lines.clone());
                    h_flex()
                        .id(("diff-hunk-bar", (pane_id as usize) * 65536 + ix * 256 + hix))
                        .group(grp.clone())
                        .w_full()
                        .px_3()
                        .py_1()
                        .gap_2()
                        .items_center()
                        .bg(c(pal::HUNK_BG))
                        .child(div().flex_1().min_w_0().truncate().text_color(c(pal::FAINT)).child(hdr_text))
                        .child(
                            div()
                                .id(("diff-hunk-disc", (pane_id as usize) * 65536 + ix * 256 + hix))
                                .flex_none()
                                .px_1p5()
                                .py_0p5()
                                .rounded(px(4.))
                                .cursor_pointer()
                                .when(confirming, |d| d.bg(c(pal::DEL_BG)).text_color(c(pal::ROSE)).font_weight(FontWeight::SEMIBOLD))
                                .when(!confirming, |d| {
                                    d.text_color(c(pal::FAINT)).opacity(0.).group_hover(grp, |s| s.opacity(1.)).hover(|s| s.text_color(c(pal::ROSE)))
                                })
                                .child(if confirming { t("Confirm discard") } else { t("Discard hunk") })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    if let Some(ToolPane::Diff(t)) = this.tool_panes.get_mut(&pane_id) {
                                        if t.confirm_discard.as_deref() == Some(hunk_key.as_str()) {
                                            t.confirm_discard = None;
                                            if let Some(patch) = diff::extract_hunk_patch(&p_hk, &raw_hk, hix) {
                                                this.send(TuiToDaemon::GitDiscardHunk { bot_id: b_hk.clone(), repo: r_hk.clone(), path: p_hk.clone(), patch });
                                            }
                                        } else {
                                            t.confirm_discard = Some(hunk_key.clone());
                                        }
                                    }
                                    cx.notify();
                                })),
                        )
                        .into_any_element()
                };

                if self.diff_split {
                    for (ri, srow) in diff::to_split_rows(&parsed).into_iter().enumerate() {
                        match srow {
                            diff::SplitRow::Hunk(h, hix) => {
                                lines_el = lines_el.child(render_hunk_row(h, hix, cx));
                            }
                            diff::SplitRow::Pair { left, right } => {
                                let render_cell = |side: Option<&diff::ParsedLine>| {
                                    let Some(l) = side else {
                                        return div().flex_1().min_w_0().bg(c(pal::SIDEBAR).opacity(0.4)).into_any_element();
                                    };
                                    let is_add = l.kind == diff::LineKind::Add;
                                    let is_del = l.kind == diff::LineKind::Del;
                                    let no = l.new_no.or(l.old_no).map_or_else(String::new, |n| n.to_string());
                                    h_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .line_height(relative(1.65))
                                        .when(is_add, |el| el.bg(c(pal::ADD_BG)).text_color(c(pal::TEXT)))
                                        .when(is_del, |el| el.bg(c(pal::DEL_BG)).text_color(c(pal::TEXT)))
                                        .when(!is_add && !is_del, |el| el.text_color(c(pal::MUTED)))
                                        .child(
                                            div().w(px(3.)).flex_none().h_full().when(is_add, |el| el.bg(c(pal::GREEN))).when(is_del, |el| el.bg(c(pal::ROSE))),
                                        )
                                        .child(div().w(px(34.)).flex_none().pr_2().text_right().text_color(c(pal::FAINT)).child(no))
                                        .child(styled_code(l))
                                        .into_any_element()
                                };
                                let click_line =
                                    right.as_ref().and_then(diff::ParsedLine::comment_line).or_else(|| left.as_ref().and_then(diff::ParsedLine::comment_line));
                                let path_c = f.path.clone();
                                lines_el = lines_el.child(
                                    h_flex()
                                        .id(("diff-srow", (pane_id as usize) * 1_000_000 + ix * 10000 + ri))
                                        .w_full()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(c(pal::HOVER)))
                                        .child(render_cell(left.as_ref()))
                                        .child(div().w(px(1.)).flex_none().h_full().bg(c(pal::LINE)))
                                        .child(render_cell(right.as_ref()))
                                        .when_some(click_line, |el, ln| {
                                            el.on_click(cx.listener(move |this, _, window, cx| this.open_diff_comment(path_c.clone(), ln, window, cx)))
                                        }),
                                );
                                if click_line.is_some_and(|ln| self.diff_comment_target.as_ref() == Some(&(f.path.clone(), ln))) {
                                    let b_c = bot.clone();
                                    lines_el = lines_el.child(self.render_inline_comment_box(&b_c, cx));
                                }
                            }
                        }
                    }
                } else {
                    for (li, l) in parsed.iter().enumerate() {
                        if matches!(l.kind, diff::LineKind::Hunk | diff::LineKind::Meta) {
                            lines_el = lines_el.child(render_hunk_row(l.text.clone(), l.hunk_ix, cx));
                            continue;
                        }
                        let is_add = l.kind == diff::LineKind::Add;
                        let is_del = l.kind == diff::LineKind::Del;
                        let old_s = l.old_no.map_or_else(String::new, |n| n.to_string());
                        let new_s = l.new_no.map_or_else(String::new, |n| n.to_string());
                        let sig = if is_add {
                            "+"
                        } else if is_del {
                            "-"
                        } else {
                            " "
                        };
                        let ln_opt = l.comment_line();
                        let path_c = f.path.clone();
                        let is_commenting = ln_opt.is_some_and(|ln| self.diff_comment_target.as_ref() == Some(&(f.path.clone(), ln)));

                        lines_el = lines_el.child(
                            h_flex()
                                .id(("diff-urow", (pane_id as usize) * 1_000_000 + ix * 10000 + li))
                                .w_full()
                                .line_height(relative(1.65))
                                .cursor_pointer()
                                .when(is_add, |el| el.bg(c(pal::ADD_BG)).text_color(c(pal::TEXT)))
                                .when(is_del, |el| el.bg(c(pal::DEL_BG)).text_color(c(pal::TEXT)))
                                .when(!is_add && !is_del, |el| el.text_color(c(pal::MUTED)))
                                .hover(|s| s.bg(c(pal::HOVER)))
                                .child(div().w(px(3.)).flex_none().h_full().when(is_add, |el| el.bg(c(pal::GREEN))).when(is_del, |el| el.bg(c(pal::ROSE))))
                                .child(div().w(px(34.)).flex_none().pr_1p5().text_right().text_color(c(pal::FAINT)).child(old_s))
                                .child(div().w(px(34.)).flex_none().pr_2().text_right().text_color(c(pal::FAINT)).child(new_s))
                                .child(
                                    div()
                                        .w(px(14.))
                                        .flex_none()
                                        .text_color(if is_add {
                                            c(pal::GREEN)
                                        } else if is_del {
                                            c(pal::ROSE)
                                        } else {
                                            c(pal::FAINT)
                                        })
                                        .child(sig),
                                )
                                .child(styled_code(l))
                                .when_some(ln_opt, |el, ln| {
                                    el.on_click(cx.listener(move |this, _, window, cx| this.open_diff_comment(path_c.clone(), ln, window, cx)))
                                }),
                        );

                        if let Some(ln) = ln_opt {
                            for (ci, (cp, cl, body_txt)) in self.diff_draft_comments.iter().enumerate() {
                                if cp == &f.path && *cl == ln {
                                    lines_el = lines_el.child(
                                        h_flex()
                                            .mx_3()
                                            .my_1()
                                            .px_2p5()
                                            .py_1()
                                            .gap_2()
                                            .items_center()
                                            .rounded(px(6.))
                                            .bg(c(pal::AMBER_BG))
                                            .border_1()
                                            .border_color(c(pal::AMBER).opacity(0.4))
                                            .child(div().flex_1().text_xs().text_color(c(pal::TEXT)).child(body_txt.clone()))
                                            .child(
                                                div()
                                                    .id(("diff-c-rm", (pane_id as usize) * 1024 + ci))
                                                    .p_0p5()
                                                    .rounded(px(4.))
                                                    .cursor_pointer()
                                                    .text_color(c(pal::FAINT))
                                                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::ROSE)))
                                                    .child(Icon::new(IconName::Close).size_3())
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if ci < this.diff_draft_comments.len() {
                                                            this.diff_draft_comments.remove(ci);
                                                            cx.notify();
                                                        }
                                                    })),
                                            ),
                                    );
                                }
                            }
                        }

                        if is_commenting {
                            let b_c = bot.clone();
                            lines_el = lines_el.child(self.render_inline_comment_box(&b_c, cx));
                        }
                    }
                }

                if f.lines.len() > DIFF_FILE_LINES {
                    lines_el = lines_el
                        .child(div().px_3().py_1().text_color(c(pal::FAINT)).child(tf("… {n} more lines", &[("n", &(f.lines.len() - DIFF_FILE_LINES))])));
                }
                card = card.child(self.appear(&key, lines_el));
            }
            body = body.child(card);
        }

        v_flex()
            .size_full()
            .min_h_0()
            .child(subhead)
            .children(commit_list)
            .children(turn_list)
            .children(host_bar)
            .children(replica_bar)
            .children(ship_bar)
            .children(review_bar)
            .child(div().flex_1().min_h_0().child(div().child(body).overflow_y_scrollbar()))
            .into_any_element()
    }

    fn render_inline_comment_box(&self, target_bot: &str, cx: &mut Context<Self>) -> Div {
        let b_send = target_bot.to_string();
        v_flex()
            .mx_3()
            .my_1p5()
            .p_2()
            .gap_1p5()
            .rounded(px(8.))
            .bg(c(pal::SIDEBAR))
            .border_1()
            .border_color(c(pal::AMBER).opacity(0.6))
            .child(Input::new(&self.diff_comment_input).text_xs())
            .child(
                h_flex()
                    .gap_1p5()
                    .justify_end()
                    .child(button("dc-cancel", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                        this.diff_comment_target = None;
                        cx.notify();
                    })))
                    .child(button("dc-add", t("Add"), Kind::Quiet).on_click(cx.listener(|this, _, window, cx| {
                        this.commit_diff_comment_for(None, window, cx);
                    })))
                    .child(button("dc-send", t("Send to the bot"), Kind::Primary).on_click(cx.listener(move |this, _, window, cx| {
                        this.commit_diff_comment_for(Some(b_send.clone()), window, cx);
                    }))),
            )
    }

    pub(super) fn commit_diff_comment_for(&mut self, send_to_bot: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some((path, line)) = self.diff_comment_target.take() else { return };
        let body = self.diff_comment_input.read(cx).value().trim().to_string();
        if !body.is_empty() {
            self.diff_draft_comments.push((path, line, body));
        }
        self.diff_comment_input.update(cx, |s, cx| s.set_value("", window, cx));
        if let Some(bot) = send_to_bot {
            self.submit_diff_review(&bot, window, cx);
        }
        cx.notify();
    }

    pub(super) fn submit_diff_review(&mut self, bot_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.send_diff_comments_to(bot_id, cx);
        self.diff_review_note_input.update(cx, |s, cx| s.set_value("", window, cx));
    }

    pub(super) fn send_diff_comments_to(&mut self, bot_id: &str, cx: &mut Context<Self>) {
        if self.diff_draft_comments.is_empty() {
            return;
        }
        let summary_note = self.diff_review_note_input.read(cx).value().trim().to_string();
        let diff_files: Vec<crate::model::DiffFile> = self
            .tool_panes
            .iter()
            .find_map(|(&pid, tp)| match tp {
                ToolPane::Diff(t) => {
                    let owner = if pid == self.active_pane {
                        self.model.selected.as_deref()
                    } else {
                        self.extra_panes.get(&pid).and_then(|ep| ep.bot_id.as_deref())
                    };
                    (owner == Some(bot_id)).then(|| t.files.clone())
                }
                _ => None,
            })
            .unwrap_or_default();

        let mut msg = String::from("Please address these inline diff review comments:\n");
        if !summary_note.is_empty() {
            msg.push_str(&format!("\nOverall review note: {summary_note}\n\n"));
        }
        for (path, line, body) in self.diff_draft_comments.drain(..) {
            let code_snippet = diff_files
                .iter()
                .find(|f| f.path == path)
                .and_then(|f| diff::parse_unified(&f.lines).into_iter().find(|pl| pl.comment_line() == Some(line)).map(|pl| pl.text))
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            match code_snippet {
                Some(code) => msg.push_str(&format!("- `{path}:{line}` (`{code}`): {body}\n")),
                None => msg.push_str(&format!("- `{path}:{line}`: {body}\n")),
            }
        }
        self.send(TuiToDaemon::SendPrompt { bot_id: bot_id.to_string(), request_id: request_id(), content: msg });
        self.model.set_status(t("Sent the review comments to the bot").into());
        cx.notify();
    }

    fn render_files_tile(&self, pane_id: PaneId, bot_id: &str, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(ToolPane::Files(tile)) = self.tool_panes.get(&pane_id) else {
            return div().into_any_element();
        };
        let mono = cx.theme().mono_font_family.clone();
        let filter_q = tile.filter_input.read(cx).value().trim().to_ascii_lowercase();
        let filter_input = tile.filter_input.clone();
        let edit_input = tile.edit_input.clone();
        let editing = tile.editing;
        let md_preview = tile.md_preview;
        let raw_content = tile.raw_content.clone();
        let changed_only = tile.changed_only;
        let tree_open = tile.tree_open;
        let current_path = tile.current_path.clone();
        let is_md = current_path.as_deref().is_some_and(is_markdown_path);
        let sel_range = tile.sel_range;
        let code_list = tile.code_list.clone();
        let total_lines = tile.total_lines;
        let binary = tile.binary;
        let loading = tile.loading;
        let bot = bot_id.to_string();

        // リポジトリの変更ファイル状態マップ（パス -> "M"/"A"/"D"/"?"）
        let mut dirty_map: HashMap<String, String> = HashMap::new();
        if let Some(ws) = self.bot_ws(bot_id) {
            for r in &ws.repos {
                let prefix = if r.path == "." { String::new() } else { format!("{}/", r.path) };
                for fc in &r.files {
                    dirty_map.insert(format!("{prefix}{}", fc.path), fc.status.clone());
                }
            }
        }

        let mut all_paths: Vec<String> = self.model.files.get(bot_id).map(|(_, v)| v.clone()).unwrap_or_default();
        for dp in dirty_map.keys() {
            if !all_paths.contains(dp) {
                all_paths.push(dp.clone());
            }
        }
        all_paths.sort();

        let filtered: Vec<String> = all_paths
            .into_iter()
            .filter(|p| (!changed_only || dirty_map.contains_key(p)) && (filter_q.is_empty() || crate::keys::matches(p, &filter_q)))
            .take(400)
            .collect();

        let quote_label = match (&current_path, sel_range) {
            (Some(_), Some((s, e))) if s == e => tf("Quote L{s} in chat", &[("s", &s)]),
            (Some(_), Some((s, e))) => tf("Quote L{s}–L{e} in chat", &[("s", &s.min(e)), ("e", &s.max(e))]),
            _ => t("Quote file in chat").to_string(),
        };

        let md_toggle = (is_md && !editing && !binary).then(|| {
            let pill = |id: (&'static str, u64), label: &'static str, on: bool, preview: bool| {
                div()
                    .id(id)
                    .px_2()
                    .py_0p5()
                    .rounded(px(5.))
                    .text_xs()
                    .cursor_pointer()
                    .when(on, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(!on, |el| el.text_color(c(pal::FAINT)).hover(|s| s.text_color(c(pal::TEXT))))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(ToolPane::Files(t)) = this.tool_panes.get_mut(&pane_id) {
                            t.md_preview = preview;
                        }
                        cx.notify();
                    }))
            };
            h_flex()
                .p_0p5()
                .rounded(px(6.))
                .bg(c(pal::BG))
                .border_1()
                .border_color(c(pal::LINE))
                .child(pill(("ft-md-prev", pane_id), t("Preview"), md_preview, true))
                .child(pill(("ft-md-code", pane_id), t("Code"), !md_preview, false))
        });

        let b_ref = bot.clone();
        let subhead = h_flex()
            .h(px(38.))
            .px_3()
            .gap_2()
            .items_center()
            .bg(c(pal::SIDEBAR).opacity(0.45))
            .border_b_1()
            .border_color(c(pal::LINE))
            .child(
                div()
                    .id(("ft-toggle-tree", pane_id))
                    .p_1()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .when(tree_open, |el| el.bg(c(pal::LINE)).text_color(c(pal::TEXT)))
                    .when(!tree_open, |el| el.text_color(c(pal::FAINT)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                    .child(Icon::new(IconName::PanelLeft).size_3p5())
                    .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Files")).build(window, cx))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(ToolPane::Files(t)) = this.tool_panes.get_mut(&pane_id) {
                            t.tree_open = !t.tree_open;
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_family(mono.clone())
                    .text_xs()
                    .text_color(if current_path.is_some() { c(pal::TEXT) } else { c(pal::FAINT) })
                    .child(current_path.clone().unwrap_or_else(|| t("Select a file").to_string())),
            )
            .children(md_toggle)
            .when(total_lines > 0 && !binary && !editing, |el| {
                el.child(div().flex_none().text_xs().text_color(c(pal::FAINT)).child(tf("{n} lines", &[("n", &total_lines)])))
            })
            .when(current_path.is_some() && !binary && !editing, |el| {
                let text_init = raw_content.clone();
                el.child(button(SharedString::from(format!("ft-edit-{pane_id}")), t("Edit"), Kind::Quiet).on_click(cx.listener(move |this, _, window, cx| {
                    let input_opt = if let Some(ToolPane::Files(t)) = this.tool_panes.get_mut(&pane_id) {
                        t.editing = true;
                        Some(t.edit_input.clone())
                    } else {
                        None
                    };
                    if let Some(inp) = input_opt {
                        let init = text_init.clone();
                        inp.update(cx, |s, cx| {
                            s.set_value(init, window, cx);
                            s.focus(window, cx);
                        });
                    }
                    cx.notify();
                })))
            })
            .when(editing, |el| {
                el.child(button(SharedString::from(format!("ft-cancel-{pane_id}")), t("Cancel"), Kind::Quiet).on_click(cx.listener(move |this, _, _, cx| {
                    if let Some(ToolPane::Files(t)) = this.tool_panes.get_mut(&pane_id) {
                        t.editing = false;
                    }
                    cx.notify();
                })))
                .child(button(SharedString::from(format!("ft-save-{pane_id}")), t("Save"), Kind::Primary).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.save_files_tile_edit(pane_id, cx);
                    },
                )))
            })
            .when_some(current_path.clone().filter(|_| !editing), |el, path_q| {
                let b_q = bot.clone();
                el.child(button(SharedString::from(format!("ft-quote-{pane_id}")), quote_label, Kind::Primary).on_click(cx.listener(
                    move |this, _, window, cx| {
                        this.quote_file_to_chat(b_q.clone(), path_q.clone(), sel_range, pane_id, window, cx);
                    },
                )))
            })
            .when(!editing, |el| {
                el.child(
                    div()
                        .id(("ft-refresh", pane_id))
                        .p_1()
                        .rounded(px(6.))
                        .cursor_pointer()
                        .text_color(c(pal::FAINT))
                        .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                        .child(Icon::from(Ico::Refresh).size_3p5())
                        .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Refresh")).build(window, cx))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.send(TuiToDaemon::ListWorkspaceFiles { bot_id: b_ref.clone() });
                            let read_req = if let Some(ToolPane::Files(t)) = this.tool_panes.get_mut(&pane_id) {
                                t.current_path.clone().map(|p| {
                                    let rid = request_id();
                                    t.request_id = Some(rid.clone());
                                    t.loading = true;
                                    (rid, p)
                                })
                            } else {
                                None
                            };
                            if let Some((rid, p)) = read_req {
                                this.send(TuiToDaemon::ReadWorkspaceFile { bot_id: b_ref.clone(), request_id: rid, path: p });
                            }
                            cx.notify();
                        })),
                )
            });

        let tree_col = tree_open.then(|| {
            let rows = filtered.into_iter().enumerate().map(|(ix, p)| {
                let selected = current_path.as_deref() == Some(p.as_str());
                let st = dirty_map.get(&p).cloned();
                let st_col = match st.as_deref() {
                    Some("A") => c(pal::GREEN),
                    Some("D") => c(pal::ROSE),
                    Some("M") => c(pal::AMBER),
                    _ => c(pal::FAINT),
                };
                let (b_cl, p_cl) = (bot.clone(), p.clone());
                h_flex()
                    .id(("ft-row", (pane_id as usize) * 4096 + ix))
                    .h(px(26.))
                    .px_2p5()
                    .gap_1p5()
                    .items_center()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .when(selected, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(!selected, |el| el.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                    .child(div().flex_1().min_w_0().truncate().font_family(mono.clone()).text_xs().child(p))
                    .when_some(st, |el, s| el.child(div().flex_none().font_family(mono.clone()).text_xs().text_color(st_col).child(s)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let rid = request_id();
                        if let Some(ToolPane::Files(t)) = this.tool_panes.get_mut(&pane_id) {
                            t.editing = false;
                            t.md_preview = is_markdown_path(&p_cl);
                            t.current_path = Some(p_cl.clone());
                            t.request_id = Some(rid.clone());
                            t.loading = true;
                            t.sel_range = None;
                        }
                        this.send(TuiToDaemon::ReadWorkspaceFile { bot_id: b_cl.clone(), request_id: rid, path: p_cl.clone() });
                        cx.notify();
                    }))
            });

            v_flex()
                .w(px(216.))
                .h_full()
                .flex_none()
                .bg(c(pal::SIDEBAR).opacity(0.55))
                .border_r_1()
                .border_color(c(pal::LINE))
                .child(
                    h_flex()
                        .p_2()
                        .gap_1p5()
                        .items_center()
                        .border_b_1()
                        .border_color(c(pal::LINE))
                        .child(div().flex_1().min_w_0().child(Input::new(&filter_input).text_xs().appearance(false)))
                        .child(
                            div()
                                .id(("ft-changed", pane_id))
                                .px_1p5()
                                .py_0p5()
                                .rounded(px(5.))
                                .text_xs()
                                .cursor_pointer()
                                .when(changed_only, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::AMBER)))
                                .when(!changed_only, |el| el.text_color(c(pal::FAINT)).hover(|s| s.text_color(c(pal::TEXT))))
                                .child(t("Changed"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(ToolPane::Files(t)) = this.tool_panes.get_mut(&pane_id) {
                                        t.changed_only = !t.changed_only;
                                    }
                                    cx.notify();
                                })),
                        ),
                )
                .child(div().flex_1().min_h_0().child(v_flex().p_1p5().gap_0p5().children(rows).overflow_y_scrollbar()))
        });

        let code_body: AnyElement = if loading && tile.lines.is_empty() && !editing {
            div().p_4().text_sm().text_color(c(pal::MUTED)).child(t("Loading…")).into_any_element()
        } else if binary {
            div().p_4().text_sm().text_color(c(pal::MUTED)).child(t("Binary file")).into_any_element()
        } else if current_path.is_none() {
            div().p_4().text_sm().text_color(c(pal::MUTED)).child(t("Select a file")).into_any_element()
        } else if editing {
            div()
                .id(("ft-editor-wrap", pane_id))
                .size_full()
                .p_3()
                .bg(c(pal::BG))
                .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, _, cx| {
                    let k = &ev.keystroke;
                    if k.key == "s" && (k.modifiers.control || k.modifiers.platform) {
                        this.save_files_tile_edit(pane_id, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(Input::new(&edit_input).h_full().font_family(mono).text_xs().appearance(false))
                .into_any_element()
        } else if is_md && md_preview {
            div()
                .size_full()
                .child(
                    v_flex()
                        .px_8()
                        .py_6()
                        .w_full()
                        .min_w_0()
                        .items_center()
                        .child(div().w_full().max_w(px(740.)).min_w_0().text_color(c(pal::TEXT)).child(md(
                            format!("ft-md-doc-{pane_id}"),
                            &raw_content,
                            window,
                            cx,
                        )))
                        .overflow_y_scrollbar(),
                )
                .into_any_element()
        } else {
            let mono_row = mono.clone();
            list(
                code_list,
                cx.processor(move |this, ix: usize, _, cx| {
                    let Some(ToolPane::Files(t)) = this.tool_panes.get(&pane_id) else {
                        return div().into_any_element();
                    };
                    let ln = ix + 1;
                    let text = t.lines.get(ix).cloned().unwrap_or_default();
                    let in_sel = t.sel_range.is_some_and(|(s, e)| ln >= s.min(e) && ln <= s.max(e));
                    h_flex()
                        .id(("code-ln", (pane_id as usize) * 1_000_000 + ix))
                        .w_full()
                        .line_height(relative(1.65))
                        .font_family(mono_row.clone())
                        .text_xs()
                        .cursor_pointer()
                        .when(in_sel, |el| el.bg(gpui::white().opacity(0.08)).text_color(c(pal::TEXT)))
                        .when(!in_sel, |el| el.text_color(c(pal::TEXT).opacity(0.88)).hover(|s| s.bg(c(pal::HOVER))))
                        .child(div().w(px(3.)).flex_none().h_full().when(in_sel, |el| el.bg(c(pal::AMBER))))
                        .child(
                            div()
                                .w(px(46.))
                                .flex_none()
                                .pr_3()
                                .text_right()
                                .text_color(if in_sel { c(pal::AMBER) } else { c(pal::FAINT) })
                                .child(ln.to_string()),
                        )
                        .child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().child(if text.is_empty() { " ".into() } else { text }))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                if let Some(ToolPane::Files(ft)) = this.tool_panes.get_mut(&pane_id) {
                                    ft.sel_range = match (ft.sel_range, ev.modifiers.shift) {
                                        (Some((anchor, _)), true) => Some((anchor, ln)),
                                        (Some((s, e)), false) if s == ln && e == ln => None,
                                        _ => Some((ln, ln)),
                                    };
                                }
                                cx.notify();
                            }),
                        )
                        .into_any_element()
                }),
            )
            .size_full()
            .py_2()
            .into_any_element()
        };

        v_flex()
            .size_full()
            .min_h_0()
            .child(subhead)
            .child(h_flex().flex_1().min_h_0().w_full().children(tree_col).child(div().flex_1().min_w_0().h_full().child(code_body)))
            .into_any_element()
    }

    fn render_terminal_tile(&mut self, pane_id: PaneId, bot_id: &str, _is_active: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let tabs: Vec<(String, bool)> = self.terms.iter().filter(|t| t.bot_id == bot_id).map(|t| (t.id.clone(), t.exited)).collect();
        let chosen_id = self
            .tool_panes
            .get(&pane_id)
            .and_then(|tp| match tp {
                ToolPane::Terminal(tt) => tt.active_term.clone(),
                _ => None,
            })
            .filter(|id| tabs.iter().any(|(tid, _)| tid == id))
            .or_else(|| self.term_tab.get(bot_id).cloned().filter(|id| tabs.iter().any(|(tid, _)| tid == id)))
            .or_else(|| tabs.first().map(|(id, _)| id.clone()));

        if let Some(ToolPane::Terminal(tt)) = self.tool_panes.get_mut(&pane_id) {
            tt.active_term = chosen_id.clone();
        }

        let scripts: Vec<botness_protocol::ProjectScript> = self.bot_ws(bot_id).map(|w| w.project_scripts.clone()).unwrap_or_default();
        let bot = bot_id.to_string();

        let Some(active_id) = chosen_id else {
            let b_spawn = bot.clone();
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap_3()
                .child(div().text_sm().text_color(c(pal::MUTED)).child(t("No active terminal")))
                .child(button(SharedString::from(format!("tt-open-{pane_id}")), t("New terminal"), Kind::Primary).on_click(cx.listener(
                    move |this, _, window, cx| {
                        let tid = this.spawn_bot_term(b_spawn.clone(), false, window, cx);
                        if let Some(ToolPane::Terminal(tt)) = this.tool_panes.get_mut(&pane_id) {
                            tt.active_term = Some(tid);
                        }
                    },
                )))
                .into_any_element();
        };

        let Some(tv_ix) = self.terms.iter().position(|t| t.id == active_id) else {
            return div().into_any_element();
        };
        let font_id = window.text_system().resolve_font(&font(mono.clone()));
        let cw = window.text_system().advance(font_id, px(TERM_FONT), 'm').map_or(7.8, |s| f32::from(s.width));
        let b = self.terms[tv_ix].bounds.get();
        let mut resize = None;
        if f32::from(b.size.width) > 0. && f32::from(b.size.height) > 0. {
            let cols = ((f32::from(b.size.width) - 2. * TERM_PAD) / cw).floor().max(2.) as u16;
            let rows = ((f32::from(b.size.height) - 2. * TERM_PAD) / TERM_LINE).floor().max(2.) as u16;
            if (cols, rows) != self.terms[tv_ix].size {
                self.terms[tv_ix].size = (cols, rows);
                self.terms[tv_ix].parser.set_size(rows, cols);
                resize = Some(TuiToDaemon::TermResize { term_id: active_id.clone(), cols, rows });
            }
        }
        {
            let cnt = self.terms[tv_ix].ime.read(cx).sent_counter.get();
            if cnt != self.terms[tv_ix].last_sent_counter {
                self.terms[tv_ix].last_sent_counter = cnt;
                self.terms[tv_ix].parser.set_scrollback(0);
            }
        }
        let (fg, bg) = (c(pal::TEXT), c(pal::SIDEBAR));
        let (raw_rows, cr, cc, app_cursor, bounds, focus, ime_entity, preedit, cursor_rect_cell, exited) = {
            let tv = &self.terms[tv_ix];
            let screen = tv.parser.screen();
            let (rows, cols) = screen.size();
            let (cr, cc) = screen.cursor_position();
            let ime_r = tv.ime.read(cx);
            let pre = ime_r.preedit.clone();
            let crect = ime_r.cursor_rect.clone();
            let show_cursor = tv.focus.is_focused(window) && !screen.hide_cursor() && screen.scrollback() == 0 && !tv.exited && pre.is_empty();
            let raw_rows: Vec<_> = (0..rows)
                .map(|r| {
                    let (text, runs) = crate::term::row(screen, r, cols, (show_cursor && r == cr).then_some(cc), fg, bg);
                    (r, text, runs)
                })
                .collect();
            (raw_rows, cr, cc, screen.application_cursor(), tv.bounds.clone(), tv.focus.clone(), tv.ime.clone(), pre, crect, tv.exited)
        };
        let lines: Vec<AnyElement> = raw_rows
            .into_iter()
            .map(|(r, text, runs)| Self::build_terminal_row_el(format!("tt-ln-{pane_id}-{active_id}-r{r}"), text, runs, Some(pane_id), &bot, cx))
            .collect();
        if let Some(m) = resize {
            self.send(m);
        }

        let b_new = bot.clone();
        let kill_active = active_id.clone();
        let weak = cx.entity().downgrade();
        let tab_bar = h_flex()
            .h(px(36.))
            .flex_none()
            .px_2p5()
            .gap_1()
            .items_center()
            .bg(bg)
            .border_b_1()
            .border_color(c(pal::LINE))
            .text_xs()
            .children(tabs.into_iter().enumerate().map(|(i, (tid, dead))| {
                let on = tid == active_id;
                let (pick, close_id, kill_id, b_cl) = (tid.clone(), tid.clone(), tid.clone(), bot.clone());
                let weak_menu = weak.clone();
                h_flex()
                    .id(SharedString::from(format!("tt-tab-{pane_id}-{tid}")))
                    .h(px(24.))
                    .pl_2()
                    .pr(px(if dead { 4. } else { 8. }))
                    .gap_1()
                    .items_center()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .when(dead, |el| el.opacity(0.55))
                    .when(on, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(!on, |el| el.text_color(c(pal::FAINT)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                    .child(Icon::new(IconName::SquareTerminal).size_3())
                    .child(tf("Terminal {n}", &[("n", &(i + 1))]))
                    .when(dead, |el| {
                        el.child(
                            div()
                                .id(SharedString::from(format!("tt-close-{pane_id}-{tid}")))
                                .p_0p5()
                                .rounded(px(4.))
                                .hover(|s| s.bg(c(pal::HOVER)))
                                .child(Icon::new(IconName::Close).size_3())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.kill_term(&close_id, window, cx);
                                })),
                        )
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(ToolPane::Terminal(tt)) = this.tool_panes.get_mut(&pane_id) {
                            tt.active_term = Some(pick.clone());
                        }
                        this.term_tab.insert(b_cl.clone(), pick.clone());
                        this.save_term_ui_state();
                        if let Some(t) = this.terms.iter().find(|t| t.id == pick) {
                            window.focus(&t.focus);
                        }
                        cx.notify();
                    }))
                    .context_menu(move |menu, _, _| {
                        let (w, tid_kill) = (weak_menu.clone(), kill_id.clone());
                        menu.item(PopupMenuItem::new(t("Kill terminal")).icon(Icon::from(Ico::Trash)).on_click(move |_, window, cx| {
                            let _ = w.update(cx, |this, cx| this.kill_term(&tid_kill, window, cx));
                        }))
                    })
            }))
            .child(
                div()
                    .id(("tt-new", pane_id))
                    .p_1()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .text_color(c(pal::FAINT))
                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                    .child(Icon::new(IconName::Plus).size_3p5())
                    .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("New terminal")).build(window, cx))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let tid = this.spawn_bot_term(b_new.clone(), false, window, cx);
                        if let Some(ToolPane::Terminal(tt)) = this.tool_panes.get_mut(&pane_id) {
                            tt.active_term = Some(tid);
                        }
                    })),
            )
            .child(div().flex_1())
            .children(scripts.into_iter().take(4).enumerate().map(|(si, sc)| {
                let tid_run = active_id.clone();
                let focus_run = focus.clone();
                let cmd_str = if sc.repo == "." { format!("{}\r", sc.cmd) } else { format!("(cd {} && {})\r", sc.repo, sc.cmd) };
                h_flex()
                    .id(("tt-script", (pane_id as usize) * 64 + si))
                    .h(px(22.))
                    .px_2()
                    .gap_1()
                    .items_center()
                    .rounded(px(5.))
                    .bg(c(pal::SURFACE))
                    .text_color(c(pal::MUTED))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal::LINE)).text_color(c(pal::TEXT)))
                    .child(Icon::from(Ico::Play).size_3())
                    .child(sc.name)
                    .on_click(cx.listener(move |this, _, window, _| {
                        window.focus(&focus_run);
                        this.term_send_id(&tid_run, cmd_str.as_bytes());
                    }))
            }))
            .child(
                div()
                    .id(("tt-kill", pane_id))
                    .p_1()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .text_color(c(pal::FAINT))
                    .hover(|s| s.bg(c(pal::DEL_BG)).text_color(c(pal::ROSE)))
                    .child(Icon::from(Ico::Trash).size_3p5())
                    .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Kill terminal")).build(window, cx))
                    .on_click(cx.listener(move |this, _, window, cx| this.kill_term(&kill_active, window, cx))),
            );

        let click_focus = focus.clone();
        let focus_for_ime = focus.clone();
        let ime_for_key = ime_entity.clone();
        let ime_for_paint = ime_entity;
        let key_tid = active_id.clone();
        let wheel_tid = active_id;
        let preedit_overlay = (!preedit.is_empty()).then(|| {
            div()
                .absolute()
                .left(px(TERM_PAD + cc as f32 * cw))
                .top(px(TERM_PAD + cr as f32 * TERM_LINE))
                .px_1()
                .bg(c(pal::SURFACE))
                .border_b_2()
                .border_color(c(pal::AMBER))
                .text_color(c(pal::TEXT))
                .whitespace_nowrap()
                .child(preedit)
        });

        v_flex()
            .size_full()
            .min_h_0()
            .bg(bg)
            .child(tab_bar)
            .child(
                div()
                    .id(("terminal-tile", pane_id))
                    .key_context("Terminal")
                    .track_focus(&focus)
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .p(px(TERM_PAD))
                    .overflow_hidden()
                    .bg(bg)
                    .font_family(mono)
                    .text_size(px(TERM_FONT))
                    .line_height(px(TERM_LINE))
                    .text_color(fg)
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            this.activate_pane(pane_id, false, window, cx);
                            window.focus(&click_focus);
                        }),
                    )
                    .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
                        if ime_for_key.read(cx).has_preedit() {
                            return;
                        }
                        let k = &ev.keystroke;
                        if k.key == "`" && (k.modifiers.control || k.modifiers.platform) {
                            return;
                        }
                        if k.key == "v" && ((k.modifiers.control && k.modifiers.shift) || k.modifiers.platform) {
                            if let Some(s) = cx.read_from_clipboard().and_then(|c| c.text()) {
                                this.term_send_id(&key_tid, s.as_bytes());
                            }
                            window.prevent_default();
                            cx.stop_propagation();
                        } else if let Some(b) = crate::term::non_text_key_bytes(k, app_cursor) {
                            this.term_send_id(&key_tid, &b);
                            window.prevent_default();
                            cx.stop_propagation();
                        }
                    }))
                    .on_scroll_wheel(cx.listener(move |this, ev: &ScrollWheelEvent, window, cx| {
                        if let Some(tv) = this.terms.iter_mut().find(|t| t.id == wheel_tid) {
                            let n = (f32::from(ev.delta.pixel_delta(window.line_height()).y) / TERM_LINE).round() as isize;
                            let cur = tv.parser.screen().scrollback() as isize;
                            tv.parser.set_scrollback((cur + n).max(0) as usize);
                            cx.notify();
                        }
                    }))
                    .children(lines)
                    .children(preedit_overlay)
                    .when(exited, |el| el.child(div().text_color(c(pal::FAINT)).child(t("[exited]"))))
                    .child(
                        canvas(
                            move |b, _, _| bounds.set(b),
                            move |b, _, window, cx| {
                                let caret = Bounds::new(
                                    b.origin + point(px(TERM_PAD + cc as f32 * cw), px(TERM_PAD + cr as f32 * TERM_LINE)),
                                    size(px(cw.max(8.)), px(TERM_LINE)),
                                );
                                cursor_rect_cell.set(caret);
                                window.handle_input(&focus_for_ime, ElementInputHandler::new(b, ime_for_paint.clone()), cx);
                            },
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn term_send_id(&mut self, term_id: &str, bytes: &[u8]) {
        use base64::Engine as _;
        if let Some(t) = self.terms.iter_mut().find(|t| t.id == term_id && !t.exited) {
            t.parser.set_scrollback(0);
            let msg = TuiToDaemon::TermInput { term_id: t.id.clone(), data: base64::engine::general_purpose::STANDARD.encode(bytes) };
            self.send(msg);
        }
    }

    /// ホストリポジトリ隔離接続 / 複数 Bot 並列競走（Fan-out）モーダルを開く
    pub(super) fn open_repo_modal(&mut self, race_tab: bool, prefill_prompt: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.send(TuiToDaemon::ListHostRepos);
        self.repo_modal.open = true;
        self.repo_modal.race_tab = race_tab;
        if let Some(cur_bot) = self.model.selected.clone() {
            if self.repo_modal.selected_repo.is_none() {
                self.repo_modal.selected_repo = self.bot_ws(&cur_bot).and_then(|w| w.repos.iter().find_map(|r| r.host_repo.clone()));
            }
            if self.repo_modal.selected_bots.is_empty() {
                let mut picks = vec![cur_bot.clone()];
                for b in &self.model.bots {
                    if b.bot_id != cur_bot && picks.len() < 3 {
                        picks.push(b.bot_id.clone());
                    }
                }
                self.repo_modal.selected_bots = picks;
            }
        }
        if let Some(p) = prefill_prompt.filter(|s| !s.is_empty()) {
            let inp = self.repo_modal.race_prompt_input.clone();
            inp.update(cx, |s, cx| set_text_end(s, p, window, cx));
        }
        let focus_inp = if race_tab { self.repo_modal.race_prompt_input.clone() } else { self.repo_modal.filter_input.clone() };
        focus_inp.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    pub(super) fn close_repo_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.repo_modal.open = false;
        self.focus_pane_target_safe(window, cx);
        cx.notify();
    }

    fn suggest_unique_bot_id(&self, base: &str) -> String {
        if !self.model.bots.iter().any(|b| b.bot_id == base) {
            return base.to_string();
        }
        for n in 2..100 {
            let cand = format!("{base}-{n}");
            if !self.model.bots.iter().any(|b| b.bot_id == cand) {
                return cand;
            }
        }
        format!("{base}-new")
    }

    pub(super) fn open_new_bot_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.adding_bot = false;
        self.new_bot_modal.open = true;
        self.new_bot_modal.replicas = 1;
        self.new_bot_modal.max_replicas = 1;
        let tpl = self.new_bot_modal.template;
        self.apply_new_bot_template_defaults(tpl, window, cx);
        let inp = self.new_bot_modal.id_input.clone();
        inp.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    pub(super) fn close_new_bot_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_bot_modal.open = false;
        self.focus_pane_target_safe(window, cx);
        cx.notify();
    }

    pub(super) fn apply_new_bot_template_defaults(&mut self, tpl_id: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.new_bot_modal.template = tpl_id;
        if let Some(&(_, base_id, title_key, _, _)) = BOT_TEMPLATES.iter().find(|t| t.0 == tpl_id) {
            let unique_id = self.suggest_unique_bot_id(base_id);
            let display_name = if unique_id == base_id {
                t(title_key).to_string()
            } else {
                format!("{} {}", t(title_key), unique_id.trim_start_matches(&format!("{base_id}-")))
            };
            let id_inp = self.new_bot_modal.id_input.clone();
            let name_inp = self.new_bot_modal.name_input.clone();
            id_inp.update(cx, |s, cx| set_text_end(s, unique_id, window, cx));
            name_inp.update(cx, |s, cx| set_text_end(s, display_name, window, cx));
        }
    }

    pub(super) fn submit_new_bot_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.new_bot_modal.id_input.read(cx).value().trim().to_string();
        if id.is_empty() {
            return;
        }
        let name = {
            let n = self.new_bot_modal.name_input.read(cx).value().trim().to_string();
            (!n.is_empty()).then_some(n)
        };
        let template = Some(self.new_bot_modal.template.to_string());
        let provider = self.new_bot_modal.provider.clone();
        let rep = self.new_bot_modal.replicas.clamp(1, 32);
        let max_rep = self.new_bot_modal.max_replicas.max(rep).clamp(rep, 32);
        self.creating = Some(id.clone());
        self.send(TuiToDaemon::CreateBot {
            bot_id: id,
            name,
            template,
            provider,
            replicas: Some(rep),
            max_replicas: Some(max_rep),
        });
        self.close_new_bot_modal(window, cx);
    }

    /// Orca Bots 流の「役割テンプレート付き新規 Bot 採用モーダル」を描画する
    pub(super) fn render_new_bot_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let cur_tpl = self.new_bot_modal.template;
        let enabled_provs: Vec<(Option<String>, String)> = std::iter::once((None, t("Default").to_string()))
            .chain(self.providers.items.iter().filter(|p| p.enabled).map(|p| (Some(p.id.clone()), p.display_name.clone())))
            .collect();
        let prov_pills = enabled_provs.into_iter().enumerate().map(|(ix, (pid, lbl))| {
            let on = self.new_bot_modal.provider == pid;
            div()
                .id(("nb-prov", ix))
                .px_2p5()
                .py_1()
                .rounded(px(6.))
                .text_xs()
                .cursor_pointer()
                .border_1()
                .when(on, |d| d.bg(c(pal::SURFACE)).border_color(c(pal::FAINT)).text_color(c(pal::TEXT)))
                .when(!on, |d| d.bg(c(pal::BG)).border_color(c(pal::LINE)).text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                .child(lbl)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.new_bot_modal.provider = pid.clone();
                    cx.notify();
                }))
        });

        let ready = !self.new_bot_modal.id_input.read(cx).value().trim().is_empty();

        let cards = v_flex().gap_1p5().children(BOT_TEMPLATES.chunks(2).enumerate().map(|(rix, pair)| {
            h_flex().id(("nb-row", rix)).gap_2().children(pair.iter().enumerate().map(|(cix, &(tid, _, title_k, desc_k, hex_col))| {
                let on = cur_tpl == tid;
                v_flex()
                    .id(("nb-tpl", rix * 4 + cix))
                    .flex_1()
                    .min_w_0()
                    .p_2p5()
                    .gap_1()
                    .rounded(px(9.))
                    .cursor_pointer()
                    .border_1()
                    .when(on, |d| d.bg(c(pal::SURFACE)).border_color(rgb(hex_col)))
                    .when(!on, |d| d.bg(c(pal::BG)).border_color(c(pal::LINE)).hover(|s| s.bg(c(pal::HOVER))))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(div().size(px(8.)).rounded_full().bg(rgb(hex_col)))
                            .child(div().flex_1().min_w_0().truncate().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::TEXT)).child(t(title_k)))
                            .when(on, |d| d.child(Icon::new(IconName::Check).size_3().text_color(rgb(hex_col)))),
                    )
                    .child(div().text_xs().line_height(relative(1.38)).text_color(c(pal::MUTED)).child(t(desc_k)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.apply_new_bot_template_defaults(tid, window, cx);
                        cx.notify();
                    }))
            }))
        }));

        deferred(
            div()
                .id("new-bot-modal-backdrop")
                .occlude()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .bg(gpui::black().opacity(0.48))
                .flex()
                .justify_center()
                .pt(px(68.))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.close_new_bot_modal(window, cx)))
                .on_action(cx.listener(|this, _: &Escape, window, cx| this.close_new_bot_modal(window, cx)))
                .child(
                    v_flex()
                        .id("new-bot-modal-card")
                        .occlude()
                        .w(px(610.))
                        .h_auto()
                        .rounded(px(14.))
                        .bg(c(pal::SIDEBAR))
                        .border_1()
                        .border_color(gpui::white().opacity(0.10))
                        .shadow_lg()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            h_flex()
                                .px_4()
                                .py_3()
                                .items_center()
                                .border_b_1()
                                .border_color(c(pal::LINE))
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::TEXT)).child(t("Hire a new bot")))
                                .child(div().flex_1())
                                .child(
                                    div()
                                        .id("nb-close-x")
                                        .p_1()
                                        .rounded(px(6.))
                                        .cursor_pointer()
                                        .text_color(c(pal::FAINT))
                                        .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                        .child(Icon::new(IconName::Close).size_3p5())
                                        .on_click(cx.listener(|this, _, window, cx| this.close_new_bot_modal(window, cx))),
                                ),
                        )
                        .child(
                            v_flex()
                                .p_4()
                                .gap_3()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c(pal::MUTED))
                                        .child(t("Pick a specialist role template (pre-configured SOUL.md & starter routines) or start blank.")),
                                )
                                .child(cards)
                                .child(
                                    v_flex()
                                        .gap_1()
                                        .child(div().text_xs().text_color(c(pal::FAINT)).child(t("Provider")))
                                        .child(h_flex().flex_wrap().gap_1p5().children(prov_pills)),
                                )
                                .child(
                                    h_flex()
                                        .gap_2p5()
                                        .pt_1()
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .gap_1()
                                                .child(div().text_xs().text_color(c(pal::FAINT)).child(t("Bot id")))
                                                .child(Input::new(&self.new_bot_modal.id_input).font_family(mono).text_xs()),
                                        )
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .gap_1()
                                                .child(div().text_xs().text_color(c(pal::FAINT)).child(t("Name")))
                                                .child(Input::new(&self.new_bot_modal.name_input).text_xs()),
                                        )
                                        .child(
                                            v_flex()
                                                .gap_1()
                                                .child(div().text_xs().text_color(c(pal::FAINT)).child(t("Replicas")))
                                                .child(
                                                    h_flex()
                                                        .h(px(28.))
                                                        .px_1()
                                                        .gap_1p5()
                                                        .items_center()
                                                        .rounded(px(6.))
                                                        .bg(c(pal::BG))
                                                        .border_1()
                                                        .border_color(c(pal::LINE))
                                                        .child(
                                                            div()
                                                                .id("nb-rep-dec")
                                                                .size(px(20.))
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .rounded(px(4.))
                                                                .cursor_pointer()
                                                                .text_color(c(pal::MUTED))
                                                                .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                                                .child(Icon::new(IconName::Minus).size_3())
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.new_bot_modal.replicas = this.new_bot_modal.replicas.saturating_sub(1).max(1);
                                                                    if this.new_bot_modal.max_replicas < this.new_bot_modal.replicas {
                                                                        this.new_bot_modal.max_replicas = this.new_bot_modal.replicas;
                                                                    }
                                                                    cx.notify();
                                                                })),
                                                        )
                                                        .child(div().min_w(px(18.)).text_center().text_xs().child(format!("{}", self.new_bot_modal.replicas)))
                                                        .child(
                                                            div()
                                                                .id("nb-rep-inc")
                                                                .size(px(20.))
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .rounded(px(4.))
                                                                .cursor_pointer()
                                                                .text_color(c(pal::MUTED))
                                                                .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                                                .child(Icon::new(IconName::Plus).size_3())
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.new_bot_modal.replicas = (this.new_bot_modal.replicas + 1).min(16);
                                                                    if this.new_bot_modal.max_replicas < this.new_bot_modal.replicas {
                                                                        this.new_bot_modal.max_replicas = this.new_bot_modal.replicas;
                                                                    }
                                                                    cx.notify();
                                                                })),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            v_flex()
                                                .gap_1()
                                                .child(div().text_xs().text_color(c(pal::FAINT)).child(t("Max replicas")))
                                                .child(
                                                    h_flex()
                                                        .h(px(28.))
                                                        .px_1()
                                                        .gap_1p5()
                                                        .items_center()
                                                        .rounded(px(6.))
                                                        .bg(c(pal::BG))
                                                        .border_1()
                                                        .border_color(c(pal::LINE))
                                                        .child(
                                                            div()
                                                                .id("nb-maxrep-dec")
                                                                .size(px(20.))
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .rounded(px(4.))
                                                                .cursor_pointer()
                                                                .text_color(c(pal::MUTED))
                                                                .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                                                .child(Icon::new(IconName::Minus).size_3())
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.new_bot_modal.max_replicas =
                                                                        this.new_bot_modal.max_replicas.saturating_sub(1).max(this.new_bot_modal.replicas);
                                                                    cx.notify();
                                                                })),
                                                        )
                                                        .child(
                                                            div().min_w(px(18.)).text_center().text_xs().child(format!("{}", self.new_bot_modal.max_replicas)),
                                                        )
                                                        .child(
                                                            div()
                                                                .id("nb-maxrep-inc")
                                                                .size(px(20.))
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .rounded(px(4.))
                                                                .cursor_pointer()
                                                                .text_color(c(pal::MUTED))
                                                                .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                                                .child(Icon::new(IconName::Plus).size_3())
                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                    this.new_bot_modal.max_replicas = (this.new_bot_modal.max_replicas + 1).min(32);
                                                                    cx.notify();
                                                                })),
                                                        ),
                                                ),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .pt_1()
                                        .gap_2()
                                        .justify_end()
                                        .child(
                                            button("nb-cancel", t("Cancel"), Kind::Quiet)
                                                .on_click(cx.listener(|this, _, window, cx| this.close_new_bot_modal(window, cx))),
                                        )
                                        .child(
                                            button("nb-create", t("Create bot"), Kind::Primary)
                                                .when(!ready, |el| el.opacity(0.4))
                                                .on_click(cx.listener(|this, _, window, cx| this.submit_new_bot_modal(window, cx))),
                                        ),
                                ),
                        ),
                )
                .into_any_element(),
        )
        .with_priority(3)
        .into_any_element()
    }

    pub(super) fn effective_replicas_of(&self, bot_or_base: &str) -> u32 {
        let base = self.bot_base_scope(bot_or_base);
        let actual_pods = self.model.bots.iter().filter(|b| b.bot_id == base || b.group == base).count() as u32;
        let reported = self
            .model
            .bots
            .iter()
            .find(|b| b.bot_id == base)
            .map(|b| b.replicas.max(1))
            .unwrap_or(1)
            .max(actual_pods)
            .max(1);
        self.pending_scale_out
            .get(&base)
            .filter(|(_, at)| at.elapsed() < Duration::from_secs(8))
            .map(|(target, _)| (*target).max(reported))
            .unwrap_or(reported)
    }

    pub(super) fn is_scaling_out(&self, bot_or_base: &str) -> bool {
        let base = self.bot_base_scope(bot_or_base);
        let actual_pods = self.model.bots.iter().filter(|b| b.bot_id == base || b.group == base).count() as u32;
        self.pending_scale_out
            .get(&base)
            .is_some_and(|(target, at)| at.elapsed() < Duration::from_secs(8) && actual_pods < *target)
    }

    pub(super) fn merge_replica_to_base(&mut self, replica_id: &str, repo: &str, retire_replica: bool, cx: &mut Context<Self>) {
        let base = self.bot_base_scope(replica_id);
        if base == replica_id {
            return;
        }
        if retire_replica {
            self.pending_merge_retire = Some((replica_id.to_string(), base.clone()));
            self.pending_scale_out.remove(&base);
        }
        self.send(TuiToDaemon::MergeReplicaToBase {
            replica_id: replica_id.to_string(),
            repo: repo.to_string(),
            retire_replica,
        });
        self.model.set_status(tf("Merging @{rep} into @{base}…", &[("rep", &replica_id), ("base", &base)]));
        cx.notify();
    }

    pub(super) fn scale_out_bot(&mut self, bot_or_base: &str, cx: &mut Context<Self>) {
        let base = self.bot_base_scope(bot_or_base);
        let cur = self.effective_replicas_of(&base);
        if cur >= 32 {
            return;
        }
        let next = (cur + 1).min(32);
        self.pending_scale_out.insert(base.clone(), (next, std::time::Instant::now()));
        self.collapsed_groups.remove(&base);
        self.send(TuiToDaemon::SetBotReplicas { bot_id: base.clone(), replicas: next, max_replicas: None });
        self.model.set_status(tf("Scaling {bot} to ×{n}…", &[("bot", &base), ("n", &next)]));
        cx.notify();
    }

    pub(super) fn open_remove_replicas_modal(&mut self, bot_or_base: &str, preselect_replica: Option<&str>, cx: &mut Context<Self>) {
        let base = self.bot_base_scope(bot_or_base);
        let members: Vec<String> = self
            .model
            .bots
            .iter()
            .filter(|b| b.bot_id == base || b.group == base)
            .map(|b| b.bot_id.clone())
            .collect();
        let secondaries: Vec<String> = members.iter().filter(|id| *id != &base).cloned().collect();
        if secondaries.is_empty() {
            return;
        }
        for id in &members {
            if self.bot_ws(id).is_none() {
                self.send(TuiToDaemon::GetWorkspace { bot_id: id.clone() });
            }
        }
        let mut checked = HashSet::new();
        if let Some(pre) = preselect_replica.filter(|p| *p != base && secondaries.iter().any(|s| s == p)) {
            checked.insert(pre.to_string());
        } else if secondaries.len() == 1 {
            checked.insert(secondaries[0].clone());
        }
        self.palette_open = false;
        self.new_bot_modal.open = false;
        self.repo_modal.open = false;
        self.remove_replicas_modal.open = true;
        self.remove_replicas_modal.base_id = base;
        self.remove_replicas_modal.checked = checked;
        self.remove_replicas_modal.delete_data = true;
        cx.notify();
    }

    pub(super) fn close_remove_replicas_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.remove_replicas_modal.open = false;
        self.remove_replicas_modal.checked.clear();
        self.focus_pane_target_safe(window, cx);
        cx.notify();
    }

    pub(super) fn submit_remove_replicas_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let base = self.remove_replicas_modal.base_id.clone();
        let mut replica_ids: Vec<String> = self.remove_replicas_modal.checked.iter().filter(|id| *id != &base).cloned().collect();
        replica_ids.sort();
        if replica_ids.is_empty() {
            return;
        }
        let delete_data = self.remove_replicas_modal.delete_data;
        self.remove_replicas_modal.open = false;
        self.remove_replicas_modal.checked.clear();
        self.pending_scale_out.remove(&base);

        // 削除対象のレプリカをアクティブペインで開いていた場合は親 Bot へ即座に切り替える
        if self.model.selected.as_ref().is_some_and(|sel| replica_ids.contains(sel)) {
            self.select_bot(base.clone(), window, cx);
        }
        let close_panes: Vec<PaneId> = self
            .extra_panes
            .iter()
            .filter_map(|(&pid, ep)| ep.bot_id.as_ref().filter(|id| replica_ids.contains(id)).map(|_| pid))
            .collect();
        for pid in close_panes {
            self.close_pane(pid, window, cx);
        }

        // Snapshot 到着を待たずサイドバーから 0ms で除外してグループ表示も即座に整える
        self.model.bots.retain(|b| !replica_ids.contains(&b.bot_id));
        let remaining = self.model.bots.iter().filter(|b| b.bot_id == base || b.group == base).count().max(1) as u32;
        for b in &mut self.model.bots {
            if b.bot_id == base || b.group == base {
                b.replicas = remaining;
                if remaining <= 1 {
                    b.group.clear();
                }
            }
        }

        let removed_count = replica_ids.len();
        self.send(TuiToDaemon::RemoveBotReplicas { bot_id: base.clone(), replica_ids, delete_data });
        self.model.set_status(tf("Removed {n} replica(s) from {bot}", &[("n", &removed_count), ("bot", &base)]));
        self.focus_pane_target_safe(window, cx);
        cx.notify();
    }

    pub(super) fn render_remove_replicas_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let base = self.remove_replicas_modal.base_id.clone();
        let mut members: Vec<&botness_protocol::BotSummary> =
            self.model.bots.iter().filter(|b| b.bot_id == base || b.group == base).collect();
        members.sort_by_key(|b| (b.bot_id != base, b.replica_index, b.bot_id.clone()));

        let display_name = members
            .iter()
            .find(|b| b.bot_id == base)
            .map(|b| b.name.clone())
            .unwrap_or_else(|| base.clone());
        let secondary_ids: Vec<String> = members.iter().filter(|b| b.bot_id != base).map(|b| b.bot_id.clone()).collect();
        let idle_secondary_ids: Vec<String> = members
            .iter()
            .filter(|b| b.bot_id != base && !matches!(b.status, BotStatus::Running | BotStatus::WaitingItem))
            .map(|b| b.bot_id.clone())
            .collect();
        let selected_count = self.remove_replicas_modal.checked.iter().filter(|id| secondary_ids.contains(id)).count();
        let has_running_selected = members
            .iter()
            .any(|b| b.status == BotStatus::Running && self.remove_replicas_modal.checked.contains(&b.bot_id));
        let delete_data = self.remove_replicas_modal.delete_data;

        let rows = members.iter().enumerate().map(|(ix, b)| {
            let is_primary = b.bot_id == base;
            let on = !is_primary && self.remove_replicas_modal.checked.contains(&b.bot_id);
            let ws = self.bot_ws(&b.bot_id);
            let repo_meta = ws.and_then(|w| w.repos.first()).map(|r| {
                let (added, removed) = r.files.iter().fold((0u64, 0u64), |(a, d), f| (a + f.added, d + f.removed));
                (r.path.clone(), r.branch.clone(), added, removed, r.base_ahead)
            });
            let can_merge_row = !is_primary && repo_meta.as_ref().is_some_and(|(_, _, a, d, ahead)| *a > 0 || *d > 0 || *ahead > 0);
            let merge_row_target = repo_meta.as_ref().map(|(rp, _, _, _, _)| (b.bot_id.clone(), rp.clone()));
            let rid_toggle = b.bot_id.clone();

            h_flex()
                .id(("rm-rep-row", ix))
                .px_3()
                .py_2p5()
                .gap_2p5()
                .items_center()
                .rounded(px(9.))
                .border_1()
                .when(is_primary, |d| d.bg(c(pal::BG).opacity(0.6)).border_color(c(pal::LINE)))
                .when(!is_primary && on, |d| d.cursor_pointer().bg(c(pal::ROSE).opacity(0.1)).border_color(c(pal::ROSE).opacity(0.45)))
                .when(!is_primary && !on, |d| d.cursor_pointer().bg(c(pal::BG)).border_color(c(pal::LINE)).hover(|s| s.bg(c(pal::HOVER))))
                .child(if is_primary {
                    div()
                        .size(px(16.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.))
                        .bg(c(pal::SURFACE))
                        .text_size(px(10.))
                        .text_color(c(pal::FAINT))
                        .child("1")
                        .into_any_element()
                } else {
                    div()
                        .size(px(16.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.))
                        .border_1()
                        .when(on, |d| {
                            d.bg(c(pal::ROSE).opacity(0.22))
                                .border_color(c(pal::ROSE))
                                .child(Icon::new(IconName::Check).size_3().text_color(c(pal::ROSE)))
                        })
                        .when(!on, |d| d.bg(c(pal::SIDEBAR)).border_color(c(pal::FAINT)))
                        .into_any_element()
                })
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .font_family(mono.clone())
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c(pal::TEXT))
                                        .child(format!("#{}  @{}", b.replica_index.max(1), b.bot_id)),
                                )
                                .when(is_primary, |d| {
                                    d.child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded(px(4.))
                                            .bg(c(pal::SURFACE))
                                            .text_size(px(10.))
                                            .text_color(c(pal::MUTED))
                                            .child(t("Primary (kept)")),
                                    )
                                }),
                        )
                        .child(match repo_meta {
                            Some((_, branch, added, removed, ahead)) => h_flex()
                                .gap_1p5()
                                .items_center()
                                .text_size(px(11.))
                                .child(Icon::from(Ico::GitBranch).size_3().text_color(c(pal::FAINT)))
                                .child(div().min_w_0().truncate().font_family(mono.clone()).text_color(c(pal::MUTED)).child(branch))
                                .when(added == 0 && removed == 0 && ahead > 0, |d| {
                                    d.child(div().font_family(mono.clone()).text_color(c(pal::GREEN)).child(format!("↑{ahead}")))
                                })
                                .when(added > 0 || removed > 0, |d| {
                                    d.child(div().font_family(mono.clone()).text_color(c(pal::GREEN)).child(format!("+{added}")))
                                        .child(div().font_family(mono.clone()).text_color(c(pal::ROSE)).child(format!("-{removed}")))
                                })
                                .when(added == 0 && removed == 0 && ahead == 0, |d| d.child(div().text_color(c(pal::FAINT)).child(t("clean"))))
                                .into_any_element(),
                            None => div().text_size(px(11.)).font_family(mono.clone()).text_color(c(pal::FAINT)).child(b.model_label()).into_any_element(),
                        }),
                )
                .when(can_merge_row, |d| {
                    if let Some((m_bid, m_repo)) = merge_row_target {
                        d.child(
                            div()
                                .id(("rm-rep-merge", ix))
                                .occlude()
                                .px_2()
                                .py_0p5()
                                .rounded(px(5.))
                                .bg(c(pal::SURFACE))
                                .border_1()
                                .border_color(c(pal::LINE))
                                .text_size(px(11.))
                                .cursor_pointer()
                                .text_color(c(pal::TEXT))
                                .hover(|s| s.bg(c(pal::HOVER)))
                                .child(t("Merge into #1"))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.merge_replica_to_base(&m_bid, &m_repo, false, cx);
                                })),
                        )
                    } else {
                        d
                    }
                })
                .child(
                    h_flex()
                        .flex_none()
                        .gap_1p5()
                        .items_center()
                        .child(status_dot(("rm-rep-dot", ix), b.status))
                        .child(
                            div()
                                .text_xs()
                                .text_color(if b.status == BotStatus::Running { c(pal::AMBER) } else { c(pal::MUTED) })
                                .child(status_word(b.status)),
                        ),
                )
                .when(!is_primary, |d| {
                    d.on_click(cx.listener(move |this, _, _, cx| {
                        if !this.remove_replicas_modal.checked.remove(&rid_toggle) {
                            this.remove_replicas_modal.checked.insert(rid_toggle.clone());
                        }
                        cx.notify();
                    }))
                })
        });

        let del_entire_base = base.clone();
        let submit_label: SharedString = if selected_count == 0 {
            t("Select replicas to remove").into()
        } else {
            tf("Remove {n} selected", &[("n", &selected_count)]).into()
        };

        deferred(
            div()
                .id("remove-replicas-backdrop")
                .occlude()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .bg(gpui::black().opacity(0.55))
                .flex()
                .justify_center()
                .pt(px(72.))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.close_remove_replicas_modal(window, cx)))
                .on_action(cx.listener(|this, _: &Escape, window, cx| this.close_remove_replicas_modal(window, cx)))
                .child(
                    v_flex()
                        .id("remove-replicas-card")
                        .occlude()
                        .w(px(540.))
                        .h_auto()
                        .rounded(px(14.))
                        .bg(c(pal::SIDEBAR))
                        .border_1()
                        .border_color(gpui::white().opacity(0.10))
                        .shadow_lg()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            h_flex()
                                .px_4()
                                .py_3()
                                .gap_2()
                                .items_center()
                                .border_b_1()
                                .border_color(c(pal::LINE))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c(pal::TEXT))
                                        .child(tf("Remove replicas of {name}", &[("name", &display_name)])),
                                )
                                .when(secondary_ids.len() >= 2 && !idle_secondary_ids.is_empty(), |d| {
                                    let idle_to_pick = idle_secondary_ids.clone();
                                    d.child(
                                        div()
                                            .id("rm-rep-select-idle")
                                            .px_2()
                                            .py_0p5()
                                            .rounded(px(5.))
                                            .bg(c(pal::BG))
                                            .border_1()
                                            .border_color(c(pal::LINE))
                                            .text_xs()
                                            .cursor_pointer()
                                            .text_color(c(pal::MUTED))
                                            .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                            .child(t("Select idle"))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                for id in &idle_to_pick {
                                                    this.remove_replicas_modal.checked.insert(id.clone());
                                                }
                                                cx.notify();
                                            })),
                                    )
                                })
                                .child(
                                    div()
                                        .id("rm-rep-close-x")
                                        .p_1()
                                        .rounded(px(6.))
                                        .cursor_pointer()
                                        .text_color(c(pal::FAINT))
                                        .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                        .child(Icon::new(IconName::Close).size_3p5())
                                        .on_click(cx.listener(|this, _, window, cx| this.close_remove_replicas_modal(window, cx))),
                                ),
                        )
                        .child(
                            v_flex()
                                .p_4()
                                .gap_3()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(c(pal::MUTED))
                                        .child(t("Select which worker replicas to remove. Unselected replicas continue running uninterrupted.")),
                                )
                                .child(div().max_h(px(280.)).child(v_flex().gap_1p5().children(rows)).overflow_y_scrollbar())
                                .when(has_running_selected, |d| {
                                    d.child(
                                        div()
                                            .px_3()
                                            .py_2()
                                            .rounded(px(8.))
                                            .bg(c(pal::AMBER_BG))
                                            .border_1()
                                            .border_color(c(pal::AMBER).opacity(0.45))
                                            .text_xs()
                                            .text_color(c(pal::AMBER))
                                            .child(t("A currently running replica is selected — removing it will interrupt its in-progress turn.")),
                                    )
                                })
                                .child(
                                    h_flex()
                                        .id("rm-rep-delete-data-tog")
                                        .px_3()
                                        .py_2()
                                        .gap_2p5()
                                        .items_start()
                                        .rounded(px(8.))
                                        .bg(c(pal::BG))
                                        .border_1()
                                        .border_color(c(pal::LINE))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(c(pal::HOVER)))
                                        .child(
                                            div()
                                                .mt(px(2.))
                                                .size(px(15.))
                                                .flex_none()
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .rounded(px(4.))
                                                .border_1()
                                                .when(delete_data, |d| {
                                                    d.bg(c(pal::TEXT).opacity(0.14))
                                                        .border_color(c(pal::TEXT))
                                                        .child(Icon::new(IconName::Check).size_3().text_color(c(pal::TEXT)))
                                                })
                                                .when(!delete_data, |d| d.bg(c(pal::SIDEBAR)).border_color(c(pal::FAINT))),
                                        )
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_weight(FontWeight::MEDIUM)
                                                        .text_color(c(pal::TEXT))
                                                        .child(t("Also delete workspace & conversation history (moves to ~/.botness/trash/)")),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(11.))
                                                        .text_color(c(pal::FAINT))
                                                        .child(t("Uncheck to stop only the replica container and keep its files for future scale-out.")),
                                                ),
                                        )
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.remove_replicas_modal.delete_data = !this.remove_replicas_modal.delete_data;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    h_flex()
                                        .pt_1()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            div()
                                                .id("rm-rep-del-bot")
                                                .text_xs()
                                                .cursor_pointer()
                                                .text_color(c(pal::FAINT))
                                                .hover(|s| s.text_color(c(pal::ROSE)))
                                                .child(t("Delete entire bot…"))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.close_remove_replicas_modal(window, cx);
                                                    this.open_app_settings(Some(0), cx);
                                                    this.confirm_delete = Some(del_entire_base.clone());
                                                    cx.notify();
                                                })),
                                        )
                                        .child(div().flex_1())
                                        .child(
                                            button("rm-rep-cancel", t("Cancel"), Kind::Quiet)
                                                .on_click(cx.listener(|this, _, window, cx| this.close_remove_replicas_modal(window, cx))),
                                        )
                                        .child(
                                            button("rm-rep-submit", submit_label, Kind::Danger)
                                                .when(selected_count == 0, |el| el.opacity(0.4))
                                                .on_click(cx.listener(|this, _, window, cx| this.submit_remove_replicas_modal(window, cx))),
                                        ),
                                ),
                        ),
                )
                .into_any_element(),
        )
        .with_priority(3)
        .into_any_element()
    }

    pub(super) fn focus_pane_target_safe(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.tool_panes.contains_key(&self.active_pane) {
            self.prompt.update(cx, |s, cx| s.focus(window, cx));
        } else {
            window.focus(&self.focus);
        }
    }

    pub(super) fn submit_import_host_repo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bot_id) = self.model.selected.clone() else { return };
        let typed = self.repo_modal.filter_input.read(cx).value().trim().to_string();
        let host_path = if typed.starts_with('/') || typed.starts_with("~/") {
            if let Some(rest) = typed.strip_prefix("~/") {
                std::env::var("HOME").map(|h| format!("{h}/{rest}")).unwrap_or(typed)
            } else {
                typed
            }
        } else if let Some(sel) = self.repo_modal.selected_repo.clone() {
            sel
        } else {
            return;
        };
        let branch = {
            let b = self.repo_modal.branch_input.read(cx).value().trim().to_string();
            (!b.is_empty()).then_some(b)
        };
        self.send(TuiToDaemon::ImportHostRepo { bot_id, host_path, branch, dest_name: None });
        self.repo_modal.branch_input.update(cx, |s, cx| s.set_value("", window, cx));
        self.close_repo_modal(window, cx);
    }

    pub(super) fn submit_parallel_race(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = self.repo_modal.race_prompt_input.read(cx).value().trim().to_string();
        if prompt.is_empty() || self.repo_modal.selected_bots.is_empty() {
            return;
        }
        let bots = self.repo_modal.selected_bots.clone();
        let host_repo = self.repo_modal.selected_repo.clone();
        self.send(TuiToDaemon::FanoutPrompt { bots, host_repo, prompt });
        self.repo_modal.race_prompt_input.update(cx, |s, cx| s.set_value("", window, cx));
        self.close_repo_modal(window, cx);
    }

    /// 並列競走（Fan-out）開始時、対象 Bot 群をスプリットビューへ横に並べて一望できるようにする
    pub(super) fn tile_bots_for_race(&mut self, bots: &[String], window: &mut Window, cx: &mut Context<Self>) {
        if bots.is_empty() {
            return;
        }
        self.clear_overlay_pages();
        if self.pane_of_bot(&bots[0]).is_none() {
            if let Some(chat_pid) = self.first_chat_pane() {
                self.activate_pane(chat_pid, false, window, cx);
                self.select_bot(bots[0].clone(), window, cx);
            } else {
                self.tool_panes.remove(&self.active_pane);
                self.select_bot(bots[0].clone(), window, cx);
            }
        }
        for bid in &bots[1..] {
            if self.pane_of_bot(bid).is_none() {
                self.split_pane(self.active_pane, SplitAxis::Horizontal, Some(bid.clone()), window, cx);
            }
        }
        cx.notify();
    }

    /// ホストリポジトリ隔離接続 & 複数 Bot 並列競走（Fan-out）モーダルを描画する
    pub(super) fn render_repo_modal(&self, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let race_tab = self.repo_modal.race_tab;
        let q = self.repo_modal.filter_input.read(cx).value().trim().to_string();
        let selected_repo = self.repo_modal.selected_repo.clone();
        let selected_bots = self.repo_modal.selected_bots.clone();
        let race_ready = !self.repo_modal.race_prompt_input.read(cx).value().trim().is_empty() && !selected_bots.is_empty();
        let connect_ready = selected_repo.is_some() || q.starts_with('/') || q.starts_with("~/");

        let filtered_repos: Vec<botness_protocol::HostRepoSummary> = self
            .repo_modal
            .host_repos
            .iter()
            .filter(|r| q.is_empty() || q.starts_with('/') || q.starts_with("~/") || crate::keys::matches(&format!("{} {}", r.name, r.path), &q))
            .take(80)
            .cloned()
            .collect();

        let tab_btn = |id: &'static str, label: &'static str, active: bool, to_race: bool| {
            div()
                .id(id)
                .px_3()
                .py_1()
                .rounded(px(6.))
                .text_xs()
                .cursor_pointer()
                .when(active, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)).font_weight(FontWeight::SEMIBOLD))
                .when(!active, |el| el.text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                .child(label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.repo_modal.race_tab = to_race;
                    let inp = if to_race { this.repo_modal.race_prompt_input.clone() } else { this.repo_modal.filter_input.clone() };
                    inp.update(cx, |s, cx| s.focus(window, cx));
                    cx.notify();
                }))
        };

        let repo_list = v_flex()
            .max_h(px(if race_tab { 150. } else { 240. }))
            .gap_0p5()
            .when(race_tab, |el| {
                let none_on = selected_repo.is_none();
                el.child(
                    h_flex()
                        .id("rm-repo-none")
                        .h(px(30.))
                        .px_2p5()
                        .gap_2()
                        .rounded(px(6.))
                        .items_center()
                        .cursor_pointer()
                        .text_xs()
                        .when(none_on, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                        .when(!none_on, |d| d.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER))))
                        .child(t("Current workspace (no new repo clone)"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.repo_modal.selected_repo = None;
                            cx.notify();
                        })),
                )
            })
            .children(filtered_repos.into_iter().enumerate().map(|(ix, r)| {
                let on = selected_repo.as_deref() == Some(r.path.as_str());
                let p_pick = r.path.clone();
                h_flex()
                    .id(("rm-repo", ix))
                    .h(px(30.))
                    .px_2p5()
                    .gap_2()
                    .rounded(px(6.))
                    .items_center()
                    .cursor_pointer()
                    .text_xs()
                    .when(on, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(!on, |d| d.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                    .child(Icon::from(Ico::FolderOpen).size_3p5().text_color(if on { c(pal::AMBER) } else { c(pal::FAINT) }))
                    .child(div().flex_1().min_w_0().truncate().font_family(mono.clone()).child(r.name))
                    .child(div().flex_none().font_family(mono.clone()).text_color(c(pal::FAINT)).child(r.branch))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.repo_modal.selected_repo = Some(p_pick.clone());
                        cx.notify();
                    }))
            }))
            .overflow_y_scrollbar();

        let body: AnyElement = if !race_tab {
            v_flex()
                .p_3p5()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(c(pal::MUTED))
                        .child(t("Clone a host Git repository into an isolated container branch. Host .git stays untouched until you sync or merge back.")),
                )
                .child(Input::new(&self.repo_modal.filter_input).text_xs())
                .child(div().p_1().rounded(px(8.)).bg(c(pal::BG)).border_1().border_color(c(pal::LINE)).child(repo_list))
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().flex_1().child(Input::new(&self.repo_modal.branch_input).text_xs()))
                        .child(button("rm-cancel", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, window, cx| this.close_repo_modal(window, cx))))
                        .child(
                            button("rm-connect", t("Connect & isolate"), Kind::Primary)
                                .when(!connect_ready, |el| el.opacity(0.4))
                                .on_click(cx.listener(|this, _, window, cx| this.submit_import_host_repo(window, cx))),
                        ),
                )
                .into_any_element()
        } else {
            let bot_chips = h_flex().flex_wrap().gap_1p5().children(self.model.bots.iter().enumerate().map(|(ix, b)| {
                let on = selected_bots.contains(&b.bot_id);
                let bid = b.bot_id.clone();
                h_flex()
                    .id(("rm-bot", ix))
                    .h(px(28.))
                    .px_2p5()
                    .gap_1p5()
                    .rounded(px(7.))
                    .items_center()
                    .cursor_pointer()
                    .text_xs()
                    .border_1()
                    .when(on, |d| d.bg(c(pal::SURFACE)).border_color(c(pal::TEXT).opacity(0.35)).text_color(c(pal::TEXT)))
                    .when(!on, |d| d.bg(c(pal::BG)).border_color(c(pal::LINE)).text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                    .child(avatar(bot_color(&b.bot_id, b.color.as_deref()), b.icon.as_deref(), &b.name, 16.))
                    .child(b.name.clone())
                    .when(on, |d| d.child(Icon::new(IconName::Check).size_3().text_color(c(pal::GREEN))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(pos) = this.repo_modal.selected_bots.iter().position(|x| x == &bid) {
                            this.repo_modal.selected_bots.remove(pos);
                        } else {
                            this.repo_modal.selected_bots.push(bid.clone());
                        }
                        cx.notify();
                    }))
            }));

            v_flex()
                .p_3p5()
                .gap_3()
                .child(
                    div()
                        .text_xs()
                        .text_color(c(pal::MUTED))
                        .child(t("Fan out one prompt across multiple bots in parallel, tile them side by side, and merge the best result.")),
                )
                .child(bot_chips)
                .child(Input::new(&self.repo_modal.filter_input).text_xs())
                .child(div().p_1().rounded(px(8.)).bg(c(pal::BG)).border_1().border_color(c(pal::LINE)).child(repo_list))
                .child(
                    div()
                        .h(px(88.))
                        .p_2()
                        .rounded(px(8.))
                        .bg(c(pal::BG))
                        .border_1()
                        .border_color(c(pal::LINE))
                        .child(Input::new(&self.repo_modal.race_prompt_input).h_full().text_xs().appearance(false)),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .justify_end()
                        .child(button("rm-rcancel", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, window, cx| this.close_repo_modal(window, cx))))
                        .child(
                            button("rm-rgo", t("Start parallel race"), Kind::Primary)
                                .when(!race_ready, |el| el.opacity(0.4))
                                .on_click(cx.listener(|this, _, window, cx| this.submit_parallel_race(window, cx))),
                        ),
                )
                .into_any_element()
        };

        deferred(
            div()
                .id("repo-modal-backdrop")
                .occlude()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .bg(gpui::black().opacity(0.48))
                .flex()
                .justify_center()
                .pt(px(68.))
                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.close_repo_modal(window, cx)))
                .on_action(cx.listener(|this, _: &Escape, window, cx| this.close_repo_modal(window, cx)))
                .child(
                    v_flex()
                        .id("repo-modal-card")
                        .occlude()
                        .w(px(580.))
                        .h_auto()
                        .max_h(px(560.))
                        .rounded(px(14.))
                        .bg(c(pal::SIDEBAR))
                        .border_1()
                        .border_color(gpui::white().opacity(0.10))
                        .shadow_lg()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            h_flex()
                                .px_3p5()
                                .py_2p5()
                                .gap_2()
                                .items_center()
                                .border_b_1()
                                .border_color(c(pal::LINE))
                                .child(
                                    h_flex()
                                        .p_0p5()
                                        .gap_0p5()
                                        .rounded(px(7.))
                                        .bg(c(pal::BG))
                                        .border_1()
                                        .border_color(c(pal::LINE))
                                        .child(tab_btn("rm-tab-repo", t("Connect repository"), !race_tab, false))
                                        .child(tab_btn("rm-tab-race", t("Parallel race"), race_tab, true)),
                                )
                                .child(div().flex_1())
                                .child(
                                    div()
                                        .id("rm-close-x")
                                        .p_1()
                                        .rounded(px(6.))
                                        .cursor_pointer()
                                        .text_color(c(pal::FAINT))
                                        .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                        .child(Icon::new(IconName::Close).size_3p5())
                                        .on_click(cx.listener(|this, _, window, cx| this.close_repo_modal(window, cx))),
                                ),
                        )
                        .child(body),
                )
                .into_any_element(),
        )
        .with_priority(3)
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{format_file_quote, is_markdown_path, AdeToolSpec, DiffScope};

    #[test]
    fn diff_scope_and_tool_spec_roundtrip_cleanly() {
        for sc in [DiffScope::Working, DiffScope::Base("origin/main".into()), DiffScope::Commit("abc1234".into()), DiffScope::Checkpoint("cp-42".into())] {
            assert_eq!(DiffScope::from_wire(&sc.to_wire()), sc);
        }
        assert!(is_markdown_path("docs/PLAN.md"));
        assert!(!is_markdown_path("src/main.rs"));
        for spec in [
            AdeToolSpec::Diff { repo: "proj".into(), scope: DiffScope::Base("main".into()) },
            AdeToolSpec::Files { path: Some("src/lib.rs".into()) },
            AdeToolSpec::Terminal,
        ] {
            assert_eq!(AdeToolSpec::from_value(&spec.to_value()).unwrap(), spec);
        }
    }

    #[test]
    fn format_file_quote_handles_whole_file_single_line_and_range() {
        assert_eq!(format_file_quote("src/app.rs", None), "@src/app.rs ");
        assert_eq!(format_file_quote("src/app.rs", Some((42, 42))), "@src/app.rs:42 ");
        assert_eq!(format_file_quote("src/app.rs", Some((30, 12))), "@src/app.rs:12-30 ");
    }
}
