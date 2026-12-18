//! Bot スタジオ `Triggers`（Webhook）タブ。
//! Cloudflare Relay 経由の公開 Webhook URL 発行、GitHub / Slack / Linear 署名検証シークレット生成・設定、
//! ヘッダー／JSON ペイロード条件フィルタ、ワンクリックのテスト発火（`▶`）、および直近の着信ログ（`delivered` / `filtered` / `bad_signature`）を提供する。

use super::*;
use botness_protocol::{WebhookCallLog, WebhookSummary, WebhookUpsert};

pub(super) struct TriggerStudio {
    pub bot_id: String,
    pub relay_configured: bool,
    pub items: Vec<WebhookSummary>,
    pub recent_calls: Vec<WebhookCallLog>,
    pub selected: Option<String>,
    pub pending_select: Option<String>,
    pub creating_new: bool,
    pub confirm_delete: Option<String>,
    pub form_error: Option<String>,
    /// 新規生成・ローテーション直後だけ保持される `(hook_name, secret)`（画面上は伏せ字で Copy のみ提供）
    pub revealed_secret: Option<(String, String)>,
    /// `"auto"` | `"keep"` | `"rotate"` | `"custom"` | `"none"`
    pub secret_mode: String,
    pub name_input: Entity<InputState>,
    pub custom_secret_input: Entity<InputState>,
    pub filter_input: Entity<InputState>,
}

struct TriggerPreset {
    id: &'static str,
    title: &'static str,
    desc: &'static str,
    secret_mode: &'static str,
    filter_lines: &'static str,
}

const TRIGGER_PRESETS: &[TriggerPreset] = &[
    TriggerPreset {
        id: "github-pr",
        title: "GitHub PRs & Reviews",
        desc: "Wake on pull_request, review, and issue_comment events",
        secret_mode: "auto",
        filter_lines: "header.x-github-event = pull_request, pull_request_review, issue_comment",
    },
    TriggerPreset {
        id: "github-ci-fail",
        title: "GitHub CI Failure",
        desc: "Wake only when a GitHub Actions workflow_run fails",
        secret_mode: "auto",
        filter_lines: "header.x-github-event = workflow_run\naction = completed\nworkflow_run.conclusion = failure",
    },
    TriggerPreset {
        id: "slack-events",
        title: "Slack Events / Slash Cmd",
        desc: "Verify X-Slack-Signature with your Slack Signing Secret",
        secret_mode: "custom",
        filter_lines: "",
    },
    TriggerPreset {
        id: "linear-issues",
        title: "Linear Issues",
        desc: "Wake on Linear issue/comment webhooks (Linear-Signature)",
        secret_mode: "auto",
        filter_lines: "",
    },
    TriggerPreset {
        id: "custom-hook",
        title: "Custom HTTP Webhook",
        desc: "Generic JSON/HTTP trigger from CI, Stripe, or scripts",
        secret_mode: "auto",
        filter_lines: "",
    },
];

impl TriggerStudio {
    pub fn new(window: &mut Window, cx: &mut Context<BotnessApp>) -> Self {
        Self {
            bot_id: String::new(),
            relay_configured: true,
            items: vec![],
            recent_calls: vec![],
            selected: None,
            pending_select: None,
            creating_new: false,
            confirm_delete: None,
            form_error: None,
            revealed_secret: None,
            secret_mode: "auto".into(),
            name_input: cx.new(|cx| InputState::new(window, cx).placeholder("github-pr")),
            custom_secret_input: cx.new(|cx| InputState::new(window, cx).masked(true).placeholder(t("Paste Slack Signing Secret or custom HMAC key"))),
            filter_input: cx.new(|cx| {
                InputState::new(window, cx)
                    .multi_line(true)
                    .placeholder("header.x-github-event = pull_request, issue_comment\naction = opened, synchronize")
            }),
        }
    }
}

fn field_row(label: &'static str, hint: Option<String>, control: AnyElement) -> AnyElement {
    v_flex()
        .min_w_0()
        .gap_1()
        .child(
            v_flex()
                .min_w_0()
                .gap_0p5()
                .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(c(pal::TEXT)).child(label))
                .when_some(hint, |d, h| d.child(div().min_w_0().text_xs().text_color(c(pal::FAINT)).child(h))),
        )
        .child(control)
        .into_any_element()
}

impl BotnessApp {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn receive_webhooks(
        &mut self,
        bot_id: String,
        relay_configured: bool,
        webhooks: Vec<WebhookSummary>,
        recent_calls: Vec<WebhookCallLog>,
        revealed_secret: Option<(String, String)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(open_bot) = self.settings.as_deref() {
            if self.bot_base_scope(open_bot) != self.bot_base_scope(&bot_id) {
                return;
            }
        }
        self.triggers.bot_id = bot_id;
        self.triggers.relay_configured = relay_configured;
        self.triggers.items = webhooks;
        self.triggers.recent_calls = recent_calls;
        if let Some(rev) = revealed_secret {
            self.triggers.revealed_secret = Some(rev);
        }

        if let Some(pnm) = self.triggers.pending_select.take() {
            if self.triggers.items.iter().any(|w| w.name == pnm) {
                self.triggers.form_error = None;
                self.select_trigger_card(&pnm, window, cx);
                return;
            }
        }

        if self.triggers.items.is_empty() && !self.triggers.creating_new {
            self.start_new_trigger_from_preset("github-pr", window, cx);
            return;
        }

        if !self.triggers.creating_new {
            let keep = self
                .triggers
                .selected
                .as_ref()
                .filter(|nm| self.triggers.items.iter().any(|w| &w.name == *nm))
                .cloned();
            let next = keep.or_else(|| self.triggers.items.first().map(|w| w.name.clone()));
            if let Some(nm) = next {
                if self.triggers.selected.as_deref() != Some(nm.as_str()) {
                    self.select_trigger_card(&nm, window, cx);
                }
            }
        }
        cx.notify();
    }

    pub(super) fn select_trigger_card(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(wh) = self.triggers.items.iter().find(|w| w.name == name).cloned() else { return };
        self.triggers.creating_new = false;
        self.triggers.confirm_delete = None;
        self.triggers.form_error = None;
        self.triggers.selected = Some(wh.name.clone());
        self.triggers.secret_mode = if wh.signed { "keep".into() } else { "none".into() };
        self.triggers.name_input.update(cx, |s, cx| s.set_value(wh.name, window, cx));
        self.triggers.custom_secret_input.update(cx, |s, cx| s.set_value("", window, cx));
        self.triggers.filter_input.update(cx, |s, cx| s.set_value(wh.filter_lines, window, cx));
        cx.notify();
    }

    pub(super) fn start_new_trigger_from_preset(&mut self, preset_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let pr = TRIGGER_PRESETS.iter().find(|p| p.id == preset_id).unwrap_or(&TRIGGER_PRESETS[0]);
        self.triggers.creating_new = true;
        self.triggers.confirm_delete = None;
        self.triggers.form_error = None;
        self.triggers.secret_mode = pr.secret_mode.to_string();

        let mut candidate = pr.id.to_string();
        let mut n = 2usize;
        while self.triggers.items.iter().any(|w| w.name == candidate) {
            candidate = format!("{}-{n}", pr.id);
            n += 1;
        }
        self.triggers.name_input.update(cx, |s, cx| s.set_value(candidate, window, cx));
        self.triggers.custom_secret_input.update(cx, |s, cx| s.set_value("", window, cx));
        self.triggers.filter_input.update(cx, |s, cx| s.set_value(pr.filter_lines.to_string(), window, cx));
        cx.notify();
    }

    pub(super) fn save_current_trigger(&mut self, cx: &mut Context<Self>) {
        let Some(bot_id) = self.settings.clone() else { return };
        let name = self.triggers.name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            let msg = t("Enter a trigger name before saving.").to_string();
            self.triggers.form_error = Some(msg.clone());
            self.model.set_status(msg);
            cx.notify();
            return;
        }
        if !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_') {
            let msg = t("Trigger name may only contain lowercase letters, digits, `-`, and `_`.").to_string();
            self.triggers.form_error = Some(msg.clone());
            self.model.set_status(msg);
            cx.notify();
            return;
        }
        let custom_sec = self.triggers.custom_secret_input.read(cx).value().trim().to_string();
        if self.triggers.secret_mode == "custom" && custom_sec.is_empty() && self.triggers.creating_new {
            let msg = t("Paste a signing secret or switch signature verification to Auto-generate.").to_string();
            self.triggers.form_error = Some(msg.clone());
            self.model.set_status(msg);
            cx.notify();
            return;
        }
        let filter_lines = self.triggers.filter_input.read(cx).value().to_string();
        let previous_name = if self.triggers.creating_new { None } else { self.triggers.selected.clone() };
        self.triggers.form_error = None;
        self.triggers.pending_select = Some(name.clone());
        self.send(TuiToDaemon::UpsertWebhook {
            spec: Box::new(WebhookUpsert {
                bot_id,
                previous_name,
                name: name.clone(),
                secret_mode: self.triggers.secret_mode.clone(),
                custom_secret: (!custom_sec.is_empty()).then_some(custom_sec),
                filter_lines,
            }),
        });
        self.model.set_status(tf("Saved trigger `{name}`", &[("name", &name)]));
        cx.notify();
    }

    pub(super) fn render_bot_triggers_studio(&self, bot: &str, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let bot_owned = bot.to_string();

        let toolbar = h_flex()
            .pb_3()
            .gap_3()
            .flex_wrap()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w(px(260.))
                    .text_sm()
                    .text_color(c(pal::MUTED))
                    .child(t("Inbound HTTP webhooks wake this bot via the E2EE relay with optional HMAC signature checks and payload filters.")),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .items_center()
                    .child(button("trig-refresh", t("Refresh"), Kind::Quiet).on_click({
                        let b = bot_owned.clone();
                        cx.listener(move |this, _, _, cx| {
                            this.send(TuiToDaemon::ListWebhooks { bot_id: b.clone() });
                            cx.notify();
                        })
                    }))
                    .when(!self.triggers.creating_new, |d| {
                        d.child(
                            button("trig-add", t("+ New trigger"), Kind::Primary).on_click(cx.listener(|this, _, window, cx| {
                                this.start_new_trigger_from_preset("custom-hook", window, cx);
                                this.triggers.name_input.update(cx, |s, cx| s.focus(window, cx));
                            })),
                        )
                    }),
            );

        let mut left_col = v_flex().w(px(248.)).flex_none().gap_2();
        left_col = left_col.child(div().px_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::MUTED)).child(t("Configured triggers")));

        if self.triggers.items.is_empty() {
            left_col = left_col.child(
                div()
                    .px_3()
                    .py_3()
                    .rounded(px(9.))
                    .bg(c(pal::SIDEBAR))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .text_xs()
                    .text_color(c(pal::FAINT))
                    .child(t("No triggers yet")),
            );
        } else {
            for (ix, wh) in self.triggers.items.iter().enumerate() {
                let selected = !self.triggers.creating_new && self.triggers.selected.as_deref() == Some(wh.name.as_str());
                let dot_col = if wh.signed { c(pal::GREEN) } else { c(pal::MUTED) };
                let filter_n = wh.filter_lines.lines().filter(|l| !l.trim().is_empty()).count();
                let sub_txt = if filter_n == 0 {
                    t("All events").to_string()
                } else {
                    tf("{n} filter rule(s)", &[("n", &filter_n)])
                };
                let nm_sel = wh.name.clone();
                let url_copy = wh.url.clone();
                let nm_test = wh.name.clone();
                let bot_test = bot_owned.clone();

                left_col = left_col.child(
                    v_flex()
                        .id(("trig-card", ix))
                        .px_3()
                        .py_2p5()
                        .gap_1()
                        .rounded(px(9.))
                        .border_1()
                        .cursor_pointer()
                        .when(selected, |d| d.bg(c(pal::SURFACE)).border_color(c(pal::FAINT)))
                        .when(!selected, |d| d.bg(c(pal::SIDEBAR)).border_color(c(pal::LINE)).hover(|s| s.bg(c(pal::HOVER))))
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(div().size(px(7.)).rounded_full().flex_none().bg(dot_col))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .font_family(mono.clone())
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c(pal::TEXT))
                                        .child(wh.name.clone()),
                                )
                                .child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded(px(4.))
                                        .bg(c(pal::BG))
                                        .text_size(px(10.))
                                        .text_color(if wh.signed { c(pal::GREEN) } else { c(pal::MUTED) })
                                        .child(if wh.signed { t("Signed") } else { t("Open") }),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_1p5()
                                .items_center()
                                .child(div().flex_1().min_w_0().truncate().text_size(px(11.)).text_color(c(pal::FAINT)).child(sub_txt))
                                .child(
                                    div()
                                        .id(("trig-copy-url", ix))
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded(px(4.))
                                        .bg(c(pal::BG))
                                        .text_size(px(10.))
                                        .cursor_pointer()
                                        .text_color(c(pal::MUTED))
                                        .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                        .child(t("Copy URL"))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            cx.write_to_clipboard(ClipboardItem::new_string(url_copy.clone()));
                                            this.model.set_status(t("Copied webhook URL").into());
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .id(("trig-test-run", ix))
                                        .size(px(20.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(4.))
                                        .bg(c(pal::BG))
                                        .cursor_pointer()
                                        .text_color(c(pal::MUTED))
                                        .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                        .child(Icon::from(Ico::Play).size(px(10.)))
                                        .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Send test event")).build(window, cx))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            cx.stop_propagation();
                                            this.send(TuiToDaemon::TestWebhook { bot_id: bot_test.clone(), name: nm_test.clone() });
                                            this.model.set_status(tf("Sent test event to `{name}`", &[("name", &nm_test)]));
                                            cx.notify();
                                        })),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| this.select_trigger_card(&nm_sel, window, cx))),
                );
            }
        }

        left_col = left_col.child(div().pt_2().px_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::MUTED)).child(t("1-click presets")));
        for (ix, pr) in TRIGGER_PRESETS.iter().enumerate() {
            let pid = pr.id;
            left_col = left_col.child(
                v_flex()
                    .id(("trig-preset", ix))
                    .px_3()
                    .py_2()
                    .gap_0p5()
                    .rounded(px(9.))
                    .border_1()
                    .cursor_pointer()
                    .bg(c(pal::SIDEBAR))
                    .border_color(c(pal::LINE))
                    .hover(|s| s.bg(c(pal::HOVER)))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(div().flex_1().min_w_0().truncate().text_xs().font_weight(FontWeight::MEDIUM).text_color(c(pal::TEXT)).child(t(pr.title)))
                            .child(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(px(4.))
                                    .bg(c(pal::BG))
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c(pal::TEXT))
                                    .child(t("+ New")),
                            ),
                    )
                    .child(div().min_w_0().truncate().text_size(px(11.)).text_color(c(pal::FAINT)).child(t(pr.desc)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.start_new_trigger_from_preset(pid, window, cx);
                        this.triggers.name_input.update(cx, |s, cx| s.focus(window, cx));
                    })),
            );
        }

        let right_col = self.render_trigger_editor(&mono, &bot_owned, cx);

        v_flex()
            .pb_6()
            .child(toolbar)
            .child(h_flex().gap_4().items_start().child(left_col).child(div().flex_1().min_w_0().child(right_col)))
            .into_any_element()
    }

    fn render_trigger_editor(&self, mono: &SharedString, bot: &str, cx: &mut Context<Self>) -> AnyElement {
        let creating = self.triggers.creating_new || self.triggers.selected.is_none();
        let current = (!creating)
            .then(|| self.triggers.selected.as_deref().and_then(|nm| self.triggers.items.iter().find(|w| w.name == nm)))
            .flatten();

        let title = if creating {
            t("New webhook trigger").to_string()
        } else {
            current.map(|w| w.name.clone()).unwrap_or_else(|| t("Trigger").to_string())
        };
        let submit_label = if creating { t("Create trigger") } else { t("Save changes") };

        let mut outer = v_flex().gap_3p5();

        if !self.triggers.relay_configured {
            outer = outer.child(
                h_flex()
                    .px_4()
                    .py_2p5()
                    .gap_3()
                    .items_center()
                    .rounded(px(10.))
                    .bg(c(pal::AMBER_BG))
                    .border_1()
                    .border_color(c(pal::AMBER).opacity(0.45))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(c(pal::AMBER))
                            .child(t("relay_url is not configured in config.toml — set it to receive external webhooks without port forwarding.")),
                    )
                    .child(button("trig-open-cfg", "config.toml", Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                        this.open_app_settings(Some(1), cx);
                    }))),
            );
        }

        if let Some((rev_hook, rev_secret)) = self.triggers.revealed_secret.as_ref() {
            let sec_to_copy = rev_secret.clone();
            outer = outer.child(
                h_flex()
                    .px_4()
                    .py_2p5()
                    .gap_2p5()
                    .items_center()
                    .rounded(px(10.))
                    .bg(c(pal::GREEN).opacity(0.12))
                    .border_1()
                    .border_color(c(pal::GREEN).opacity(0.45))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c(pal::GREEN))
                                    .child(tf("Signing secret ready for `{name}`", &[("name", rev_hook)])),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(c(pal::MUTED))
                                    .child(t("Copy this secret into GitHub / Linear Webhook Secret (shown only right after creation or rotation).")),
                            ),
                    )
                    .child(button("trig-copy-secret", t("Copy secret"), Kind::Primary).on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(sec_to_copy.clone()));
                        this.model.set_status(t("Copied signing secret to clipboard").into());
                        cx.notify();
                    })))
                    .child(button("trig-dismiss-secret", t("Dismiss"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                        this.triggers.revealed_secret = None;
                        cx.notify();
                    }))),
            );
        }

        let mode_choices: Vec<(&'static str, &'static str)> = if !creating && current.is_some_and(|w| w.signed) {
            vec![
                ("keep", t("Keep secret")),
                ("rotate", t("Rotate secret")),
                ("custom", t("Paste secret")),
                ("none", t("Unsigned")),
            ]
        } else {
            vec![
                ("auto", t("Auto-generate secret")),
                ("custom", t("Paste secret")),
                ("none", t("Unsigned")),
            ]
        };

        let secret_pills = mode_choices
            .into_iter()
            .enumerate()
            .map(|(ix, (val, label))| {
                let on = self.triggers.secret_mode == val;
                div()
                    .id(("trig-sec-mode", ix))
                    .px_2p5()
                    .py_1()
                    .rounded(px(6.))
                    .text_xs()
                    .cursor_pointer()
                    .when(on, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)).font_weight(FontWeight::MEDIUM))
                    .when(!on, |d| d.text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.triggers.secret_mode = val.to_string();
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect::<Vec<_>>();

        let mut pane = v_flex()
            .p_5()
            .gap_3p5()
            .rounded(px(12.))
            .bg(c(pal::SIDEBAR))
            .border_1()
            .border_color(c(pal::LINE))
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().text_base().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::TEXT)).child(title))
                    .when_some(current, |d, cur| {
                        let b_t = bot.to_string();
                        let n_t = cur.name.clone();
                        d.child(button("trig-test-btn", t("▶ Send test event"), Kind::Quiet).on_click(cx.listener(move |this, _, _, cx| {
                            this.send(TuiToDaemon::TestWebhook { bot_id: b_t.clone(), name: n_t.clone() });
                            this.model.set_status(tf("Sent test event to `{name}`", &[("name", &n_t)]));
                            cx.notify();
                        })))
                    }),
            );

        if let Some(err) = self.triggers.form_error.as_ref() {
            pane = pane.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .bg(c(pal::ROSE).opacity(0.14))
                    .border_1()
                    .border_color(c(pal::ROSE).opacity(0.45))
                    .text_xs()
                    .text_color(c(pal::ROSE))
                    .child(err.clone()),
            );
        }

        if let Some(cur) = current {
            let url_str = cur.url.clone();
            let url_copy = cur.url.clone();
            pane = pane.child(field_row(
                t("Webhook URL"),
                Some(t("POST JSON or form events to this URL (Content-Type: application/json)").into()),
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .px_3()
                            .py_1p5()
                            .rounded(px(7.))
                            .bg(c(pal::BG))
                            .border_1()
                            .border_color(c(pal::LINE))
                            .font_family(mono.clone())
                            .text_xs()
                            .text_color(c(pal::MUTED))
                            .truncate()
                            .child(url_str),
                    )
                    .child(button("trig-url-copy-main", t("Copy URL"), Kind::Quiet).on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(url_copy.clone()));
                        this.model.set_status(t("Copied webhook URL").into());
                        cx.notify();
                    })))
                    .into_any_element(),
            ));
        }

        pane = pane
            .child(field_row(
                t("Trigger name"),
                Some(t("Identifier shown in `[webhook <name>]` messages (lowercase letters, digits, `-`, `_`)").into()),
                Input::new(&self.triggers.name_input).font_family(mono.clone()).text_xs().into_any_element(),
            ))
            .child(field_row(
                t("Signature verification"),
                Some(t("Verifies GitHub X-Hub-Signature-256, Slack X-Slack-Signature, or Linear-Signature before waking the bot").into()),
                h_flex().flex_wrap().p_0p5().gap_0p5().rounded(px(8.)).bg(c(pal::BG)).border_1().border_color(c(pal::LINE)).children(secret_pills).into_any_element(),
            ));

        if self.triggers.secret_mode == "custom" {
            pane = pane.child(field_row(
                t("Signing secret"),
                Some(t("Stored in bots/<bot>/webhooks.json (0600) and never written to chat or logs").into()),
                Input::new(&self.triggers.custom_secret_input).text_xs().into_any_element(),
            ));
        }

        pane = pane.child(field_row(
            t("Event & payload filter"),
            Some(t("Optional `field = val1, val2` per line (`header.x-github-event = pull_request`, `action = opened`). Empty accepts all.").into()),
            div()
                .h(px(110.))
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                    let k = &ev.keystroke;
                    if (k.modifiers.control || k.modifiers.platform) && k.key.eq_ignore_ascii_case("s") {
                        this.save_current_trigger(cx);
                        cx.stop_propagation();
                    }
                }))
                .child(Input::new(&self.triggers.filter_input).font_family(mono.clone()).text_xs().h_full())
                .into_any_element(),
        ));

        let mut footer = h_flex().pt_2().border_t_1().border_color(c(pal::LINE)).gap_2().items_center();
        if creating {
            if !self.triggers.items.is_empty() {
                footer = footer.child(button("trig-cancel-new", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, window, cx| {
                    this.triggers.creating_new = false;
                    if let Some(nm) = this.triggers.selected.clone() {
                        this.select_trigger_card(&nm, window, cx);
                    }
                    cx.notify();
                })));
            }
        } else if let Some(cur) = current {
            let cur_nm = cur.name.clone();
            let confirming = self.triggers.confirm_delete.as_deref() == Some(cur_nm.as_str());
            if confirming {
                let d_bot = bot.to_string();
                let d_nm = cur_nm.clone();
                footer = footer
                    .child(button("trig-del-confirm", t("Confirm delete"), Kind::Danger).on_click(cx.listener(move |this, _, _, cx| {
                        this.triggers.confirm_delete = None;
                        this.triggers.selected = None;
                        this.send(TuiToDaemon::DeleteWebhook { bot_id: d_bot.clone(), name: d_nm.clone() });
                        cx.notify();
                    })))
                    .child(button("trig-del-cancel", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                        this.triggers.confirm_delete = None;
                        cx.notify();
                    })));
            } else {
                footer = footer.child(button("trig-del-ask", t("Delete trigger"), Kind::Quiet).on_click(cx.listener(move |this, _, _, cx| {
                    this.triggers.confirm_delete = Some(cur_nm.clone());
                    cx.notify();
                })));
            }
        }

        footer = footer
            .child(div().flex_1())
            .child(button("trig-save", submit_label, Kind::Primary).on_click(cx.listener(|this, _, _, cx| this.save_current_trigger(cx))));

        outer = outer.child(pane.child(footer));

        // 直近の着信ログカード
        let mut log_card = v_flex()
            .p_4()
            .gap_2()
            .rounded(px(12.))
            .bg(c(pal::SIDEBAR))
            .border_1()
            .border_color(c(pal::LINE))
            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::MUTED)).child(t("Recent deliveries")));

        if self.triggers.recent_calls.is_empty() {
            log_card = log_card.child(div().text_xs().text_color(c(pal::FAINT)).child(t("No webhook requests recorded yet.")));
        } else {
            for (ix, call) in self.triggers.recent_calls.iter().take(12).enumerate() {
                let (badge_col, badge_lbl) = match call.result.as_str() {
                    "delivered" => (c(pal::GREEN), t("Delivered")),
                    "bad_signature" => (c(pal::ROSE), t("Bad signature")),
                    _ => (c(pal::MUTED), t("Filtered")),
                };
                log_card = log_card.child(
                    h_flex()
                        .id(("trig-log-row", ix))
                        .px_2p5()
                        .py_1p5()
                        .gap_2()
                        .items_center()
                        .rounded(px(7.))
                        .bg(c(pal::BG))
                        .border_1()
                        .border_color(c(pal::LINE))
                        .child(
                            div()
                                .px_1p5()
                                .py_0p5()
                                .rounded(px(4.))
                                .bg(badge_col.opacity(0.15))
                                .text_size(px(10.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(badge_col)
                                .child(badge_lbl),
                        )
                        .child(div().font_family(mono.clone()).text_xs().font_weight(FontWeight::MEDIUM).text_color(c(pal::TEXT)).child(call.hook.clone()))
                        .child(div().flex_1().min_w_0().truncate().text_xs().text_color(c(pal::MUTED)).child(call.note.clone()))
                        .child(div().flex_none().font_family(mono.clone()).text_size(px(10.5)).text_color(c(pal::FAINT)).child(call.at.clone())),
                );
            }
        }

        outer.child(log_card).into_any_element()
    }
}
