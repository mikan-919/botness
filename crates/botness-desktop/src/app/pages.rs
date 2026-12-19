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
            .child(self.overlay_header(t("Shared tasks"), None, cx))
            .child(div().id("tasks-list").flex_1().min_h_0().child(body).overflow_y_scrollbar())
            .into_any_element()
    }

    /// オーバーレイ画面（設定・受信箱・イベント・タスク・使用量）の共通ヘッダ。
    /// Windows のカスタムタイトルバー領域（SIDE_TOP）を避けつつ、右端に会話へ戻る導線を揃える
    pub(super) fn overlay_header(&self, title: impl Into<SharedString>, subtitle: Option<String>, cx: &Context<Self>) -> Div {
        let top_pad = if OWN_TITLEBAR { SIDE_TOP } else { 28. };
        h_flex()
            .flex_none()
            .px_8()
            .pt(px(top_pad))
            .pb_3()
            .gap_4()
            .items_center()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.55)).text_color(c(pal::TEXT)).child(title.into()))
                    .when_some(subtitle, |d, sub| d.child(div().text_xs().text_color(c(pal::MUTED)).truncate().child(sub))),
            )
            .child(
                h_flex()
                    .id("overlay-back-btn")
                    .occlude()
                    .h(px(28.))
                    .px_2p5()
                    .gap_1()
                    .items_center()
                    .rounded(px(7.))
                    .bg(c(pal::SURFACE).opacity(0.45))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c(pal::MUTED))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal::HOVER)).border_color(c(pal::FAINT).opacity(0.55)).text_color(c(pal::TEXT)))
                    .child(Icon::new(IconName::ChevronLeft).size_3p5())
                    .child(t("Back to conversation"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.clear_overlay_pages();
                        this.saving = false;
                        this.action = None;
                        this.focus_pane_target_safe(window, cx);
                        cx.notify();
                    })),
            )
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
        if target.starts_with("human:") {
            t("You").to_string()
        } else {
            self.model.name_of(target)
        }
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

    /// サイドバーの Bot の行を右クリックしたときのメニュー（Orca の作業場所の右クリック）。選ばなくても、その Bot を動かす・止める・並べる・レプリカ数を変えるなどができる
    fn bot_menu(
        &self,
        b: &botness_protocol::BotSummary,
        unread: bool,
        is_split: bool,
        cx: &mut Context<Self>,
    ) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
        let root_id = if !b.group.is_empty() { b.group.clone() } else { b.bot_id.clone() };
        let has_secondaries = self.model.bots.iter().any(|x| x.group == root_id && x.bot_id != root_id);
        let preselect_id = (b.bot_id != root_id).then(|| b.bot_id.clone());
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
            let (weak_up, root_up) = (weak.clone(), root_id.clone());
            let (weak_dn, root_dn, pre_dn) = (weak.clone(), root_id.clone(), preselect_id.clone());
            let (weak_del, root_del) = (weak.clone(), root_id.clone());
            menu.item(item(if is_split { t("Close pane") } else { t("Split right") }, Icon::from(Ico::Columns2), |this, id, window, cx| {
                this.toggle_split_bot_axis(id, SplitAxis::Horizontal, window, cx)
            }))
            .when(!is_split, |m| {
                m.item(item(t("Split down"), Icon::from(Ico::Rows2), |this, id, window, cx| this.toggle_split_bot_axis(id, SplitAxis::Vertical, window, cx)))
            })
            .item(item(t("Open Changes pane"), Icon::from(Ico::FileDiff), |this, id, window, cx| {
                let spec = this.default_diff_spec(&id, None);
                this.open_or_focus_tool_pane(None, id, spec, SplitAxis::Horizontal, window, cx);
            }))
            .item(item(t("Open Files pane"), Icon::from(Ico::FileText), |this, id, window, cx| {
                this.open_or_focus_tool_pane(None, id, AdeToolSpec::Files { path: None }, SplitAxis::Horizontal, window, cx);
            }))
            .item(item(t("Open Terminal pane"), Icon::new(IconName::SquareTerminal), |this, id, window, cx| {
                this.open_or_focus_tool_pane(None, id, AdeToolSpec::Terminal, SplitAxis::Vertical, window, cx);
            }))
            .item(match status {
                BotStatus::Running => item(t("Interrupt"), Icon::from(Ico::Stop), |this, id, _, _| this.send(TuiToDaemon::CancelBot { bot_id: id })),
                BotStatus::Stopped | BotStatus::Sleeping | BotStatus::Error => {
                    item(t("Start"), Icon::from(Ico::Play), |this, id, _, _| this.send(TuiToDaemon::StartBot { bot_id: id }))
                }
                _ => item(t("Stop container"), Icon::from(Ico::Power), |this, id, _, _| this.send(TuiToDaemon::StopBot { bot_id: id })),
            })
            .item(item(t("SOUL & Memory"), Icon::from(Ico::Brain), |this, id, window, cx| {
                this.select_bot(id.clone(), window, cx);
                this.open_settings_tab(id, 1, window, cx);
            }))
            .item(item(t("Edit settings"), Icon::new(IconName::Settings), |this, id, window, cx| {
                this.select_bot(id.clone(), window, cx);
                this.open_settings(id, window, cx);
            }))
            .when(unread, |m| m.item(item(t("Mark as read"), Icon::new(IconName::Check), |this, id, _, _| this.mark_bot_read(&id))))
            .separator()
            .item(PopupMenuItem::new(t("Scale up (+1 replica)")).icon(Icon::new(IconName::Plus)).on_click(move |_, _, cx| {
                let _ = weak_up.update(cx, |this, cx| {
                    this.scale_out_bot(&root_up, cx);
                });
            }))
            .when(has_secondaries, |m| {
                let pre = pre_dn.clone();
                m.item(PopupMenuItem::new(t("Remove replicas…")).icon(Icon::from(Ico::Trash)).on_click(move |_, _, cx| {
                    let _ = weak_dn.update(cx, |this, cx| {
                        this.open_remove_replicas_modal(&root_dn, pre.as_deref(), cx);
                    });
                }))
            })
            .separator()
            .item(item(t("Copy the bot id"), Icon::new(IconName::Copy), |_, id, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(id))))
            .item(PopupMenuItem::new(t("Delete bot…")).icon(Icon::from(Ico::Trash)).on_click(move |_, _, cx| {
                let _ = weak_del.update(cx, |this, cx| {
                    this.open_app_settings(Some(0), cx);
                    this.confirm_delete = Some(root_del.clone());
                    cx.notify();
                });
            }))
        }
    }

    /// 複数レプリカを持つ Bot（Deployment）の見出しの行。アバターを保持しつつ開閉・レプリカ増設・選択削除ができる
    fn group_row(&self, rix: usize, name: String, members: &[usize], cx: &mut Context<Self>) -> AnyElement {
        let open = !self.collapsed_groups.contains(&name);
        let bots: Vec<&botness_protocol::BotSummary> = members.iter().filter_map(|i| self.model.bots.get(*i)).collect();
        let root_bot = bots.iter().copied().find(|b| b.replica_index <= 1).or_else(|| bots.first().copied());
        let display_name = root_bot.filter(|b| b.replica_index <= 1).map(|b| b.name.clone()).unwrap_or_else(|| name.clone());
        let accent = bot_color(&name, root_bot.and_then(|b| b.color.as_deref()));
        let icon_opt = root_bot.and_then(|b| b.icon.clone());
        let blocking: usize = bots.iter().map(|b| b.open_blocking_items).sum();
        let status =
            [BotStatus::Error, BotStatus::WaitingItem, BotStatus::Running].into_iter().find(|s| bots.iter().any(|b| b.status == *s)).unwrap_or(BotStatus::Idle);
        let unread = !open && bots.iter().any(|b| self.bot_unread(&b.bot_id));
        let group_in_split = !open && self.is_split() && bots.iter().any(|b| self.pane_of_bot(&b.bot_id).is_some());
        let key = format!("group-{name}");
        let toggle = name.clone();
        let grp_menu_name = name.clone();
        let scale_dn_id = name.clone();
        let scale_up_id = name.clone();
        let mono = cx.theme().mono_font_family.clone();
        let weak = cx.entity().downgrade();
        let member_ids: Vec<String> = bots.iter().map(|b| b.bot_id.clone()).collect();
        let group_drag = DragBot {
            bots: member_ids.clone(),
            label: display_name.clone(),
            sublabel: Some(format!("×{}", member_ids.len())),
            color_id: name.clone(),
            color: root_bot.and_then(|b| b.color.clone()),
            icon: icon_opt.clone(),
            from_pane: None,
            tool: None,
        };
        let shown_rep = self.effective_replicas_of(&name);
        let scaling_out = self.is_scaling_out(&name);
        let rep_label = format!("×{shown_rep}");

        let group_trail: Option<AnyElement> = match status {
            BotStatus::Running | BotStatus::WaitingItem | BotStatus::Error => Some(status_dot(("group-dot", rix), status)),
            _ if unread => Some(unread_dot()),
            _ => None,
        };

        h_flex()
            .id(("group", rix))
            .mx_2p5()
            .mb(px(SIDE_ROW_GAP))
            .px_2p5()
            .h(px(BOT_ROW))
            .gap_2()
            .items_center()
            .rounded(px(9.))
            .cursor_pointer()
            .hover(|s| s.bg(c(pal::HOVER)))
            .child(div().w(px(12.)).flex_none().flex().justify_center().child(self.chevron(&key, open, IconName::ChevronRight, 0.25, c(pal::MUTED))))
            .child(avatar(accent, icon_opt.as_deref(), &display_name, 20.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c(pal::TEXT))
                    .child(display_name),
            )
            .child(
                h_flex()
                    .id(("group-scale-pill", rix))
                    .occlude()
                    .flex_none()
                    .h(px(20.))
                    .items_center()
                    .rounded(px(5.))
                    .bg(c(pal::BG))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .overflow_hidden()
                    .child(
                        h_flex()
                            .id(("group-scale-manage", rix))
                            .h_full()
                            .px(px(6.))
                            .gap_1()
                            .items_center()
                            .cursor_pointer()
                            .hover(|s| s.bg(c(pal::HOVER)))
                            .when(scaling_out, |d| {
                                d.child(
                                    Icon::new(IconName::LoaderCircle)
                                        .size(px(10.))
                                        .text_color(c(pal::MUTED))
                                        .with_animation(("grp-scale-spin", rix), gpui::Animation::new(Duration::from_millis(900)).repeat(), |el, delta| {
                                            el.transform(gpui::Transformation::rotate(gpui::percentage(delta)))
                                        }),
                                )
                            })
                            .child(div().font_family(mono).text_size(px(11.)).font_weight(FontWeight::MEDIUM).text_color(c(pal::MUTED)).child(rep_label))
                            .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Remove replicas…")).build(window, cx))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.open_remove_replicas_modal(&scale_dn_id, None, cx);
                            })),
                    )
                    .child(div().w(px(1.)).h(px(12.)).bg(c(pal::LINE)))
                    .child(
                        div()
                            .id(("group-scale-up", rix))
                            .w(px(20.))
                            .h_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(if shown_rep < 32 { c(pal::MUTED) } else { c(pal::FAINT).opacity(0.35) })
                            .when(shown_rep < 32, |d| d.cursor_pointer().hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                            .child(Icon::new(IconName::Plus).size(px(11.)))
                            .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Scale up (+1 replica)")).build(window, cx))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.scale_out_bot(&scale_up_id, cx);
                            })),
                    ),
            )
            .when(group_in_split, |d| {
                d.child(
                    div()
                        .id(("group-split-ind", rix))
                        .flex_none()
                        .text_color(c(pal::FAINT))
                        .child(Icon::from(Ico::Columns2).size_3())
                        .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Shown in split view")).build(window, cx)),
                )
            })
            .when(blocking > 0, |d| d.child(badge(blocking, true)))
            .children(group_trail)
            .when(!member_ids.is_empty(), |d| {
                d.on_drag(group_drag, |drag, _, _, cx| {
                    cx.stop_propagation();
                    cx.new(|_| drag.clone())
                })
            })
            .on_click(cx.listener(move |this, _, _, cx| {
                if !this.collapsed_groups.remove(&toggle) {
                    this.collapsed_groups.insert(toggle.clone());
                }
                cx.notify();
            }))
            .context_menu(move |menu, _, _| {
                let (weak_up, g_up) = (weak.clone(), grp_menu_name.clone());
                let (weak_dn, g_dn) = (weak.clone(), grp_menu_name.clone());
                let (weak_cfg, g_cfg) = (weak.clone(), grp_menu_name.clone());
                let (weak_del, g_del) = (weak.clone(), grp_menu_name.clone());
                menu.item(PopupMenuItem::new(t("Scale up (+1 replica)")).icon(Icon::new(IconName::Plus)).on_click(move |_, _, cx| {
                    let _ = weak_up.update(cx, |this, cx| {
                        this.scale_out_bot(&g_up, cx);
                    });
                }))
                .when(shown_rep > 1, |m| {
                    m.item(PopupMenuItem::new(t("Remove replicas…")).icon(Icon::from(Ico::Trash)).on_click(move |_, _, cx| {
                        let _ = weak_dn.update(cx, |this, cx| {
                            this.open_remove_replicas_modal(&g_dn, None, cx);
                        });
                    }))
                })
                .item(PopupMenuItem::new(t("Edit settings")).icon(Icon::new(IconName::Settings)).on_click(move |_, window, cx| {
                    let _ = weak_cfg.update(cx, |this, cx| {
                        this.select_bot(g_cfg.clone(), window, cx);
                        this.open_settings(g_cfg.clone(), window, cx);
                        cx.notify();
                    });
                }))
                .separator()
                .item(PopupMenuItem::new(t("Delete bot…")).icon(Icon::from(Ico::Trash)).on_click(move |_, _, cx| {
                    let _ = weak_del.update(cx, |this, cx| {
                        this.open_app_settings(Some(0), cx);
                        this.confirm_delete = Some(g_del.clone());
                        cx.notify();
                    });
                }))
            })
            .into_any_element()
    }

    pub(super) fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let on_global_page = self.app_settings || self.inbox || self.usage_page || self.activity_page || self.tasks_page;
        let selected = (!on_global_page).then(|| self.model.selected.clone()).flatten();
        let mono = cx.theme().mono_font_family.clone();

        let bot_row = |ix: usize, nested: bool, last_nested: bool, cx: &mut Context<Self>| -> AnyElement {
            let b = &self.model.bots[ix];
            let id = b.bot_id.clone();
            let is_sel = selected.as_deref() == Some(id.as_str());
            let is_split = self.pane_of_bot(&id).is_some_and(|pid| pid != self.active_pane);
            let in_split_view = !on_global_page && self.is_split() && (is_sel || self.is_bot_in_extra_pane(&id));
            let unread = self.bot_unread(&b.bot_id);
            let resting = matches!(b.status, BotStatus::Idle | BotStatus::Sleeping | BotStatus::Stopped);
            let accent = bot_color(&b.bot_id, b.color.as_deref());
            let bot_drag = DragBot {
                bots: vec![b.bot_id.clone()],
                label: b.name.clone(),
                sublabel: (b.name != b.bot_id).then(|| format!("@{}", b.bot_id)),
                color_id: b.bot_id.clone(),
                color: b.color.clone(),
                icon: b.icon.clone(),
                from_pane: None,
                tool: None,
            };

            let ws = self.bot_ws(&b.bot_id);
            let primary_repo = ws.and_then(|w| w.repos.first());
            let first_port = ws.and_then(|w| w.ports.first().map(|p| p.host_port));

            let repo_summary = |r: &botness_protocol::RepoStatus| -> AnyElement {
                let (added, removed) = r.files.iter().fold((0, 0), |(a, d), f| (a + f.added, d + f.removed));
                h_flex()
                    .gap_1()
                    .min_w_0()
                    .items_center()
                    .child(Icon::from(Ico::GitBranch).size_3().text_color(c(pal::FAINT)))
                    .child(div().min_w_0().truncate().font_family(mono.clone()).text_color(c(pal::MUTED)).child(r.branch.clone()))
                    .when(added > 0 || removed > 0, |d| {
                        d.child(div().flex_none().font_family(mono.clone()).text_color(c(pal::GREEN)).child(format!("+{added}")))
                            .child(div().flex_none().font_family(mono.clone()).text_color(c(pal::ROSE)).child(format!("-{removed}")))
                    })
                    .when(added == 0 && removed == 0 && r.base_ahead > 0, |d| {
                        d.child(div().flex_none().font_family(mono.clone()).text_color(c(pal::MUTED)).child(format!("↑{}", r.base_ahead)))
                    })
                    .when_some(first_port, |d, port| d.child(div().flex_none().font_family(mono.clone()).text_color(c(pal::GREEN)).child(format!(":{port}"))))
                    .into_any_element()
            };

            let trail_status: Option<AnyElement> = match b.status {
                BotStatus::Running => Some(
                    Icon::new(IconName::LoaderCircle)
                        .size_3p5()
                        .flex_none()
                        .text_color(c(pal::TEXT).opacity(0.85))
                        .with_animation(("dot", ix), Animation::new(Duration::from_millis(900)).repeat(), |i, t| {
                            i.transform(Transformation::rotate(percentage(t)))
                        })
                        .into_any_element(),
                ),
                BotStatus::WaitingItem => Some(ico(Ico::Hand, c(pal::AMBER)).flex_none().into_any_element()),
                BotStatus::Error => Some(ico(IconName::TriangleAlert, c(pal::ROSE)).flex_none().into_any_element()),
                _ if unread && resting => Some(div().size(px(7.)).flex_none().rounded_full().bg(c(pal::TEXT)).into_any_element()),
                BotStatus::Stopped => Some(div().size(px(6.)).flex_none().rounded_full().border_1().border_color(c(pal::FAINT)).into_any_element()),
                BotStatus::Sleeping => Some(div().size(px(6.)).flex_none().rounded_full().bg(c(pal::FAINT).opacity(0.65)).into_any_element()),
                BotStatus::Idle => None,
            };

            if nested {
                // グループ内レプリカ行（1 行コンパクト表示: #1 / #2 と「今このレプリカで何が違うか」だけを鮮明に出す）
                let rep_no = format!("#{}", b.replica_index.max(1));
                let is_primary = b.replica_index <= 1;
                let detail: AnyElement = match b.status {
                    BotStatus::Running => {
                        div().min_w_0().truncate().text_color(c(pal::TEXT).opacity(0.85)).child(self.activity_text(&b.bot_id)).into_any_element()
                    }
                    BotStatus::WaitingItem => div().min_w_0().truncate().text_color(c(pal::AMBER)).child(t("Waiting on you")).into_any_element(),
                    BotStatus::Error => div().min_w_0().truncate().text_color(c(pal::ROSE)).child(status_word(BotStatus::Error)).into_any_element(),
                    _ if primary_repo.is_some() => repo_summary(primary_repo.unwrap()),
                    BotStatus::Stopped => div()
                        .min_w_0()
                        .truncate()
                        .text_color(c(pal::FAINT))
                        .child(if is_primary { t("Primary · Stopped") } else { t("Stopped") })
                        .into_any_element(),
                    _ => div()
                        .min_w_0()
                        .truncate()
                        .text_color(c(pal::MUTED).opacity(0.85))
                        .child(if is_primary { t("Primary · Idle") } else { t("Idle") })
                        .into_any_element(),
                };

                return h_flex()
                    .id(("bot", ix))
                    .group("bot-row")
                    .relative()
                    .mx_2p5()
                    .mb(px(SIDE_ROW_GAP))
                    .pl(px(32.))
                    .pr_2p5()
                    .h(px(BOT_NESTED_H))
                    .gap_2()
                    .items_center()
                    .rounded(px(8.))
                    .cursor_pointer()
                    .when(!is_sel, |d| d.hover(|s| s.bg(c(pal::HOVER))))
                    .child(
                        // ツリー接続線: 最後のレプリカでは中央で止めて └ にする（下に線が飛び出さない）
                        div()
                            .absolute()
                            .left(px(16.))
                            .top(px(-2.))
                            .h(px(if last_nested { BOT_NESTED_H * 0.5 + 2. } else { BOT_NESTED_H + SIDE_ROW_GAP + 2. }))
                            .w(px(1.))
                            .bg(c(pal::LINE)),
                    )
                    .child(div().absolute().left(px(16.)).top(px(BOT_NESTED_H * 0.5)).w(px(9.)).h(px(1.)).bg(c(pal::LINE)))
                    .child(
                        div()
                            .flex_none()
                            .px_1p5()
                            .py(px(1.))
                            .rounded(px(4.))
                            .font_family(mono.clone())
                            .text_size(px(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(is_sel || is_primary, |d| d.bg(c(pal::BG)).border_1().border_color(c(pal::LINE)).text_color(c(pal::TEXT)))
                            .when(!is_sel && !is_primary, |d| d.text_color(c(pal::MUTED)))
                            .child(rep_no),
                    )
                    .child(div().flex_1().min_w_0().text_xs().child(detail))
                    .when(in_split_view, |d| {
                        d.child(
                            div()
                                .id(("bot-split-ind", ix))
                                .flex_none()
                                .text_color(if is_sel { c(pal::MUTED) } else { c(pal::FAINT) })
                                .child(Icon::from(Ico::Columns2).size_3())
                                .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Shown in split view")).build(window, cx)),
                        )
                    })
                    .when(b.open_blocking_items > 0, |d| d.child(badge(b.open_blocking_items, true)))
                    .when_some(self.model.running_since.get(&b.bot_id).filter(|_| b.status == BotStatus::Running), |d, at| {
                        d.child(div().flex_none().font_family(mono.clone()).text_size(px(11.)).text_color(c(pal::MUTED)).child(fmt_mins(at.elapsed().as_secs())))
                    })
                    .children(trail_status)
                    .on_drag(bot_drag, |drag, _, _, cx| {
                        cx.stop_propagation();
                        cx.new(|_| drag.clone())
                    })
                    .on_click(cx.listener(move |this, _, window, cx| this.select_bot(id.clone(), window, cx)))
                    .context_menu(self.bot_menu(b, unread, is_split, cx))
                    .into_any_element();
            }

            // 単独 Bot カード（左に 24px アバターを貫通配置し、1 段目に名前＋操作、2 段目に進行状況／ブランチ／モデルを鮮明に揃える）
            let name_color = if b.status == BotStatus::Stopped && !is_sel {
                c(pal::MUTED)
            } else {
                c(pal::TEXT)
            };
            let up_id = b.bot_id.clone();
            let scaling = self.is_scaling_out(&up_id);
            let target_rep = self.effective_replicas_of(&up_id);

            let sub_line: AnyElement = match b.status {
                BotStatus::Running => div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(11.5))
                    .text_color(c(pal::TEXT).opacity(0.8))
                    .child(self.activity_text(&b.bot_id))
                    .into_any_element(),
                BotStatus::WaitingItem => {
                    div().min_w_0().truncate().text_size(px(11.5)).font_weight(FontWeight::MEDIUM).text_color(c(pal::AMBER)).child(t("Waiting on you")).into_any_element()
                }
                BotStatus::Error => {
                    div().min_w_0().truncate().text_size(px(11.5)).text_color(c(pal::ROSE)).child(status_word(BotStatus::Error)).into_any_element()
                }
                _ if primary_repo.is_some() => div().min_w_0().text_size(px(11.5)).child(repo_summary(primary_repo.unwrap())).into_any_element(),
                _ => {
                    let model_txt = if b.status == BotStatus::Stopped {
                        format!("{} · {}", t("Stopped"), b.model_label())
                    } else {
                        b.model_label()
                    };
                    div()
                        .min_w_0()
                        .truncate()
                        .font_family(mono.clone())
                        .text_size(px(11.5))
                        .text_color(c(pal::MUTED).opacity(0.82))
                        .child(model_txt)
                        .into_any_element()
                }
            };

            let top_line = h_flex()
                .w_full()
                .gap_1p5()
                .items_center()
                .min_w_0()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(13.5))
                        .text_color(name_color)
                        .font_weight(if is_sel || unread || b.status == BotStatus::Running { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                        .child(b.name.clone()),
                )
                .when(b.max_replicas > 1, |d| {
                    let max_r = b.max_replicas;
                    d.child(
                        div()
                            .id(("bot-hpa-ind", ix))
                            .flex_none()
                            .px_1()
                            .rounded(px(4.))
                            .bg(c(pal::BG))
                            .border_1()
                            .border_color(c(pal::LINE))
                            .font_family(mono.clone())
                            .text_size(px(10.))
                            .text_color(c(pal::MUTED))
                            .child(format!("1..{max_r}"))
                            .tooltip(|window, cx| {
                                gpui_component::tooltip::Tooltip::new(t("Autoscales replicas when tasks queue up")).build(window, cx)
                            }),
                    )
                })
                .child(
                    h_flex()
                        .id(("bot-scale-up", ix))
                        .occlude()
                        .flex_none()
                        .h(px(18.))
                        .min_w(px(18.))
                        .px_1()
                        .gap_0p5()
                        .items_center()
                        .justify_center()
                        .rounded(px(4.))
                        .bg(c(pal::BG))
                        .border_1()
                        .border_color(c(pal::LINE))
                        .text_xs()
                        .text_color(c(pal::MUTED))
                        .cursor_pointer()
                        .when(!scaling, |el| el.opacity(0.).group_hover("bot-row", |s| s.opacity(1.)))
                        .hover(|s| s.bg(c(pal::HOVER)).border_color(c(pal::FAINT)).text_color(c(pal::TEXT)))
                        .when(scaling, |el| {
                            el.child(
                                Icon::new(IconName::LoaderCircle)
                                    .size(px(10.))
                                    .text_color(c(pal::MUTED))
                                    .with_animation(("bot-scale-spin", ix), gpui::Animation::new(Duration::from_millis(900)).repeat(), |i, delta| {
                                        i.transform(gpui::Transformation::rotate(gpui::percentage(delta)))
                                    }),
                            )
                            .child(div().font_family(mono.clone()).text_size(px(10.)).child(format!("×{target_rep}")))
                        })
                        .when(!scaling, |el| el.child(Icon::new(IconName::Plus).size(px(11.))))
                        .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Scale up (+1 replica)")).build(window, cx))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.scale_out_bot(&up_id, cx);
                        })),
                )
                .when(in_split_view, |d| {
                    d.child(
                        div()
                            .id(("bot-split-ind", ix))
                            .flex_none()
                            .text_color(if is_sel { c(pal::MUTED) } else { c(pal::FAINT) })
                            .child(Icon::from(Ico::Columns2).size_3())
                            .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Shown in split view")).build(window, cx)),
                    )
                })
                .when(b.open_blocking_items > 0, |d| d.child(badge(b.open_blocking_items, true)))
                .when_some(self.model.running_since.get(&b.bot_id).filter(|_| b.status == BotStatus::Running), |d, at| {
                    d.child(div().flex_none().font_family(mono.clone()).text_size(px(11.)).text_color(c(pal::MUTED)).child(fmt_mins(at.elapsed().as_secs())))
                })
                .children(trail_status);

            h_flex()
                .id(("bot", ix))
                .group("bot-row")
                .mx_2p5()
                .mb(px(SIDE_ROW_GAP))
                .px_2p5()
                .h(px(BOT_CARD_H))
                .gap_2p5()
                .items_center()
                .rounded(px(9.))
                .cursor_pointer()
                .when(!is_sel, |d| d.hover(|s| s.bg(c(pal::HOVER))))
                .child(
                    avatar(accent, b.icon.as_deref(), &b.name, 24.)
                        .when(!is_sel && !unread && b.status == BotStatus::Stopped, |a| a.opacity(0.6).group_hover("bot-row", |s| s.opacity(1.))),
                )
                .child(v_flex().flex_1().min_w_0().gap_0p5().justify_center().child(top_line).child(sub_line))
                .on_drag(bot_drag, |drag, _, _, cx| {
                    cx.stop_propagation();
                    cx.new(|_| drag.clone())
                })
                .on_click(cx.listener(move |this, _, window, cx| this.select_bot(id.clone(), window, cx)))
                .context_menu(self.bot_menu(b, unread, is_split, cx))
                .into_any_element()
        };

        let side_rows_vec = crate::model::side_rows(&self.model.bots, &self.collapsed_groups);
        let mut bots: Vec<AnyElement> = Vec::with_capacity(side_rows_vec.len());
        for (rix, row) in side_rows_vec.iter().enumerate() {
            bots.push(match row {
                crate::model::SideRow::Bot { ix, nested } => {
                    let last_nested = *nested && !matches!(side_rows_vec.get(rix + 1), Some(crate::model::SideRow::Bot { nested: true, .. }));
                    bot_row(*ix, *nested, last_nested, cx)
                }
                crate::model::SideRow::Group { name, members } => self.group_row(rix, name.clone(), members, cx),
            });
        }

        let connected = self.model.conn == Conn::Connected;
        let conn = match &self.model.conn {
            Conn::Connected => None,
            Conn::Connecting => Some(t("Connecting to botnessd…").to_string()),
            Conn::Disconnected(_) => Some(t("Can't reach botnessd. Retrying every 2 seconds.").to_string()),
        };

        let app_settings_btn = div()
            .id("app-settings")
            .occlude()
            .size(px(28.))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .cursor_pointer()
            .when(self.app_settings, |d| d.bg(c(pal::SURFACE)).border_1().border_color(c(pal::LINE)).text_color(c(pal::TEXT)))
            .when(!self.app_settings, |d| d.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
            .child(Icon::new(IconName::Settings).size_4())
            .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Settings")).build(window, cx))
            .on_click(cx.listener(|this, _, _, cx| {
                if this.app_settings {
                    this.app_settings = false;
                    cx.notify();
                } else {
                    this.open_app_settings(None, cx);
                }
            }));

        let kbd_shortcut = if cfg!(target_os = "macos") { "⌘K" } else { "Ctrl+K" };
        let search_bar = h_flex()
            .id("side-search-btn")
            .occlude()
            .mx_2p5()
            .mb_2()
            .h(px(30.))
            .px_2p5()
            .gap_2()
            .items_center()
            .rounded(px(8.))
            .bg(c(pal::BG))
            .border_1()
            .border_color(c(pal::LINE))
            .cursor_pointer()
            .hover(|s| s.border_color(c(pal::FAINT)).bg(c(pal::HOVER)))
            .child(Icon::new(IconName::Search).size_3p5().text_color(c(pal::FAINT)))
            .child(div().flex_1().min_w_0().truncate().text_xs().text_color(c(pal::MUTED)).child(t("Search or command…")))
            .child(
                div()
                    .px_1p5()
                    .py(px(1.))
                    .rounded(px(4.))
                    .bg(c(pal::SIDEBAR))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .font_family(mono.clone())
                    .text_size(px(10.))
                    .text_color(c(pal::FAINT))
                    .child(kbd_shortcut),
            )
            .on_click(cx.listener(|this, _, window, cx| this.open_palette(window, cx)));

        let adding = (connected && self.adding_bot).then(|| {
            h_flex().mx_2p5().pb_2().gap_1().child(div().flex_1().min_w_0().child(Input::new(&self.new_bot_input))).child(
                button("new-bot-cancel", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, window, cx| {
                    this.adding_bot = false;
                    this.new_bot_input.update(cx, |s, cx| s.set_value("", window, cx));
                    cx.notify();
                })),
            )
        });

        let open_tasks = self.model.tasks.iter().filter(|t| t.status != "done").count();
        let unread_events = self.activity_unread();
        let waiting_items = self.model.items.len();
        let today = self.today_usage();
        let today_str = (today.calls > 0 || today.input > 0 || today.output > 0).then(|| usage_short(&today));

        let nav_row = |id: &'static str, icon: Icon, label: &'static str, on: bool, count: usize, amber: bool, right_hint: Option<String>| {
            let icon_col = if on {
                if amber { c(pal::AMBER) } else { c(pal::TEXT) }
            } else if amber && count > 0 {
                c(pal::AMBER)
            } else {
                c(pal::FAINT)
            };
            h_flex()
                .id(id)
                .relative()
                .h(px(30.))
                .px_2p5()
                .gap_2p5()
                .items_center()
                .rounded(px(7.))
                .border_1()
                .text_size(px(12.5))
                .cursor_pointer()
                .when(on, |d| {
                    d.bg(c(pal::SURFACE))
                        .border_color(c(pal::LINE))
                        .text_color(c(pal::TEXT))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(6.))
                                .bottom(px(6.))
                                .w(px(2.5))
                                .rounded_full()
                                .bg(if amber { c(pal::AMBER) } else { c(pal::TEXT) }),
                        )
                })
                .when(!on && amber && count > 0, |d| {
                    d.bg(c(pal::AMBER_BG)).border_color(c(pal::AMBER).opacity(0.35)).text_color(c(pal::AMBER)).font_weight(FontWeight::MEDIUM)
                })
                .when(!on && !(amber && count > 0), |d| {
                    d.border_color(gpui::transparent_black()).text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                })
                .child(div().w(px(16.)).flex_none().flex().justify_center().child(icon.size_3p5().text_color(icon_col)))
                .child(div().flex_1().min_w_0().truncate().child(label))
                .when(count > 0, |d| d.child(badge(count, amber)))
                .when_some(right_hint.filter(|_| count == 0), |d, hint| {
                    d.child(div().font_family(mono.clone()).text_size(px(11.)).text_color(c(pal::FAINT)).child(hint))
                })
        };

        let nav_section = v_flex()
            .mx_2p5()
            .gap_0p5()
            .child(nav_row("nav-inbox", Icon::new(IconName::Inbox), t("Waiting on you"), self.inbox, waiting_items, true, None).on_click(cx.listener(
                |this, _, _, cx| {
                    if this.inbox {
                        this.inbox = false;
                        cx.notify();
                    } else {
                        this.open_inbox(cx);
                    }
                },
            )))
            .child(nav_row("nav-events", Icon::new(IconName::Bell), t("Events"), self.activity_page, unread_events, false, None).on_click(cx.listener(
                |this, _, _, cx| {
                    if this.activity_page {
                        this.activity_page = false;
                        cx.notify();
                    } else {
                        this.open_activity(cx);
                    }
                },
            )))
            .child(nav_row("nav-tasks", Icon::from(Ico::Package), t("Shared tasks"), self.tasks_page, open_tasks, false, None).on_click(cx.listener(
                |this, _, _, cx| {
                    if this.tasks_page {
                        this.tasks_page = false;
                        cx.notify();
                    } else {
                        this.open_tasks(cx);
                    }
                },
            )))
            .child(nav_row("nav-usage", Icon::new(IconName::ChartPie), t("Usage"), self.usage_page, 0, false, today_str).on_click(cx.listener(
                |this, _, _, cx| {
                    if this.usage_page {
                        this.usage_page = false;
                        cx.notify();
                    } else {
                        this.open_usage(cx);
                    }
                },
            )));

        let running_count = self.model.bots.iter().filter(|b| b.status == BotStatus::Running).count();
        let total_count = self.model.bots.len();
        let fleet_count_str = if running_count > 0 { format!("{running_count}/{total_count}") } else { total_count.to_string() };
        let fleet_header = h_flex()
            .px_3p5()
            .pb_1p5()
            .gap_1p5()
            .items_center()
            .text_xs()
            .child(div().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::MUTED)).child(t("Agents")))
            .when(total_count > 0, |d| {
                d.child(
                    div()
                        .px_1p5()
                        .rounded_full()
                        .bg(c(pal::BG))
                        .font_family(mono.clone())
                        .text_size(px(10.5))
                        .text_color(if running_count > 0 { c(pal::GREEN) } else { c(pal::FAINT) })
                        .child(fleet_count_str),
                )
            })
            .child(div().flex_1())
            .when(total_count > 1, |d| {
                d.child(
                    div()
                        .id("side-race-btn")
                        .size(px(22.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(5.))
                        .cursor_pointer()
                        .text_color(c(pal::MUTED))
                        .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                        .child(Icon::from(Ico::Columns2).size_3())
                        .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Parallel race")).build(window, cx))
                        .on_click(cx.listener(|this, _, window, cx| this.open_repo_modal(true, None, window, cx))),
                )
            })
            .when(connected && !self.adding_bot, |d| {
                d.child(
                    h_flex()
                        .id("new-bot")
                        .occlude()
                        .h(px(22.))
                        .px_2()
                        .gap_1()
                        .items_center()
                        .rounded(px(6.))
                        .bg(c(pal::SURFACE).opacity(0.65))
                        .border_1()
                        .border_color(c(pal::LINE))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c(pal::TEXT).opacity(0.9))
                        .cursor_pointer()
                        .hover(|s| s.bg(c(pal::HOVER)).border_color(c(pal::FAINT)).text_color(c(pal::TEXT)))
                        .child(Icon::new(IconName::Plus).size(px(11.)))
                        .child(t("Add"))
                        .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("New bot")).build(window, cx))
                        .on_click(cx.listener(|this, _, window, cx| this.open_new_bot_modal(window, cx))),
                )
            });

        let sidebar_close_preview = (self.is_split() && cx.has_active_drag() && self.sidebar_drop_hover).then(|| {
            div()
                .id("sidebar-drop-close")
                .occlude()
                .absolute()
                .top(px(SIDE_TOP + 6.))
                .bottom(px(8.))
                .left(px(8.))
                .right(px(8.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(12.))
                .border_2()
                .border_color(gpui::white().opacity(0.38))
                .bg(c(pal::BG).opacity(0.76))
                .child(
                    div()
                        .px_3()
                        .py_1()
                        .rounded_full()
                        .bg(c(pal::SURFACE))
                        .border_1()
                        .border_color(gpui::white().opacity(0.18))
                        .shadow_md()
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c(pal::TEXT))
                        .child(t("Close pane")),
                )
                .on_drop(cx.listener(|this, drag: &DragBot, window, cx| {
                    this.sidebar_drop_hover = false;
                    if let Some(src_pane) = drag.from_pane {
                        if this.is_split() {
                            this.close_pane(src_pane, window, cx);
                        }
                    }
                }))
                .into_any_element()
        });

        v_flex()
            .w(px(SIDEBAR_W))
            .h_full()
            .flex_none()
            .relative()
            .bg(c(pal::SIDEBAR))
            .border_r_1()
            .border_color(c(pal::LINE))
            .when(self.is_split(), |d| {
                d.on_drag_move(cx.listener(|this, ev: &DragMoveEvent<DragBot>, _, cx| {
                    let next = ev.bounds.contains(&ev.event.position) && ev.drag(cx).from_pane.is_some();
                    if this.sidebar_drop_hover != next {
                        this.sidebar_drop_hover = next;
                        cx.notify();
                    }
                }))
                .on_drop(cx.listener(|this, drag: &DragBot, window, cx| {
                    this.sidebar_drop_hover = false;
                    if let Some(src_pane) = drag.from_pane {
                        if this.is_split() {
                            this.close_pane(src_pane, window, cx);
                        }
                    }
                }))
            })
            .child(
                h_flex()
                    .h(px(SIDE_TOP))
                    .flex_none()
                    .px_3p5()
                    .gap_2()
                    .items_center()
                    .child(
                        h_flex()
                            .flex_none()
                            .gap_1p5()
                            .items_center()
                            .child(div().size(px(7.)).rounded_full().bg(match self.model.conn {
                                Conn::Connected => c(pal::GREEN),
                                Conn::Connecting => c(pal::AMBER),
                                Conn::Disconnected(_) => c(pal::ROSE),
                            }))
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("botness")),
                    )
                    .child(
                        div()
                            .id("env-label")
                            .occlude()
                            .min_w_0()
                            .truncate()
                            .px_1p5()
                            .py_0p5()
                            .rounded(px(5.))
                            .font_family(mono)
                            .text_size(px(11.))
                            .text_color(c(pal::FAINT))
                            .cursor_pointer()
                            .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                            .child(self.active_env_label())
                            .on_click(cx.listener(|this, _, _, cx| this.open_app_settings(Some(3), cx))),
                    )
                    .child(div().flex_1())
                    .child(app_settings_btn),
            )
            .when_some(conn, |d, msg| d.child(div().px_3p5().pb_1p5().text_xs().text_color(c(pal::ROSE)).child(msg)))
            .child(search_bar)
            .child(nav_section)
            .child(div().mx_3p5().my_2p5().h(px(1.)).bg(c(pal::LINE)))
            .child(fleet_header)
            .children(adding)
            .child(
                div()
                    .id("side-list")
                    .flex_1()
                    .min_h_0()
                    .pt_0p5()
                    .child(div().relative().pb_4().children(self.sel_highlight()).children(bots))
                    .overflow_y_scrollbar(),
            )
            .children(sidebar_close_preview)
    }

    /// ウィンドウ最下部の Orca 流ミッションコントロール・ステータスバー（接続環境・稼働コンテナ・PTY・ポート・通知・トークン・テーマ即切替）
    pub(super) fn render_status_bar(&self, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let (conn_col, conn_label) = match &self.model.conn {
            Conn::Connected => (c(pal::GREEN), self.active_env_label()),
            Conn::Connecting => (c(pal::AMBER), t("Connecting to botnessd…").to_string()),
            Conn::Disconnected(_) => (c(pal::ROSE), self.active_env_label()),
        };
        let running = self.model.bots.iter().filter(|b| b.status == BotStatus::Running).count();
        let total = self.model.bots.len();
        let live_terms = self.terms.iter().filter(|t| !t.exited).count();
        let mut all_ports: Vec<u16> = self.ws_by_bot.values().flat_map(|w| w.ports.iter().map(|p| p.host_port)).collect();
        all_ports.sort_unstable();
        all_ports.dedup();
        let usage = self.today_usage();
        let has_usage = usage.calls > 0 || usage.input > 0 || usage.output > 0;
        let cur_theme = theme::current();
        let sep = || div().w(px(1.)).h(px(12.)).bg(c(pal::LINE));

        let theme_swatch = div()
            .size(px(11.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(3.))
            .bg(rgb(cur_theme.bg))
            .border_1()
            .border_color(rgb(cur_theme.line))
            .child(div().size(px(4.)).rounded_full().bg(rgb(cur_theme.amber)));

        let weak_theme = cx.entity().downgrade();
        let theme_pill = h_flex()
            .id("status-theme-btn")
            .occlude()
            .h(px(20.))
            .px_1p5()
            .gap_1p5()
            .items_center()
            .rounded(px(5.))
            .cursor_pointer()
            .text_color(c(pal::MUTED))
            .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
            .child(theme_swatch)
            .child(cur_theme.label)
            .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Click to cycle theme (right-click to choose)")).build(window, cx))
            .on_click(cx.listener(|this, _, _, cx| {
                let th = theme::cycle();
                crate::apply_theme(cx);
                this.model.set_status(tf("Theme: {name}", &[("name", &th.label)]));
                cx.notify();
            }))
            .context_menu(move |mut menu, _, _| {
                for th in theme::THEMES {
                    let w = weak_theme.clone();
                    let id = th.id;
                    let label = th.label;
                    let active = theme::current().id == id;
                    menu = menu.item(PopupMenuItem::new(label).checked(active).on_click(move |_, _, cx| {
                        let _ = w.update(cx, |this, cx| {
                            theme::select(id);
                            crate::apply_theme(cx);
                            this.model.set_status(tf("Theme: {name}", &[("name", &label)]));
                            cx.notify();
                        });
                    }));
                }
                menu
            });

        h_flex()
            .id("global-status-bar")
            .occlude()
            .h(px(STATUS_BAR_H))
            .w_full()
            .flex_none()
            .px_3()
            .gap_2p5()
            .items_center()
            .bg(c(pal::SIDEBAR))
            .border_t_1()
            .border_color(c(pal::LINE))
            .text_xs()
            .text_color(c(pal::MUTED))
            .child(
                h_flex()
                    .id("sb-env")
                    .h(px(20.))
                    .px_1p5()
                    .gap_1p5()
                    .items_center()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                    .child(div().size(px(6.)).rounded_full().bg(conn_col))
                    .child(div().font_family(mono.clone()).child(conn_label))
                    .on_click(cx.listener(|this, _, _, cx| this.open_app_settings(Some(3), cx))),
            )
            .child(sep())
            .child(
                h_flex()
                    .id("sb-agents")
                    .h(px(20.))
                    .px_1p5()
                    .gap_1()
                    .items_center()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                    .child(Icon::new(IconName::Bot).size_3().text_color(c(pal::FAINT)))
                    .child(tf("{running}/{total} active", &[("running", &running), ("total", &total)]))
                    .on_click(cx.listener(|this, _, _, cx| this.open_diagnostics(cx))),
            )
            .when(live_terms > 0, |d| {
                d.child(sep()).child(
                    h_flex()
                        .id("sb-pty")
                        .h(px(20.))
                        .px_1p5()
                        .gap_1()
                        .items_center()
                        .rounded(px(5.))
                        .cursor_pointer()
                        .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                        .child(Icon::new(IconName::SquareTerminal).size_3().text_color(c(pal::GREEN)))
                        .child(div().font_family(mono.clone()).child(format!("{live_terms} PTY")))
                        .on_click(cx.listener(|this, _, window, cx| this.toggle_term(window, cx))),
                )
            })
            .children(all_ports.into_iter().take(2).map(|port| {
                let url = format!("http://localhost:{port}");
                h_flex()
                    .id(("sb-port", port as usize))
                    .h(px(20.))
                    .px_1p5()
                    .gap_1()
                    .items_center()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .font_family(mono.clone())
                    .text_color(c(pal::GREEN))
                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                    .child(Icon::new(IconName::Globe).size_3())
                    .child(format!(":{port}"))
                    .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url)))
            }))
            .child(div().id("sb-status-msg").flex_1().min_w_0().px_2().flex().justify_center().when(!self.model.status.is_empty(), |d| {
                d.cursor_pointer().child(div().min_w_0().truncate().text_color(c(pal::TEXT)).child(self.model.status.clone())).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.model.status.clear();
                        this.model.status_at = None;
                        cx.notify();
                    },
                ))
            }))
            .when(has_usage, |d| {
                d.child(
                    h_flex()
                        .id("sb-usage")
                        .h(px(20.))
                        .px_1p5()
                        .gap_1()
                        .items_center()
                        .rounded(px(5.))
                        .cursor_pointer()
                        .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                        .child(Icon::new(IconName::ChartPie).size_3().text_color(c(pal::FAINT)))
                        .child(div().font_family(mono).child(format!("{} {}", t("Today"), usage_short(&usage))))
                        .on_click(cx.listener(|this, _, _, cx| this.open_usage(cx))),
                )
                .child(sep())
            })
            .child(theme_pill)
            .into_any_element()
    }

    /// 判断待ちの一覧。全 Bot の未処理の項目を Bot ごとにまとめ、その場で答えられる
    pub(super) fn render_inbox(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mut body = v_flex().px_5().pb_8().gap_2();
        for b in &self.model.bots {
            let items: Vec<AnyElement> = self
                .model
                .items
                .iter()
                .enumerate()
                .filter(|(_, i)| i.bot_id == b.bot_id)
                .map(|(ix, i)| self.render_decision(ix, i, true, window, cx))
                .collect();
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
            .child(self.overlay_header(t("Waiting on you"), None, cx))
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
                    .with_animation(("act-spin", ix), Animation::new(Duration::from_millis(900)).repeat(), |i, t| {
                        i.transform(Transformation::rotate(percentage(t)))
                    })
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
            .child(self.overlay_header(t("Events"), None, cx))
            .child(div().id("activity-list").flex_1().min_h_0().child(body).overflow_y_scrollbar())
            .into_any_element()
    }

    /// この端末の暦日で今日の使用量
    pub(super) fn today_usage(&self) -> UsageSum {
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        usage_by(&self.model.usage, |r| r.day.clone()).into_iter().find(|(d, _)| *d == today).map(|(_, s)| s).unwrap_or_default()
    }

    /// 使用量のページ。今日の合計、直近の Bot ごと・日ごとの合計
    pub(super) fn render_usage(&self, cx: &Context<Self>) -> AnyElement {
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
            .child(self.overlay_header(t("Usage"), None, cx))
            .child(div().id("usage-list").flex_1().min_h_0().child(body).overflow_y_scrollbar())
            .into_any_element()
    }

    /// 全体の設定画面。Bot（Deployment）の一覧・レプリカ数スケール・削除、config.toml の編集
    pub(super) fn render_app_settings(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        // 1 Bot (Deployment) = 1 行に統合。右側の [−] ×N [+] でレプリカ数を直接調整し、削除も一括で行える
        let mut seen_deployments: std::collections::HashSet<String> = std::collections::HashSet::new();
        let root_bots: Vec<&botness_protocol::BotSummary> = self
            .model
            .bots
            .iter()
            .filter(|b| {
                let key = if !b.group.is_empty() { b.group.clone() } else { b.bot_id.clone() };
                seen_deployments.insert(key)
            })
            .collect();
        let rows = root_bots.into_iter().enumerate().map(|(row_ix, b)| {
            let root_id = if !b.group.is_empty() { b.group.clone() } else { b.bot_id.clone() };
            let open_id = b.bot_id.clone();
            let active_pods = self
                .model
                .bots
                .iter()
                .filter(|x| if !b.group.is_empty() { x.group == b.group } else { x.bot_id == b.bot_id })
                .count();
            let desired_rep = b.replicas.max(1);
            let max_rep = b.max_replicas.max(desired_rep);
            let confirming = self.confirm_delete.as_deref() == Some(root_id.as_str());
            let model = b.model_label();
            let row = h_flex()
                .id(("settings-bot", row_ix))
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
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(div().text_sm().child(b.name.clone()))
                                .when(b.name != root_id, |d| d.child(div().text_xs().text_color(c(pal::FAINT)).child(format!("@{root_id}"))))
                                .when(max_rep > desired_rep, |d| {
                                    d.child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded(px(4.))
                                            .bg(c(pal::BG))
                                            .font_family(mono.clone())
                                            .text_size(px(10.))
                                            .text_color(c(pal::MUTED))
                                            .child(tf("max {n}", &[("n", &max_rep.to_string())])),
                                    )
                                }),
                        )
                        .child(
                            h_flex()
                                .gap_1()
                                .text_xs()
                                .text_color(c(pal::FAINT))
                                .child(div().min_w_0().truncate().child(model))
                                .child("·")
                                .when(!matches!(b.status, BotStatus::Idle | BotStatus::Stopped), |d| {
                                    d.child(status_dot(("settings-dot", row_ix), b.status))
                                })
                                .child(div().flex_none().child(status_word(b.status))),
                        ),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select_bot(open_id.clone(), window, cx);
                    this.open_settings(open_id.clone(), window, cx);
                }));
            let row = if confirming {
                let del = root_id.clone();
                row.child(
                    button(("delete-confirm", row_ix), t("Delete"), Kind::Primary).bg(c(pal::ROSE)).on_click(cx.listener(move |this, _, _, cx| {
                        this.send(TuiToDaemon::DeleteBot { bot_id: del.clone() });
                        this.model.set_status(tf("Deleting {del}…", &[("del", &del)]));
                        this.confirm_delete = None;
                        cx.stop_propagation();
                        cx.notify();
                    })),
                )
                .child(button(("delete-cancel", row_ix), t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                    this.confirm_delete = None;
                    cx.stop_propagation();
                    cx.notify();
                })))
            } else {
                let dn_id = root_id.clone();
                let up_id = root_id.clone();
                let del_id = root_id.clone();
                let shown_rep = self.effective_replicas_of(&root_id);
                let has_secondaries = active_pods > 1;
                row.when(has_secondaries, |r| {
                    r.child(
                        div()
                            .id(("settings-rep-rm", row_ix))
                            .occlude()
                            .px_2p5()
                            .py_1()
                            .rounded(px(6.))
                            .bg(c(pal::BG))
                            .border_1()
                            .border_color(c(pal::LINE))
                            .text_xs()
                            .cursor_pointer()
                            .text_color(c(pal::MUTED))
                            .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                            .child(tf("×{n} · Remove replicas…", &[("n", &shown_rep)]))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.open_remove_replicas_modal(&dn_id, None, cx);
                            })),
                    )
                })
                .child(
                    div()
                        .id(("settings-rep-up", row_ix))
                        .occlude()
                        .px_2p5()
                        .py_1()
                        .rounded(px(6.))
                        .bg(c(pal::BG))
                        .border_1()
                        .border_color(c(pal::LINE))
                        .text_xs()
                        .text_color(if shown_rep < 32 { c(pal::TEXT) } else { c(pal::FAINT).opacity(0.4) })
                        .when(shown_rep < 32, |d| d.cursor_pointer().hover(|s| s.bg(c(pal::HOVER))))
                        .child(t("+ Add replica"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.scale_out_bot(&up_id, cx);
                        })),
                )
                .child(
                    div()
                        .id(("delete", row_ix))
                        .px_3()
                        .py_1()
                        .rounded(px(6.))
                        .text_sm()
                        .cursor_pointer()
                        .text_color(c(pal::FAINT))
                        .hover(|s| s.bg(c(pal::DEL_BG)).text_color(c(pal::ROSE)))
                        .child(t("Delete"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.confirm_delete = Some(del_id.clone());
                            cx.stop_propagation();
                            cx.notify();
                        })),
                )
            };
            let total_pods = active_pods.max(desired_rep as usize);
            v_flex()
                .when(row_ix > 0, |d| d.border_t_1().border_color(c(pal::LINE)))
                .child(row)
                .when(confirming, |d| {
                    let warn_txt = if total_pods > 1 {
                        tf(
                            "Delete {bot} and all {n} replicas? Their conversations, containers, settings, and workspaces move to ~/.botness/trash/.",
                            &[("bot", &root_id), ("n", &total_pods.to_string())],
                        )
                    } else {
                        tf(
                            "Delete {bot}? Its conversation, memory and container are removed, and unfinished shared tasks for it are dropped. Its settings and workspace are moved to ~/.botness/trash/.",
                            &[("bot", &root_id)],
                        )
                    };
                    d.child(div().px_4().pb_3().pl(px(50.)).text_xs().text_color(c(pal::ROSE)).child(warn_txt))
                })
        });
        // 下線で今のタブを示す（上の見出しと分けて全タブで高さが揺れないようにする）
        let tab = |id: &'static str, label: &'static str, idx: u8| {
            let on = self.app_tab == idx;
            div()
                .id(id)
                .mr_5()
                .pb_2p5()
                .mb(px(-1.))
                .border_b_2()
                .border_color(if on { c(pal::TEXT) } else { gpui::transparent_black() })
                .text_xs()
                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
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
                    if idx == 4 && this.providers.items.is_empty() {
                        let probe_bot_id = this.providers.probed_bot_id.clone().or_else(|| this.model.selected.clone());
                        this.providers.probing = true;
                        this.send(TuiToDaemon::GetProviders { probe_bot_id, refresh_probe: true });
                    }
                    if idx == 5 {
                        this.send(TuiToDaemon::ListMcpServers { probe: false });
                    }
                    if idx == 6 {
                        this.send(TuiToDaemon::ListSkills);
                    }
                    cx.notify();
                }))
        };
        let head = v_flex()
            .flex_none()
            .child(self.overlay_header(t("Settings"), None, cx))
            .child(
                h_flex()
                    .px_8()
                    .mb_4()
                    .border_b_1()
                    .border_color(c(pal::LINE))
                    .child(tab("tab-general", t("General"), 7))
                    .child(tab("tab-providers", t("Providers"), 4))
                    .child(tab("tab-mcp", t("MCP"), 5))
                    .child(tab("tab-skills", t("Skills"), 6))
                    .child(tab("tab-bots", t("Bots"), 0))
                    .child(tab("tab-envs", t("Environments"), 3))
                    .child(tab("tab-diag", t("Diagnostics"), 2))
                    .child(tab("tab-config", "config.toml", 1)),
            );
        if self.app_tab == 7 {
            let option_row = |label: &'static str, options: Vec<AnyElement>, first: bool| {
                h_flex()
                    .px_4()
                    .py_3()
                    .gap_4()
                    .items_center()
                    .when(!first, |d| d.border_t_1().border_color(c(pal::LINE)))
                    .child(div().w(px(176.)).flex_none().text_xs().font_weight(FontWeight::MEDIUM).text_color(c(pal::TEXT)).child(label))
                    .child(div().flex_1().min_w_0().flex().justify_end().child(segmented(options)))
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

            let theme_grid = v_flex().gap_2p5().children(theme::THEMES.chunks(3).enumerate().map(|(rix, trio)| {
                h_flex().id(("theme-row", rix)).gap_2p5().children(trio.iter().map(|th| {
                    let id = th.id;
                    let on = theme::current().id == id;
                    let mini_window = h_flex()
                        .w_full()
                        .h(px(38.))
                        .rounded(px(6.))
                        .overflow_hidden()
                        .border_1()
                        .border_color(rgb(th.line))
                        .bg(rgb(th.bg))
                        .child(
                            v_flex()
                                .w(px(38.))
                                .h_full()
                                .p_1p5()
                                .gap_1()
                                .bg(rgb(th.sidebar))
                                .border_r_1()
                                .border_color(rgb(th.line))
                                .child(div().w(px(18.)).h(px(4.)).rounded_full().bg(Hsla::from(rgb(th.muted)).opacity(0.65)))
                                .child(div().w_full().h(px(8.)).rounded(px(2.)).bg(rgb(th.surface)))
                                .child(div().w(px(22.)).h(px(4.)).rounded_full().bg(Hsla::from(rgb(th.faint)).opacity(0.5))),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .h_full()
                                .p_1p5()
                                .justify_between()
                                .child(
                                    h_flex()
                                        .gap_1()
                                        .items_center()
                                        .child(div().size(px(5.)).rounded_full().bg(rgb(th.green)))
                                        .child(div().w(px(28.)).h(px(4.)).rounded_full().bg(Hsla::from(rgb(th.text)).opacity(0.75))),
                                )
                                .child(
                                    h_flex()
                                        .w_full()
                                        .h(px(10.))
                                        .px_1p5()
                                        .items_center()
                                        .justify_between()
                                        .rounded(px(3.))
                                        .bg(rgb(th.surface))
                                        .border_1()
                                        .border_color(rgb(th.line))
                                        .child(div().w(px(24.)).h(px(3.)).rounded_full().bg(Hsla::from(rgb(th.muted)).opacity(0.6)))
                                        .child(div().size(px(4.)).rounded_full().bg(rgb(th.amber))),
                                ),
                        );
                    v_flex()
                        .id(SharedString::from(format!("theme-{id}")))
                        .flex_1()
                        .min_w_0()
                        .p_2p5()
                        .gap_2()
                        .rounded(px(10.))
                        .cursor_pointer()
                        .border_1()
                        .when(on, |d| d.bg(c(pal::SURFACE)).border_color(c(pal::FAINT)))
                        .when(!on, |d| d.bg(c(pal::SIDEBAR)).border_color(c(pal::LINE)).hover(|s| s.bg(c(pal::HOVER))))
                        .child(mini_window)
                        .child(
                            h_flex()
                                .items_center()
                                .justify_between()
                                .child(div().text_xs().font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).text_color(c(pal::TEXT)).child(th.label))
                                .when(on, |d| d.child(Icon::new(IconName::Check).size_3p5().text_color(c(pal::GREEN)))),
                        )
                        .on_click(cx.listener(move |_this, _, _, cx| {
                            theme::select(id);
                            crate::apply_theme(cx);
                            cx.notify();
                        }))
                        .into_any_element()
                }))
            }));

            let general_body = v_flex()
                .px_8()
                .pb_8()
                .gap_5()
                .child(
                    v_flex()
                        .gap_2()
                        .child(div().px_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::MUTED)).child(t("Theme")))
                        .child(theme_grid),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .child(div().px_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::MUTED)).child(t("Interface & notifications")))
                        .child(
                            v_flex()
                                .rounded(px(12.))
                                .overflow_hidden()
                                .bg(c(pal::SIDEBAR))
                                .border_1()
                                .border_color(c(pal::LINE))
                                .child(option_row(t("Language"), langs, true))
                                .child(option_row(t("Tool output lines"), lines, false))
                                .child(option_row(t("Notifications"), notifies, false)),
                        ),
                );
            return v_flex()
                .size_full()
                .child(head)
                .child(div().id("settings-general-scroll").flex_1().min_h_0().child(general_body).overflow_y_scrollbar())
                .into_any_element();
        }
        if self.app_tab == 6 {
            return v_flex()
                .size_full()
                .child(head)
                .child(div().id("settings-skills-scroll").flex_1().min_h_0().child(self.render_skills_tab(window, cx)).overflow_y_scrollbar())
                .into_any_element();
        }
        if self.app_tab == 5 {
            return v_flex()
                .size_full()
                .child(head)
                .child(div().id("settings-mcp-scroll").flex_1().min_h_0().child(self.render_mcp_tab(cx)).overflow_y_scrollbar())
                .into_any_element();
        }
        if self.app_tab == 4 {
            return v_flex()
                .size_full()
                .child(head)
                .child(div().id("settings-prov-scroll").flex_1().min_h_0().child(self.render_providers_tab(cx)).overflow_y_scrollbar())
                .into_any_element();
        }
        if self.app_tab == 3 {
            return v_flex()
                .size_full()
                .child(head)
                .child(div().id("settings-envs-scroll").flex_1().min_h_0().child(self.render_envs_tab(cx)).overflow_y_scrollbar())
                .into_any_element();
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
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(tf("botnessd v{ver} · protocol v{proto}", &[("ver", ver), ("proto", proto)])),
                            )
                            .child(div().text_xs().text_color(c(if compat { pal::MUTED } else { pal::AMBER })).child(tf(
                                "up {time} · this app speaks protocol v{proto} · {route}",
                                &[("time", &fmt_secs(*uptime)), ("proto", &botness_protocol::PROTOCOL_VERSION), ("route", &self.model.route)],
                            ))),
                    )
                    .child(
                        button("diag-manage-mcp", t("Manage MCP servers…"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                            this.app_tab = 5;
                            this.send(TuiToDaemon::ListMcpServers { probe: false });
                            cx.notify();
                        })),
                    )
                    .child(refresh);
                body = body.child(summary);
                for b in bots {
                    let mut card = v_flex().px_4().py_3().gap_2().rounded(px(12.)).bg(c(pal::SIDEBAR)).border_1().border_color(c(pal::LINE)).child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(self.bot_avatar(&b.bot_id, 20.))
                            .child(div().font_weight(FontWeight::MEDIUM).child(b.name.clone()))
                            .child(div().text_xs().text_color(c(pal::FAINT)).child(format!("@{} · {}", b.bot_id, status_word(b.status))))
                            .child(div().flex_1())
                            .child(div().text_xs().font_family(mono.clone()).text_color(c(if b.container_running { pal::GREEN } else { pal::FAINT })).child(
                                if b.container_running {
                                    tf("container running · idle {time}", &[("time", &fmt_secs(b.idle_secs))])
                                } else {
                                    t("Container stopped").into()
                                },
                            )),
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
                                        .child(
                                            div()
                                                .text_color(c(pal::FAINT))
                                                .child(tf("{transport} · {n} tools", &[("transport", &m.transport), ("n", &m.tools)])),
                                        ),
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
            // overflow_y_scrollbar は flex_1().min_h_0() の要素に直接付けると高さを窓内に拘束して正しくスクロールする
            return v_flex().size_full().child(head).child(div().id("settings-diag-scroll").flex_1().min_h_0().child(body).overflow_y_scrollbar()).into_any_element();
        }
        let list = v_flex()
            .px_8()
            .pb_8()
            .gap_2()
            .child(v_flex().rounded(px(12.)).overflow_hidden().bg(c(pal::SIDEBAR)).border_1().border_color(c(pal::LINE)).children(rows))
            .when(self.model.bots.is_empty(), |d| d.child(div().text_sm().text_color(c(pal::MUTED)).child(t("No bots."))));
        // Bot が多いと窓に収まらないので、一覧はスクロールさせる
        v_flex().size_full().child(head).child(div().id("settings-bots-scroll").flex_1().min_h_0().child(list).overflow_y_scrollbar()).into_any_element()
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
                .child(
                    div().text_sm().text_color(c(pal::MUTED)).child(t(
                        "botness installs botnessd into ~/.botness/bin of the distribution you pick and starts it there. Docker must work inside it.",
                    )),
                )
                .child(v_flex().rounded(px(12.)).overflow_hidden().bg(c(pal::SIDEBAR)).border_1().border_color(c(pal::LINE)).children(rows))
                .into_any_element(),
        )
    }

    /// Bot が 1 つも無いとき、プロバイダ未設定なら初回ウィザードを、設定済みなら新しい Bot 作成カードを出す
    pub(super) fn render_setup(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !(self.model.conn == Conn::Connected && self.model.bots.is_empty() && self.model.distros.is_none()) {
            return None;
        }
        let has_configured_provider = self.providers.items.iter().any(|p| p.defined_in_config || p.status == "ready");
        if has_configured_provider {
            return Some(
                v_flex()
                    .px(px(LANE_PAD))
                    .gap_4()
                    .max_w(px(520. + 2. * LANE_PAD))
                    .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.9)).child(t("No bots yet")))
                    .child(
                        div()
                            .text_sm()
                            .text_color(c(pal::MUTED))
                            .child(t("Create a new bot from a role template using your configured providers.")),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .child(button("empty-hire-bot", t("Hire a new bot"), Kind::Primary).on_click(cx.listener(|this, _, window, cx| {
                                this.open_new_bot_modal(window, cx);
                            })))
                            .child(button("empty-cfg-prov", t("Configure providers"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                                this.open_app_settings(Some(4), cx);
                            }))),
                    )
                    .into_any_element(),
            );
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

    /// T3 Code 流の一体型フローティング Composer 下段バー。
    /// 左にモデル・権限モード・リポジトリ/ブランチ・並列 Fan-out・Stash ピル、右にコンテキスト使用率・添付・停止・送信ボタンを収める
    pub(super) fn render_composer_footer(
        &self,
        pane_id: PaneId,
        is_running: bool,
        prompt_empty: bool,
        pane_prompt: &Entity<InputState>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let Some(b) = self.model.selected_bot().cloned() else {
            return div().into_any_element();
        };
        let ws = self.bot_ws(&b.bot_id);
        let bot_id = b.bot_id.clone();

        let composer_prov_label = if b.harness.starts_with("acp:") {
            let acp_id = b.harness.strip_prefix("acp:").map(str::trim).unwrap_or("");
            let p_name = self.providers.items.iter().find(|p| p.id == acp_id).map(|p| p.display_name.clone()).unwrap_or_else(|| b.provider_display());
            if b.model_id.is_empty() || b.model_id == "default" {
                p_name
            } else {
                format!("{p_name} · {}", b.model_id)
            }
        } else {
            let p_name = self.providers.items.iter().find(|p| p.id == b.provider_name).map(|p| p.display_name.clone()).unwrap_or_else(|| b.provider_display());
            if p_name == "API" || b.model_id.starts_with(&format!("{p_name}/")) {
                b.model_id.clone()
            } else {
                format!("{p_name} · {}", b.model_id)
            }
        };
        let model_btn = h_flex()
            .id(("inline-model-btn", pane_id))
            .h(px(24.))
            .gap_1()
            .px_2()
            .rounded(px(6.))
            .items_center()
            .cursor_pointer()
            .text_color(c(pal::MUTED))
            .when(self.model_picker_open && self.active_pane == pane_id, |d| d.bg(c(pal::BG)).text_color(c(pal::TEXT)))
            .when(!(self.model_picker_open && self.active_pane == pane_id), |d| d.hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
            .child(Icon::from(Ico::Brain).size_3().text_color(c(pal::FAINT)))
            .child(div().max_w(px(220.)).truncate().child(composer_prov_label))
            .child(Icon::new(IconName::ChevronDown).size_3().text_color(c(pal::FAINT)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.activate_pane(pane_id, false, window, cx);
                this.toggle_model_picker(window, cx);
            }));

        let is_plan = b.permission_mode == "plan";
        let is_auto = b.permission_mode == "auto";
        let (perm_dot, perm_label) = match b.permission_mode.as_str() {
            "plan" => (c(pal::MUTED), "Plan"),
            "auto" => (c(pal::GREEN), "Auto"),
            _ => (c(pal::AMBER), "Ask"),
        };
        let mode_btn = h_flex()
            .id(("inline-mode-btn", pane_id))
            .h(px(24.))
            .gap_1p5()
            .px_2()
            .rounded(px(6.))
            .items_center()
            .cursor_pointer()
            .when(is_plan, |d| d.bg(c(pal::BG)).border_1().border_color(c(pal::LINE)).text_color(c(pal::TEXT)))
            .when(is_auto, |d| d.bg(c(pal::GREEN).opacity(0.11)).text_color(c(pal::GREEN)))
            .when(!is_plan && !is_auto, |d| d.text_color(c(pal::MUTED)))
            .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
            .when(is_plan, |d| d.child(Icon::new(IconName::Eye).size_3().text_color(c(pal::MUTED))))
            .when(!is_plan, |d| d.child(div().size(px(6.)).rounded_full().bg(perm_dot)))
            .child(perm_label)
            .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Permission mode")).build(window, cx))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.activate_pane(pane_id, false, window, cx);
                this.cycle_permission_mode(cx);
            }));

        let branch_label = ws.and_then(|w| w.repos.first().map(|r| r.branch.clone()));
        let bot_repo = bot_id.clone();
        let repo_btn = h_flex()
            .id(("inline-repo-btn", pane_id))
            .h(px(24.))
            .gap_1()
            .px_2()
            .rounded(px(6.))
            .items_center()
            .cursor_pointer()
            .text_color(c(pal::MUTED))
            .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
            .child(Icon::from(Ico::GitBranch).size_3().text_color(c(pal::FAINT)))
            .child(
                div()
                    .max_w(px(140.))
                    .truncate()
                    .when(branch_label.is_some(), |d| d.font_family(mono.clone()))
                    .child(branch_label.unwrap_or_else(|| t("Connect repository").to_string())),
            )
            .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Connect repository")).build(window, cx))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.activate_pane(pane_id, false, window, cx);
                if this.model.selected.as_deref() != Some(bot_repo.as_str()) {
                    this.select_bot(bot_repo.clone(), window, cx);
                }
                this.open_repo_modal(false, None, window, cx);
            }));

        let mut row =
            h_flex().px_2p5().pb_2().pt_1().gap_1().items_center().text_xs().text_color(c(pal::FAINT)).child(model_btn).child(mode_btn).child(repo_btn);

        if self.model.bots.len() > 1 {
            let prompt_ref = pane_prompt.clone();
            row = row.child(
                h_flex()
                    .id(("inline-race-btn", pane_id))
                    .h(px(24.))
                    .gap_1()
                    .px_2()
                    .rounded(px(6.))
                    .items_center()
                    .cursor_pointer()
                    .text_color(c(pal::MUTED))
                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                    .child(Icon::from(Ico::Columns2).size_3().text_color(c(pal::FAINT)))
                    .child(t("Race"))
                    .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Parallel race")).build(window, cx))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.activate_pane(pane_id, false, window, cx);
                        let typed = prompt_ref.read(cx).value().trim().to_string();
                        this.open_repo_modal(true, (!typed.is_empty()).then_some(typed), window, cx);
                    })),
            );
        }

        if let Some(w) = ws.filter(|w| w.focus != "/workspace") {
            row = row.child(
                h_flex()
                    .gap_1()
                    .px_1p5()
                    .min_w_0()
                    .items_center()
                    .child(Icon::new(IconName::Folder).size_3().text_color(c(pal::FAINT)))
                    .child(div().max_w(px(110.)).truncate().font_family(mono).child(w.focus.clone())),
            );
        }

        let stash_useful = self.stash_open || !self.prompt_stash.is_empty();
        if stash_useful {
            let stash_label = if self.prompt_stash.is_empty() { t("Stash").to_string() } else { tf("Stash ({n})", &[("n", &self.prompt_stash.len())]) };
            let stash_btn = h_flex()
                .id(("inline-stash-btn", pane_id))
                .h(px(24.))
                .px_2()
                .items_center()
                .rounded(px(6.))
                .cursor_pointer()
                .when(self.stash_open && self.active_pane == pane_id, |d| d.bg(c(pal::BG)).text_color(c(pal::TEXT)))
                .when(!(self.stash_open && self.active_pane == pane_id), |d| d.hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                .child(stash_label)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.activate_pane(pane_id, false, window, cx);
                    this.stash_current(window, cx);
                }));
            row = row.child(stash_btn);
        }

        row = row.child(div().flex_1());

        let used = self.context_used(&b.bot_id);
        if used > 0 && b.context_window > 0 {
            let frac = (used as f32 / b.context_window as f32).min(1.);
            if frac >= 0.15 {
                let tip = tf("Context {used} of {window} tokens", &[("used", &fmt_tokens(used)), ("window", &fmt_tokens(b.context_window))]);
                let color = if frac >= 0.75 { c(pal::AMBER) } else { c(pal::MUTED) };
                row = row.child(
                    h_flex()
                        .id(("context-meter", pane_id))
                        .px_1p5()
                        .gap_1p5()
                        .items_center()
                        .child(div().w(px(24.)).h(px(3.)).rounded_full().bg(c(pal::LINE)).child(div().h_full().w(relative(frac)).rounded_full().bg(color)))
                        .child(format!("{}%", (frac * 100.).round()))
                        .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(tip.clone()).build(window, cx)),
                );
            }
        }

        let stop_bot = bot_id;
        row = row
            .child(
                div()
                    .id(("composer-attach", pane_id))
                    .size(px(28.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .cursor_pointer()
                    .text_color(c(pal::MUTED))
                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                    .child(Icon::from(Ico::Paperclip).size_3p5())
                    .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Attach")).build(window, cx))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.activate_pane(pane_id, false, window, cx);
                        this.pick_attachments(cx);
                    })),
            )
            .when(is_running, |d| {
                d.child(
                    div()
                        .id(("composer-stop", pane_id))
                        .size(px(28.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .cursor_pointer()
                        .bg(c(pal::DEL_BG))
                        .text_color(c(pal::ROSE))
                        .hover(|s| s.opacity(0.85))
                        .child(Icon::from(Ico::Stop).size_3p5())
                        .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Interrupt")).build(window, cx))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.send(TuiToDaemon::CancelBot { bot_id: stop_bot.clone() });
                            cx.notify();
                        })),
                )
            })
            .child(
                div()
                    .id(("composer-send", pane_id))
                    .size(px(28.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .bg(c(pal::TEXT))
                    .text_color(c(pal::BG))
                    .when(prompt_empty, |d| d.opacity(0.28))
                    .when(!prompt_empty, |d| d.hover(|s| s.bg(c(pal::MUTED))))
                    .child(Icon::new(IconName::ArrowUp).size_3p5())
                    .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Send")).build(window, cx))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.activate_pane(pane_id, true, window, cx);
                        this.send_prompt(window, cx);
                    })),
            );

        row.into_any_element()
    }

    /// Bot が直近の呼び出しで送った文脈の大きさ（トークン。Bot の返答の記録の input_tokens）。分からなければ 0（ACP の Bot など）
    pub(super) fn context_used(&self, bot: &str) -> u64 {
        self.model
            .timelines
            .get(bot)
            .and_then(|tl| tl.iter().rev().find_map(|e| (e.role == "assistant").then(|| e.payload["input_tokens"].as_u64()).flatten()))
            .unwrap_or(0)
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
        let font_id = window.text_system().resolve_font(&font(mono.clone()));
        let cw = window.text_system().advance(font_id, px(TERM_FONT), 'm').map_or(7.8, |s| f32::from(s.width));
        if f32::from(b.size.width) > 0. {
            let cols = ((f32::from(b.size.width) - 2. * TERM_PAD) / cw).floor().max(2.) as u16;
            let rows = ((f32::from(b.size.height) - 2. * TERM_PAD) / TERM_LINE).floor().max(2.) as u16;
            if (cols, rows) != tv.size {
                tv.size = (cols, rows);
                tv.parser.set_size(rows, cols);
                resize = Some(TuiToDaemon::TermResize { term_id: tv.id.clone(), cols, rows });
            }
        }
        {
            let cnt = tv.ime.read(cx).sent_counter.get();
            if cnt != tv.last_sent_counter {
                tv.last_sent_counter = cnt;
                tv.parser.set_scrollback(0);
            }
        }
        let (fg, bg) = (c(pal::TEXT), c(pal::SIDEBAR));
        let height = self.term_height;
        let (raw_rows, cr, cc, app_cursor, bounds, focus, ime_entity, preedit, cursor_rect_cell, exited, draw_tid) = {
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
            (raw_rows, cr, cc, screen.application_cursor(), tv.bounds.clone(), tv.focus.clone(), tv.ime.clone(), pre, crect, tv.exited, tv.id.clone())
        };
        let active_pane = self.active_pane;
        let lines: Vec<AnyElement> = raw_rows
            .into_iter()
            .map(|(r, text, runs)| Self::build_terminal_row_el(format!("term-ln-{draw_tid}-r{r}"), text, runs, Some(active_pane), &sel, cx))
            .collect();
        if let Some(m) = resize {
            self.send(m);
        }
        let click_focus = focus.clone();
        let focus_for_ime = focus.clone();
        let ime_for_key = ime_entity.clone();
        let ime_for_paint = ime_entity;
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
        let active_tid = cur_id.clone();
        let bot_hide = sel.clone();
        let weak = cx.entity().downgrade();
        // タブの行（T3 Code・Orca の端末のタブ）。閉じる操作はすべて Hide とし、セッション破棄は明示的なゴミ箱ボタン／右クリックからのみ行う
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
                let (pick, close, kill_id, dock_bot, bot) = (id.clone(), id.clone(), id.clone(), sel.clone(), sel.clone());
                let weak_menu = weak.clone();
                h_flex()
                    .id(SharedString::from(format!("term-tab-{id}")))
                    .h(px(22.))
                    .pl_2()
                    .pr(px(if dead { 2. } else { 8. }))
                    .gap_1()
                    .items_center()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .when(dead, |d| d.opacity(0.55))
                    .when(active, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(!active, |d| d.text_color(c(pal::FAINT)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                    .child(Icon::new(IconName::SquareTerminal).size_3())
                    .child(tf("Terminal {n}", &[("n", &(i + 1))]))
                    .when(dead, |d| {
                        d.child(
                            div()
                                .id(SharedString::from(format!("term-close-{id}")))
                                .p_0p5()
                                .rounded(px(4.))
                                .hover(|s| s.bg(c(pal::HOVER)))
                                .child(Icon::new(IconName::Close).size_3())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.kill_term(&close, window, cx);
                                    cx.stop_propagation();
                                })),
                        )
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(t) = this.terms.iter().find(|t| t.id == pick) {
                            window.focus(&t.focus);
                        }
                        this.term_tab.insert(bot.clone(), pick.clone());
                        this.save_term_ui_state();
                        cx.notify();
                    }))
                    .context_menu(move |menu, _, _| {
                        let (w1, b1, tid1) = (weak_menu.clone(), dock_bot.clone(), kill_id.clone());
                        let (w2, tid2) = (weak_menu.clone(), kill_id.clone());
                        menu.item(PopupMenuItem::new(t("Open Terminal pane")).icon(Icon::from(Ico::Columns2)).on_click(move |_, window, cx| {
                            let _ = w1.update(cx, |this, cx| {
                                this.term_tab.insert(b1.clone(), tid1.clone());
                                this.term_shown.remove(&b1);
                                this.save_term_ui_state();
                                this.open_or_focus_tool_pane(Some(this.active_pane), b1.clone(), AdeToolSpec::Terminal, SplitAxis::Vertical, window, cx);
                            });
                        }))
                        .separator()
                        .item(PopupMenuItem::new(t("Kill terminal")).icon(Icon::from(Ico::Trash)).on_click(move |_, window, cx| {
                            let _ = w2.update(cx, |this, cx| this.kill_term(&tid2, window, cx));
                        }))
                    })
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
            .child(div().flex_1())
            .when_some(active_tid, |row, kill_active| {
                row.child(
                    div()
                        .id("term-kill")
                        .p_1()
                        .rounded(px(5.))
                        .cursor_pointer()
                        .text_color(c(pal::FAINT))
                        .hover(|s| s.bg(c(pal::DEL_BG)).text_color(c(pal::ROSE)))
                        .child(Icon::from(Ico::Trash).size_3p5())
                        .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Kill terminal")).build(window, cx))
                        .on_click(cx.listener(move |this, _, window, cx| this.kill_term(&kill_active, window, cx))),
                )
            })
            .child(
                div()
                    .id("term-hide")
                    .p_1()
                    .rounded(px(5.))
                    .cursor_pointer()
                    .text_color(c(pal::FAINT))
                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                    .child(Icon::new(IconName::ChevronDown).size_3p5())
                    .tooltip(|window, cx| gpui_component::tooltip::Tooltip::new(t("Hide terminal")).build(window, cx))
                    .on_click(cx.listener(move |this, _, window, cx| this.hide_term(&bot_hide, window, cx))),
            )
            .child(div().id("term-resize").absolute().top(px(-3.)).left_0().w_full().h(px(6.)).cursor_row_resize().on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.drag = Some(Drag::Term);
                    cx.stop_propagation();
                }),
            ));
        Some(
            v_flex()
                .flex_none()
                .overflow_hidden()
                .child(tab_row)
                .child(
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
                        .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
                            if ime_for_key.read(cx).has_preedit() {
                                return;
                            }
                            let k = &ev.keystroke;
                            if k.key == "`" && (k.modifiers.control || k.modifiers.platform) {
                                return;
                            }
                            // 貼り付けは Ctrl+Shift+V（mac は Cmd+V）
                            if k.key == "v" && ((k.modifiers.control && k.modifiers.shift) || k.modifiers.platform) {
                                if let Some(s) = cx.read_from_clipboard().and_then(|c| c.text()) {
                                    this.term_send(s.as_bytes());
                                }
                                window.prevent_default();
                                cx.stop_propagation();
                            } else if let Some(b) = crate::term::non_text_key_bytes(k, app_cursor) {
                                this.term_send(&b);
                                window.prevent_default();
                                cx.stop_propagation();
                            }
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
                        .children(preedit_overlay)
                        .when(exited, |d| d.child(div().text_color(c(pal::FAINT)).child(t("[exited]"))))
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
                    d.child(
                        h_flex()
                            .flex_none()
                            .gap_0p5()
                            .opacity(0.)
                            .group_hover("queue-row", |s| s.opacity(1.))
                            .child(act("q-edit", t("Edit"), true))
                            .child(act("q-drop", t("Remove"), false)),
                    )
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
            div()
                .px(px(LANE_PAD))
                .pb_1p5()
                .child(
                    h_flex()
                        .h(px(30.))
                        .px_3()
                        .gap_2()
                        .items_center()
                        .rounded(px(9.))
                        .bg(c(pal::SIDEBAR))
                        .border_1()
                        .border_color(c(pal::LINE))
                        .text_xs()
                        .child(spinner)
                        .child(
                            div().font_weight(FontWeight::MEDIUM).text_color(c(pal::TEXT)).child(tf("{who} is working", &[("who", &self.model.name_of(id))])),
                        )
                        .child(div().flex_1().min_w_0().truncate().text_color(c(pal::MUTED)).child(what))
                        .child(div().flex_none().text_color(c(pal::FAINT)).child(fmt(total)))
                        .when(quiet >= QUIET_SECS, |d| {
                            d.child(div().flex_none().text_color(c(pal::FAINT)).child(tf("· no output for {time}", &[("time", &fmt(quiet))])))
                        }),
                )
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
