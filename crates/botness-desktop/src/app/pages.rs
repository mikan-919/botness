use super::*;

impl BotnessApp {
    /// 共有タスクの一覧のページ。終わっていないものを上に、終わったものを下に並べる。行を押すと中身をその下に開く
    pub(super) fn render_tasks_page(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (done, active): (Vec<_>, Vec<_>) = self.model.tasks.iter().rev().partition(|t| t.status == "done");
        let heading = |s: &'static str| div().mx_3().px(px(10.)).pt_4().pb_1().text_xs().text_color(c(pal::FAINT)).child(s);
        let mut body = v_flex().px_5().pb_8().gap_0p5();
        if !active.is_empty() {
            body = body.child(heading(t("In progress")));
            for (ix, task) in active.iter().enumerate() {
                body = body.child(self.task_row(ix, task, window, cx));
            }
        }
        if !done.is_empty() {
            body = body.child(heading(t("Done")));
            for (ix, task) in done.iter().enumerate() {
                body = body.child(self.task_row(active.len() + ix, task, window, cx));
            }
        }
        if self.model.tasks.is_empty() {
            body = body.child(div().mx_3().px(px(10.)).pt_4().text_sm().text_color(c(pal::MUTED)).child(t("No shared tasks yet")));
        }
        v_flex()
            .size_full()
            .child(div().px_8().pt_8().pb_2().text_2xl().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.9)).child(t("Shared tasks")))
            .child(div().id("tasks-list").flex_1().min_h_0().child(body).overflow_y_scrollbar())
            .into_any_element()
    }

    /// 共有タスクの状態の印と語。進行中は回る印、あなたの承認を待つ段は挙手（琥珀）、失敗は ×、終わったものはチェック、
    /// まだ誰も取っていないものは中の空いた丸。語に色を付けるのは判断待ちと失敗だけ（ほかは印で分かる）
    pub(super) fn task_mark(task: &botness_protocol::SharedTaskSummary, id: impl Into<ElementId>) -> (AnyElement, &'static str, Hsla) {
        match task.status.as_str() {
            "claimed" if task.target_bot.starts_with("human:") => (ico(Ico::Hand, c(pal::AMBER)).into_any_element(), t("Waiting on you"), c(pal::AMBER)),
            "claimed" => (
                Icon::new(IconName::LoaderCircle)
                    .size_3p5()
                    .text_color(c(pal::MUTED))
                    .with_animation(id, Animation::new(Duration::from_millis(900)).repeat(), |i, t| i.transform(Transformation::rotate(percentage(t))))
                    .into_any_element(),
                t("in progress"),
                c(pal::FAINT),
            ),
            "failed" => (ico(IconName::CircleX, c(pal::ROSE)).into_any_element(), t("failed"), c(pal::ROSE)),
            "done" => (ico(IconName::Check, c(pal::FAINT)).into_any_element(), t("done"), c(pal::FAINT)),
            _ => (div().size(px(11.)).rounded_full().border_1().border_color(c(pal::FAINT)).into_any_element(), t("queued"), c(pal::FAINT)),
        }
    }

    /// 共有タスクの 1 行: 状態の印、題、担当、状態の語
    fn task_row(&self, ix: usize, task: &botness_protocol::SharedTaskSummary, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let picked = self.task_preview.as_ref() == Some(&task.task_id);
        let done = task.status == "done";
        let (mark, word, word_color) = Self::task_mark(task, ("task-spin", ix));
        // 人の承認を待つタスク（human:…）は人の印と「あなた」
        let owner: AnyElement = if task.target_bot.starts_with("human:") {
            div().size(px(16.)).flex_none().flex().items_center().justify_center().child(ico(IconName::User, c(pal::FAINT))).into_any_element()
        } else {
            self.bot_avatar(&task.target_bot, 16.).into_any_element()
        };
        let id = task.task_id.clone();
        v_flex()
            .child(
                h_flex()
                    .id(("task", ix))
                    .mx_3()
                    .px(px(10.))
                    .h(px(36.))
                    .gap(px(10.))
                    .rounded(px(8.))
                    .items_center()
                    .text_size(px(13.))
                    .cursor_pointer()
                    .when(picked, |d| d.bg(c(pal::SURFACE)))
                    .when(!picked, |d| d.hover(|s| s.bg(c(pal::HOVER))))
                    .child(div().w(px(16.)).flex_none().flex().justify_center().child(mark))
                    .child(div().flex_1().min_w_0().truncate().text_color(c(if done { pal::MUTED } else { pal::TEXT })).child(task.scope.clone()))
                    .child(
                        h_flex()
                            .w(px(150.))
                            .flex_none()
                            .gap_1p5()
                            .items_center()
                            .child(owner)
                            .child(div().min_w_0().truncate().text_color(c(pal::MUTED)).child(self.task_owner(&task.target_bot))),
                    )
                    .child(div().w(px(64.)).flex_none().text_xs().text_color(word_color).child(word))
                    .on_click(cx.listener(move |this, _, _, cx| this.pick_task(id.clone(), cx))),
            )
            .when(picked, |d| d.child(self.render_task_detail(window, cx)))
            .into_any_element()
    }

    /// 共有タスクの担当の名前。人の承認を待つタスク（human:…）は「あなた」
    pub(super) fn task_owner(&self, target: &str) -> String {
        if target.starts_with("human:") { t("You").to_string() } else { self.model.name_of(target) }
    }

    /// bot_id の Bot のアバター（一覧に無ければ bot_id から色と頭文字を決める）
    pub(super) fn bot_avatar(&self, id: &str, size: f32) -> Div {
        let b = self.model.bots.iter().find(|b| b.bot_id == id);
        avatar(bot_color(id, b.and_then(|b| b.color.as_deref())), b.and_then(|b| b.icon.as_deref()), &self.model.name_of(id), size)
    }

    /// ページの中の小さい見出し
    pub(super) fn section(title: &'static str) -> Div {
        div().px_4().pt_5().pb_1p5().text_xs().text_color(c(pal::FAINT)).child(title)
    }

    /// サイドバーの Bot の行を右クリックしたときのメニュー（Orca の作業場所の右クリック）。選ばなくても、その Bot を動かす・止める・並べるなどができる
    fn bot_menu(&self, b: &botness_protocol::BotSummary, unread: bool, is_split: bool, cx: &mut Context<Self>) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
        let (weak, id, status) = (cx.entity().downgrade(), b.bot_id.clone(), b.status);
        move |menu, _, _| {
            let item = |label: &'static str, icon: Icon, f: fn(&mut BotnessApp, String, &mut Window, &mut Context<BotnessApp>)| {
                let (weak, id) = (weak.clone(), id.clone());
                PopupMenuItem::new(label).icon(icon).on_click(move |_, window, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        f(this, id.clone(), window, cx);
                        cx.notify();
                    });
                })
            };
            menu.item(item(if is_split { t("Close the side view") } else { t("Open side by side") }, Icon::new(IconName::PanelRight), |this, id, _, cx| this.toggle_split_bot(id, cx)))
                .item(match status {
                    BotStatus::Running => item(t("Interrupt"), Icon::from(Ico::Stop), |this, id, _, _| this.send(TuiToDaemon::CancelBot { bot_id: id })),
                    BotStatus::Stopped | BotStatus::Sleeping | BotStatus::Error => {
                        item(t("Start"), Icon::from(Ico::Play), |this, id, _, _| this.send(TuiToDaemon::StartBot { bot_id: id }))
                    }
                    _ => item(t("Stop container"), Icon::from(Ico::Power), |this, id, _, _| this.send(TuiToDaemon::StopBot { bot_id: id })),
                })
                .item(item(t("Edit settings"), Icon::new(IconName::Settings), |this, id, window, cx| {
                    this.select_bot(id.clone(), window, cx);
                    this.open_settings(id, window, cx);
                }))
                .when(unread, |m| m.item(item(t("Mark as read"), Icon::new(IconName::Check), |this, id, _, _| this.mark_bot_read(&id))))
                .separator()
                .item(item(t("Copy the bot id"), Icon::new(IconName::Copy), |_, id, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(id))))
        }
    }

    /// ワーカーグループの見出しの行。左の矢印で開閉し、右にいちばん目を引く状態と判断待ちの数を出す
    fn group_row(&self, rix: usize, name: String, members: &[usize], cx: &mut Context<Self>) -> AnyElement {
        let open = !self.collapsed_groups.contains(&name);
        let bots: Vec<&botness_protocol::BotSummary> = members.iter().filter_map(|i| self.model.bots.get(*i)).collect();
        let blocking: usize = bots.iter().map(|b| b.open_blocking_items).sum();
        // 見出しの状態は、いちばん目を引くもの（エラー > 判断待ち > 作業中）。休んでいるだけなら何も出さない
        let status = [BotStatus::Error, BotStatus::WaitingItem, BotStatus::Running].into_iter().find(|s| bots.iter().any(|b| b.status == *s)).unwrap_or(BotStatus::Idle);
        // 閉じているときは、メンバーのどれかが見た後に返答していれば見出しを未読にする（開いていればメンバーの行に出る）
        let unread = !open && bots.iter().any(|b| self.bot_unread(&b.bot_id));
        let key = format!("group-{name}");
        let toggle = name.clone();
        // T3 Code のフォルダの見出しと同じく、名前は中太の明るい字にしてメンバーの行と分ける
        h_flex()
            .id(("group", rix))
            .mx_2()
            .px(px(ROW_PAD))
            .h(px(BOT_ROW))
            .gap(px(ROW_GAP))
            .rounded(px(8.))
            .cursor_pointer()
            .hover(|s| s.bg(c(pal::HOVER)))
            .child(div().w(px(ROW_ICON)).flex_none().flex().justify_center().child(self.chevron(&key, open, IconName::ChevronRight, 0.25, c(pal::FAINT))))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_weight(if unread { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                    .text_color(if unread { c(pal::TEXT) } else { c(pal::TEXT).opacity(0.9) })
                    .child(name),
            )
            .when(blocking > 0, |d| d.child(badge(blocking, true)))
            .child(if unread && status == BotStatus::Idle { unread_dot() } else { status_dot(("group-dot", rix), status) })
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.collapsed_groups.remove(&toggle) {
                    this.collapsed_groups.insert(toggle.clone());
                }
                cx.notify();
            }))
            .into_any_element()
    }

    pub(super) fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.model.selected.clone();
        // ページへの入口の行。選んでいるページは背景を上げる。数は右に丸い札で
        let nav = |id: &'static str, icon: Icon, label: &'static str, on: bool, count: usize, amber: bool| {
            h_flex()
                .id(id)
                .h(px(BOT_ROW))
                .mx_2()
                .px(px(ROW_PAD))
                .gap(px(ROW_GAP))
                .items_center()
                .rounded(px(8.))
                .text_sm()
                .cursor_pointer()
                .when(on, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                .when(!on, |d| d.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                .child(div().w(px(ROW_ICON)).flex_none().flex().justify_center().child(icon.size_4().text_color(if on { c(pal::TEXT) } else { c(pal::FAINT) })))
                .child(div().flex_1().min_w_0().truncate().child(label))
                .when(count > 0, |d| d.child(badge(count, amber)))
        };
        let bot_row = |ix: usize, nested: bool, cx: &mut Context<Self>| -> AnyElement {
            let b = &self.model.bots[ix];
            let id = b.bot_id.clone();
            let split_id = id.clone();
            let is_sel = selected.as_deref() == Some(id.as_str());
            let is_split = self.split_bot.as_deref() == Some(id.as_str());
            // グループのメンバーは見出しの下に字下げし、名前の共通部分（arcade-）を省いて番号だけにする。アバターは付けない
            let label = match b.bot_id.strip_prefix(&format!("{}-", b.group)).filter(|_| nested) {
                Some(n) => format!("#{n}"),
                None => b.name.clone(),
            };
            // 見た後に返答した Bot は、名前を太く明るくして印を付ける
            let unread = self.bot_unread(&b.bot_id);
            // コンテナを止めた Bot は名前を薄くする
            let name_color = if is_sel || unread {
                c(pal::TEXT)
            } else if b.status == BotStatus::Stopped {
                c(pal::FAINT)
            } else {
                c(pal::MUTED)
            };
            // T3 Code の一覧と同じく、選んでいない・動いていない Bot のアバターは薄くして一歩下げる（行に乗せると戻す）
            let resting = matches!(b.status, BotStatus::Idle | BotStatus::Sleeping | BotStatus::Stopped);
            let recede = !is_sel && !unread && resting;
            h_flex()
                .id(("bot", ix))
                // 横に並べて開くボタンは、行に乗せたときと開いているときだけ出す
                .group("bot-row")
                .mx_2()
                // メンバーの名前は、グループの名前より一段下げる
                .pl(px(if nested { ROW_PAD + ROW_ICON + ROW_GAP + 12. } else { ROW_PAD }))
                .pr(px(ROW_PAD))
                .h(px(BOT_ROW))
                .gap(px(ROW_GAP))
                .rounded(px(8.))
                .cursor_pointer()
                .when(!is_sel, |d| d.hover(|s| s.bg(c(pal::HOVER))))
                .when(!nested, |d| {
                    d.child(
                        avatar(bot_color(&b.bot_id, b.color.as_deref()), b.icon.as_deref(), &b.name, ROW_ICON)
                            .when(recede, |a| a.opacity(0.5).group_hover("bot-row", |s| s.opacity(1.))),
                    )
                })
                .child(div().flex_1().min_w_0().truncate().text_sm().text_color(name_color).when(unread, |d| d.font_weight(FontWeight::SEMIBOLD)).child(label))
                .when(!is_sel, |d| {
                    d.child(
                        div()
                            .id(("bot-split", ix))
                            .p_1()
                            .rounded(px(4.))
                            .text_color(if is_split { c(pal::TEXT) } else { c(pal::FAINT) })
                            .when(!is_split, |d| d.opacity(0.).group_hover("bot-row", |s| s.opacity(1.)))
                            .hover(|s| s.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                            .child(Icon::new(IconName::PanelRight).size_3())
                            .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Open side by side")).build(window, cx))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.toggle_split_bot(split_id.clone(), cx);
                                cx.stop_propagation();
                            })),
                    )
                })
                .when(b.open_blocking_items > 0, |d| d.child(badge(b.open_blocking_items, true)))
                // 作業中は、作業を始めてからの時間を印の左に薄く出す（T3 Code の一覧の Working と経過時間）
                .when_some(self.model.running_since.get(&b.bot_id).filter(|_| b.status == BotStatus::Running), |d, at| {
                    d.child(div().flex_none().text_xs().text_color(c(pal::FAINT)).child(fmt_mins(at.elapsed().as_secs())))
                })
                // 休んでいる・待機中は印を出さない（作業中・判断待ち・エラーだけが目に入るように）。見た後に返答していれば未読の印
                .child(match b.status {
                    _ if unread && resting => unread_dot(),
                    BotStatus::Sleeping => status_dot(("dot", ix), BotStatus::Idle),
                    s => status_dot(("dot", ix), s),
                })
                .on_click(cx.listener(move |this, _, window, cx| this.select_bot(id.clone(), window, cx)))
                .context_menu(self.bot_menu(b, unread, is_split, cx))
                .into_any_element()
        };
        let mut bots: Vec<AnyElement> = vec![];
        for (rix, row) in crate::model::side_rows(&self.model.bots, &self.collapsed_groups).into_iter().enumerate() {
            bots.push(match row {
                crate::model::SideRow::Bot { ix, nested } => bot_row(ix, nested, cx),
                crate::model::SideRow::Group { name, members } => self.group_row(rix, name, &members, cx),
            });
        }
        let connected = self.model.conn == Conn::Connected;
        let conn = match &self.model.conn {
            Conn::Connected => None,
            Conn::Connecting => Some(t("Connecting to botnessd…").to_string()),
            Conn::Disconnected(_) => Some(t("Can't reach botnessd. Retrying every 2 seconds.").to_string()),
        };
        // 見出し「Bot」の右の + で新しい Bot を作る（つながっていない間は作れないので出さない）
        let new_bot = div()
            .id("new-bot")
            .p_1()
            .rounded(px(5.))
            .cursor_pointer()
            .text_color(c(pal::FAINT))
            .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
            .child(Icon::new(IconName::Plus).size_3p5())
            .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("New bot")).build(window, cx))
            .on_click(cx.listener(|this, _, window, cx| {
                this.adding_bot = true;
                window.focus(&this.new_bot_input.focus_handle(cx));
                cx.notify();
            }));
        // 見出しと名前は、行の中の文字と同じ左端（サイドバーの端から 8 + 10）に置く
        let bots_heading = h_flex()
            .pl(px(8. + ROW_PAD))
            .pr_3()
            .pt_4()
            .pb_1()
            .items_center()
            .child(div().flex_1().text_xs().text_color(c(pal::FAINT)).child(t("Bots")))
            .when(connected && !self.adding_bot, |d| d.child(new_bot));
        let adding = (connected && self.adding_bot).then(|| {
            h_flex()
                .mx_2()
                .px_2()
                .pb_1()
                .gap_1()
                .child(div().flex_1().min_w_0().child(Input::new(&self.new_bot_input)))
                .child(button("new-bot-cancel", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, window, cx| {
                    this.adding_bot = false;
                    this.new_bot_input.update(cx, |s, cx| s.set_value("", window, cx));
                    cx.notify();
                })))
        });
        let open_tasks = self.model.tasks.iter().filter(|t| t.status != "done").count();
        v_flex()
            .w(px(SIDEBAR_W))
            .h_full()
            .flex_none()
            .bg(c(pal::SIDEBAR))
            .border_r_1()
            .border_color(c(pal::LINE))
            // 名前と、つないでいる環境（同じ行の右に薄く。押すと設定の環境のタブ）。高さは右の列の見出しの帯（52px）にそろえる。
            // Windows ではこの行もウィンドウをつかむ場所なので、環境の名前は occlude で押せるようにする
            .child(
                h_flex()
                    .h(px(SIDE_TOP))
                    .flex_none()
                    .pl(px(8. + ROW_PAD))
                    .pr_4()
                    .gap_2()
                    .items_center()
                    .child(div().flex_none().text_base().font_weight(FontWeight::SEMIBOLD).child("botness"))
                    .child(div().flex_1())
                    .child(
                        div()
                            .id("env-label")
                            .occlude()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(c(pal::FAINT))
                            .cursor_pointer()
                            .hover(|s| s.text_color(c(pal::TEXT)))
                            .child(self.active_env_label())
                            .on_click(cx.listener(|this, _, _, cx| this.open_app_settings(Some(3), cx))),
                    ),
            )
            .when_some(conn, |d, msg| d.child(div().pl(px(8. + ROW_PAD)).pr_4().text_xs().text_color(c(pal::ROSE)).child(msg)))
            // 全 Bot にまたがるページ: 出来事（未読の数）、判断待ち（待っている数）、共有タスク（終わっていない数）
            .child(
                v_flex()
                    .pt_1()
                    .gap_0p5()
                    .child(nav("activity", Icon::new(IconName::Bell), t("Events"), self.activity_page, self.activity_unread(), false).on_click(cx.listener(|this, _, _, cx| this.open_activity(cx))))
                    .child(nav("inbox", Icon::new(IconName::Inbox), t("Waiting on you"), self.inbox, self.model.items.len(), true).on_click(cx.listener(|this, _, _, cx| this.open_inbox(cx))))
                    .child(nav("tasks", Icon::from(Ico::Package), t("Shared tasks"), self.tasks_page, open_tasks, false).on_click(cx.listener(|this, _, _, cx| this.open_tasks(cx)))),
            )
            .child(bots_heading)
            .children(adding)
            .child(
                // Bot やグループが増えたら、ここだけをスクロールさせる
                div()
                    .id("side-list")
                    .flex_1()
                    .min_h_0()
                    // 選んだ行の背景は 1 枚だけ置き、選び直したら前の行から滑らせる
                    .child(div().relative().pb_4().children(self.sel_highlight()).children(bots))
                    .overflow_y_scrollbar(),
            )
            // 今日の使用量（押すと使用量のページ）と全体の設定
            .child(
                v_flex()
                    .py_2()
                    .gap_0p5()
                    .border_t_1()
                    .border_color(c(pal::LINE))
                    .child(
                        nav("usage", Icon::new(IconName::ChartPie), t("Usage"), self.usage_page, 0, false)
                            .child(div().text_xs().text_color(c(pal::FAINT)).child(usage_short(&self.today_usage())))
                            .on_click(cx.listener(|this, _, _, cx| this.open_usage(cx))),
                    )
                    .child(nav("app-settings", Icon::new(IconName::Settings), t("Settings"), self.app_settings, 0, false).on_click(cx.listener(|this, _, _, cx| this.open_app_settings(None, cx)))),
            )
    }

    /// 操作の結果などの短い知らせ。サイドバーの下に浮かせて並びを動かさず、数秒で消える（押しても消える）
    pub(super) fn render_toast(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.model.status.is_empty() {
            return None;
        }
        let at = self.model.status_at;
        Some(
            div()
                .id("toast")
                .occlude()
                .absolute()
                .left(px(10.))
                .bottom(px(10.))
                .w(px(SIDEBAR_W - 20.))
                .px_3()
                .py_2()
                .rounded(px(10.))
                .bg(c(pal::SURFACE))
                .border_1()
                .border_color(c(pal::LINE))
                .shadow_lg()
                .text_xs()
                .line_height(relative(1.45))
                .text_color(c(pal::TEXT))
                .cursor_pointer()
                .child(self.model.status.clone())
                .on_click(cx.listener(|this, _, _, cx| {
                    this.model.status.clear();
                    this.model.status_at = None;
                    cx.notify();
                }))
                .with_animation(SharedString::from(format!("toast-{at:?}")), Animation::new(MORPH).with_easing(ease_out_quint()), |d, t| d.opacity(t).bottom(px(4. + 6. * t)))
                .into_any_element(),
        )
    }

    /// 判断待ちの一覧。全 Bot の未処理の項目を Bot ごとにまとめ、その場で答えられる
    pub(super) fn render_inbox(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mut body = v_flex().px_5().pb_8().gap_2();
        for b in &self.model.bots {
            let items: Vec<AnyElement> =
                self.model.items.iter().enumerate().filter(|(_, i)| i.bot_id == b.bot_id).map(|(ix, i)| self.render_decision(ix, i, true, window, cx)).collect();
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
    pub(super) fn render_activity_page(&self, cx: &mut Context<Self>) -> AnyElement {
        let running: Vec<&botness_protocol::BotSummary> = self.model.bots.iter().filter(|b| b.status == BotStatus::Running).collect();
        // 1 行: 未読の印、時刻（動いている Bot は回る印）、Bot、何が起きたか（薄い字で幅をそろえる）、本文の書き出し
        let row = |key: String, bot: &str, lead: AnyElement, label: String, text: String, unread: bool| {
            let id = bot.to_string();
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
                .child(div().w(px(6.)).flex_none().when(unread, |d| d.child(div().size(px(6.)).rounded_full().bg(c(pal::TEXT)))))
                .child(div().w(px(40.)).flex_none().child(lead))
                .child(self.bot_avatar(bot, 18.))
                .child(div().w(px(116.)).flex_none().truncate().font_weight(FontWeight::MEDIUM).child(self.model.name_of(bot)))
                .child(div().w(px(110.)).flex_none().truncate().text_color(c(pal::FAINT)).child(label))
                .child(div().flex_1().min_w_0().truncate().text_color(c(pal::TEXT).opacity(0.8)).child(text))
                .on_click(cx.listener(move |this, _, window, cx| this.select_bot(id.clone(), window, cx)))
                .into_any_element()
        };
        let mut body = v_flex().px_5().pb_8().gap_0p5();
        if !running.is_empty() {
            body = body.child(div().mx_3().px(px(10.)).pt_4().pb_1().text_xs().text_color(c(pal::FAINT)).child(t("Working now")));
            for (ix, b) in running.iter().enumerate() {
                let spin = Icon::new(IconName::LoaderCircle)
                    .size_3p5()
                    .text_color(c(pal::MUTED))
                    .with_animation(("act-spin", ix), Animation::new(Duration::from_millis(900)).repeat(), |i, t| i.transform(Transformation::rotate(percentage(t))))
                    .into_any_element();
                body = body.child(row(format!("act-run-{}", b.bot_id), &b.bot_id, spin, t("Working").into(), self.activity_text(&b.bot_id), false));
            }
        }
        body = body.child(div().mx_3().px(px(10.)).pt_4().pb_1().text_xs().text_color(c(pal::FAINT)).child(t("Recent")));
        for (ix, e) in self.activity.iter().enumerate() {
            let label: String = match e.kind.as_str() {
                "replied" => t("Replied").into(),
                k if k.starts_with("woke:") => source_label(&k[5..]).into(),
                k if k.starts_with("item:") => item_label(&k[5..]).into(),
                k if k.starts_with("resolved:") => tf("Closed ({status})", &[("status", &status_word_item(&k[9..]))]),
                k => k.to_string(),
            };
            // 依頼の本文には botness が前に付けた共有コンテキストの更新や [shared_task …] の行があるので、それを飛ばした最初の行。
            // 人の判断を伝えた文は、会話の画面と同じ日本語の 1 文にする
            let text = match (e.title.is_empty(), e.kind.as_str()) {
                (false, _) => e.title.clone(),
                (true, "woke:item_decision") => note_summary(&split_context(&e.text, None).1),
                (true, _) => first_line(&split_context(&e.text, None).1),
            };
            let unread = e.at > self.activity_seen && (e.kind == "replied" || e.kind.starts_with("item:"));
            let at = div().text_xs().text_color(c(pal::FAINT)).child(clock_hm(e.at)).into_any_element();
            body = body.child(row(format!("act-{ix}"), &e.bot_id, at, label, text, unread));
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
    pub(super) fn today_usage(&self) -> UsageSum {
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        usage_by(&self.model.usage, |r| r.day.clone()).into_iter().find(|(d, _)| *d == today).map(|(_, s)| s).unwrap_or_default()
    }

    /// 使用量のページ。今日の合計、直近の Bot ごと・日ごとの合計
    pub(super) fn render_usage(&self) -> AnyElement {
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
    pub(super) fn render_app_settings(&self, cx: &mut Context<Self>) -> AnyElement {
        // Bot の行。押すとその Bot の設定を開く。削除は控えめに置き、押すと確かめる
        let rows = self.model.bots.iter().enumerate().map(|(ix, b)| {
            let id = b.bot_id.clone();
            let open_id = id.clone();
            let confirming = self.confirm_delete.as_deref() == Some(id.as_str());
            let model = b.model_label();
            let row = h_flex()
                .id(("settings-bot", ix))
                .px_4()
                .py_2p5()
                .gap_3()
                .items_center()
                .cursor_pointer()
                .hover(|s| s.bg(c(pal::HOVER)))
                .child(self.bot_avatar(&b.bot_id, 22.))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(h_flex().gap_2().child(div().text_sm().child(b.name.clone())).when(b.name != b.bot_id, |d| d.child(div().text_xs().text_color(c(pal::FAINT)).child(format!("@{}", b.bot_id)))))
                        .child(
                            h_flex()
                                .gap_1()
                                .text_xs()
                                .text_color(c(pal::FAINT))
                                .child(div().min_w_0().truncate().child(model))
                                .child("·")
                                .when(!matches!(b.status, BotStatus::Idle | BotStatus::Stopped), |d| d.child(status_dot(("settings-dot", ix), b.status)))
                                .child(div().flex_none().child(status_word(b.status))),
                        ),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select_bot(open_id.clone(), window, cx);
                    this.open_settings(open_id.clone(), window, cx);
                }));
            let row = if confirming {
                let del = id.clone();
                row.child(
                    button(("delete-confirm", ix), t("Delete"), Kind::Primary).bg(c(pal::ROSE)).on_click(cx.listener(move |this, _, _, cx| {
                        this.send(TuiToDaemon::DeleteBot { bot_id: del.clone() });
                        this.model.set_status(tf("Deleting {del}…", &[("del", &del)]));
                        this.confirm_delete = None;
                        cx.stop_propagation();
                        cx.notify();
                    })),
                )
                .child(button(("delete-cancel", ix), t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                    this.confirm_delete = None;
                    cx.stop_propagation();
                    cx.notify();
                })))
            } else {
                row.child(
                    div()
                        .id(("delete", ix))
                        .px_3()
                        .py_1()
                        .rounded(px(6.))
                        .text_sm()
                        .cursor_pointer()
                        .text_color(c(pal::FAINT))
                        .hover(|s| s.bg(c(pal::DEL_BG)).text_color(c(pal::ROSE)))
                        .child(t("Delete"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.confirm_delete = Some(id.clone());
                            cx.stop_propagation();
                            cx.notify();
                        })),
                )
            };
            v_flex()
                .when(ix > 0, |d| d.border_t_1().border_color(c(pal::LINE)))
                .child(row)
                .when(confirming, |d| {
                    d.child(div().px_4().pb_3().pl(px(50.)).text_xs().text_color(c(pal::ROSE)).child(tf(
                        "Delete {bot}? Its conversation, memory and container are removed, and unfinished shared tasks for it are dropped. Its settings and workspace are moved to ~/.botness/trash/.",
                        &[("bot", &b.bot_id)],
                    )))
                })
        });
        // 下線で今のタブを示す（上の選択肢のボタンと見分ける）
        let tab = |id: &'static str, label: &'static str, idx: u8| {
            let on = self.app_tab == idx;
            div()
                .id(id)
                .mr_5()
                .pb_2()
                .mb(px(-1.))
                .border_b_2()
                .border_color(if on { c(pal::TEXT) } else { gpui::transparent_black() })
                .text_sm()
                .cursor_pointer()
                .text_color(if on { c(pal::TEXT) } else { c(pal::MUTED) })
                .hover(|s| s.text_color(c(pal::TEXT)))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.app_tab = idx;
                    if idx == 2 {
                        this.send(TuiToDaemon::GetHealth);
                    }
                    if idx == 3 {
                        this.load_wsl_distros(cx);
                    }
                    cx.notify();
                }))
        };
        // 選択肢の行。見出しの幅をそろえ、選択肢は枠に入れて並べる
        let option_row = |label: &'static str, options: Vec<AnyElement>| {
            h_flex().gap_3().items_center().child(div().w(px(140.)).flex_none().text_sm().text_color(c(pal::MUTED)).child(label)).child(segmented(options))
        };
        let option = |id: SharedString, on: bool| segment(id, on);
        let langs = crate::i18n::Lang::ALL
            .into_iter()
            .map(|l| {
                option(SharedString::from(format!("lang-{l:?}")), crate::i18n::chosen() == l)
                    .child(l.label())
                    .on_click(cx.listener(move |this, _, window, cx| this.set_language(l, window, cx)))
                    .into_any_element()
            })
            .collect();
        // テーマは地の色の四角に差し色の点を入れた見本を添える
        let themes = theme::THEMES
            .iter()
            .map(|th| {
                let id = th.id;
                let swatch = div().size(px(14.)).flex_none().flex().items_center().justify_center().rounded(px(4.)).bg(rgb(th.bg)).border_1().border_color(rgb(th.line)).child(div().size(px(5.)).rounded_full().bg(rgb(th.amber)));
                option(SharedString::from(format!("theme-{id}")), theme::current().id == id)
                    .child(swatch)
                    .child(th.label)
                    .on_click(cx.listener(move |_this, _, _, cx| {
                        theme::select(id);
                        crate::apply_theme(cx);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let lines = OUTPUT_LINE_CHOICES
            .into_iter()
            .map(|n| {
                option(SharedString::from(format!("outlines-{n}")), self.output_lines == n)
                    .child(n.to_string())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.output_lines = n;
                        let _ = botness_client::save_setting("tool_output_lines", &n.to_string());
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        // アプリが前に出ていないときの OS の通知（Orca の通知の設定）
        let notifies = [("all", t("All")), ("items", t("Waiting on you only")), ("off", t("Off"))]
            .into_iter()
            .map(|(v, label)| {
                option(SharedString::from(format!("notify-{v}")), self.notify == v)
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.notify = v;
                        let _ = botness_client::save_setting("notify", v);
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let head = v_flex()
            .px_8()
            .pt_8()
            .pb_4()
            .gap_3()
            .child(div().pb_1().text_2xl().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.9)).child(t("Settings")))
            .child(option_row(t("Language"), langs))
            .child(option_row(t("Theme"), themes))
            .child(option_row(t("Tool output lines"), lines))
            .child(option_row(t("Notifications"), notifies))
            .child(
                h_flex()
                    .mt_4()
                    .border_b_1()
                    .border_color(c(pal::LINE))
                    .child(tab("tab-bots", t("Bots"), 0))
                    .child(tab("tab-config", "config.toml", 1))
                    .child(tab("tab-diag", t("Diagnostics"), 2))
                    .child(tab("tab-envs", t("Environments"), 3)),
            );
        if self.app_tab == 3 {
            return v_flex().size_full().child(head).child(div().flex_1().min_h_0().child(div().child(self.render_envs_tab(cx)).overflow_y_scrollbar())).into_any_element();
        }
        if self.app_tab == 1 {
            let mono = cx.theme().mono_font_family.clone();
            return v_flex()
                .size_full()
                .child(head)
                .child(div().px_8().pb_3().text_sm().text_color(c(pal::MUTED)).child(t(
                    "~/.botness/config.toml: providers, [defaults] and [profiles.*] for every bot. Saving reloads all bots; settings any bot cannot read are rolled back. daemon_tcp and runner_path apply after restarting botnessd.",
                )))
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
        if self.app_tab == 2 {
            let mono = cx.theme().mono_font_family.clone();
            let mut body = v_flex().px_8().pb_8().gap_3();
            let refresh = button("diag-refresh", t("Refresh"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                this.send(TuiToDaemon::GetHealth);
                cx.notify();
            }));
            if let Some((ver, proto, uptime, bots)) = &self.model.health {
                let compat = *proto == botness_protocol::PROTOCOL_VERSION;
                let summary = h_flex()
                    .px_4()
                    .py_3()
                    .gap_3()
                    .items_center()
                    .rounded(px(12.))
                    .bg(c(pal::SIDEBAR))
                    .border_1()
                    .border_color(c(if compat { pal::LINE } else { pal::AMBER }))
                    .child(
                        v_flex()
                            .flex_1()
                            .gap_0p5()
                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(tf("botnessd v{ver} · protocol v{proto}", &[("ver", ver), ("proto", proto)])))
                            .child(div().text_xs().text_color(c(if compat { pal::MUTED } else { pal::AMBER })).child(tf(
                                "up {time} · this app speaks protocol v{proto} · {route}",
                                &[("time", &fmt_secs(*uptime)), ("proto", &botness_protocol::PROTOCOL_VERSION), ("route", &self.model.route)],
                            ))),
                    )
                    .child(refresh);
                body = body.child(summary);
                for b in bots {
                    let mut card = v_flex()
                        .px_4()
                        .py_3()
                        .gap_2()
                        .rounded(px(12.))
                        .bg(c(pal::SIDEBAR))
                        .border_1()
                        .border_color(c(pal::LINE))
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(self.bot_avatar(&b.bot_id, 20.))
                                .child(div().font_weight(FontWeight::MEDIUM).child(b.name.clone()))
                                .child(div().text_xs().text_color(c(pal::FAINT)).child(format!("@{} · {}", b.bot_id, status_word(b.status))))
                                .child(div().flex_1())
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(mono.clone())
                                        .text_color(c(if b.container_running { pal::GREEN } else { pal::FAINT }))
                                        .child(if b.container_running {
                                            tf("container running · idle {time}", &[("time", &fmt_secs(b.idle_secs))])
                                        } else {
                                            t("Container stopped").into()
                                        }),
                                ),
                        );
                    if b.mcp_servers.is_empty() && b.mcp_errors.is_empty() {
                        card = card.child(div().text_xs().text_color(c(pal::FAINT)).child(t("No MCP servers")));
                    }
                    for m in &b.mcp_servers {
                        let ok = m.status != "dead";
                        card = card.child(
                            v_flex()
                                .pl_3()
                                .gap_0p5()
                                .border_l_2()
                                .border_color(c(if ok { pal::GREEN } else { pal::ROSE }))
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .text_xs()
                                        .font_family(mono.clone())
                                        .child(div().text_color(c(pal::TEXT)).child(m.name.clone()))
                                        .child(div().text_color(c(if ok { pal::GREEN } else { pal::ROSE })).child(m.status.clone()))
                                        .child(div().text_color(c(pal::FAINT)).child(tf("{transport} · {n} tools", &[("transport", &m.transport), ("n", &m.tools)]))),
                                )
                                .when(!m.stderr_tail.is_empty(), |d| {
                                    d.child(div().text_xs().font_family(mono.clone()).text_color(c(pal::MUTED)).child(m.stderr_tail.clone()))
                                }),
                        );
                    }
                    for e in &b.mcp_errors {
                        card = card.child(div().text_xs().font_family(mono.clone()).text_color(c(pal::ROSE)).child(e.clone()));
                    }
                    body = body.child(card);
                }
            } else {
                body = body.child(h_flex().gap_2().items_center().child(div().text_sm().text_color(c(pal::MUTED)).child(t("Loading…"))).child(refresh));
            }
            // overflow_y_scrollbar は付けた要素の gap を外の枠に移すので、並べた中身は内側の要素に持たせる
            return v_flex().size_full().child(head).child(div().flex_1().min_h_0().child(div().child(body).overflow_y_scrollbar())).into_any_element();
        }
        let list = v_flex()
            .px_8()
            .pb_8()
            .gap_2()
            .child(v_flex().rounded(px(12.)).overflow_hidden().bg(c(pal::SIDEBAR)).border_1().border_color(c(pal::LINE)).children(rows))
            .when(self.model.bots.is_empty(), |d| d.child(div().text_sm().text_color(c(pal::MUTED)).child(t("No bots."))));
        // Bot が多いと窓に収まらないので、一覧はスクロールさせる
        v_flex().size_full().child(head).child(div().flex_1().min_h_0().child(div().child(list).overflow_y_scrollbar())).into_any_element()
    }

    // ------------------------------------------------------------------
    // 会話の列
    // ------------------------------------------------------------------

    /// 初回の設定で、botnessd を置く WSL のディストリビューションを選ぶ
    pub(super) fn render_distro_choice(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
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
                .when(d.default, |r| r.child(div().text_xs().text_color(c(pal::FAINT)).child(t("default"))))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let _ = this.distro_tx.send(name.clone());
                    this.model.distros = None;
                    this.model.set_status(tf("Setting up botnessd in {name}…", &[("name", &name)]));
                    cx.notify();
                }))
        });
        Some(
            v_flex()
                .px(px(LANE_PAD))
                .gap_3()
                .max_w(px(560. + 2. * LANE_PAD))
                .child(div().text_color(c(pal::TEXT)).child(t("Which WSL distribution should run botnessd?")))
                .child(div().text_sm().text_color(c(pal::MUTED)).child(t("botness installs botnessd into ~/.botness/bin of the distribution you pick and starts it there. Docker must work inside it.")))
                .child(v_flex().rounded(px(12.)).overflow_hidden().bg(c(pal::SIDEBAR)).border_1().border_color(c(pal::LINE)).children(rows))
                .into_any_element(),
        )
    }

    /// Bot が 1 つも無いとき、プロバイダと API キーを入れて最初の Bot を作る
    pub(super) fn render_setup(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !(self.model.conn == Conn::Connected && self.model.bots.is_empty() && self.model.distros.is_none()) {
            return None;
        }
        let s = &self.setup;
        let row = |label: &'static str, control: AnyElement| {
            h_flex().gap_6().items_center().child(div().w(px(140.)).flex_none().text_sm().child(label)).child(div().flex_1().min_w_0().child(control))
        };
        // ほかの設定と同じ、枠に入れた選択肢
        let providers = h_flex().child(segmented(SETUP_PROVIDERS.iter().map(|&(id, label, model)| {
            segment(SharedString::from(format!("setup-{id}")), s.provider == id)
                .child(t(label))
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.setup.provider = id;
                    this.setup.model.update(cx, |m, cx| m.set_value(model, window, cx));
                    this.fetch_models(window, cx);
                }))
                .into_any_element()
        })));
        let submit = button("setup-submit", if s.busy { t("Setting up…") } else { t("Create bot") }, Kind::Primary).on_click(cx.listener(|this, _, _, cx| {
            if this.setup.busy {
                return;
            }
            let v = |e: &Entity<InputState>, cx: &mut Context<Self>| e.read(cx).value().trim().to_string();
            let msg = TuiToDaemon::Setup {
                provider: this.setup.provider.into(),
                base_url: (this.setup.provider == "custom").then_some(v(&this.setup.url, cx)),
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
                .px(px(LANE_PAD))
                .gap_4()
                .max_w(px(640. + 2. * LANE_PAD))
                .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.9)).child(t("Set up your first bot")))
                .child(div().text_sm().text_color(c(pal::MUTED)).child(t(
                    "Pick the model provider and paste its API key. The key is saved to ~/.botness/.env on the machine running botnessd, and the provider becomes the default for every bot in config.toml.",
                )))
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

    pub(super) fn render_header(&self) -> impl IntoElement {
        let Some(b) = self.model.selected_bot().cloned() else {
            let msg = match self.model.conn {
                Conn::Connected if self.model.bots.is_empty() => t("Welcome to botness."),
                Conn::Connected => t("Pick a bot on the left to see what it is doing."),
                _ => t("Waiting for botnessd. Start it with `botnessd` and this window connects on its own."),
            };
            return centered(div().px(px(LANE_PAD)).pt_8().pb_4().text_color(c(pal::MUTED)).child(msg));
        };
        let status_color = match b.status {
            BotStatus::WaitingItem => c(pal::AMBER),
            BotStatus::Error => c(pal::ROSE),
            BotStatus::Running => c(pal::TEXT),
            _ => c(pal::MUTED),
        };
        // 右上の操作ボタン・右ペインと高さを 52px + 下線で完全に揃える
        h_flex()
            .h(px(SIDE_TOP))
            .flex_none()
            .px_5()
            .items_center()
            .border_b_1()
            .border_color(c(pal::LINE))
            .child(
                h_flex()
                    .h(px(28.))
                    .gap_2p5()
                    .items_center()
                    .min_w_0()
                    .child(avatar(bot_color(&b.bot_id, b.color.as_deref()), b.icon.as_deref(), &b.name, 22.))
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).truncate().child(b.name.clone()))
                    // 名前が id と同じなら @id は重ねない
                    .when(b.name != b.bot_id, |d| d.child(div().text_xs().text_color(c(pal::FAINT)).truncate().child(format!("@{}", b.bot_id))))
                    // 状態はサイドバーと同じ印と語。変わったら新しい語を浮かび上がらせる
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .text_xs()
                            .text_color(status_color)
                            .when(!matches!(b.status, BotStatus::Idle | BotStatus::Stopped), |d| d.child(status_dot("header-dot", b.status)))
                            .child(status_word(b.status))
                            .with_animation(
                                SharedString::from(format!("status-{}-{:?}", b.bot_id, b.status)),
                                Animation::new(MORPH).with_easing(ease_out_quint()),
                                |d, t| d.opacity(t).relative().top(px(4. * (1. - t))),
                            ),
                    ),
            )
    }

    /// 入力欄の下の細い行。モデル（クリックでインライン切替）、権限モード（Ask/Plan/Auto）、作業場所、git ブランチ、退避
    pub(super) fn render_info_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let b = self.model.selected_bot()?;
        let ws = self.ws.as_ref().filter(|w| w.bot_id == b.bot_id);
        let item = |icon: Icon, s: String| h_flex().gap_1().min_w_0().items_center().child(icon.size_3p5().text_color(c(pal::FAINT))).child(div().min_w_0().truncate().child(s));
        let model_btn = h_flex()
            .id("inline-model-btn")
            .gap_1()
            .px_1p5()
            .py_0p5()
            .rounded(px(5.))
            .items_center()
            .cursor_pointer()
            .when(self.model_picker_open, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
            .when(!self.model_picker_open, |d| d.hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
            .child(Icon::new(Ico::Brain).size_3p5().text_color(if self.model_picker_open { c(pal::TEXT) } else { c(pal::FAINT) }))
            .child(div().truncate().child(b.model_label()))
            .child(Icon::new(IconName::ChevronDown).size_3().text_color(c(pal::FAINT)))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_model_picker(window, cx)));
        // 権限モードはモデル名と同じ薄い字（色や背景で目立たせない）
        let perm_label = match b.permission_mode.as_str() {
            "plan" => "Plan",
            "auto" => "Auto",
            _ => "Ask",
        };
        let mode_btn = h_flex()
            .id("inline-mode-btn")
            .gap_1()
            .px_1p5()
            .py_0p5()
            .rounded(px(5.))
            .items_center()
            .cursor_pointer()
            .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
            .child(perm_label)
            .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Permission mode")).build(window, cx))
            .on_click(cx.listener(|this, _, _, cx| this.cycle_permission_mode(cx)));
        let mut row = h_flex().px_1().pt_0p5().gap_2p5().items_center().text_xs().text_color(c(pal::FAINT)).child(model_btn).child(mode_btn);
        if let Some(w) = ws {
            row = row.child(item(Icon::new(IconName::Folder), w.focus.clone()));
            if let Some(r) = w.repos.first() {
                let name = if r.path == "." { r.branch.clone() } else { format!("{} · {}", r.path, r.branch) };
                row = row.child(item(Icon::new(Ico::GitBranch), name));
            }
        }
        let stash_label = if self.prompt_stash.is_empty() { t("Stash").to_string() } else { tf("Stash ({n})", &[("n", &self.prompt_stash.len())]) };
        let stash_btn = div()
            .id("inline-stash-btn")
            .px_1p5()
            .py_0p5()
            .rounded(px(5.))
            .cursor_pointer()
            .when(self.stash_open, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
            .when(!self.stash_open, |d| d.hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
            .child(stash_label)
            .on_click(cx.listener(|this, _, window, cx| this.stash_current(window, cx)));
        // 退避のボタンは、退避できる下書きを書いているときと、退避した下書きがあるときだけ出す（/stash とパレットからも使える）。
        // テーマは設定のページと /theme で変える（入力欄の下には毎日使うものだけを置く）
        let stash_useful = self.stash_open || !self.prompt_stash.is_empty() || !self.prompt.read(cx).value().trim().is_empty();
        row = row.child(div().flex_1()).when(stash_useful, |d| d.child(stash_btn));
        // 文脈の窓のどれだけを使っているか（T3 Code の入力欄の Context window）。直近の呼び出しで送った大きさ。
        // 自動で要約する 75% を越えたら明るくする
        let used = self.context_used(&b.bot_id);
        if used > 0 && b.context_window > 0 {
            let frac = (used as f32 / b.context_window as f32).min(1.);
            let tip = tf("Context {used} of {window} tokens", &[("used", &fmt_tokens(used)), ("window", &fmt_tokens(b.context_window))]);
            let color = if frac >= 0.75 { c(pal::TEXT) } else { c(pal::MUTED) };
            row = row.child(
                h_flex()
                    .id("context-meter")
                    .gap_1p5()
                    .items_center()
                    .child(div().w(px(28.)).h(px(4.)).rounded_full().bg(c(pal::LINE)).child(div().h_full().w(relative(frac)).rounded_full().bg(color)))
                    .child(format!("{}%", (frac * 100.).round()))
                    .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(tip.clone()).build(window, cx)),
            );
        }
        Some(row.into_any_element())
    }

    /// Bot が直近の呼び出しで送った文脈の大きさ（トークン。Bot の返答の記録の input_tokens）。分からなければ 0（ACP の Bot など）
    pub(super) fn context_used(&self, bot: &str) -> u64 {
        self.model.timelines.get(bot).and_then(|tl| tl.iter().rev().find_map(|e| (e.role == "assistant").then(|| e.payload["input_tokens"].as_u64()).flatten())).unwrap_or(0)
    }

    /// 人が使う端末。会話の列の一番下に出す。押すとキー入力を受け取り、ホイールで過去の行を遡る
    pub(super) fn render_term(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let sel = self.model.selected.clone()?;
        let mono = cx.theme().mono_font_family.clone();
        // 欄を出している Bot の、見せているタブ。隠したばかりや最後のタブを閉じたばかりなら、閉じる動きの間だけ描く
        let shown = self.term_shown.contains(&sel);
        let hiding = self.term_hidden_at.as_ref().filter(|(b, at)| !shown && *b == sel && at.elapsed() < MORPH).map(|(_, at)| *at);
        let closed = self.term_closing.as_ref().filter(|(t, at)| !shown && hiding.is_none() && t.bot_id == sel && at.elapsed() < MORPH).map(|(_, at)| *at);
        let closing = hiding.or(closed);
        // タブの並び（この Bot の端末）。押すとそのタブに移り、× で閉じる
        let tabs: Vec<(String, bool)> = self.terms.iter().filter(|t| t.bot_id == sel).map(|t| (t.id.clone(), t.exited)).collect();
        let cur_id = self.term_tab.get(&sel).cloned();
        let tv = if closed.is_some() {
            self.term_closing.as_mut().map(|(t, _)| t)?
        } else if shown || hiding.is_some() {
            let id = cur_id.clone()?;
            self.terms.iter_mut().find(|t| t.id == id)?
        } else {
            return None;
        };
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
        // タブの行（T3 Code・Orca の端末のタブ）。上の線をドラッグして欄の高さを変える
        let tab_row = h_flex()
            .relative()
            .h(px(TERM_TABS_H))
            .flex_none()
            .px_2()
            .gap_1()
            .items_center()
            .bg(bg)
            .border_t_1()
            .border_color(c(pal::LINE))
            .text_xs()
            .children(tabs.into_iter().enumerate().map(|(i, (id, dead))| {
                let active = Some(&id) == cur_id.as_ref();
                let (pick, close, bot) = (id.clone(), id.clone(), sel.clone());
                h_flex()
                    .id(SharedString::from(format!("term-tab-{id}")))
                    .h(px(22.))
                    .pl_2()
                    .pr_0p5()
                    .gap_1()
                    .items_center()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .when(dead, |d| d.opacity(0.55))
                    .when(active, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(!active, |d| d.text_color(c(pal::FAINT)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                    .child(Icon::new(IconName::SquareTerminal).size_3())
                    .child(tf("Terminal {n}", &[("n", &(i + 1))]))
                    .child(
                        div()
                            .id(SharedString::from(format!("term-close-{id}")))
                            .p_0p5()
                            .rounded(px(4.))
                            .hover(|s| s.bg(c(pal::HOVER)))
                            .child(Icon::new(IconName::Close).size_3())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.close_term(&close, window, cx);
                                cx.stop_propagation();
                            })),
                    )
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(t) = this.terms.iter().find(|t| t.id == pick) {
                            window.focus(&t.focus);
                        }
                        this.term_tab.insert(bot.clone(), pick.clone());
                        cx.notify();
                    }))
            }))
            .child(
                div()
                    .id("term-new")
                    .p_1()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .text_color(c(pal::FAINT))
                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                    .child(Icon::new(IconName::Plus).size_3p5())
                    .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("New terminal")).build(window, cx))
                    .on_click(cx.listener(|this, _, window, cx| this.new_term(window, cx))),
            )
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
            );
        Some(
            v_flex().flex_none().overflow_hidden().child(tab_row).child(
            div()
                .id("terminal")
                .key_context("Terminal")
                .track_focus(&focus)
                .relative()
                // 会話の列の下に付けた引き出し（高さはタブの行を含めて term_height）
                .h(px(height - TERM_TABS_H))
                .flex_none()
                .p(px(TERM_PAD))
                .overflow_hidden()
                .bg(bg)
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
                    let id = this.model.selected.as_ref().and_then(|b| this.term_tab.get(b)).cloned();
                    if let Some(tv) = this.terms.iter_mut().find(|t| Some(&t.id) == id.as_ref()) {
                        let n = (f32::from(ev.delta.pixel_delta(window.line_height()).y) / TERM_LINE).round() as isize;
                        let cur = tv.parser.screen().scrollback() as isize;
                        tv.parser.set_scrollback((cur + n).max(0) as usize);
                        cx.notify();
                    }
                }))
                .children(lines)
                .when(exited, |d| d.child(div().text_color(c(pal::FAINT)).child(t("[exited]"))))
                .child(canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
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

    /// 送信待ち。Bot が作業中で、まだ読んでいないメッセージを入力欄の上に並べる。
    /// 人が送ったものは、行に乗せると書き直す（入力欄に戻す）・取り消すを出す（T3 Code の送信待ち）
    pub(super) fn render_queue(&self, bot: &str, cx: &mut Context<Self>) -> Option<AnyElement> {
        let q = self.model.queue.get(bot).filter(|q| !q.is_empty())?;
        let rows = q.iter().map(|m| {
            let line = m.content.lines().map(|l| l.trim().trim_start_matches("[botness]").trim()).find(|l| !l.is_empty()).unwrap_or("").to_string();
            let mine = m.source == "user";
            let act = |key: &str, label: &'static str, edit: bool| {
                let (bot, msg_id, text) = (bot.to_string(), m.msg_id, typed_part(&m.content).to_string());
                div()
                    .id(SharedString::from(format!("{key}-{msg_id}")))
                    .px_1p5()
                    .rounded(px(5.))
                    .text_xs()
                    .text_color(c(pal::FAINT))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.send(TuiToDaemon::RemoveQueued { bot_id: bot.clone(), msg_id });
                        if edit {
                            // 書きかけの下書きがあれば、その後ろに足す
                            this.prompt.update(cx, |s, cx| {
                                let cur = s.value().trim_end().to_string();
                                set_text_end(s, if cur.is_empty() { text.clone() } else { format!("{cur}\n{text}") }, window, cx);
                                s.focus(window, cx);
                            });
                        }
                        cx.notify();
                    }))
            };
            h_flex()
                .group("queue-row")
                .gap_3()
                .h(px(28.))
                .px_3()
                .items_center()
                .text_sm()
                .child(div().flex_none().text_xs().text_color(c(pal::FAINT)).child(source_label(&m.source)))
                .child(div().flex_1().min_w_0().truncate().text_color(c(pal::MUTED)).child(line))
                .when(mine, |d| {
                    d.child(h_flex().flex_none().gap_0p5().opacity(0.).group_hover("queue-row", |s| s.opacity(1.)).child(act("q-edit", t("Edit"), true)).child(act("q-drop", t("Remove"), false)))
                })
                .overflow_hidden()
                .with_animation(("queue", m.msg_id as usize), Animation::new(MORPH).with_easing(ease_out_quint()), |d, t| d.opacity(t).h(px(28. * t)))
        });
        Some(
            div()
                .px(px(LANE_PAD))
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
    /// 作業中の Bot が今していること（「npm test を実行中」「考えています」など）
    pub(super) fn activity_text(&self, id: &str) -> String {
        match self.model.activity(id) {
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
            crate::model::Activity::Waiting => match self.model.notice.get(id).and_then(|(s, at)| provider_down_text(s, at.elapsed().as_secs())) {
                Some(s) => s,
                None => t("Waiting for the model").to_string(),
            },
        }
    }

    pub(super) fn render_activity(&self) -> Option<AnyElement> {
        let b = self.model.selected_bot().filter(|b| b.status == BotStatus::Running)?;
        let id = b.bot_id.as_str();
        let what = self.activity_text(id);
        let since = |m: &HashMap<String, std::time::Instant>| m.get(id).map(|t| t.elapsed().as_secs()).unwrap_or(0);
        let fmt = fmt_secs;
        let total = since(&self.model.running_since);
        let quiet = since(&self.model.last_output);
        let spinner = Icon::new(IconName::LoaderCircle).size_4().text_color(c(pal::MUTED)).with_animation(
            "activity-spin",
            Animation::new(Duration::from_millis(900)).repeat(),
            |icon, t| icon.transform(Transformation::rotate(percentage(t))),
        );
        Some(
            h_flex()
                .px(px(LANE_PAD))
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
    pub(super) fn render_toolbar(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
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
        let ws = tool("tb-workspace", Icon::new(IconName::PanelRight), t("Workspace"), self.ws_open).on_click(cx.listener(|this, _, _, cx| this.toggle_ws(cx)));
        let term = tool("tb-terminal", Icon::new(IconName::SquareTerminal), t("Terminal"), self.model.selected.as_ref().is_some_and(|b| self.term_shown.contains(b))).on_click(cx.listener(|this, _, window, cx| this.toggle_term(window, cx)));
        let id = b.bot_id.clone();
        let settings = tool("tb-settings", Icon::new(IconName::Settings), t("Edit settings"), self.settings.is_some())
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
        // Bot を動かす・止めるボタンは今の状態で押せるものだけ（作業中なら中断、止まっていれば起動）。
        // コンテナを止める・設定を読み直すはめったに使わないので、コマンドパレットから
        let run: Option<AnyElement> = match b.status {
            BotStatus::Running => Some(tool("tb-interrupt", Icon::new(Ico::Stop), t("Interrupt"), false).on_click(send(|b| TuiToDaemon::CancelBot { bot_id: b })).into_any_element()),
            BotStatus::Stopped | BotStatus::Sleeping | BotStatus::Error => {
                Some(tool("tb-start", Icon::new(Ico::Play), t("Start"), false).on_click(send(|b| TuiToDaemon::StartBot { bot_id: b })).into_any_element())
            }
            _ => None,
        };
        Some(
            h_flex()
                .gap_1()
                // 画面の欄を開け閉めするボタンとの間に細い線
                .when_some(run, |d, run| d.child(run).child(div().w(px(1.)).h(px(16.)).mx_1().bg(c(pal::LINE))))
                .child(term)
                .child(settings)
                .child(ws)
                .into_any_element(),
        )
    }

    /// Workspace 欄の 1 行の土台（T3 Code の詳細の欄の行: 高さ 32、角丸 8、左右 10、間 10、13px の中太、本文の 80% の明るさ）
    pub(super) fn ws_row(id: impl Into<ElementId>) -> Stateful<Div> {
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
}
