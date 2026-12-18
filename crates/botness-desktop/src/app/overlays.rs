use super::*;

impl BotnessApp {
    /// サイドバーの並びで次（1）か前（-1）の Bot を開く
    pub(super) fn step_bot(&mut self, dir: isize, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.model.bots.len() as isize;
        if n == 0 {
            return;
        }
        let cur = self.model.selected.as_ref().and_then(|s| self.model.bots.iter().position(|b| &b.bot_id == s)).map_or(-1, |i| i as isize);
        let next = (cur + dir).rem_euclid(n) as usize;
        let id = self.model.bots[next].bot_id.clone();
        self.select_bot(id, window, cx);
    }

    /// サイドバーに見えている並び（閉じたグループのメンバーは数えない）で n 番目の Bot を開く（Ctrl+1〜9）
    pub(super) fn jump_bot(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let shown = crate::model::side_rows(&self.model.bots, &self.collapsed_groups).into_iter().filter_map(|r| match r {
            crate::model::SideRow::Bot { ix, .. } => Some(ix),
            _ => None,
        });
        if let Some(id) = shown.into_iter().nth(n).and_then(|ix| self.model.bots.get(ix)).map(|b| b.bot_id.clone()) {
            self.select_bot(id, window, cx);
        }
    }

    /// コマンドパレットの行の頭の印。Bot はアバター、ほかはすることのアイコン
    fn palette_glyph(&self, cmd: &crate::keys::Cmd) -> AnyElement {
        use crate::keys::Cmd;
        let icon: Icon = match cmd {
            Cmd::Bot(id) => return self.bot_avatar(id, 18.).into_any_element(),
            Cmd::Events => IconName::Bell.into(),
            Cmd::Inbox => IconName::Inbox.into(),
            Cmd::Usage => IconName::ChartPie.into(),
            Cmd::Tasks => Ico::Package.into(),
            Cmd::Providers => Ico::Brain.into(),
            Cmd::Mcp => Ico::Package.into(),
            Cmd::Skills | Cmd::BotSkills => IconName::BookOpen.into(),
            Cmd::Settings => IconName::Settings.into(),
            Cmd::Diagnostics => IconName::Info.into(),
            Cmd::ToggleWorkspace => IconName::PanelRight.into(),
            Cmd::ToggleTerminal => IconName::SquareTerminal.into(),
            Cmd::NewTerminal => IconName::Plus.into(),
            Cmd::SplitRight => Ico::Columns2.into(),
            Cmd::SplitDown => Ico::Rows2.into(),
            Cmd::ClosePane => IconName::Close.into(),
            Cmd::NextPane => IconName::PanelRight.into(),
            Cmd::OpenDiffPane => Ico::FileDiff.into(),
            Cmd::OpenFilesPane => Ico::FileText.into(),
            Cmd::OpenTerminalPane => IconName::SquareTerminal.into(),
            Cmd::ConnectRepo => Ico::FolderOpen.into(),
            Cmd::ParallelRace => Ico::Columns2.into(),
            Cmd::NewBot => IconName::Plus.into(),
            Cmd::BotSoul => Ico::Brain.into(),
            Cmd::BotMemory => Ico::FileText.into(),
            Cmd::BotRoutines => Ico::Refresh.into(),
            Cmd::BotTriggers => IconName::Globe.into(),
            Cmd::OpenEditor => Ico::Code.into(),
            Cmd::Find => IconName::Search.into(),
            Cmd::Checkpoint => IconName::Undo2.into(),
            Cmd::Stash => IconName::GalleryVerticalEnd.into(),
            Cmd::BotSettings => IconName::Settings2.into(),
            Cmd::Interrupt => Ico::Stop.into(),
            Cmd::Start => Ico::Play.into(),
            Cmd::Stop => Ico::Power.into(),
            Cmd::Reload => Ico::Refresh.into(),
            Cmd::Share => IconName::Globe.into(),
            Cmd::Model => Ico::Brain.into(),
            Cmd::Mode => IconName::Eye.into(),
            Cmd::Hit { bot, .. } => return self.bot_avatar(bot, 18.).into_any_element(),
        };
        icon.size_4().text_color(c(pal::MUTED)).into_any_element()
    }

    /// コマンドパレット。画面を少し暗くして上の中央に重ね、打った語で絞った項目を並べる。↑↓ で選び（選んだ行が見えるように中を送る）、
    /// Enter で実行、Esc か外を押すと閉じる
    pub(super) fn render_palette(&self, cx: &mut Context<Self>) -> AnyElement {
        let entries = self.palette_entries(cx);
        let sel = self.palette_sel.min(entries.len().saturating_sub(1));
        let rows = entries.iter().enumerate().map(|(ix, (label, hint, cmd))| {
            h_flex()
                .id(("palette", ix))
                .flex_none()
                .h(px(34.))
                .px(px(10.))
                .gap(px(10.))
                .rounded(px(8.))
                .items_center()
                .text_size(px(13.))
                .cursor_pointer()
                .when(ix == sel, |d| d.bg(c(pal::LINE)))
                .hover(|s| s.bg(c(pal::LINE)))
                .child(div().w(px(18.)).flex_none().flex().justify_center().child(self.palette_glyph(cmd)))
                .child(div().flex_1().min_w_0().truncate().child(label.clone()))
                .child(div().flex_none().text_xs().text_color(c(pal::FAINT)).child(hint.clone()))
                .on_click(cx.listener(move |this, _, window, cx| this.run_palette(Some(ix), window, cx)))
        });
        let n = entries.len();
        deferred(
            div().absolute().size_full().top_0().left_0().flex().justify_center().items_start().pt(px(96.)).bg(gpui::black().opacity(0.35)).child(
                v_flex()
                    .id("palette")
                    .occlude()
                    .w(px(580.))
                    .rounded(px(16.))
                    .bg(c(pal::SIDEBAR))
                    .border_1()
                    .border_color(gpui::white().opacity(0.10))
                    .shadow_lg()
                    .overflow_hidden()
                    .capture_action(cx.listener(move |this, _: &MoveUp, _, cx| {
                        this.palette_sel = this.palette_sel.checked_sub(1).unwrap_or(n.saturating_sub(1));
                        this.palette_scroll.scroll_to_item(this.palette_sel);
                        cx.notify();
                        cx.stop_propagation();
                    }))
                    .capture_action(cx.listener(move |this, _: &MoveDown, _, cx| {
                        this.palette_sel = if this.palette_sel + 1 >= n { 0 } else { this.palette_sel + 1 };
                        this.palette_scroll.scroll_to_item(this.palette_sel);
                        cx.notify();
                        cx.stop_propagation();
                    }))
                    .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                        this.close_palette(window, cx);
                        cx.stop_propagation();
                    }))
                    .on_mouse_down_out(cx.listener(|this, _, window, cx| this.close_palette(window, cx)))
                    .child(
                        h_flex()
                            .px_4()
                            .py_2p5()
                            .gap_2p5()
                            .items_center()
                            .border_b_1()
                            .border_color(c(pal::LINE))
                            .child(Icon::new(IconName::Search).size_4().text_color(c(pal::FAINT)))
                            .child(div().flex_1().child(Input::new(&self.palette_input).appearance(false))),
                    )
                    .child(v_flex().id("palette-list").max_h(px(408.)).p_1p5().overflow_y_scroll().track_scroll(&self.palette_scroll).children(rows)),
            ),
        )
        .with_priority(3)
        .into_any_element()
    }

    /// 会話の中の検索の帯。見出しの下に出し、当たりの数と今の位置、前後へ動くボタン
    pub(super) fn render_find(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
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

    /// `/` スラッシュコマンド補完ポップアップ（T3 Code / Orca 式）
    pub(super) fn render_slash(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.slash.is_empty() || self.mention.is_some() {
            return None;
        }
        let mono = cx.theme().mono_font_family.clone();
        let rows = self.slash.iter().enumerate().map(|(i, cmd)| {
            let on = i == self.slash_sel;
            h_flex()
                .id(("slash-cmd", i))
                .flex_none()
                .h(px(30.))
                .px_3()
                .gap_3()
                .items_center()
                .rounded(px(6.))
                .cursor_pointer()
                .when(on, |d| d.bg(c(pal::SURFACE)))
                .when(!on, |d| d.hover(|s| s.bg(c(pal::HOVER))))
                .child(
                    div()
                        .w(px(176.))
                        .flex_none()
                        .whitespace_nowrap()
                        .font_family(mono.clone())
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c(pal::TEXT))
                        .child(cmd.usage),
                )
                .child(div().flex_1().min_w_0().truncate().text_xs().text_color(c(pal::MUTED)).child(t(cmd.desc)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.accept_slash(Some(i), window, cx);
                        cx.stop_propagation();
                    }),
                )
        });
        // 全部並べると会話を覆うので、8 行ほどの高さで中を送る
        Some(
            deferred(
                v_flex()
                    .id("slash-list")
                    .occlude()
                    .absolute()
                    .bottom(px(56.))
                    .left_0()
                    .right_0()
                    .max_h(px(8. * 30. + 12.))
                    .p_1p5()
                    .rounded(px(12.))
                    .bg(c(pal::SIDEBAR))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .shadow_lg()
                    .overflow_y_scroll()
                    .track_scroll(&self.slash_scroll)
                    .children(rows),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }

    /// T3 Code 式のプロバイダー横断モデル切替ポップオーバー。
    /// 有効な全プロバイダー（Claude Code / Codex / OpenCode / Direct API）ごとにモデルをグループ表示し、↑↓ と Enter でプロバイダー＋モデルを一括切替できる
    pub(super) fn render_model_picker(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.model_picker_open {
            return None;
        }
        let fetched = self.picker_models.as_ref().and_then(|(_, r)| r.as_ref());
        let choices = self.build_picker_choices(cx);
        let sel = self.picker_sel.min(choices.len().saturating_sub(1));
        let n = choices.len();
        let note = match fetched {
            None => Some(t("Loading models…").to_string()),
            Some(Err(e)) if choices.is_empty() => Some(tf("Couldn't list models ({e}). Type the model id.", &[("e", e)])),
            _ => None,
        };
        let mono = cx.theme().mono_font_family.clone();

        let mut rows: Vec<AnyElement> = Vec::new();
        let mut last_prov = String::new();
        for (i, ch) in choices.into_iter().enumerate() {
            if ch.provider_id != last_prov {
                last_prov = ch.provider_id.clone();
                let dot_col = match ch.provider_status.as_str() {
                    "ready" => c(pal::GREEN),
                    "needs_auth" => c(pal::AMBER),
                    _ => c(pal::FAINT),
                };
                rows.push(
                    h_flex()
                        .pt(px(if i == 0 { 2. } else { 8. }))
                        .pb_0p5()
                        .px_2()
                        .gap_1p5()
                        .items_center()
                        .child(div().size(px(6.)).rounded_full().bg(dot_col))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(11.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(pal::MUTED))
                                .child(ch.provider_label.clone()),
                        )
                        .child(div().text_size(px(10.)).font_family(mono.clone()).text_color(c(pal::FAINT)).child(if ch.is_acp { "ACP" } else { "API" }))
                        .into_any_element(),
                );
            }
            let active = ch.is_active;
            let harness = ch.harness.clone();
            let api_prov = ch.api_provider.clone();
            let mod_id = ch.model_id.clone();
            let prov_lbl = ch.provider_label.clone();
            rows.push(
                h_flex()
                    .id(("model-pick", i))
                    .px_2p5()
                    .py_1()
                    .gap_2()
                    .items_center()
                    .rounded(px(6.))
                    .cursor_pointer()
                    .when(i == sel, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(i != sel, |d| d.text_color(if active { c(pal::TEXT) } else { c(pal::MUTED) }).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                    .child(Icon::new(Ico::Brain).size_3p5().text_color(if active { c(pal::TEXT) } else { c(pal::FAINT) }))
                    .child(div().flex_1().min_w_0().truncate().font_family(mono.clone()).text_xs().child(ch.display_model))
                    .when(active, |d| d.child(Icon::new(IconName::Check).size_3p5().text_color(c(pal::GREEN))))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            if let Some(bot_id) = this.model.selected.clone() {
                                this.apply_provider_model_choice(bot_id, harness.clone(), api_prov.clone(), mod_id.clone(), prov_lbl.clone(), window, cx);
                            }
                            cx.stop_propagation();
                        }),
                    )
                    .into_any_element(),
            );
        }

        Some(
            deferred(
                div()
                    .occlude()
                    .capture_action(cx.listener(move |this, _: &MoveUp, _, cx| {
                        if n > 0 {
                            this.picker_sel = this.picker_sel.min(n.saturating_sub(1)).checked_sub(1).unwrap_or(n.saturating_sub(1));
                            cx.notify();
                        }
                        cx.stop_propagation();
                    }))
                    .capture_action(cx.listener(move |this, _: &MoveDown, _, cx| {
                        if n > 0 {
                            this.picker_sel = if this.picker_sel + 1 >= n { 0 } else { this.picker_sel + 1 };
                            cx.notify();
                        }
                        cx.stop_propagation();
                    }))
                    .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                        this.model_picker_open = false;
                        this.prompt.update(cx, |s, cx| s.focus(window, cx));
                        cx.notify();
                        cx.stop_propagation();
                    }))
                    .absolute()
                    .bottom(px(56.))
                    .left_0()
                    .w(px(420.))
                    .p_2()
                    .rounded(px(12.))
                    .bg(c(pal::SIDEBAR))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .shadow_lg()
                    .overflow_hidden()
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                h_flex()
                                    .px_1()
                                    .items_center()
                                    .child(div().flex_1().text_xs().font_weight(FontWeight::MEDIUM).text_color(c(pal::MUTED)).child(t("Provider & model")))
                                    .child(
                                        div()
                                            .id("model-picker-close")
                                            .p_0p5()
                                            .rounded(px(4.))
                                            .cursor_pointer()
                                            .text_color(c(pal::FAINT))
                                            .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                            .child(Icon::new(IconName::Close).size_3p5())
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.model_picker_open = false;
                                                    cx.notify();
                                                    cx.stop_propagation();
                                                }),
                                            ),
                                    ),
                            )
                            .child(Input::new(&self.model_picker_input).text_xs())
                            .children(note.map(|n| div().px_1().text_xs().text_color(c(pal::FAINT)).child(n)))
                            .child(div().max_h(px(340.)).child(v_flex().gap_0p5().children(rows)).overflow_y_scrollbar())
                            .child(
                                h_flex()
                                    .id("picker-manage-providers")
                                    .pt_1()
                                    .px_2()
                                    .py_1()
                                    .border_t_1()
                                    .border_color(c(pal::LINE))
                                    .gap_1p5()
                                    .items_center()
                                    .rounded(px(5.))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(c(pal::MUTED))
                                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                    .child(Icon::new(IconName::Settings).size_3())
                                    .child(t("Manage providers…"))
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _, _, cx| {
                                            this.model_picker_open = false;
                                            this.open_app_settings(Some(4), cx);
                                            cx.stop_propagation();
                                        }),
                                    ),
                            ),
                    ),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }

    /// T3 Code 式の Prompt Stash ポップオーバー（退避した下書きの一覧・復元・削除）
    pub(super) fn render_stash_popover(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.stash_open {
            return None;
        }
        let rows = self.prompt_stash.iter().enumerate().map(|(i, text)| {
            let preview = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or(t("(empty)")).to_string();
            h_flex()
                .id(("stash-row", i))
                .px_2p5()
                .py_1p5()
                .gap_2()
                .items_center()
                .rounded(px(6.))
                .cursor_pointer()
                .hover(|s| s.bg(c(pal::HOVER)))
                .child(div().flex_1().min_w_0().truncate().text_xs().text_color(c(pal::TEXT)).child(preview))
                .child(
                    div()
                        .id(("stash-del", i))
                        .p_0p5()
                        .rounded(px(4.))
                        .text_color(c(pal::FAINT))
                        .hover(|s| s.bg(c(pal::SURFACE)).text_color(c(pal::ROSE)))
                        .child(Icon::new(IconName::Close).size_3())
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                this.remove_stash(i, cx);
                                cx.stop_propagation();
                            }),
                        ),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, window, cx| {
                        this.pop_stash(i, window, cx);
                        cx.stop_propagation();
                    }),
                )
        });
        Some(
            deferred(
                div()
                    .occlude()
                    .absolute()
                    .bottom(px(56.))
                    .right_0()
                    .w(px(360.))
                    .p_2()
                    .rounded(px(12.))
                    .bg(c(pal::SIDEBAR))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .shadow_lg()
                    .overflow_hidden()
                    .child(
                        v_flex()
                            .gap_1p5()
                            .child(
                                h_flex()
                                    .px_1()
                                    .items_center()
                                    .child(div().flex_1().text_xs().font_weight(FontWeight::MEDIUM).text_color(c(pal::MUTED)).child(t("Stashed drafts")))
                                    .child(
                                        div()
                                            .id("stash-close")
                                            .p_0p5()
                                            .rounded(px(4.))
                                            .cursor_pointer()
                                            .text_color(c(pal::FAINT))
                                            .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                            .child(Icon::new(IconName::Close).size_3p5())
                                            .on_mouse_down(
                                                MouseButton::Left,
                                                cx.listener(|this, _, _, cx| {
                                                    this.stash_open = false;
                                                    cx.notify();
                                                    cx.stop_propagation();
                                                }),
                                            ),
                                    ),
                            )
                            .when(self.prompt_stash.is_empty(), |d| {
                                d.child(div().px_2().py_1().text_xs().text_color(c(pal::FAINT)).child(t("No stashed drafts")))
                            })
                            .child(div().max_h(px(220.)).child(v_flex().gap_0p5().children(rows)).overflow_y_scrollbar()),
                    ),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}
