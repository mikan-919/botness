//! ratatui 製 TUI（仕様 9 章）。左: Bot と shared task、中央: タイムライン、右: 受信箱、下: 入力。

use anyhow::Result;
use botness_client::{entry_lines, item_detail, parse_diff, request_id, short, Client, DiffLine};
use botness_protocol::{BotItemSummary, BotStatus, BotSummary, DaemonToTui, DiffLineComment, ItemDecision, SharedTaskSummary, TimelineEntry, TuiToDaemon};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap};
use ratatui::Frame;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Bots,
    Items,
    Input,
}

#[derive(Debug, Clone, PartialEq)]
pub enum InputMode {
    Prompt,
    Reply(String),
    Deny(String),
    Edit(String),
    Comment { path: String, line: usize },
    ChangesSummary,
}

pub struct Review {
    pub item_id: String,
    pub lines: Vec<DiffLine>,
    pub cursor: usize,
    pub comments: Vec<DiffLineComment>,
}

pub struct App {
    pub bots: Vec<BotSummary>,
    pub items: Vec<BotItemSummary>,
    pub tasks: Vec<SharedTaskSummary>,
    pub sel_bot: usize,
    pub sel_item: usize,
    pub focus: Focus,
    pub mode: InputMode,
    pub input: String,
    pub timelines: HashMap<String, Vec<TimelineEntry>>,
    pub live: HashMap<String, String>,
    pub status: String,
    pub scroll: u16,
    pub review: Option<Review>,
    pub dirty: Vec<String>,
    pub quit: bool,
}

impl App {
    pub fn new() -> App {
        App {
            bots: vec![],
            items: vec![],
            tasks: vec![],
            sel_bot: 0,
            sel_item: 0,
            focus: Focus::Bots,
            mode: InputMode::Prompt,
            input: String::new(),
            timelines: HashMap::new(),
            live: HashMap::new(),
            status: "Tab: focus  Enter: write  a/d/r/e/x: approve/deny/reply/edit/dismiss  v: review diff  s/S/R/c: start/stop/reload/cancel  q: quit".into(),
            scroll: 0,
            review: None,
            dirty: vec![],
            quit: false,
        }
    }

    pub fn bot_id(&self) -> Option<String> {
        self.bots.get(self.sel_bot).map(|b| b.bot_id.clone())
    }

    fn item(&self) -> Option<&BotItemSummary> {
        self.items.get(self.sel_item)
    }

    /// daemon からのイベントを反映する。戻り値は追加で送る要求
    pub fn on_event(&mut self, ev: DaemonToTui) -> Vec<TuiToDaemon> {
        let mut out = vec![];
        match ev {
            DaemonToTui::Snapshot { bots, open_items, shared_tasks } => {
                let first = self.bots.is_empty();
                self.bots = bots;
                self.items = open_items;
                self.tasks = shared_tasks;
                self.sel_bot = self.sel_bot.min(self.bots.len().saturating_sub(1));
                self.sel_item = self.sel_item.min(self.items.len().saturating_sub(1));
                if first {
                    out.extend(self.bot_id().map(|b| timeline_req(&b)));
                }
            }
            DaemonToTui::BotTimeline { bot_id, entries } => {
                let tl = self.timelines.entry(bot_id.clone()).or_default();
                for e in entries {
                    if e.role == "assistant" {
                        self.live.remove(&bot_id);
                    }
                    match tl.iter_mut().find(|x| x.seq == e.seq) {
                        Some(x) => *x = e,
                        None => tl.push(e),
                    }
                }
                tl.sort_by_key(|e| e.seq);
            }
            DaemonToTui::BotStatusChanged { bot_id, status } => {
                if let Some(b) = self.bots.iter_mut().find(|b| b.bot_id == bot_id) {
                    b.status = status;
                }
                if status != BotStatus::Running {
                    self.live.remove(&bot_id);
                }
            }
            DaemonToTui::StreamDelta { bot_id, chunk, .. } => self.live.entry(bot_id).or_default().push_str(&chunk),
            DaemonToTui::ItemCreated { item } => {
                if let Some(b) = self.bots.iter_mut().find(|b| b.bot_id == item.bot_id && item.blocks_bot) {
                    b.open_blocking_items += 1;
                }
                self.status = format!("new {} from {}: {}", item.kind, item.bot_id, item.title);
                self.items.push(item);
            }
            DaemonToTui::ItemResolved { item_id, status } => {
                self.items.retain(|i| i.item_id != item_id);
                self.sel_item = self.sel_item.min(self.items.len().saturating_sub(1));
                self.status = format!("{item_id} {status}");
            }
            DaemonToTui::ContextSuperseded { bot_id, .. } => {
                if !self.dirty.contains(&bot_id) {
                    self.dirty.push(bot_id);
                }
            }
            DaemonToTui::SharedContextAppended { author_bot, kind, content, .. } => {
                self.status = format!("shared {kind} by @{author_bot}: {}", short(&content, 100));
            }
            DaemonToTui::Error { message, .. } => self.status = format!("error: {message}"),
            DaemonToTui::DevicePaired { device } => self.status = format!("paired a new device: {}", device.name),
            DaemonToTui::PairLink { .. }
            | DaemonToTui::Devices { .. }
            | DaemonToTui::DaemonInfo { .. }
            | DaemonToTui::Models { .. }
            | DaemonToTui::Queue { .. }
            | DaemonToTui::TermOutput { .. }
            | DaemonToTui::TermExit { .. }
            | DaemonToTui::TermSessions { .. }
            | DaemonToTui::PushKey { .. }
            | DaemonToTui::Activity { .. }
            | DaemonToTui::Checkpoints { .. }
            | DaemonToTui::Rewound { .. }
            | DaemonToTui::Found { .. }
            | DaemonToTui::MessageImages { .. }
            | DaemonToTui::Providers { .. }
            | DaemonToTui::McpServers { .. }
            | DaemonToTui::Skills { .. }
            | DaemonToTui::Webhooks { .. }
            | DaemonToTui::Health { .. } => {}
            DaemonToTui::BotConfig { .. }
            | DaemonToTui::Secrets { .. }
            | DaemonToTui::GlobalConfig { .. }
            | DaemonToTui::WorkspaceFiles { .. }
            | DaemonToTui::Workspace { .. }
            | DaemonToTui::RepoDiff { .. }
            | DaemonToTui::WorkspaceFile { .. }
            | DaemonToTui::GitActionDone { .. }
            | DaemonToTui::HostRepos { .. }
            | DaemonToTui::FanoutStarted { .. }
            | DaemonToTui::BotFiles { .. }
            | DaemonToTui::PullRequestReady { .. }
            | DaemonToTui::SharedTaskDetail { .. }
            | DaemonToTui::ItemImages { .. }
            | DaemonToTui::Attached { .. } => {}
            DaemonToTui::Usage { .. } => {}
        }
        out
    }

    pub fn on_key(&mut self, k: KeyEvent) -> Vec<TuiToDaemon> {
        if k.kind != KeyEventKind::Press {
            return vec![];
        }
        if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
            self.quit = true;
            return vec![];
        }
        if self.focus == Focus::Input {
            return self.on_input_key(k);
        }
        if self.review.is_some() {
            return self.on_review_key(k);
        }
        let bot = self.bot_id();
        match (self.focus, k.code) {
            (_, KeyCode::Char('q')) => self.quit = true,
            (_, KeyCode::Tab) => self.focus = if self.focus == Focus::Bots { Focus::Items } else { Focus::Bots },
            (_, KeyCode::Enter) | (_, KeyCode::Char('i')) => {
                self.focus = Focus::Input;
                self.mode = InputMode::Prompt;
            }
            (_, KeyCode::PageUp) => self.scroll = self.scroll.saturating_add(10),
            (_, KeyCode::PageDown) => self.scroll = self.scroll.saturating_sub(10),
            (Focus::Bots, KeyCode::Down | KeyCode::Char('j')) if self.sel_bot + 1 < self.bots.len() => {
                self.sel_bot += 1;
                self.scroll = 0;
                return self.bot_id().map(|b| timeline_req(&b)).into_iter().collect();
            }
            (Focus::Bots, KeyCode::Up | KeyCode::Char('k')) if self.sel_bot > 0 => {
                self.sel_bot -= 1;
                self.scroll = 0;
                return self.bot_id().map(|b| timeline_req(&b)).into_iter().collect();
            }
            (Focus::Bots, KeyCode::Char('s')) => return bot.map(|b| TuiToDaemon::StartBot { bot_id: b }).into_iter().collect(),
            (Focus::Bots, KeyCode::Char('S')) => return bot.map(|b| TuiToDaemon::StopBot { bot_id: b }).into_iter().collect(),
            (Focus::Bots, KeyCode::Char('R')) => return bot.map(|b| TuiToDaemon::ReloadBot { bot_id: b }).into_iter().collect(),
            (Focus::Bots, KeyCode::Char('c')) => return bot.map(|b| TuiToDaemon::CancelBot { bot_id: b }).into_iter().collect(),
            (Focus::Items, KeyCode::Down | KeyCode::Char('j')) if self.sel_item + 1 < self.items.len() => self.sel_item += 1,
            (Focus::Items, KeyCode::Up | KeyCode::Char('k')) if self.sel_item > 0 => self.sel_item -= 1,
            (Focus::Items, KeyCode::Char('a')) => return self.resolve(ItemDecision::Approve),
            (Focus::Items, KeyCode::Char('x')) => return self.resolve(ItemDecision::Dismiss),
            (Focus::Items, KeyCode::Char('d')) => self.start_input(InputMode::Deny, String::new()),
            (Focus::Items, KeyCode::Char('r')) => self.start_input(InputMode::Reply, String::new()),
            (Focus::Items, KeyCode::Char('e')) => {
                let args = self.item().map(|i| i.payload_json["args"].to_string()).unwrap_or_default();
                self.start_input(InputMode::Edit, args);
            }
            (Focus::Items, KeyCode::Char('v')) => {
                if let Some(i) = self.item() {
                    let diff = i.payload_json["diff"].as_str().unwrap_or("");
                    if diff.is_empty() {
                        self.status = "this item has no diff".into();
                    } else {
                        self.review = Some(Review { item_id: i.item_id.clone(), lines: parse_diff(diff), cursor: 0, comments: vec![] });
                        self.status = "review: j/k move  c comment on line  s send changes  Esc close".into();
                    }
                }
            }
            _ => {}
        }
        vec![]
    }

    fn start_input(&mut self, mode: impl FnOnce(String) -> InputMode, prefill: String) {
        if let Some(id) = self.item().map(|i| i.item_id.clone()) {
            self.mode = mode(id);
            self.input = prefill;
            self.focus = Focus::Input;
        }
    }

    fn resolve(&mut self, decision: ItemDecision) -> Vec<TuiToDaemon> {
        self.item().map(|i| TuiToDaemon::ResolveItem { item_id: i.item_id.clone(), decision }).into_iter().collect()
    }

    fn on_review_key(&mut self, k: KeyEvent) -> Vec<TuiToDaemon> {
        let r = self.review.as_mut().unwrap();
        match k.code {
            KeyCode::Esc => {
                self.review = None;
            }
            KeyCode::Down | KeyCode::Char('j') => r.cursor = (r.cursor + 1).min(r.lines.len().saturating_sub(1)),
            KeyCode::Up | KeyCode::Char('k') => r.cursor = r.cursor.saturating_sub(1),
            KeyCode::Char('c') => {
                if let Some((path, line)) = r.lines.get(r.cursor).and_then(|l| l.target.clone()) {
                    self.mode = InputMode::Comment { path, line };
                    self.input.clear();
                    self.focus = Focus::Input;
                }
            }
            KeyCode::Char('s') => {
                self.mode = InputMode::ChangesSummary;
                self.input.clear();
                self.focus = Focus::Input;
            }
            _ => {}
        }
        vec![]
    }

    fn on_input_key(&mut self, k: KeyEvent) -> Vec<TuiToDaemon> {
        match k.code {
            KeyCode::Esc => {
                self.focus = if matches!(self.mode, InputMode::Prompt) || self.review.is_some() { Focus::Bots } else { Focus::Items };
                self.mode = InputMode::Prompt;
                self.input.clear();
            }
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Char(c) => self.input.push(c),
            KeyCode::Enter => {
                let text = std::mem::take(&mut self.input);
                let mode = std::mem::replace(&mut self.mode, InputMode::Prompt);
                self.focus = if self.review.is_some() || matches!(mode, InputMode::Prompt) { Focus::Bots } else { Focus::Items };
                return match mode {
                    InputMode::Prompt if text.trim().is_empty() => vec![],
                    InputMode::Prompt => {
                        if let Some(rest) = text.strip_prefix("/group ") {
                            vec![TuiToDaemon::PostGroupMessage { request_id: request_id(), content: rest.into() }]
                        } else {
                            self.bot_id().map(|b| TuiToDaemon::SendPrompt { bot_id: b, request_id: request_id(), content: text }).into_iter().collect()
                        }
                    }
                    InputMode::Reply(id) => vec![TuiToDaemon::ResolveItem { item_id: id, decision: ItemDecision::Reply { message: text } }],
                    InputMode::Deny(id) => {
                        vec![TuiToDaemon::ResolveItem { item_id: id, decision: ItemDecision::Deny { reason: (!text.is_empty()).then_some(text) } }]
                    }
                    InputMode::Edit(id) => match serde_json::from_str(&text) {
                        Ok(args_json) => vec![TuiToDaemon::ResolveItem { item_id: id, decision: ItemDecision::EditAndApprove { args_json } }],
                        Err(e) => {
                            self.status = format!("invalid JSON: {e}");
                            vec![]
                        }
                    },
                    InputMode::Comment { path, line } => {
                        if let Some(r) = self.review.as_mut() {
                            r.comments.push(DiffLineComment { path, line, comment: text });
                            self.status = format!("{} comment(s); s to send", r.comments.len());
                        }
                        vec![]
                    }
                    InputMode::ChangesSummary => match self.review.take() {
                        Some(r) => vec![TuiToDaemon::ResolveItem {
                            item_id: r.item_id,
                            decision: ItemDecision::RequestChanges { line_comments: r.comments, summary: (!text.is_empty()).then_some(text) },
                        }],
                        None => vec![],
                    },
                };
            }
            _ => {}
        }
        vec![]
    }
}

fn timeline_req(bot: &str) -> TuiToDaemon {
    TuiToDaemon::GetBotTimeline { bot_id: bot.into(), before_seq: None, limit: 300, include_superseded: true }
}

fn status_color(s: BotStatus) -> Color {
    match s {
        BotStatus::Idle => Color::Green,
        BotStatus::Sleeping => Color::Blue,
        BotStatus::Running => Color::Cyan,
        BotStatus::WaitingItem => Color::Yellow,
        BotStatus::Error => Color::Red,
        BotStatus::Stopped => Color::DarkGray,
    }
}

fn block(title: &str, focused: bool) -> Block<'_> {
    Block::default().borders(Borders::ALL).title(title).border_style(if focused { Style::default().fg(Color::Cyan) } else { Style::default() })
}

pub fn draw(f: &mut Frame, app: &App) {
    let rows = Layout::default().direction(Direction::Vertical).constraints([Constraint::Min(5), Constraint::Length(1), Constraint::Length(3)]).split(f.area());
    let cols =
        Layout::default().direction(Direction::Horizontal).constraints([Constraint::Length(30), Constraint::Min(30), Constraint::Length(42)]).split(rows[0]);
    let left = Layout::default().direction(Direction::Vertical).constraints([Constraint::Percentage(60), Constraint::Percentage(40)]).split(cols[0]);

    // Bot 一覧
    let bots: Vec<ListItem> = app
        .bots
        .iter()
        .map(|b| {
            let mut spans = vec![Span::styled("● ", Style::default().fg(status_color(b.status))), Span::raw(b.bot_id.clone())];
            if b.open_blocking_items > 0 {
                spans.push(Span::styled(format!(" !{}", b.open_blocking_items), Style::default().fg(Color::Yellow)));
            }
            ListItem::new(Line::from(spans))
        })
        .collect();
    let mut st = ListState::default().with_selected((!app.bots.is_empty()).then_some(app.sel_bot));
    f.render_stateful_widget(
        List::new(bots).block(block("Bots", app.focus == Focus::Bots)).highlight_style(Style::default().add_modifier(Modifier::REVERSED)),
        left[0],
        &mut st,
    );
    let tasks: Vec<ListItem> = app.tasks.iter().rev().map(|t| ListItem::new(format!("{} →{} {}", t.status, t.target_bot, short(&t.scope, 14)))).collect();
    f.render_widget(List::new(tasks).block(block("Shared tasks", false)), left[1]);

    // タイムラインまたは diff レビュー
    if let Some(r) = &app.review {
        draw_review(f, cols[1], r);
    } else {
        draw_timeline(f, cols[1], app);
    }

    // 受信箱
    let items: Vec<ListItem> = app
        .items
        .iter()
        .map(|i| {
            let color = match i.kind.as_str() {
                "approval" => Color::Yellow,
                "ask" => Color::Magenta,
                "deliverable" => Color::Green,
                _ => Color::Blue,
            };
            ListItem::new(vec![
                Line::from(vec![
                    Span::styled(format!("{} ", i.kind), Style::default().fg(color)),
                    Span::raw(format!("@{} ", i.bot_id)),
                    Span::raw(short(&i.title, 24)),
                ]),
                Line::from(Span::styled(format!("  {}", short(&item_detail(i), 38)), Style::default().fg(Color::DarkGray))),
            ])
        })
        .collect();
    let mut ist = ListState::default().with_selected((!app.items.is_empty()).then_some(app.sel_item));
    f.render_stateful_widget(
        List::new(items).block(block("Inbox", app.focus == Focus::Items)).highlight_style(Style::default().add_modifier(Modifier::REVERSED)),
        cols[2],
        &mut ist,
    );

    f.render_widget(Paragraph::new(app.status.clone()).style(Style::default().fg(Color::DarkGray)), rows[1]);
    let title = match &app.mode {
        InputMode::Prompt => format!("To @{} (/group for @mentions)", app.bot_id().unwrap_or_default()),
        InputMode::Reply(_) => "Reply".into(),
        InputMode::Deny(_) => "Deny reason".into(),
        InputMode::Edit(_) => "Edited args (JSON)".into(),
        InputMode::Comment { path, line } => format!("Comment on {path}:{line}"),
        InputMode::ChangesSummary => "Summary of requested changes".into(),
    };
    f.render_widget(Paragraph::new(app.input.clone()).block(block(&title, app.focus == Focus::Input)), rows[2]);
    if app.focus == Focus::Input {
        let x = rows[2].x + 1 + app.input.chars().count().min(rows[2].width.saturating_sub(3) as usize) as u16;
        f.set_cursor_position((x, rows[2].y + 1));
    }
}

fn draw_timeline(f: &mut Frame, area: Rect, app: &App) {
    let bot = app.bot_id().unwrap_or_default();
    let mut lines: Vec<Line> = vec![];
    for e in app.timelines.get(&bot).into_iter().flatten() {
        for (k, text) in entry_lines(e, 6) {
            let style = match k {
                'u' => Style::default().fg(Color::Cyan),
                'c' => Style::default().fg(Color::Yellow),
                't' => Style::default().fg(Color::Gray),
                'e' => Style::default().fg(Color::Red),
                's' | '~' => Style::default().fg(Color::DarkGray).add_modifier(Modifier::ITALIC),
                _ => Style::default(),
            };
            lines.push(Line::from(Span::styled(text, style)));
        }
    }
    if let Some(live) = app.live.get(&bot) {
        for l in live.lines() {
            lines.push(Line::from(Span::styled(l.to_string(), Style::default().fg(Color::Green))));
        }
    }
    let title = app.bots.get(app.sel_bot).map(|b| format!("@{} — {} — {}", b.bot_id, b.status.as_str(), b.model_label())).unwrap_or_else(|| "no bots".into());
    let p = Paragraph::new(lines).block(block(&title, false)).wrap(Wrap { trim: false });
    // 折り返し後の行数で末尾に合わせる（枠の上下 2 行を含む）
    let total = p.line_count(area.width) as u16;
    let top = total.saturating_sub(area.height).saturating_sub(app.scroll);
    f.render_widget(p.scroll((top, 0)), area);
}

fn draw_review(f: &mut Frame, area: Rect, r: &Review) {
    let h = area.height.saturating_sub(2) as usize;
    let start = r.cursor.saturating_sub(h / 2);
    let lines: Vec<Line> = r
        .lines
        .iter()
        .enumerate()
        .skip(start)
        .take(h)
        .map(|(i, l)| {
            let mut style = if l.text.starts_with('+') {
                Style::default().fg(Color::Green)
            } else if l.text.starts_with('-') {
                Style::default().fg(Color::Red)
            } else if l.text.starts_with("@@") {
                Style::default().fg(Color::Cyan)
            } else {
                Style::default()
            };
            if i == r.cursor {
                style = style.add_modifier(Modifier::REVERSED);
            }
            let mark = if l.target.as_ref().is_some_and(|(p, n)| r.comments.iter().any(|c| &c.path == p && c.line == *n)) { "✎ " } else { "  " };
            Line::from(Span::styled(format!("{mark}{}", l.text), style))
        })
        .collect();
    f.render_widget(Paragraph::new(lines).block(block(&format!("Review {} ({} comments)", r.item_id, r.comments.len()), true)), area);
}

pub async fn main() -> Result<i32> {
    let mut c = Client::connect(&botness_client::Endpoint::from_env()?).await?;
    c.send(&TuiToDaemon::Subscribe { bot_id: None }).await?;
    let (mut w, mut lines) = c.split();
    let (ev_tx, ev_rx) = std::sync::mpsc::channel::<DaemonToTui>();
    tokio::spawn(async move {
        while let Ok(Some(l)) = lines.next_line().await {
            if let Ok(ev) = serde_json::from_str(&l) {
                if ev_tx.send(ev).is_err() {
                    break;
                }
            }
        }
    });
    let (cmd_tx, mut cmd_rx) = tokio::sync::mpsc::unbounded_channel::<TuiToDaemon>();
    tokio::spawn(async move {
        while let Some(m) = cmd_rx.recv().await {
            let mut line = serde_json::to_vec(&m).unwrap();
            line.push(b'\n');
            if w.write_all(&line).await.is_err() {
                break;
            }
        }
    });

    tokio::task::spawn_blocking(move || -> Result<()> {
        let mut term = ratatui::init();
        let mut app = App::new();
        let mut last_refresh = Instant::now();
        let r = (|| -> Result<()> {
            while !app.quit {
                while let Ok(ev) = ev_rx.try_recv() {
                    for m in app.on_event(ev) {
                        let _ = cmd_tx.send(m);
                    }
                }
                if last_refresh.elapsed() > Duration::from_millis(500) {
                    for b in std::mem::take(&mut app.dirty) {
                        let _ = cmd_tx.send(timeline_req(&b));
                    }
                    last_refresh = Instant::now();
                }
                term.draw(|f| draw(f, &app))?;
                if event::poll(Duration::from_millis(50))? {
                    if let Event::Key(k) = event::read()? {
                        for m in app.on_key(k) {
                            let _ = cmd_tx.send(m);
                        }
                    }
                }
            }
            Ok(())
        })();
        ratatui::restore();
        r
    })
    .await??;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;
    use serde_json::json;

    fn key(c: KeyCode) -> KeyEvent {
        KeyEvent::new(c, KeyModifiers::NONE)
    }

    fn sample() -> App {
        let mut app = App::new();
        app.on_event(DaemonToTui::Snapshot {
            bots: vec![BotSummary { bot_id: "coder".into(), name: "coder".into(), status: BotStatus::WaitingItem, model_id: "m".into(), open_blocking_items: 1, color: None, icon: None, permission_mode: "ask".into(), provider_name: String::new(), harness: String::new(), group: String::new(), replicas: 1, max_replicas: 1, replica_index: 1, context_window: 0 }],
            open_items: vec![BotItemSummary {
                item_id: "item-1".into(),
                bot_id: "coder".into(),
                kind: "deliverable".into(),
                blocks_bot: false,
                title: "fix add".into(),
                payload_json: json!({"summary": "fixed", "diff": "--- a/calc.py\n+++ b/calc.py\n@@ -1,2 +1,2 @@\n def add(a, b):\n-    return a - b\n+    return a + b\n"}),
                status: "open".into(),
                created_at: 0,
            }],
            shared_tasks: vec![],
        });
        app.on_event(DaemonToTui::BotTimeline {
            bot_id: "coder".into(),
            entries: vec![TimelineEntry {
                seq: 1,
                turn: 1,
                role: "user".into(),
                payload: json!({"text": "please fix calc.py"}),
                lifecycle: json!("Active"),
                created_at: 0,
            }],
        });
        app.on_event(DaemonToTui::StreamDelta { bot_id: "coder".into(), kind: botness_protocol::DeltaKind::Text, chunk: "working on it".into() });
        app
    }

    #[test]
    fn renders_panes() {
        let app = sample();
        let mut t = Terminal::new(TestBackend::new(140, 30)).unwrap();
        t.draw(|f| draw(f, &app)).unwrap();
        let s: String = t.backend().buffer().content().iter().map(|c| c.symbol()).collect();
        for want in ["coder", "please fix calc.py", "working on it", "deliverable", "fix add", "Inbox"] {
            assert!(s.contains(want), "missing {want}");
        }
    }

    #[test]
    fn review_comment_and_request_changes() {
        let mut app = sample();
        app.on_key(key(KeyCode::Tab));
        app.on_key(key(KeyCode::Char('v')));
        // 5 行目は "-    return a - b"、6 行目は "+    return a + b"（新ファイル 2 行目）
        for _ in 0..5 {
            app.on_key(key(KeyCode::Char('j')));
        }
        app.on_key(key(KeyCode::Char('c')));
        assert_eq!(app.mode, InputMode::Comment { path: "calc.py".into(), line: 2 });
        for ch in "use +".chars() {
            app.on_key(key(KeyCode::Char(ch)));
        }
        assert!(app.on_key(key(KeyCode::Enter)).is_empty());
        app.on_key(key(KeyCode::Char('s')));
        for ch in "nit".chars() {
            app.on_key(key(KeyCode::Char(ch)));
        }
        let out = app.on_key(key(KeyCode::Enter));
        match &out[..] {
            [TuiToDaemon::ResolveItem { item_id, decision: ItemDecision::RequestChanges { line_comments, summary } }] => {
                assert_eq!(item_id, "item-1");
                assert_eq!(line_comments, &vec![DiffLineComment { path: "calc.py".into(), line: 2, comment: "use +".into() }]);
                assert_eq!(summary.as_deref(), Some("nit"));
            }
            o => panic!("{o:?}"),
        }
    }

    #[test]
    fn prompt_and_group_message() {
        let mut app = sample();
        app.on_key(key(KeyCode::Enter));
        for ch in "hello".chars() {
            app.on_key(key(KeyCode::Char(ch)));
        }
        assert!(matches!(&app.on_key(key(KeyCode::Enter))[..], [TuiToDaemon::SendPrompt { bot_id, content, .. }] if bot_id == "coder" && content == "hello"));
        app.on_key(key(KeyCode::Enter));
        for ch in "/group @coder hi".chars() {
            app.on_key(key(KeyCode::Char(ch)));
        }
        assert!(matches!(&app.on_key(key(KeyCode::Enter))[..], [TuiToDaemon::PostGroupMessage { content, .. }] if content == "@coder hi"));
    }
}
