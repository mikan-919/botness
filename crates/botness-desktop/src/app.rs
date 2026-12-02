//! メイン画面。左: Bot と shared task、中央: タイムライン（または diff レビュー）と入力欄、右: 受信箱。

use crate::bridge::Incoming;
use crate::model::{Conn, Model, Row};
use botness_core::client::{item_detail, parse_diff, request_id, short, superseded_reason, DiffLine};
use botness_protocol::{BotItemSummary, BotStatus, DiffLineComment, ItemDecision, TimelineEntry, TuiToDaemon};
use futures::StreamExt;
use gpui::prelude::FluentBuilder;
use gpui::*;
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::scroll::ScrollableElement;
use gpui_component::{h_flex, v_flex, ActiveTheme, Sizable};
use serde_json::Value;
use tokio::sync::mpsc::UnboundedSender;

const TOOL_LINES: usize = 12;

/// 受信箱の項目やレビューで、入力欄に何を書いているか
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Reply(String),
    Deny(String),
    Edit(String),
    Comment { path: String, line: usize },
    ChangesSummary,
}

pub struct Review {
    pub item_id: String,
    pub lines: Vec<DiffLine>,
    pub comments: Vec<DiffLineComment>,
}

pub struct BotnessApp {
    model: Model,
    cmd: UnboundedSender<TuiToDaemon>,
    list: ListState,
    rows: Vec<Row>,
    prompt: Entity<InputState>,
    action_input: Entity<InputState>,
    action: Option<Action>,
    review: Option<Review>,
    _subs: Vec<Subscription>,
}

fn status_color(s: BotStatus, cx: &App) -> Hsla {
    let t = cx.theme();
    match s {
        BotStatus::Idle => t.success,
        BotStatus::Running => t.info,
        BotStatus::WaitingItem => t.warning,
        BotStatus::Error => t.danger,
        BotStatus::Stopped => t.muted_foreground,
    }
}

fn kind_color(kind: &str, cx: &App) -> Hsla {
    let t = cx.theme();
    match kind {
        "approval" => t.warning,
        "ask" => t.magenta,
        "deliverable" => t.success,
        _ => t.info,
    }
}

impl BotnessApp {
    pub fn new(
        cmd: UnboundedSender<TuiToDaemon>,
        mut events: futures::channel::mpsc::UnboundedReceiver<Incoming>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let prompt = cx.new(|cx| InputState::new(window, cx).placeholder("Message the selected bot (Enter to send, /group @bot … for a group message)"));
        let action_input = cx.new(|cx| InputState::new(window, cx));
        let subs = vec![
            cx.subscribe_in(&prompt, window, |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.send_prompt(window, cx);
                }
            }),
            cx.subscribe_in(&action_input, window, |this, _, ev: &InputEvent, window, cx| {
                if let InputEvent::PressEnter { .. } = ev {
                    this.submit_action(window, cx);
                }
            }),
        ];
        cx.spawn(async move |this, cx| {
            while let Some(msg) = events.next().await {
                if this.update(cx, |this, cx| this.on_incoming(msg, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        // Supersede で書き換わったタイムラインはまとめて取り直す
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(std::time::Duration::from_millis(500)).await;
            if this
                .update(cx, |this, _| {
                    for m in this.model.take_refetch() {
                        this.send(m);
                    }
                })
                .is_err()
            {
                break;
            }
        })
        .detach();
        BotnessApp {
            model: Model::new(),
            cmd,
            list: ListState::new(0, ListAlignment::Bottom, px(2000.)),
            rows: vec![],
            prompt,
            action_input,
            action: None,
            review: None,
            _subs: subs,
        }
    }

    fn send(&self, m: TuiToDaemon) {
        let _ = self.cmd.send(m);
    }

    fn on_incoming(&mut self, msg: Incoming, cx: &mut Context<Self>) {
        match msg {
            Incoming::Connected => {
                self.model.conn = Conn::Connected;
                self.model.status = "connected to botnessd".into();
            }
            Incoming::Disconnected(why) => {
                self.model.status = format!("botnessd: {why}");
                self.model.conn = Conn::Disconnected(why);
            }
            Incoming::Event(ev) => {
                for m in self.model.apply(ev) {
                    self.send(m);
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
        if new == self.rows && !touched {
            if new.last() == Some(&Row::Live) {
                let n = new.len();
                self.list.splice(n - 1..n, 1);
            }
            return;
        }
        let old = std::mem::replace(&mut self.rows, new);
        let keep = old.iter().zip(&self.rows).take_while(|(a, b)| a == b && **a != Row::Live).count();
        let appended_only = keep == old.iter().filter(|r| **r != Row::Live).count() && !old.is_empty();
        if touched || !appended_only {
            self.list.reset(self.rows.len());
        } else {
            self.list.splice(keep..old.len(), self.rows.len() - keep);
        }
    }

    fn select_bot(&mut self, id: String, cx: &mut Context<Self>) {
        for m in self.model.select(&id) {
            self.send(m);
        }
        self.review = None;
        self.action = None;
        self.sync_rows();
        cx.notify();
    }

    fn send_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.prompt.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        if let Some(rest) = text.strip_prefix("/group ") {
            self.send(TuiToDaemon::PostGroupMessage { request_id: request_id(), content: rest.into() });
        } else if let Some(bot) = self.model.selected.clone() {
            self.send(TuiToDaemon::SendPrompt { bot_id: bot, request_id: request_id(), content: text });
        } else {
            self.model.status = "no bot selected".into();
            cx.notify();
            return;
        }
        self.prompt.update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    fn start_action(&mut self, action: Action, prefill: String, window: &mut Window, cx: &mut Context<Self>) {
        let placeholder = match &action {
            Action::Reply(_) => "Reply to the bot".to_string(),
            Action::Deny(_) => "Reason (optional)".into(),
            Action::Edit(_) => "Edited arguments as JSON".into(),
            Action::Comment { path, line } => format!("Comment on {path}:{line}"),
            Action::ChangesSummary => "Summary of the requested changes".into(),
        };
        self.action_input.update(cx, |s, cx| {
            s.set_placeholder(placeholder, window, cx);
            s.set_value(prefill, window, cx);
        });
        self.action = Some(action);
        window.focus(&self.action_input.focus_handle(cx));
        cx.notify();
    }

    fn cancel_action(&mut self, cx: &mut Context<Self>) {
        self.action = None;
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
            Action::Reply(id) => self.resolve(id, ItemDecision::Reply { message: text }, cx),
            Action::Deny(id) => self.resolve(id, ItemDecision::Deny { reason: (!text.trim().is_empty()).then_some(text) }, cx),
            Action::Edit(id) => match serde_json::from_str::<Value>(&text) {
                Ok(args_json) => self.resolve(id, ItemDecision::EditAndApprove { args_json }, cx),
                Err(e) => {
                    self.model.status = format!("invalid JSON: {e}");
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
            Action::ChangesSummary => {
                if let Some(r) = self.review.take() {
                    self.resolve(r.item_id, ItemDecision::RequestChanges { line_comments: r.comments, summary: (!text.trim().is_empty()).then_some(text) }, cx);
                }
            }
        }
        self.action_input.update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    // ------------------------------------------------------------------
    // 描画
    // ------------------------------------------------------------------

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let (dot, conn) = match &self.model.conn {
            Conn::Connected => (t.success, "connected".to_string()),
            Conn::Connecting => (t.warning, "connecting…".to_string()),
            Conn::Disconnected(_) => (t.danger, "disconnected, retrying…".to_string()),
        };
        let selected = self.model.selected.clone();
        let bots = self.model.bots.iter().enumerate().map(|(ix, b)| {
            let id = b.bot_id.clone();
            let is_sel = selected.as_deref() == Some(id.as_str());
            h_flex()
                .id(("bot", ix))
                .gap_2()
                .px_3()
                .py_1p5()
                .rounded_md()
                .cursor_pointer()
                .when(is_sel, |d| d.bg(cx.theme().list_active))
                .hover(|d| d.bg(cx.theme().list_hover))
                .child(div().size_2().rounded_full().bg(status_color(b.status, cx)))
                .child(div().flex_1().child(b.bot_id.clone()))
                .when(b.open_blocking_items > 0, |d| {
                    d.child(
                        div()
                            .px_1p5()
                            .rounded_md()
                            .text_xs()
                            .bg(cx.theme().warning)
                            .text_color(cx.theme().warning_foreground)
                            .child(format!("{}", b.open_blocking_items)),
                    )
                })
                .on_click(cx.listener(move |this, _, _, cx| this.select_bot(id.clone(), cx)))
        });
        let tasks = self.model.tasks.iter().rev().take(30).map(|t| {
            let color = match t.status.as_str() {
                "done" => cx.theme().success,
                "failed" => cx.theme().danger,
                "claimed" => cx.theme().info,
                _ => cx.theme().muted_foreground,
            };
            v_flex()
                .px_3()
                .py_1()
                .child(h_flex().gap_1().text_xs().child(div().text_color(color).child(t.status.clone())).child(format!("→ @{}", t.target_bot)))
                .child(div().text_sm().child(short(&t.scope, 40)))
        });
        v_flex()
            .w(px(240.))
            .h_full()
            .border_r_1()
            .border_color(t.border)
            .bg(t.sidebar)
            .child(
                v_flex()
                    .px_3()
                    .py_3()
                    .gap_1()
                    .child(div().text_lg().font_weight(FontWeight::BOLD).child("botness"))
                    .child(h_flex().gap_1p5().text_xs().text_color(t.muted_foreground).child(div().size_2().rounded_full().bg(dot)).child(conn)),
            )
            .child(div().px_3().pt_2().text_xs().text_color(t.muted_foreground).child("BOTS"))
            .child(v_flex().px_1().gap_0p5().children(bots))
            .child(div().px_3().pt_4().text_xs().text_color(t.muted_foreground).child("SHARED TASKS"))
            .child(div().flex_1().min_h_0().child(v_flex().children(tasks).overflow_y_scrollbar()))
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let bot = self.model.selected_bot().cloned();
        let id = bot.as_ref().map(|b| b.bot_id.clone()).unwrap_or_default();
        let control = |label: &'static str, msg: fn(String) -> TuiToDaemon| {
            let id = id.clone();
            Button::new(label).label(label).small().ghost().on_click(cx.listener(move |this, _, _, cx| {
                this.send(msg(id.clone()));
                cx.notify();
            }))
        };
        h_flex()
            .px_4()
            .py_2()
            .gap_3()
            .border_b_1()
            .border_color(t.border)
            .child(match &bot {
                Some(b) => h_flex()
                    .gap_2()
                    .child(div().size_2p5().rounded_full().bg(status_color(b.status, cx)))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("@{}", b.bot_id)))
                    .child(div().text_sm().text_color(t.muted_foreground).child(format!("{} · {}", b.status.as_str(), b.model_id))),
                None => h_flex().child("no bot selected"),
            })
            .child(div().flex_1())
            .when(bot.is_some(), |d| {
                d.child(control("Start", |b| TuiToDaemon::StartBot { bot_id: b }))
                    .child(control("Stop", |b| TuiToDaemon::StopBot { bot_id: b }))
                    .child(control("Reload", |b| TuiToDaemon::ReloadBot { bot_id: b }))
                    .child(control("Cancel", |b| TuiToDaemon::CancelBot { bot_id: b }))
            })
    }

    fn render_entry(&self, e: &TimelineEntry, cx: &App) -> AnyElement {
        let t = cx.theme().clone();
        let mono = |s: String| div().font_family(cx.theme().mono_font_family.clone()).text_sm().child(s);
        if let Some(reason) = superseded_reason(e) {
            let label = if reason == "compacted" { format!("#{} compacted", e.seq) } else { format!("#{} superseded: {reason}", e.seq) };
            return div().px_4().py_0p5().text_xs().italic().text_color(t.muted_foreground).child(label).into_any_element();
        }
        match e.role.as_str() {
            "user" => {
                let source = e.payload["source"].as_str().unwrap_or("user");
                let text = e.payload["text"].as_str().unwrap_or("").to_string();
                let compacted = e.payload.get("after_seq").is_some();
                v_flex()
                    .mx_4()
                    .my_1()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .border_l_2()
                    .border_color(if compacted { t.muted_foreground } else { t.primary })
                    .bg(t.secondary)
                    .child(div().text_xs().text_color(t.muted_foreground).child(format!("#{} {}", e.seq, if compacted { "summary" } else { source })))
                    .child(text)
                    .into_any_element()
            }
            "assistant" => {
                let text = e.payload["text"].as_str().unwrap_or("").to_string();
                let thinking = e.payload["thinking"].as_str().unwrap_or("").trim().to_string();
                let calls: Vec<String> = e.payload["tool_calls"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|c| {
                        let args = match &c["arguments"] {
                            Value::String(s) => s.clone(),
                            v => v.to_string(),
                        };
                        format!("→ {}({})", c["name"].as_str().unwrap_or(""), short(&args, 220))
                    })
                    .collect();
                v_flex()
                    .px_4()
                    .py_1()
                    .gap_1()
                    .when(!thinking.is_empty(), |d| d.child(div().text_xs().italic().text_color(t.muted_foreground).child(short(&thinking, 200))))
                    .when(!text.is_empty(), |d| d.child(text))
                    .children(calls.into_iter().map(|c| mono(c).text_color(t.warning)))
                    .into_any_element()
            }
            _ => {
                let content = e.payload["content"].as_str().unwrap_or("");
                let err = e.payload["is_error"].as_bool() == Some(true);
                let lines: Vec<&str> = content.lines().collect();
                let mut body = lines.iter().take(TOOL_LINES).copied().collect::<Vec<_>>().join("\n");
                if lines.len() > TOOL_LINES {
                    body.push_str(&format!("\n… {} more lines", lines.len() - TOOL_LINES));
                }
                div()
                    .mx_4()
                    .px_3()
                    .py_1p5()
                    .rounded_md()
                    .bg(t.muted)
                    .text_color(if err { t.danger } else { t.muted_foreground })
                    .child(mono(format!("#{} {}", e.seq, body)))
                    .into_any_element()
            }
        }
    }

    fn render_row(&mut self, ix: usize, _window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.rows.get(ix) {
            Some(Row::Entry(seq)) => match self.model.entry(*seq) {
                Some(e) => self.render_entry(e, cx),
                None => div().into_any_element(),
            },
            Some(Row::Live) => {
                let live = self.model.selected.as_ref().and_then(|b| self.model.live.get(b)).cloned().unwrap_or_default();
                let tail: Vec<&str> = live.lines().rev().take(40).collect::<Vec<_>>().into_iter().rev().collect();
                div()
                    .px_4()
                    .py_1()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_sm()
                    .text_color(cx.theme().success)
                    .child(tail.join("\n"))
                    .into_any_element()
            }
            None => div().into_any_element(),
        }
    }

    fn render_review(&self, review: &Review, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let current = match &self.action {
            Some(Action::Comment { path, line }) => Some((path.clone(), *line)),
            _ => None,
        };
        let lines = review.lines.iter().enumerate().map(|(ix, l)| {
            let color = if l.text.starts_with('+') {
                t.success
            } else if l.text.starts_with('-') {
                t.danger
            } else if l.text.starts_with("@@") {
                t.info
            } else {
                t.foreground
            };
            let commented = l.target.as_ref().is_some_and(|(p, n)| review.comments.iter().any(|c| &c.path == p && c.line == *n));
            let is_cur = l.target.is_some() && l.target == current;
            let target = l.target.clone();
            h_flex()
                .id(("diff", ix))
                .px_3()
                .font_family(cx.theme().mono_font_family.clone())
                .text_sm()
                .text_color(color)
                .when(target.is_some(), |d| d.cursor_pointer().hover(|d| d.bg(cx.theme().list_hover)))
                .when(is_cur, |d| d.bg(cx.theme().list_active))
                .child(div().w(px(18.)).child(if commented { "✎" } else { "" }))
                .child(l.text.clone())
                .when_some(target, |d, (path, line)| {
                    d.on_click(cx.listener(move |this, _, window, cx| {
                        let prefill = this
                            .review
                            .as_ref()
                            .and_then(|r| r.comments.iter().find(|c| c.path == path && c.line == line))
                            .map(|c| c.comment.clone())
                            .unwrap_or_default();
                        this.start_action(Action::Comment { path: path.clone(), line }, prefill, window, cx)
                    }))
                })
        });
        let comments = review.comments.iter().map(|c| div().text_sm().child(format!("✎ {}:{} — {}", c.path, c.line, c.comment)));
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .px_4()
                    .py_2()
                    .gap_2()
                    .border_b_1()
                    .border_color(t.border)
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("Review {}", review.item_id)))
                    .child(div().text_sm().text_color(t.muted_foreground).child(format!("{} comments · click a line to comment", review.comments.len())))
                    .child(div().flex_1())
                    .child(
                        Button::new("send-changes")
                            .label("Request changes")
                            .small()
                            .primary()
                            .on_click(cx.listener(|this, _, window, cx| this.start_action(Action::ChangesSummary, String::new(), window, cx))),
                    )
                    .child(Button::new("close-review").label("Close").small().ghost().on_click(cx.listener(|this, _, _, cx| {
                        this.review = None;
                        this.action = None;
                        cx.notify();
                    }))),
            )
            .child(div().flex_1().min_h_0().child(v_flex().py_2().children(lines).overflow_y_scrollbar()))
            .when(!review.comments.is_empty(), |d| d.child(v_flex().px_4().py_2().gap_1().border_t_1().border_color(t.border).children(comments)))
            .when(matches!(self.action, Some(Action::Comment { .. }) | Some(Action::ChangesSummary)), |d| d.child(self.render_action_bar(cx)))
    }

    fn render_action_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .px_4()
            .py_2()
            .gap_2()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(div().flex_1().child(Input::new(&self.action_input)))
            .child(Button::new("action-ok").label("OK").small().primary().on_click(cx.listener(|this, _, window, cx| this.submit_action(window, cx))))
            .child(Button::new("action-cancel").label("Cancel").small().ghost().on_click(cx.listener(|this, _, _, cx| this.cancel_action(cx))))
    }

    fn render_item(&self, ix: usize, i: &BotItemSummary, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let id = i.item_id.clone();
        let has_diff = i.payload_json["diff"].as_str().is_some_and(|d| !d.is_empty());
        let editing = matches!(&self.action, Some(Action::Reply(x) | Action::Deny(x) | Action::Edit(x)) if *x == id);
        let btn = |key: &'static str, label: &'static str| Button::new((key, ix)).label(label).xsmall();
        let mut buttons = h_flex().gap_1().flex_wrap();
        let decide = |d: ItemDecision| {
            let id = id.clone();
            cx.listener(move |this, _, _, cx| this.resolve(id.clone(), d.clone(), cx))
        };
        let act = |mk: fn(String) -> Action, prefill: String| {
            let id = id.clone();
            cx.listener(move |this, _, window, cx| this.start_action(mk(id.clone()), prefill.clone(), window, cx))
        };
        if i.kind == "approval" {
            let args = i.payload_json.get("args").map(|a| serde_json::to_string_pretty(a).unwrap_or_default()).unwrap_or_default();
            buttons = buttons
                .child(btn("approve", "Approve").primary().on_click(decide(ItemDecision::Approve)))
                .child(btn("edit", "Edit…").on_click(act(Action::Edit, args)))
                .child(btn("deny", "Deny…").danger().on_click(act(Action::Deny, String::new())));
        } else {
            if has_diff {
                let diff = i.payload_json["diff"].as_str().unwrap_or("").to_string();
                let rid = id.clone();
                buttons = buttons.child(btn("review", "Review diff").primary().on_click(cx.listener(move |this, _, _, cx| {
                    this.review = Some(Review { item_id: rid.clone(), lines: parse_diff(&diff), comments: vec![] });
                    this.action = None;
                    cx.notify();
                })));
            }
            buttons = buttons.child(btn("reply", "Reply…").when(i.kind == "ask", |b| b.primary()).on_click(act(Action::Reply, String::new())));
        }
        buttons = buttons.child(btn("dismiss", "Dismiss").ghost().on_click(decide(ItemDecision::Dismiss)));

        v_flex()
            .mx_2()
            .p_3()
            .gap_1p5()
            .rounded_lg()
            .border_1()
            .border_color(if editing { t.ring } else { t.border })
            .bg(t.background)
            .child(
                h_flex()
                    .gap_1p5()
                    .text_xs()
                    .child(div().px_1p5().rounded_md().bg(kind_color(&i.kind, cx)).text_color(t.background).child(i.kind.clone()))
                    .child(div().text_color(t.muted_foreground).child(format!("@{}", i.bot_id)))
                    .when(i.blocks_bot, |d| d.child(div().text_color(t.warning).child("blocking"))),
            )
            .child(div().font_weight(FontWeight::SEMIBOLD).child(i.title.clone()))
            .child(div().text_sm().text_color(t.muted_foreground).child(short(&item_detail(i), 400)))
            .child(buttons)
            .when(editing, |d| {
                d.child(
                    v_flex().gap_1().child(Input::new(&self.action_input)).child(
                        h_flex()
                            .gap_1()
                            .child(
                                Button::new(("submit", ix))
                                    .label("Send")
                                    .xsmall()
                                    .primary()
                                    .on_click(cx.listener(|this, _, window, cx| this.submit_action(window, cx))),
                            )
                            .child(Button::new(("cancel", ix)).label("Cancel").xsmall().ghost().on_click(cx.listener(|this, _, _, cx| this.cancel_action(cx)))),
                    ),
                )
            })
    }

    fn render_inbox(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let items: Vec<AnyElement> = self.model.items.iter().enumerate().map(|(ix, i)| self.render_item(ix, i, cx).into_any_element()).collect();
        let empty = items.is_empty();
        v_flex()
            .w(px(360.))
            .h_full()
            .border_l_1()
            .border_color(t.border)
            .bg(t.sidebar)
            .child(
                h_flex()
                    .px_3()
                    .py_3()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Inbox"))
                    .child(div().text_sm().text_color(t.muted_foreground).child(format!("{}", self.model.items.len()))),
            )
            .child(
                div().flex_1().min_h_0().child(
                    v_flex()
                        .gap_2()
                        .pb_2()
                        .when(empty, |d| d.child(div().px_3().text_sm().text_color(t.muted_foreground).child("Nothing waiting for you.")))
                        .children(items)
                        .overflow_y_scrollbar(),
                ),
            )
    }
}

impl Render for BotnessApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = cx.theme().clone();
        let center = match &self.review {
            Some(r) => self.render_review(r, cx).into_any_element(),
            None => v_flex()
                .size_full()
                .child(self.render_header(cx))
                .child(div().flex_1().min_h_0().child(list(self.list.clone(), cx.processor(Self::render_row)).size_full().py_2()))
                .child(
                    h_flex()
                        .px_4()
                        .py_3()
                        .gap_2()
                        .border_t_1()
                        .border_color(t.border)
                        .child(div().flex_1().child(Input::new(&self.prompt)))
                        .child(Button::new("send").label("Send").primary().on_click(cx.listener(|this, _, window, cx| this.send_prompt(window, cx)))),
                )
                .into_any_element(),
        };
        v_flex()
            .size_full()
            .bg(t.background)
            .text_color(t.foreground)
            .child(
                h_flex().flex_1().min_h_0().child(self.render_sidebar(cx)).child(div().flex_1().h_full().min_w_0().child(center)).child(self.render_inbox(cx)),
            )
            .child(h_flex().px_3().py_1().border_t_1().border_color(t.border).text_xs().text_color(t.muted_foreground).child(if self.model.status.is_empty() {
                "ready".to_string()
            } else {
                self.model.status.clone()
            }))
    }
}
