use super::*;

impl BotnessApp {
    /// ワークスペース欄。アイコン・見出し・右の補足の行を、細い線で区切った節に並べたカード
    pub(super) fn render_ws_panel(&self, bot: &str, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        // 1 行: 左にアイコン、見出し、右に補足（矢印や数）。T3 Code の詳細の欄の行と同じ寸法
        let row = |id: SharedString, icon: Icon, label: AnyElement, right: Option<AnyElement>| {
            Self::ws_row(id).child(div().w(px(16.)).flex_none().flex().justify_center().child(icon.size_4())).child(div().flex_1().min_w_0().flex().items_center().gap_2().child(label)).children(right)
        };
        let muted = |s: String| div().min_w_0().truncate().text_color(c(pal::MUTED)).child(s).into_any_element();
        let strong = |s: String| div().min_w_0().truncate().child(s).into_any_element();
        // 節: 左右 8、上 8、下 10。節の間は薄い線（T3 Code の border-border/65）
        let section = || v_flex().px_2().pt_2().pb(px(10.)).border_t_1().border_color(c(pal::LINE).opacity(0.65));
        let card = v_flex().w_full().max_h_full();
        let ws = self.ws.as_ref().filter(|w| w.bot_id == bot);

        // 場所と取り直し
        let copy = ws.map(|w| w.host_root.clone()).unwrap_or_default();
        let id = bot.to_string();
        // 行の右の操作は T3 Code の詳細の欄のアイコンボタン（24px、角丸 6、乗せると白 8%）
        let action = |key: &'static str, icon: Icon, tip: &'static str| {
            div()
                .id(key)
                .size(px(24.))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .cursor_pointer()
                .text_color(c(pal::MUTED))
                .hover(|s| s.bg(c(pal::LINE)).text_color(c(pal::TEXT)))
                .child(icon.size_4())
                .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(tip).build(window, cx))
        };
        let actions = h_flex()
            .gap_0p5()
            .child(action("ws-copy", Icon::new(IconName::Folder), t("Copy path")).on_click(cx.listener(move |this, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                this.model.set_status(tf("Copied {copy}", &[("copy", &copy)]));
                cx.notify();
            })))
            .child(action("ws-refresh", Icon::from(Ico::Refresh), t("Refresh")).on_click(cx.listener(move |this, _, _, cx| {
                this.send(TuiToDaemon::GetWorkspace { bot_id: id.clone() });
                cx.notify();
            })));
        let top = v_flex().px_2().pt_2().pb(px(10.)).child(row(
            "ws-loc".into(),
            ico(IconName::Bot, c(pal::MUTED)),
            strong(format!("{} · {}", self.model.name_of(bot), ws.map_or("/workspace", |w| w.focus.as_str()))),
            Some(actions.into_any_element()),
        ));
        let mut card = card.child(top);
        let Some(ws) = ws else {
            let spin = Icon::new(IconName::LoaderCircle)
                .size_4()
                .text_color(c(pal::FAINT))
                .with_animation("ws-spin", Animation::new(Duration::from_millis(900)).repeat(), |i, t| i.transform(Transformation::rotate(percentage(t))));
            let loading = h_flex()
                .h(px(WS_ROW))
                .px(px(10.))
                .gap(px(10.))
                .rounded(px(8.))
                .items_center()
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c(pal::TEXT).opacity(0.8))
                .child(div().w(px(16.)).flex_none().flex().justify_center().child(spin))
                .child(muted(t("Loading…").into()));
            return card.child(section().child(loading)).into_any_element();
        };

        // リポジトリごとに 1 節: ブランチ、最新のコミット、コミットしていない変更
        if ws.repos.is_empty() {
            card = card.child(section().child(row("ws-norepo".into(), ico(Ico::GitBranch, c(pal::FAINT)), muted(t("No git repository").into()), None)));
        }
        for (ix, r) in ws.repos.iter().enumerate() {
            let (a, d) = r.files.iter().fold((0, 0), |(a, d), f| (a + f.added, d + f.removed));
            let key = format!("ws-files-{}", r.path);
            let open = self.expanded.contains(&key);
            let mut right = h_flex().gap_2().items_center().text_xs().text_color(c(pal::MUTED));
            if r.path != "." {
                right = right.child(div().text_color(c(pal::FAINT)).child(r.path.clone()));
            }
            if let Some((up, down)) = r.ahead_behind.filter(|(u, d)| u + d > 0) {
                right = right.child(format!("↑{up} ↓{down}"));
            }
            let toggle_key = key.clone();
            // ドロップダウン: ブランチの一覧（今のブランチも含む。1 つだけでも出す）。ブランチの行のすぐ下に出す
            let branch_list: Vec<AnyElement> = if open {
                let names = if r.branches.is_empty() { vec![r.branch.clone()] } else { r.branches.clone() };
                names
                    .into_iter()
                    .map(|b| {
                        let current = b == r.branch;
                        h_flex()
                            .h(px(28.))
                            .pl(px(36.))
                            .pr(px(10.))
                            .gap_2()
                            .items_center()
                            .text_sm()
                            .child(div().w(px(14.)).flex_none().when(current, |d| d.child(ico(IconName::Check, c(pal::TEXT)))))
                            .child(div().flex_1().min_w_0().truncate().text_color(if current { c(pal::TEXT) } else { c(pal::MUTED) }).child(b))
                            .into_any_element()
                    })
                    .collect()
            } else {
                vec![]
            };
            let mut sec = section()
                .child(
                    row(SharedString::from(format!("ws-branch-{ix}")), ico(Ico::GitBranch, c(pal::MUTED)), strong(r.branch.clone()), Some(
                        right.child(self.chevron(&toggle_key, open, IconName::ChevronDown, 0.5, c(pal::MUTED))).into_any_element(),
                    ))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal::LINE)))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(toggle_key.clone(), cx))),
                )
                .children(branch_list)
                .child(row(
                    SharedString::from(format!("ws-head-{ix}")),
                    ico(Ico::GitCommit, c(pal::MUTED)),
                    if r.head.is_empty() { muted(t("No commits yet").into()) } else { muted(r.head.clone()) },
                    None,
                ));
            let counts = h_flex()
                .gap_2()
                .text_xs()
                .font_family(mono.clone())
                .child(div().text_color(if a > 0 { c(pal::GREEN) } else { c(pal::FAINT) }).child(format!("+{a}")))
                .child(div().text_color(if d > 0 { c(pal::ROSE) } else { c(pal::FAINT) }).child(format!("-{d}")))
                .into_any_element();
            let label = h_flex()
                .gap_2()
                .child(div().text_color(c(pal::TEXT)).child(t("Changes")))
                .child(div().text_color(c(pal::FAINT)).child(if r.files.is_empty() { "clean".to_string() } else { format!("{} uncommitted", r.files.len()) }))
                .into_any_element();
            let changes = row(SharedString::from(format!("ws-changes-{ix}")), ico(Ico::FileDiff, c(pal::MUTED)), label, Some(counts));
            let changes = if r.files.is_empty() {
                changes
            } else {
                let (bot, repo) = (bot.to_string(), r.path.clone());
                changes.cursor_pointer().hover(|s| s.bg(c(pal::LINE))).on_click(cx.listener(move |this, _, _, cx| {
                    this.send(TuiToDaemon::GetRepoDiff { bot_id: bot.clone(), repo: repo.clone() });
                    cx.notify();
                }))
            };
            sec = sec.child(changes);
            // 開いているときは、Changes の下に変わったファイルを並べる
            if open {
                for f in r.files.iter().take(12) {
                    sec = sec.child(
                        h_flex()
                            .h(px(26.))
                            .pl(px(36.))
                            .pr(px(10.))
                            .gap_2()
                            .items_center()
                            .font_family(mono.clone())
                            .text_xs()
                            .text_color(c(pal::MUTED))
                            .child(div().w(px(10.)).flex_none().text_color(c(pal::FAINT)).child(f.status.clone()))
                            .child(div().flex_1().min_w_0().truncate().child(f.path.clone()))
                            .child(div().text_color(c(pal::GREEN)).child(format!("+{}", f.added)))
                            .child(div().text_color(c(pal::ROSE)).child(format!("-{}", f.removed))),
                    );
                }
                if r.files.len() > 12 {
                    sec = sec.child(div().pl(px(36.)).pb_1().text_xs().text_color(c(pal::FAINT)).child(format!("… {} more", r.files.len() - 12)));
                }
            }
            card = card.child(sec);
        }

        // この Bot が走らせたサブエージェント（新しい順）。行を押すと、頼んだ内容・使ったツール・最終報告を開く
        let bot_running = self.model.bots.iter().any(|b| b.bot_id == bot && b.status == BotStatus::Running);
        let now_ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
        let ago = |ms: i64| {
            let s = ((now_ms - ms).max(0) / 1000) as u64;
            if s < 60 {
                tf("{n}s ago", &[("n", &s)])
            } else if s < 3600 {
                tf("{n}m ago", &[("n", &(s / 60))])
            } else if s < 86_400 {
                tf("{n}h ago", &[("n", &(s / 3600))])
            } else {
                tf("{n}d ago", &[("n", &(s / 86_400))])
            }
        };
        let mut subs = section();
        if ws.subagents.is_empty() {
            subs = subs.child(row("ws-nosub".into(), ico(IconName::Bot, c(pal::FAINT)), muted(t("No subagents yet").into()), None));
        }
        // 終わったもの（中断を含む）は畳んだ行の下にまとめる
        let (mut done, mut n_done) = (v_flex(), 0);
        for (ix, s) in ws.subagents.iter().enumerate() {
            // 走っている記録でも、Bot が止まっていれば中断されたもの
            let live = s.status == "running" && bot_running;
            let mut els: Vec<AnyElement> = vec![];
            let icon: AnyElement = match s.status.as_str() {
                "running" if live => Icon::new(IconName::LoaderCircle)
                    .size_4()
                    .text_color(c(pal::AMBER))
                    .with_animation(SharedString::from(format!("sub-spin-{ix}")), Animation::new(Duration::from_millis(900)).repeat(), |i, t| {
                        i.transform(Transformation::rotate(percentage(t)))
                    })
                    .into_any_element(),
                "running" => ico(IconName::TriangleAlert, c(pal::FAINT)).size_4().into_any_element(),
                "completed" => ico(IconName::CircleCheck, c(pal::GREEN)).size_4().into_any_element(),
                _ => ico(IconName::CircleX, c(pal::ROSE)).size_4().into_any_element(),
            };
            let key = format!("ws-sub-{}", s.run_id);
            let open = self.expanded.contains(&key);
            let state = match s.status.as_str() {
                "running" if live => crate::i18n::t("running").to_string(),
                "running" => "interrupted".to_string(),
                st => st.to_string(),
            };
            let right = div().flex_none().text_size(px(11.)).font_weight(FontWeight::NORMAL).text_color(c(pal::MUTED)).child(tf("{n} steps · {state}", &[("n", &s.steps), ("state", &if live { state.clone() } else { ago(s.updated_at) })]));
            let first = s.prompt.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string();
            let k = key.clone();
            els.push(
                h_flex()
                    .id(SharedString::from(key.clone()))
                    .h(px(WS_ROW))
                    .px(px(10.))
                    .gap(px(10.))
                    .rounded(px(8.))
                    .items_center()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c(pal::TEXT).opacity(0.8))
                    .cursor_pointer()
                    .hover(|st| st.bg(c(pal::LINE)))
                    .child(div().w(px(16.)).flex_none().flex().justify_center().child(icon))
                    .child(div().flex_1().min_w_0().truncate().text_sm().text_color(c(pal::TEXT).opacity(0.85)).child(first))
                    .child(right)
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(k.clone(), cx)))
                    .into_any_element(),
            );
            if open {
                // 使ったツールを数でまとめる（bash ×5, fs_read ×3）
                let mut counts: Vec<(String, usize)> = vec![];
                for t in &s.tools {
                    match counts.iter_mut().find(|(n, _)| n == t) {
                        Some((_, c)) => *c += 1,
                        None => counts.push((t.clone(), 1)),
                    }
                }
                let tools = counts.iter().map(|(n, c)| format!("{n} ×{c}")).collect::<Vec<_>>().join(", ");
                let mut detail = v_flex()
                    .pl(px(36.))
                    .pr(px(10.))
                    .pb_2()
                    .gap_1p5()
                    .text_xs()
                    .text_color(c(pal::MUTED))
                    .child(div().text_color(c(pal::FAINT)).child(format!("{state} · {}", s.run_id)))
                    .child(div().line_height(relative(1.5)).child(s.prompt.clone()));
                if !tools.is_empty() {
                    detail = detail.child(div().font_family(mono.clone()).text_color(c(pal::FAINT)).child(tools));
                }
                if let Some(sum) = &s.summary {
                    detail = detail.child(div().pt_1().border_t_1().border_color(c(pal::LINE)).text_color(c(pal::TEXT)).line_height(relative(1.5)).child(sum.clone()));
                }
                els.push(self.appear(&key, detail));
            }
            if live {
                subs = subs.children(els);
            } else {
                done = done.children(els);
                n_done += 1;
            }
        }
        if n_done > 0 {
            let key = "ws-subs-done".to_string();
            let open = self.expanded.contains(&key);
            let k = key.clone();
            subs = subs.child(
                h_flex()
                    .id("ws-subs-done")
                    .h(px(WS_ROW))
                    .px(px(10.))
                    .gap(px(10.))
                    .rounded(px(8.))
                    .items_center()
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c(pal::TEXT).opacity(0.8))
                    .cursor_pointer()
                    .hover(|st| st.bg(c(pal::LINE)))
                    .child(div().w(px(16.)).flex_none().flex().justify_center().child(self.chevron(&key, open, IconName::ChevronRight, 0.25, c(pal::FAINT))))
                    .child(div().flex_1().text_color(c(pal::MUTED)).child(tf("Finished subagents ({n})", &[("n", &n_done)])))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(k.clone(), cx))),
            );
            if open {
                subs = subs.child(self.appear(&key, done));
            }
        }
        card = card.child(subs);

        // この Bot の shared task の受け渡し場所。押すと場所を写す
        let mut arts = section();
        if ws.artifacts.is_empty() {
            arts = arts.child(row("ws-noart".into(), ico(Ico::Package, c(pal::FAINT)), muted(t("No shared tasks yet").into()), None));
        }
        for (ix, a) in ws.artifacts.iter().take(5).enumerate() {
            let path = format!("{}/{}", ws.artifacts_root, a.task_id);
            let right = div().text_size(px(11.)).font_weight(FontWeight::NORMAL).text_color(c(pal::MUTED)).child(if a.files.is_empty() { a.status.clone() } else { format!("{} · {}", a.files.len(), a.status) });
            arts = arts.child(
                row(SharedString::from(format!("ws-art-{ix}")), ico(Ico::Package, c(pal::MUTED)), muted(a.scope.clone()), Some(right.into_any_element()))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal::LINE)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(path.clone()));
                        this.model.set_status(tf("Copied {path}", &[("path", &path)]));
                        cx.notify();
                    })),
            );
        }
        // `.botness/project.toml` で定義されたプロジェクト共通スクリプト（ワンクリックで端末実行）
        if !ws.project_scripts.is_empty() {
            let mut scripts = section();
            for (ix, sc) in ws.project_scripts.iter().enumerate() {
                let (repo, cmd) = (sc.repo.clone(), sc.cmd.clone());
                let right = div().flex_none().text_size(px(11.)).font_family(mono.clone()).text_color(c(pal::FAINT)).truncate().max_w(px(110.)).child(sc.cmd.clone());
                scripts = scripts.child(
                    row(SharedString::from(format!("ws-script-{ix}")), ico(Ico::Play, c(pal::GREEN)), strong(sc.name.clone()), Some(right.into_any_element()))
                        .cursor_pointer()
                        .hover(|s| s.bg(c(pal::LINE)))
                        .on_click(cx.listener(move |this, _, window, cx| this.run_project_script(repo.clone(), cmd.clone(), window, cx))),
                );
            }
            card = card.child(scripts);
        }

        // チェックポイントと巻き戻し（タイムラインのみ／git スナップショット込み）
        let mut cps = section();
        let save_bot = bot.to_string();
        let save_btn = div()
            .id("ws-cp-save")
            .px_2()
            .py_0p5()
            .rounded(px(5.))
            .text_xs()
            .cursor_pointer()
            .text_color(c(pal::MUTED))
            .hover(|s| s.bg(c(pal::LINE)).text_color(c(pal::TEXT)))
            .child("+ Save")
            .on_click(cx.listener(move |this, _, _, cx| {
                this.send(TuiToDaemon::CreateCheckpoint { bot_id: save_bot.clone(), label: None });
                this.model.set_status("Saved checkpoint".into());
                cx.notify();
            }));
        cps = cps.child(row("ws-cp-head".into(), ico(Ico::Refresh, c(pal::FAINT)), muted("Checkpoints".into()), Some(save_btn.into_any_element())));
        for (ix, cp) in ws.checkpoints.iter().take(5).enumerate() {
            let id_tl = cp.checkpoint_id.clone();
            let id_fs = cp.checkpoint_id.clone();
            let has_repos = !cp.repos.is_empty();
            cps = cps.child(
                h_flex()
                    .id(("ws-cp", ix))
                    .h(px(28.))
                    .pl(px(10.))
                    .pr(px(8.))
                    .gap_1p5()
                    .items_center()
                    .rounded(px(6.))
                    .text_xs()
                    .hover(|s| s.bg(c(pal::HOVER)))
                    .child(div().flex_none().font_family(mono.clone()).text_color(c(pal::FAINT)).child(format!("t{}", cp.turn)))
                    .child(div().flex_1().min_w_0().truncate().text_color(c(pal::MUTED)).child(cp.label.clone()))
                    .child(
                        div()
                            .id(("ws-cp-tl", ix))
                            .px_1p5()
                            .py_0p5()
                            .rounded(px(4.))
                            .cursor_pointer()
                            .text_color(c(pal::MUTED))
                            .hover(|s| s.bg(c(pal::LINE)).text_color(c(pal::TEXT)))
                            .child("Rewind")
                            .on_click(cx.listener(move |this, _, _, cx| this.rewind_checkpoint(id_tl.clone(), false, cx))),
                    )
                    .when(has_repos, |d| {
                        d.child(
                            div()
                                .id(("ws-cp-fs", ix))
                                .px_1p5()
                                .py_0p5()
                                .rounded(px(4.))
                                .cursor_pointer()
                                .text_color(c(pal::AMBER))
                                .hover(|s| s.bg(c(pal::LINE)))
                                .child("+Files")
                                .on_click(cx.listener(move |this, _, _, cx| this.rewind_checkpoint(id_fs.clone(), true, cx))),
                        )
                    }),
            );
        }
        card = card.child(cps);

        card.child(arts).overflow_y_scrollbar().into_any_element()
    }

    /// Zed 風の差分表示（デュアルガター・左端アクセントバー・行内差分ハイライト・Unified/Split 切替）
    /// ＋ Orca 風のインライン行コメント送信。行をクリックするとその場にコメント欄が開く
    pub(super) fn render_diff_pane(&self, p: &DiffPane, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let (a, d) = p.files.iter().fold((0, 0), |(a, d), f| (a + f.added, d + f.removed));
        let counts = |a: usize, d: usize| {
            h_flex()
                .gap_2()
                .text_xs()
                .font_family(mono.clone())
                .child(div().text_color(if a > 0 { c(pal::GREEN) } else { c(pal::FAINT) }).child(format!("+{a}")))
                .child(div().text_color(if d > 0 { c(pal::ROSE) } else { c(pal::FAINT) }).child(format!("-{d}")))
        };
        let icon_button = |id: &'static str, icon: Icon| {
            div().id(id).p_1().rounded(px(6.)).cursor_pointer().text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))).child(icon.size_4())
        };
        let (bot, repo) = (p.bot_id.clone(), p.repo.clone());
        let mode_btn = |id: &'static str, label: &'static str, on: bool, split: bool| {
            div()
                .id(id)
                .px_2()
                .py_0p5()
                .rounded(px(5.))
                .text_xs()
                .cursor_pointer()
                .when(on, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                .when(!on, |d| d.text_color(c(pal::FAINT)).hover(|s| s.text_color(c(pal::TEXT))))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.diff_split = split;
                    cx.notify();
                }))
        };
        let draft_n = self.diff_draft_comments.len();
        let head = h_flex()
            .h(px(44.))
            .pl_4()
            .pr_3()
            .gap_2()
            .items_center()
            .border_b_1()
            .border_color(c(pal::LINE))
            .child(Icon::new(Ico::FileDiff).size_4().text_color(c(pal::MUTED)))
            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(t("Changes")))
            .child(div().flex_1().min_w_0().truncate().text_xs().text_color(c(pal::FAINT)).child(if repo == "." { self.ws.as_ref().map_or("/workspace".to_string(), |w| w.focus.clone()) } else { repo.clone() }))
            .child(counts(a, d))
            .child(
                h_flex()
                    .p_0p5()
                    .rounded(px(6.))
                    .bg(c(pal::BG))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .child(mode_btn("diff-mode-uni", "Unified", !self.diff_split, false))
                    .child(mode_btn("diff-mode-split", "Split", self.diff_split, true)),
            )
            .when(draft_n > 0, |d| {
                d.child(
                    button("diff-send-all", format!("Send {draft_n}"), Kind::Primary)
                        .on_click(cx.listener(|this, _, _, cx| this.send_diff_comments(cx))),
                )
            })
            .child(icon_button("diff-refresh", Icon::new(Ico::Refresh)).on_click(cx.listener(move |this, _, _, cx| {
                this.send(TuiToDaemon::GetRepoDiff { bot_id: bot.clone(), repo: repo.clone() });
                cx.notify();
            })))
            .child(icon_button("diff-close", Icon::new(IconName::Close)).on_click(cx.listener(|this, _, _, cx| {
                this.diff_pane = None;
                cx.notify();
            })));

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
            let runs: Vec<(std::ops::Range<usize>, HighlightStyle)> = line
                .highlights
                .iter()
                .cloned()
                .map(|r| (r, HighlightStyle { background_color: Some(hl_bg), ..Default::default() }))
                .collect();
            div().flex_1().min_w_0().truncate().child(StyledText::new(txt).with_highlights(runs)).into_any_element()
        };

        let mut body = v_flex().p_3().gap_3();
        if p.files.is_empty() {
            body = body.child(div().px_2().py_3().text_sm().text_color(c(pal::MUTED)).child(t("No uncommitted changes.")));
        }
        for (ix, f) in p.files.iter().enumerate() {
            let key = format!("diff-{}-{}-{}", p.bot_id, p.repo, f.path);
            let open = self.expanded.contains(&key) != (p.files.len() == 1);
            let (status_color, k) = (
                match f.status {
                    "A" => c(pal::GREEN),
                    "D" => c(pal::ROSE),
                    _ => c(pal::AMBER),
                },
                key.clone(),
            );
            let file_hdr = h_flex()
                .id(("diff-file", ix))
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
                .child(div().flex_1().min_w_0().truncate().font_family(mono.clone()).font_weight(FontWeight::MEDIUM).text_color(c(pal::TEXT)).child(f.path.clone()))
                .child(counts(f.added, f.removed))
                .on_click(cx.listener(move |this, _, _, cx| this.toggle(k.clone(), cx)));

            let mut card = v_flex().rounded(px(8.)).border_1().border_color(c(pal::LINE)).bg(c(pal::BG)).overflow_hidden().child(file_hdr);
            if open {
                let parsed = diff::parse_unified(&f.lines[..f.lines.len().min(DIFF_FILE_LINES)]);
                let mut lines_el = v_flex().border_t_1().border_color(c(pal::LINE)).font_family(mono.clone()).text_xs();

                if self.diff_split {
                    for (ri, srow) in diff::to_split_rows(&parsed).into_iter().enumerate() {
                        match srow {
                            diff::SplitRow::Hunk(h) => {
                                lines_el = lines_el.child(div().px_3().py_1().bg(c(pal::HUNK_BG)).text_color(c(pal::FAINT)).truncate().child(h));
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
                                        .when(is_add, |d| d.bg(c(pal::ADD_BG)).text_color(c(pal::TEXT)))
                                        .when(is_del, |d| d.bg(c(pal::DEL_BG)).text_color(c(pal::TEXT)))
                                        .when(!is_add && !is_del, |d| d.text_color(c(pal::MUTED)))
                                        .child(div().w(px(3.)).flex_none().h_full().when(is_add, |d| d.bg(c(pal::GREEN))).when(is_del, |d| d.bg(c(pal::ROSE))))
                                        .child(div().w(px(34.)).flex_none().pr_2().text_right().text_color(c(pal::FAINT)).child(no))
                                        .child(styled_code(l))
                                        .into_any_element()
                                };
                                let click_line = right.as_ref().and_then(diff::ParsedLine::comment_line).or_else(|| left.as_ref().and_then(diff::ParsedLine::comment_line));
                                let path_c = f.path.clone();
                                lines_el = lines_el.child(
                                    h_flex()
                                        .id(("diff-srow", ix * 10000 + ri))
                                        .w_full()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(c(pal::HOVER)))
                                        .child(render_cell(left.as_ref()))
                                        .child(div().w(px(1.)).flex_none().h_full().bg(c(pal::LINE)))
                                        .child(render_cell(right.as_ref()))
                                        .when_some(click_line, |d, ln| {
                                            d.on_click(cx.listener(move |this, _, window, cx| this.open_diff_comment(path_c.clone(), ln, window, cx)))
                                        }),
                                );
                                if click_line.is_some_and(|ln| self.diff_comment_target.as_ref() == Some(&(f.path.clone(), ln))) {
                                    lines_el = lines_el.child(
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
                                                    .child(button("dc-s-cancel", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                                                        this.diff_comment_target = None;
                                                        cx.notify();
                                                    })))
                                                    .child(button("dc-s-add", "Add", Kind::Quiet).on_click(cx.listener(|this, _, window, cx| {
                                                        this.commit_diff_comment(false, window, cx);
                                                    })))
                                                    .child(button("dc-s-send", "Send to bot", Kind::Primary).on_click(cx.listener(|this, _, window, cx| {
                                                        this.commit_diff_comment(true, window, cx);
                                                    }))),
                                            ),
                                    );
                                }
                            }
                        }
                    }
                } else {
                    for (li, l) in parsed.iter().enumerate() {
                        if matches!(l.kind, diff::LineKind::Hunk | diff::LineKind::Meta) {
                            lines_el = lines_el.child(div().px_3().py_1().bg(c(pal::HUNK_BG)).text_color(c(pal::FAINT)).truncate().child(l.text.clone()));
                            continue;
                        }
                        let is_add = l.kind == diff::LineKind::Add;
                        let is_del = l.kind == diff::LineKind::Del;
                        let old_s = l.old_no.map_or_else(String::new, |n| n.to_string());
                        let new_s = l.new_no.map_or_else(String::new, |n| n.to_string());
                        let sig = if is_add { "+" } else if is_del { "-" } else { " " };
                        let ln_opt = l.comment_line();
                        let path_c = f.path.clone();
                        let is_commenting = ln_opt.is_some_and(|ln| self.diff_comment_target.as_ref() == Some(&(f.path.clone(), ln)));

                        lines_el = lines_el.child(
                            h_flex()
                                .id(("diff-urow", ix * 10000 + li))
                                .w_full()
                                .line_height(relative(1.65))
                                .cursor_pointer()
                                .when(is_add, |d| d.bg(c(pal::ADD_BG)).text_color(c(pal::TEXT)))
                                .when(is_del, |d| d.bg(c(pal::DEL_BG)).text_color(c(pal::TEXT)))
                                .when(!is_add && !is_del, |d| d.text_color(c(pal::MUTED)))
                                .hover(|s| s.bg(c(pal::HOVER)))
                                // Zed 風の左端変更アクセントバー（3px）
                                .child(div().w(px(3.)).flex_none().h_full().when(is_add, |d| d.bg(c(pal::GREEN))).when(is_del, |d| d.bg(c(pal::ROSE))))
                                // デュアルガター（旧行番号 | 新行番号）
                                .child(div().w(px(34.)).flex_none().pr_1p5().text_right().text_color(c(pal::FAINT)).child(old_s))
                                .child(div().w(px(34.)).flex_none().pr_2().text_right().text_color(c(pal::FAINT)).child(new_s))
                                .child(div().w(px(14.)).flex_none().text_color(if is_add { c(pal::GREEN) } else if is_del { c(pal::ROSE) } else { c(pal::FAINT) }).child(sig))
                                .child(styled_code(l))
                                .when_some(ln_opt, |d, ln| {
                                    d.on_click(cx.listener(move |this, _, window, cx| this.open_diff_comment(path_c.clone(), ln, window, cx)))
                                }),
                        );

                        // この行に溜まっているドラフトコメントを表示
                        if let Some(ln) = ln_opt {
                            for (ci, (cp, cl, body)) in self.diff_draft_comments.iter().enumerate() {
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
                                            .child(div().flex_1().text_xs().text_color(c(pal::TEXT)).child(body.clone()))
                                            .child(
                                                div()
                                                    .id(("diff-c-rm", ci))
                                                    .cursor_pointer()
                                                    .text_color(c(pal::FAINT))
                                                    .hover(|s| s.text_color(c(pal::ROSE)))
                                                    .child("×")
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

                        // Orca 風のインライン行コメント入力欄
                        if is_commenting {
                            lines_el = lines_el.child(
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
                                            .child(button("dc-add", "Add", Kind::Quiet).on_click(cx.listener(|this, _, window, cx| {
                                                this.commit_diff_comment(false, window, cx);
                                            })))
                                            .child(button("dc-send", "Send to bot", Kind::Primary).on_click(cx.listener(|this, _, window, cx| {
                                                this.commit_diff_comment(true, window, cx);
                                            }))),
                                    ),
                            );
                        }
                    }
                }

                if f.lines.len() > DIFF_FILE_LINES {
                    lines_el = lines_el.child(div().px_3().py_1().text_color(c(pal::FAINT)).child(tf("… {n} more lines", &[("n", &(f.lines.len() - DIFF_FILE_LINES))])));
                }
                card = card.child(self.appear(&key, lines_el));
            }
            body = body.child(card);
        }
        v_flex()
            .size_full()
            .child(head)
            .child(div().flex_1().min_h_0().child(body.overflow_y_scrollbar()))
            .into_any_element()
    }

    /// サイドバーで押した共有タスクを、サイドバーの右に重ねたカードで見せる。外を押すか × で閉じる
    pub(super) fn render_task_preview(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let id = self.task_preview.clone()?;
        let height = f32::from(window.viewport_size().height) - 2. * WS_MARGIN;
        let status_of = |s: &str| match s {
            "done" => (crate::i18n::t("done"), c(pal::GREEN)),
            "failed" => (crate::i18n::t("failed"), c(pal::ROSE)),
            "claimed" => (crate::i18n::t("in progress"), c(pal::AMBER)),
            _ => (crate::i18n::t("queued"), c(pal::FAINT)),
        };
        let heading = |s: &'static str| div().px_5().pt_3().pb_1().text_xs().text_color(c(pal::FAINT)).child(s);
        let section = || v_flex().pb_3().border_t_1().border_color(c(pal::LINE));
        let mut card = v_flex()
            .id("task-preview")
            // 重なっている下の要素（タイムラインなど）にホイールやクリックを渡さない
            .occlude()
            .w(px(460.))
            .max_h(px(height))
            .bg(c(pal::SURFACE))
            .border_1()
            .border_color(c(pal::LINE))
            .rounded(px(14.))
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                if let Some(id) = this.task_preview.take() {
                    this.task_closed = Some((id, std::time::Instant::now()));
                }
                cx.notify();
            }));
        let Some(t) = self.task_detail.as_ref().filter(|t| t.task_id == id) else {
            card = card.child(div().px_5().py_4().text_sm().text_color(c(pal::MUTED)).child(t("Loading…")));
            return Some(deferred(anchored().position(point(px(240.), px(WS_MARGIN))).child(card)).with_priority(2).into_any_element());
        };
        let (word, color) = status_of(&t.status);
        let head = v_flex()
            .px_5()
            .pt_4()
            .pb_3()
            .gap_1p5()
            .child(
                h_flex()
                    .gap_3()
                    .items_start()
                    .child(div().flex_1().min_w_0().text_base().font_weight(FontWeight::SEMIBOLD).child(t.scope.clone()))
                    .child(
                        div()
                            .id("task-preview-close")
                            .p_1()
                            .rounded(px(6.))
                            .cursor_pointer()
                            .text_color(c(pal::MUTED))
                            .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                            .child(Icon::new(IconName::Close).size_4())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.task_preview = None;
                                cx.notify();
                            })),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .text_xs()
                    .child(div().text_color(color).child(word))
                    .child(div().text_color(c(pal::FAINT)).child("·"))
                    .child(self.bot_avatar(&t.target_bot, 14.))
                    .child(div().text_color(c(pal::MUTED)).child(self.model.name_of(&t.target_bot)))
                    .child(div().text_color(c(pal::FAINT)).child("·"))
                    .child(div().min_w_0().truncate().font_family(cx.theme().mono_font_family.clone()).text_color(c(pal::FAINT)).child(t.task_id.clone())),
            )
            // 失敗したタスク（や、完了したがやり直したいタスク）は未着手に戻して、空いた Bot に最初からやり直させる
            .when(matches!(t.status.as_str(), "failed" | "done"), |d| {
                let task_id = t.task_id.clone();
                let kind = if t.status == "failed" { Kind::Primary } else { Kind::Quiet };
                d.child(h_flex().pt_1().child(button("task-retry", crate::i18n::t("Retry"), kind).on_click(cx.listener(move |this, _, _, cx| {
                    this.send(TuiToDaemon::RetrySharedTask { task_id: task_id.clone() });
                    this.send(TuiToDaemon::GetSharedTask { task_id: task_id.clone() });
                    cx.notify();
                }))))
            });
        // 待っているタスク・待たれているタスク
        let link_rows = |list: &[botness_protocol::SharedTaskSummary]| -> Vec<AnyElement> {
            list.iter()
                .map(|d| {
                    let (w, col) = status_of(&d.status);
                    h_flex()
                        .h(px(28.))
                        .px_5()
                        .gap_3()
                        .items_center()
                        .text_sm()
                        .child(div().size(px(7.)).flex_none().rounded_full().bg(col))
                        .child(div().flex_1().min_w_0().truncate().text_color(c(pal::MUTED)).child(d.scope.clone()))
                        .child(div().text_xs().text_color(c(pal::FAINT)).child(format!("{} · {w}", self.model.name_of(&d.target_bot))))
                        .into_any_element()
                })
                .collect()
        };
        let mut body = v_flex();
        if !t.depends_on.is_empty() {
            body = body.child(section().child(heading(crate::i18n::t("Waits for"))).children(link_rows(&t.depends_on)));
        }
        if !t.dependents.is_empty() {
            body = body.child(section().child(heading(crate::i18n::t("Unblocks"))).children(link_rows(&t.dependents)));
        }
        body = body.child(
            section()
                .child(heading(crate::i18n::t("Request")))
                .child(div().px_5().text_sm().text_color(c(pal::MUTED)).child(md(format!("task-prompt-{}", t.task_id), &t.prompt, window, cx))),
        );
        if let Some(s) = &t.summary {
            body = body.child(section().child(heading("SUMMARY.md")).child(div().px_5().text_sm().child(md(format!("task-summary-{}", t.task_id), s, window, cx))));
        }
        if !t.artifacts.is_empty() {
            let files = t.artifacts.iter().map(|f| {
                div().px_2().py_0p5().rounded(px(5.)).bg(c(pal::HOVER)).text_xs().font_family(cx.theme().mono_font_family.clone()).text_color(c(pal::MUTED)).child(f.clone())
            });
            body = body.child(
                section()
                    .child(heading(crate::i18n::t("Artifacts")))
                    .child(h_flex().px_5().gap_1p5().flex_wrap().child(ico(Ico::Package, c(pal::FAINT))).children(files)),
            );
        }
        if !t.events.is_empty() {
            let rows = t.events.iter().rev().take(10).map(|e| {
                let first: String = e.content.lines().take(3).collect::<Vec<_>>().join("\n");
                v_flex()
                    .px_5()
                    .py_1()
                    .gap_0p5()
                    .child(h_flex().gap_2().text_xs().child(div().text_color(c(pal::TEXT)).child(format!("@{}", e.author_bot))).child(div().text_color(c(pal::FAINT)).child(e.kind.clone())))
                    .child(div().text_xs().text_color(c(pal::MUTED)).line_height(relative(1.5)).child(first))
            });
            body = body.child(section().child(heading(crate::i18n::t("Activity"))).children(rows));
        }
        card = card.child(head).child(div().flex_1().min_h_0().child(body.overflow_y_scrollbar()));
        Some(deferred(anchored().position(point(px(240.), px(WS_MARGIN))).child(card)).with_priority(2).into_any_element())
    }

    /// 発言者名と本文を、左の通し番号の溝とそろえて並べる
    pub(super) fn turn(at: Option<i64>, who: Option<impl IntoElement>, body: impl IntoElement) -> Div {
        h_flex()
            .items_start()
            .px_8()
            .py_2p5()
            .gap_3()
            .child(
                div().w(px(32.)).flex_none().pt(px(2.)).text_xs().text_color(c(pal::FAINT)).text_right().whitespace_nowrap().child(at.map(clock).unwrap_or_default()),
            )
            .child(v_flex().flex_1().min_w_0().gap_1().children(who).child(body))
    }

    /// 1 行に畳んだ行（アイコン・見出しの部品・›）。クリックで key を開閉し、開いていれば body を下に出す
    #[allow(clippy::too_many_arguments)]
    pub(super) fn fold_row(
        &self,
        key: String,
        icon: AnyElement,
        parts: Vec<AnyElement>,
        color: Hsla,
        pulse: bool,
        body: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.expanded.contains(&key);
        let k = key.clone();
        // 部品をこの行の flex に直接並べる。間に箱を挟むと長いコマンドが省略されずに列からはみ出す
        let row = h_flex()
            .id(SharedString::from(format!("fold-{key}")))
            .w_full()
            .min_w_0()
            .gap_1p5()
            .py_0p5()
            .text_sm()
            .text_color(color)
            .cursor_pointer()
            .hover(|s| s.text_color(c(pal::TEXT)))
            .child(div().w(px(16.)).mr_0p5().flex_none().flex().justify_center().child(icon))
            .children(parts)
            .child(self.chevron(&key, open, IconName::ChevronRight, 0.25, c(pal::FAINT)))
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(k.clone(), cx)));
        let row = if pulse {
            row.with_animation(
                SharedString::from(format!("pulse-{key}")),
                Animation::new(Duration::from_millis(1400)).repeat().with_easing(pulsating_between(0.35, 1.0)),
                |d, t| d.opacity(t),
            )
            .into_any_element()
        } else {
            row.into_any_element()
        };
        v_flex()
            .w_full()
            .min_w_0()
            .child(row)
            .when_some(body.filter(|_| open), |d, b| d.child(self.appear(&key, div().pl(px(26.)).pt_1().pb_1p5().child(b))))
            .into_any_element()
    }
}
