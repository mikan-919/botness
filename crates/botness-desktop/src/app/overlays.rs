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
            Cmd::Settings => IconName::Settings.into(),
            Cmd::Diagnostics => IconName::Info.into(),
            Cmd::ToggleWorkspace => IconName::PanelRight.into(),
            Cmd::ToggleTerminal => IconName::SquareTerminal.into(),
            Cmd::NewTerminal => IconName::Plus.into(),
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
            div()
                .absolute()
                .size_full()
                .top_0()
                .left_0()
                .flex()
                .justify_center()
                .items_start()
                .pt(px(96.))
                .bg(gpui::black().opacity(0.35))
                .child(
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
                .child(div().w(px(176.)).flex_none().whitespace_nowrap().font_family(mono.clone()).text_xs().font_weight(FontWeight::MEDIUM).text_color(c(pal::TEXT)).child(cmd.usage))
                .child(div().flex_1().min_w_0().truncate().text_xs().text_color(c(pal::MUTED)).child(t(cmd.desc)))
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| {
                    this.accept_slash(Some(i), window, cx);
                    cx.stop_propagation();
                }))
        });
        // 全部並べると会話を覆うので、8 行ほどの高さで中を送る
        Some(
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
                .children(rows)
                .into_any_element(),
        )
    }

    /// モデルを切り替えるポップオーバーに並べるモデル。今のモデル、前に選んだモデル（新しい順）、その Bot のプロバイダが返した一覧の順で、
    /// 打った文字で絞り込む。打った文字と同じものがあれば先頭に置く（Enter でそれを選ぶ）
    pub(super) fn picker_list(&self, cx: &App) -> Vec<String> {
        let cur = self.model.selected_bot().map(|b| b.model_id.clone()).unwrap_or_default();
        let fetched = match &self.picker_models {
            Some((_, Some(Ok(list)))) => list.as_slice(),
            _ => &[],
        };
        // 前に選んだモデルは builtin のもの。ACP の Bot にはエージェントが返したものだけを出す
        let acp = self.model.selected_bot().is_some_and(|b| b.harness.starts_with("acp:"));
        pick_models(&cur, if acp { &[] } else { &self.recent_models }, fetched, self.model_picker_input.read(cx).value().trim())
    }

    /// T3 Code 式のインライン・モデル切替ポップオーバー。↑↓ で選び、Enter で選んだモデルにする（一覧に無い名前は打ったまま使う）
    pub(super) fn render_model_picker(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.model_picker_open {
            return None;
        }
        let cur = self.model.selected_bot().map(|b| b.model_id.clone()).unwrap_or_default();
        let fetched = self.picker_models.as_ref().and_then(|(_, r)| r.as_ref());
        let models = self.picker_list(cx);
        let sel = self.picker_sel.min(models.len().saturating_sub(1));
        let n = models.len();
        let note = match fetched {
            None => Some(t("Loading models…").to_string()),
            Some(Err(e)) => Some(tf("Couldn't list models ({e}). Type the model id.", &[("e", e)])),
            Some(Ok(_)) => None,
        };
        let mono = cx.theme().mono_font_family.clone();
        let list = models.into_iter().enumerate().map(|(i, m)| {
            let active = m == cur;
            let pick = m.clone();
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
                .child(div().flex_1().min_w_0().truncate().font_family(mono.clone()).text_xs().child(m))
                .when(active, |d| d.child(Icon::new(IconName::Check).size_3p5().text_color(c(pal::GREEN))))
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| {
                    this.apply_inline_model(pick.clone(), window, cx);
                    cx.stop_propagation();
                }))
        });
        Some(
            div()
                .occlude()
                .capture_action(cx.listener(move |this, _: &MoveUp, _, cx| {
                    this.picker_sel = this.picker_sel.min(n.saturating_sub(1)).checked_sub(1).unwrap_or(n.saturating_sub(1));
                    cx.notify();
                    cx.stop_propagation();
                }))
                .capture_action(cx.listener(move |this, _: &MoveDown, _, cx| {
                    this.picker_sel = if this.picker_sel + 1 >= n { 0 } else { this.picker_sel + 1 };
                    cx.notify();
                    cx.stop_propagation();
                }))
                // 絞り込みの欄で Esc を押したら閉じて、入力欄に戻る
                .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                    this.model_picker_open = false;
                    this.prompt.update(cx, |s, cx| s.focus(window, cx));
                    cx.notify();
                    cx.stop_propagation();
                }))
                .absolute()
                .bottom(px(56.))
                .left_0()
                .w(px(340.))
                .p_2()
                .rounded(px(12.))
                .bg(c(pal::SIDEBAR))
                .border_1()
                .border_color(c(pal::LINE))
                .shadow_lg()
                .child(
                    v_flex()
                        .gap_1p5()
                        .child(
                            h_flex()
                                .px_1()
                                .items_center()
                                .child(div().flex_1().text_xs().font_weight(FontWeight::MEDIUM).text_color(c(pal::MUTED)).child(t("Switch model")))
                                .child(
                                    div()
                                        .id("model-picker-close")
                                        .p_0p5()
                                        .rounded(px(4.))
                                        .cursor_pointer()
                                        .text_color(c(pal::FAINT))
                                        .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                        .child(Icon::new(IconName::Close).size_3p5())
                                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                                            this.model_picker_open = false;
                                            cx.notify();
                                            cx.stop_propagation();
                                        })),
                                ),
                        )
                        .child(Input::new(&self.model_picker_input).text_xs())
                        .children(note.map(|n| div().px_1().text_xs().text_color(c(pal::FAINT)).child(n)))
                        .child(div().max_h(px(220.)).child(v_flex().gap_0p5().children(list)).overflow_y_scrollbar()),
                )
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
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                            this.remove_stash(i, cx);
                            cx.stop_propagation();
                        })),
                )
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, window, cx| {
                    this.pop_stash(i, window, cx);
                    cx.stop_propagation();
                }))
        });
        Some(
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
                                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| {
                                            this.stash_open = false;
                                            cx.notify();
                                            cx.stop_propagation();
                                        })),
                                ),
                        )
                        .when(self.prompt_stash.is_empty(), |d| d.child(div().px_2().py_1().text_xs().text_color(c(pal::FAINT)).child(t("No stashed drafts"))))
                        .child(div().max_h(px(220.)).child(v_flex().gap_0p5().children(rows)).overflow_y_scrollbar()),
                )
                .into_any_element(),
        )
    }

    /// 右側スプリットペインの 1 行を描画する（左ペインと全く同じ render_entry / render_group を再利用）
    pub(super) fn render_split_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(split_id) = self.split_bot.clone() else {
            return div().into_any_element();
        };
        let mut target = Some(split_id);
        std::mem::swap(&mut self.model.selected, &mut target);
        let row = match self.split_rows.get(ix).cloned() {
            Some(Row::Entry(seq)) => match self.model.entry(seq).cloned() {
                Some(e) => {
                    self.want_images(&e);
                    self.render_entry(&e, window, cx)
                }
                None => div().into_any_element(),
            },
            Some(Row::Group { seqs, live }) => self.render_group(&seqs, live, ix + 1 == self.split_rows.len(), window, cx),
            None => div().into_any_element(),
        };
        std::mem::swap(&mut self.model.selected, &mut target);
        centered(row).into_any_element()
    }

    /// Orca 式の 2 Bot 同時操作スプリットペイン（左と同じタイムライン＋判断待ち＋専用入力欄）。
    /// caption_room なら、見出しの右端をウィンドウのボタン（OWN_TITLEBAR）の分だけ空ける
    pub(super) fn render_split_pane(&mut self, caption_room: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let bot_id = self.split_bot.clone()?;
        if self.model.selected.as_deref() == Some(bot_id.as_str()) {
            return None;
        }
        let b = self.model.bots.iter().find(|b| b.bot_id == bot_id)?.clone();
        if self.split_placeholder_for.as_deref() != Some(bot_id.as_str()) {
            self.split_placeholder_for = Some(bot_id.clone());
            let name = b.name.clone();
            self.split_prompt.update(cx, |s, cx| s.set_placeholder(tf("Message {who}…", &[("who", &name)]), window, cx));
        }
        // 右ペインの Bot の判断待ち項目があれば入力欄の上に重ねる
        let waiting: Vec<(usize, BotItemSummary)> = self
            .model
            .items
            .iter()
            .enumerate()
            .filter(|(_, i)| i.bot_id == bot_id)
            .map(|(ix, i)| (ix, i.clone()))
            .collect();
        let more = waiting.len().saturating_sub(1);
        let decision = waiting.first().map(|(ix, i)| self.render_decision(*ix, i, false, window, cx));

        let focus_id = bot_id.clone();
        let stop_id = bot_id.clone();
        let is_running = matches!(b.status, BotStatus::Running);
        let input_row = h_flex()
            // 左の入力欄と同じく、Enter で送り（Ctrl+Enter は割り込み）、Shift+Enter で改行する
            .capture_action(cx.listener(|this, a: &Enter, window, cx| {
                this.send_split_prompt(a.secondary, window, cx);
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|this, _: &crate::keys::NewLine, window, cx| this.split_prompt.update(cx, |s, cx| s.replace("\n", window, cx))))
            .px_3p5()
            .py_2p5()
            .gap_2()
            .items_center()
            .child(div().flex_1().min_w_0().child(Input::new(&self.split_prompt).appearance(false)))
            // 左の入力欄と同じアイコンのボタン。作業中は中断のボタンも出す
            .when(is_running, |d| {
                d.child(composer_button("split-stop", Ico::Stop, t("Interrupt"), false).on_click(cx.listener(move |this, _, _, cx| {
                    this.send(TuiToDaemon::CancelBot { bot_id: stop_id.clone() });
                    cx.notify();
                })))
            })
            .child(composer_button("split-send", IconName::ArrowUp, t("Send"), true).when(self.split_prompt.read(cx).value().trim().is_empty(), |d| d.opacity(0.35)).on_click(
                cx.listener(|this, _, window, cx| {
                    this.send_split_prompt(false, window, cx);
                }),
            ));

        let composer = v_flex()
            // T3 Code の入力欄: 角丸 16、地より少し明るい面、白 7% の縁、影なし（判断待ちのときは縁を琥珀にする）
            .rounded(px(16.))
            .bg(c(pal::SURFACE).opacity(0.5))
            .border_1()
            .border_color(if decision.is_some() { c(pal::AMBER) } else { gpui::white().opacity(0.07) })
            .overflow_hidden()
            .children(decision)
            .when(more > 0, |d| {
                d.child(
                    div()
                        .id("split-composer-more")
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

        let info_row = h_flex()
            .px_1()
            .pt_0p5()
            .gap_3()
            .items_center()
            .text_xs()
            .text_color(c(pal::FAINT))
            .child(h_flex().gap_1().items_center().child(Icon::new(Ico::Brain).size_3p5()).child(b.model_label()));

        Some(
            v_flex()
                .size_full()
                .bg(c(pal::BG))
                .child(
                    h_flex()
                        .h(px(SIDE_TOP))
                        .flex_none()
                        .px_5()
                        .when(caption_room, |d| d.pr(px(20. + 3. * CAPTION_W)))
                        .gap_2p5()
                        .items_center()
                        .border_b_1()
                        .border_color(c(pal::LINE))
                        .child(avatar(bot_color(&b.bot_id, b.color.as_deref()), b.icon.as_deref(), &b.name, 22.))
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).truncate().child(b.name.clone()))
                        // 状態は左の見出しと同じ印と語。モデルは下の行に出す
                        .child(
                            h_flex()
                                .flex_1()
                                .gap_1()
                                .items_center()
                                .text_xs()
                                .text_color(if b.status == BotStatus::WaitingItem { c(pal::AMBER) } else { c(pal::MUTED) })
                                .when(!matches!(b.status, BotStatus::Idle | BotStatus::Stopped), |d| d.child(status_dot("split-dot", b.status)))
                                .child(status_word(b.status)),
                        )
                        // 見出しはウィンドウをつかむ場所の上にあるので、ボタンは occlude で押せるようにする
                        .child(button("split-focus", t("Swap"), Kind::Quiet).occlude().on_click(cx.listener(move |this, _, window, cx| {
                            let prev = this.model.selected.clone();
                            this.select_bot(focus_id.clone(), window, cx);
                            this.split_bot = prev;
                            this.sync_rows();
                            cx.notify();
                        })))
                        .child(
                            div()
                                .id("split-close")
                                .occlude()
                                .p_1()
                                .rounded(px(6.))
                                .cursor_pointer()
                                .text_color(c(pal::MUTED))
                                .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                                .child(Icon::new(IconName::Close).size_4())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.split_bot = None;
                                    this.sync_rows();
                                    cx.notify();
                                })),
                        ),
                )
                .child(div().flex_1().min_h_0().child(list(self.split_list.clone(), cx.processor(Self::render_split_row)).size_full().pb_4()))
                .child(centered(v_flex().px_6().pb_4().pt_2().gap_1p5().child(composer).child(info_row)))
                .into_any_element(),
        )
    }
}
