//! Bot 設定スタジオの「定期実行（Routines）」タブ（`~/.botness/bots/<bot_id>/routines/<name>.md`）。
//! Orca Bots 流の常駐スタッフ運用（有効／無効の 1 クリック切替、今すぐ 1 回テスト実行、テンプレート作成、Markdown プレビュー／編集）を GUI で完結させる。

use super::*;
use botness_protocol::RoutineSummary;

pub(super) struct RoutineStudio {
    pub items: Vec<RoutineSummary>,
    pub errors: Vec<String>,
    /// 選択中の既存ルーチン名（新規作成中は None）
    pub selected: Option<String>,
    pub creating_new: bool,
    pub preview: bool,
    pub confirm_delete: Option<String>,
    pub name_input: Entity<InputState>,
    pub body_input: Entity<InputState>,
}

pub(super) struct RoutinePreset {
    pub slug: &'static str,
    pub title: &'static str,
    pub desc: &'static str,
    pub content: &'static str,
}

pub(super) const ROUTINE_PRESETS: &[RoutinePreset] = &[
    RoutinePreset {
        slug: "morning-brief",
        title: "Morning briefing",
        desc: "Weekday 09:00 read-only status & task digest",
        content: "---\ncron: 0 9 * * 1-5\nmode: look_around\nenabled: false\n---\nCheck workspace repositories (`git status -sb`, recent commits) and any open shared tasks, then post a concise morning briefing highlighting blockers and suggested priorities.\n",
    },
    RoutinePreset {
        slug: "watch-changes",
        title: "Watch changes",
        desc: "Polls a command every 15m and wakes only when output changes",
        content: "---\ncron: \"*/15 * * * *\"\nmode: look_around\nwatch: git status -sb\nenabled: false\n---\nThe watched command output changed since the last check. Inspect what changed, summarize anything noteworthy, and flag potential issues.\n",
    },
    RoutinePreset {
        slug: "memory-upkeep",
        title: "Nightly memory upkeep",
        desc: "23:00 on active days: distills lessons into MEMORY.md",
        content: "---\ncron: 0 23 * * *\nmode: memory_upkeep\nonly_on_active_days: true\nenabled: true\n---\nReview today's timeline and recent changes. Distill durable architectural facts, gotchas, and user preferences into `MEMORY.md` via `update_memory`, keeping entries concise and up to date.\n",
    },
];

/// YAML フロントマター内の `enabled:` 行を書き換える（無ければ閉じ `---` の直前に足す）。
/// コメントや他のキー、本文は一切壊さない。
pub(super) fn flip_routine_enabled(raw: &str, enabled: bool) -> String {
    let norm = raw.replace("\r\n", "\n");
    let flag = if enabled { "true" } else { "false" };
    let Some((fm, rest)) = norm.strip_prefix("---\n").and_then(|r| r.split_once("\n---")) else {
        return format!("---\nenabled: {flag}\n---\n{norm}");
    };
    let mut replaced = false;
    let mut lines: Vec<String> = fm
        .lines()
        .map(|line| {
            let trimmed = line.split_once(" #").map_or(line, |(l, _)| l).trim();
            if let Some((k, _)) = trimmed.split_once(':') {
                if k.trim() == "enabled" {
                    replaced = true;
                    let comment = line.split_once(" #").map(|(_, c)| format!(" #{c}")).unwrap_or_default();
                    return format!("enabled: {flag}{comment}");
                }
            }
            line.to_string()
        })
        .collect();
    if !replaced {
        lines.push(format!("enabled: {flag}"));
    }
    format!("---\n{}\n---{rest}", lines.join("\n"))
}

fn valid_routine_slug(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn fmt_next_run(ms: Option<i64>, enabled: bool) -> String {
    if !enabled {
        return t("Paused").to_string();
    }
    let Some(ms) = ms else {
        return "—".to_string();
    };
    use chrono::TimeZone;
    let Some(dt) = chrono::Local.timestamp_millis_opt(ms).single() else {
        return "—".to_string();
    };
    if dt.date_naive() == chrono::Local::now().date_naive() {
        dt.format("%H:%M").to_string()
    } else {
        dt.format("%m/%d %H:%M").to_string()
    }
}

fn mode_human(mode: &str) -> &'static str {
    match mode {
        "look_around" => t("Read-only (look_around)"),
        "memory_upkeep" => t("Read + Memory (memory_upkeep)"),
        _ => t("Full tools (normal)"),
    }
}

impl BotnessApp {
    pub(super) fn on_routines_loaded(&mut self, routines: Vec<RoutineSummary>, errors: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.routines.items = routines;
        self.routines.errors = errors;
        self.routines.confirm_delete = None;

        if self.routines.creating_new {
            return;
        }
        if let Some(sel) = self.routines.selected.clone() {
            if let Some(found) = self.routines.items.iter().find(|r| r.name == sel).cloned() {
                self.routines.preview = found.parse_error.is_none();
                let raw = found.raw;
                self.routines.body_input.update(cx, |s, cx| set_text_end(s, raw, window, cx));
                return;
            }
        }
        if let Some(first) = self.routines.items.first().cloned() {
            self.select_routine_item(&first.name.clone(), window, cx);
        } else {
            self.routines.selected = None;
        }
    }

    pub(super) fn select_routine_item(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.routines.items.iter().find(|r| r.name == name).cloned() else { return };
        self.routines.creating_new = false;
        self.routines.selected = Some(item.name.clone());
        self.routines.confirm_delete = None;
        self.routines.preview = item.parse_error.is_none();
        self.routines.name_input.update(cx, |s, cx| set_text_end(s, item.name, window, cx));
        self.routines.body_input.update(cx, |s, cx| set_text_end(s, item.raw, window, cx));
        cx.notify();
    }

    pub(super) fn start_new_routine(&mut self, preset: Option<&RoutinePreset>, window: &mut Window, cx: &mut Context<Self>) {
        let (base_slug, body) = match preset {
            Some(p) => (p.slug, p.content),
            None => ("daily-check", "---\ncron: 0 9 * * *\nmode: look_around\nenabled: false\n---\nSummarize workspace status and any pending tasks.\n"),
        };
        let mut slug = base_slug.to_string();
        let mut n = 2usize;
        while self.routines.items.iter().any(|r| r.name == slug) {
            slug = format!("{base_slug}-{n}");
            n += 1;
        }
        self.routines.creating_new = true;
        self.routines.selected = None;
        self.routines.confirm_delete = None;
        self.routines.preview = false;
        self.routines.name_input.update(cx, |s, cx| set_text_end(s, slug, window, cx));
        self.routines.body_input.update(cx, |s, cx| {
            set_text_end(s, body, window, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    pub(super) fn toggle_routine_enabled(&mut self, name: String, cx: &mut Context<Self>) {
        let Some(bot_id) = self.settings.clone() else { return };
        let Some(item) = self.routines.items.iter().find(|r| r.name == name) else { return };
        let updated = flip_routine_enabled(&item.raw, !item.enabled);
        self.send(TuiToDaemon::SaveRoutine { bot_id, name, content: updated });
        cx.notify();
    }

    pub(super) fn run_routine_now(&mut self, name: String, cx: &mut Context<Self>) {
        let Some(bot_id) = self.settings.clone() else { return };
        self.send(TuiToDaemon::RunRoutineNow { bot_id, name });
        cx.notify();
    }

    pub(super) fn delete_routine(&mut self, name: String, cx: &mut Context<Self>) {
        let Some(bot_id) = self.settings.clone() else { return };
        self.routines.confirm_delete = None;
        if self.routines.selected.as_deref() == Some(name.as_str()) {
            self.routines.selected = None;
        }
        self.send(TuiToDaemon::SaveRoutine { bot_id, name, content: String::new() });
        cx.notify();
    }

    pub(super) fn save_current_routine(&mut self, cx: &mut Context<Self>) {
        let Some(bot_id) = self.settings.clone() else { return };
        let name = if self.routines.creating_new {
            self.routines.name_input.read(cx).value().trim().trim_end_matches(".md").to_string()
        } else if let Some(sel) = &self.routines.selected {
            sel.clone()
        } else {
            return;
        };
        if !valid_routine_slug(&name) {
            self.model.set_status(t("Enter a routine name using a-z, 0-9, _ or -.").to_string());
            cx.notify();
            return;
        }
        let content = self.routines.body_input.read(cx).value().to_string();
        self.routines.creating_new = false;
        self.routines.selected = Some(name.clone());
        self.send(TuiToDaemon::SaveRoutine { bot_id, name, content });
        cx.notify();
    }

    pub(super) fn render_routines_studio(&self, bot: &str, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let selected_item = self.routines.selected.as_ref().and_then(|sel| self.routines.items.iter().find(|r| &r.name == sel));

        // 左列: ルーチン一覧 + 新規作成ボタン（MCP / Skills / Triggers と同じ 248px 幅）
        let left_col = v_flex()
            .w(px(248.))
            .flex_none()
            .h_full()
            .min_h_0()
            .rounded(px(10.))
            .bg(c(pal::SIDEBAR))
            .border_1()
            .border_color(c(pal::LINE))
            .overflow_hidden()
            .child(
                h_flex()
                    .h(px(40.))
                    .px_3()
                    .justify_between()
                    .items_center()
                    .border_b_1()
                    .border_color(c(pal::LINE))
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::MUTED)).child(t("Routines")))
                    .child(
                        div()
                            .id("rt-new-btn")
                            .px_2p5()
                            .py_1()
                            .rounded(px(6.))
                            .bg(c(pal::SURFACE))
                            .border_1()
                            .border_color(c(pal::LINE))
                            .text_xs()
                            .text_color(c(pal::TEXT))
                            .cursor_pointer()
                            .hover(|s| s.bg(c(pal::HOVER)))
                            .child(format!("+ {}", t("New routine")))
                            .on_click(cx.listener(|this, _, window, cx| this.start_new_routine(None, window, cx))),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .p_2()
                    .gap_1p5()
                    .overflow_y_scrollbar()
                    .when(self.routines.items.is_empty(), |d| {
                        d.child(div().p_3().text_xs().line_height(relative(1.6)).text_color(c(pal::FAINT)).child(t("No routines yet")))
                    })
                    .children(self.routines.items.iter().enumerate().map(|(ix, r)| {
                        let is_sel = !self.routines.creating_new && self.routines.selected.as_deref() == Some(r.name.as_str());
                        let name_click = r.name.clone();
                        let name_toggle = r.name.clone();
                        let name_run = r.name.clone();
                        let has_err = r.parse_error.is_some();

                        v_flex()
                            .id(("rt-row", ix))
                            .w_full()
                            .px_2p5()
                            .py_2()
                            .gap_1()
                            .rounded(px(8.))
                            .border_1()
                            .cursor_pointer()
                            .when(is_sel, |d| d.bg(c(pal::SURFACE)).border_color(c(pal::LINE)))
                            .when(!is_sel, |d| d.border_color(gpui::transparent_black()).hover(|s| s.bg(c(pal::HOVER))))
                            .on_click(cx.listener(move |this, _, window, cx| this.select_routine_item(&name_click, window, cx)))
                            .child(
                                h_flex()
                                    .w_full()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        div()
                                            .id(("rt-tog", ix))
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded(px(5.))
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .when(r.enabled, |d| d.bg(c(pal::GREEN).opacity(0.18)).text_color(c(pal::GREEN)))
                                            .when(!r.enabled, |d| d.bg(c(pal::BG)).text_color(c(pal::FAINT)))
                                            .child(if r.enabled { t("ON") } else { t("OFF") })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.toggle_routine_enabled(name_toggle.clone(), cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .font_family(mono.clone())
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(if has_err { c(pal::ROSE) } else { c(pal::TEXT) })
                                            .child(r.name.clone()),
                                    )
                                    .when(!has_err, |d| {
                                        d.child(
                                            div()
                                                .id(("rt-run", ix))
                                                .size(px(22.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .rounded(px(5.))
                                                .text_color(c(pal::MUTED))
                                                .hover(|s| s.bg(c(pal::BG)).text_color(c(pal::TEXT)))
                                                .child(Icon::from(Ico::Play).size_3())
                                                .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Run now")).build(window, cx))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.run_routine_now(name_run.clone(), cx);
                                                })),
                                        )
                                    }),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .justify_between()
                                    .gap_2()
                                    .text_xs()
                                    .text_color(c(pal::FAINT))
                                    .child(div().min_w_0().truncate().font_family(mono.clone()).child(r.spec.clone()))
                                    .child(div().flex_none().child(fmt_next_run(r.next_run_ms, r.enabled))),
                            )
                    })),
            );

        // 右列: 選択中ルーチンの詳細 / 新規作成 / 空状態のテンプレートギャラリー
        let right_col: AnyElement = if !self.routines.creating_new && selected_item.is_none() {
            v_flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .p_6()
                .gap_4()
                .rounded(px(10.))
                .bg(c(pal::SIDEBAR))
                .border_1()
                .border_color(c(pal::LINE))
                .justify_center()
                .child(v_flex().gap_1().child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::TEXT)).child(t("No routines yet"))).child(
                    div().text_sm().text_color(c(pal::MUTED)).child(t("Pick a starter template below or click + New routine to schedule autonomous work.")),
                ))
                .child(v_flex().gap_2p5().children(ROUTINE_PRESETS.iter().enumerate().map(|(ix, p)| {
                    v_flex()
                        .id(("rt-preset-empty", ix))
                        .w_full()
                        .px_4()
                        .py_3()
                        .gap_1()
                        .rounded(px(10.))
                        .bg(c(pal::SURFACE).opacity(0.65))
                        .border_1()
                        .border_color(c(pal::LINE))
                        .cursor_pointer()
                        .hover(|s| s.bg(c(pal::SURFACE)))
                        .on_click(cx.listener(move |this, _, window, cx| this.start_new_routine(Some(&ROUTINE_PRESETS[ix]), window, cx)))
                        .child(
                            h_flex()
                                .justify_between()
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::TEXT)).child(t(p.title)))
                                .child(div().font_family(mono.clone()).text_xs().text_color(c(pal::FAINT)).child(format!("routines/{}.md", p.slug))),
                        )
                        .child(div().text_xs().text_color(c(pal::MUTED)).child(t(p.desc)))
                })))
                .into_any_element()
        } else {
            let preview = self.routines.preview && !self.routines.creating_new;
            let header_bar = h_flex()
                .w_full()
                .min_w_0()
                .px_4()
                .py_2p5()
                .gap_2p5()
                .items_center()
                .border_b_1()
                .border_color(c(pal::LINE))
                .child(if self.routines.creating_new {
                    h_flex()
                        .gap_1p5()
                        .items_center()
                        .child(div().font_family(mono.clone()).text_xs().text_color(c(pal::FAINT)).child("routines/"))
                        .child(
                            div()
                                .w(px(180.))
                                .px_2()
                                .py_0p5()
                                .rounded(px(6.))
                                .bg(c(pal::BG))
                                .border_1()
                                .border_color(c(pal::LINE))
                                .child(Input::new(&self.routines.name_input).font_family(mono.clone()).text_xs().appearance(false)),
                        )
                        .child(div().font_family(mono.clone()).text_xs().text_color(c(pal::FAINT)).child(".md"))
                        .into_any_element()
                } else if let Some(r) = selected_item {
                    let toggle_name = r.name.clone();
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(
                            div()
                                .id("rt-detail-toggle")
                                .px_2()
                                .py_0p5()
                                .rounded(px(5.))
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .cursor_pointer()
                                .when(r.enabled, |d| d.bg(c(pal::GREEN).opacity(0.18)).text_color(c(pal::GREEN)))
                                .when(!r.enabled, |d| d.bg(c(pal::BG)).text_color(c(pal::FAINT)))
                                .child(if r.enabled { t("ON") } else { t("OFF") })
                                .on_click(cx.listener(move |this, _, _, cx| this.toggle_routine_enabled(toggle_name.clone(), cx))),
                        )
                        .child(
                            div()
                                .font_family(mono.clone())
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(pal::TEXT))
                                .child(format!("routines/{}.md", r.name)),
                        )
                        .into_any_element()
                } else {
                    div().into_any_element()
                })
                .child(div().flex_1())
                .when(self.routines.creating_new, |d| {
                    d.children(ROUTINE_PRESETS.iter().enumerate().map(|(ix, p)| {
                        div()
                            .id(("rt-preset-chip", ix))
                            .px_2()
                            .py_1()
                            .rounded(px(6.))
                            .bg(c(pal::SURFACE))
                            .text_xs()
                            .text_color(c(pal::MUTED))
                            .cursor_pointer()
                            .hover(|s| s.text_color(c(pal::TEXT)))
                            .child(t(p.title))
                            .on_click(cx.listener(move |this, _, window, cx| this.start_new_routine(Some(&ROUTINE_PRESETS[ix]), window, cx)))
                    }))
                })
                .when(!self.routines.creating_new, |d| {
                    let Some(r) = selected_item else { return d };
                    let run_name = r.name.clone();
                    let del_name = r.name.clone();
                    let confirming = self.routines.confirm_delete.as_deref() == Some(r.name.as_str());
                    d.when(r.parse_error.is_none(), |d2| {
                        d2.child(
                            button("rt-run-detail", t("Run now"), Kind::Quiet)
                                .on_click(cx.listener(move |this, _, _, cx| this.run_routine_now(run_name.clone(), cx))),
                        )
                    })
                    .child(if confirming {
                        let confirm_name = del_name.clone();
                        button("rt-del-confirm", t("Confirm delete"), Kind::Danger)
                            .on_click(cx.listener(move |this, _, _, cx| this.delete_routine(confirm_name.clone(), cx)))
                    } else {
                        button("rt-del-ask", t("Delete routine"), Kind::Danger).on_click(cx.listener(move |this, _, _, cx| {
                            this.routines.confirm_delete = Some(del_name.clone());
                            cx.notify();
                        }))
                    })
                    .child(
                        h_flex()
                            .p_0p5()
                            .gap_0p5()
                            .rounded(px(7.))
                            .bg(c(pal::BG))
                            .border_1()
                            .border_color(c(pal::LINE))
                            .child(
                                div()
                                    .id("rt-mode-preview")
                                    .px_2p5()
                                    .py_1()
                                    .rounded(px(5.))
                                    .text_xs()
                                    .cursor_pointer()
                                    .when(preview, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                                    .when(!preview, |el| el.text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                                    .child(t("Preview"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.routines.preview = true;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .id("rt-mode-edit")
                                    .px_2p5()
                                    .py_1()
                                    .rounded(px(5.))
                                    .text_xs()
                                    .cursor_pointer()
                                    .when(!preview, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                                    .when(preview, |el| el.text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                                    .child(t("Edit"))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.routines.preview = false;
                                        let inp = this.routines.body_input.clone();
                                        inp.update(cx, |s, cx| s.focus(window, cx));
                                        cx.notify();
                                    })),
                            ),
                    )
                });

            let error_banner = selected_item.and_then(|r| r.parse_error.as_ref()).map(|err| {
                div()
                    .mx_4()
                    .mt_3()
                    .px_3p5()
                    .py_2()
                    .rounded(px(8.))
                    .bg(c(pal::DEL_BG))
                    .border_1()
                    .border_color(c(pal::ROSE).opacity(0.45))
                    .text_xs()
                    .text_color(c(pal::ROSE))
                    .child(tf("Frontmatter error: {err}", &[("err", err)]))
            });

            let detail_body: AnyElement = if preview {
                if let Some(r) = selected_item {
                    let meta_cell = |label: &'static str, val: String, is_mono: bool| {
                        v_flex()
                            .gap_0p5()
                            .px_3()
                            .py_2()
                            .rounded(px(8.))
                            .bg(c(pal::BG).opacity(0.55))
                            .border_1()
                            .border_color(c(pal::LINE))
                            .child(div().text_xs().text_color(c(pal::FAINT)).child(label))
                            .child(div().text_xs().text_color(c(pal::TEXT)).when(is_mono, |d| d.font_family(mono.clone())).child(val))
                    };
                    v_flex()
                        .id("rt-preview-scroll")
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .min_w_0()
                        .px_6()
                        .py_5()
                        .gap_5()
                        .overflow_y_scrollbar()
                        .child(
                            h_flex()
                                .w_full()
                                .flex_wrap()
                                .gap_2p5()
                                .child(meta_cell(t("Schedule"), r.spec.clone(), true))
                                .child(meta_cell(t("Next run"), fmt_next_run(r.next_run_ms, r.enabled), false))
                                .child(meta_cell(t("Tool mode"), mode_human(&r.mode).to_string(), false))
                                .child(meta_cell(t("Active days only"), if r.only_on_active_days { t("Yes") } else { t("Every day") }.to_string(), false))
                                .when_some(r.watch.clone(), |d, w| d.child(meta_cell(t("Watch command"), w, true))),
                        )
                        .child(div().w_full().min_w_0().text_color(c(pal::TEXT)).child(md(format!("rt-md-{bot}-{}", r.name), &r.prompt_body, window, cx)))
                        .into_any_element()
                } else {
                    div().into_any_element()
                }
            } else {
                div()
                    .id("rt-editor-wrap")
                    .flex_1()
                    .min_h_0()
                    .p_2()
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                        let k = &ev.keystroke;
                        if (k.modifiers.control || k.modifiers.platform) && k.key.eq_ignore_ascii_case("s") {
                            this.save_current_routine(cx);
                            cx.stop_propagation();
                        }
                    }))
                    .child(Input::new(&self.routines.body_input).font_family(mono).text_sm().h_full().appearance(false))
                    .into_any_element()
            };

            v_flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .min_h_0()
                .rounded(px(10.))
                .bg(c(pal::SIDEBAR))
                .border_1()
                .border_color(c(pal::LINE))
                .overflow_hidden()
                .child(header_bar)
                .children(error_banner)
                .child(detail_body)
                .into_any_element()
        };

        h_flex().size_full().min_w_0().min_h_0().gap_4().child(left_col).child(right_col).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::flip_routine_enabled;

    #[test]
    fn flip_enabled_updates_existing_or_inserts_cleanly() {
        let src = "---\ncron: 0 9 * * 1-5\nmode: look_around\nenabled: false # keep comment\n---\nGood morning!\n";
        let on = flip_routine_enabled(src, true);
        assert!(on.contains("enabled: true # keep comment"), "{on}");
        assert!(on.ends_with("---\nGood morning!\n"), "{on}");

        let no_key = "---\ncron: 0 23 * * *\nmode: memory_upkeep\n---\nDistill notes.\n";
        let off = flip_routine_enabled(no_key, false);
        assert!(off.contains("\nenabled: false\n---"), "{off}");
    }
}
