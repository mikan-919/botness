use super::*;

impl BotnessApp {
    pub(super) fn render_call(&self, call: &Value, cx: &mut Context<Self>) -> AnyElement {
        let id = call["id"].as_str().unwrap_or("").to_string();
        let name = call["name"].as_str().unwrap_or("").to_string();
        let args = match &call["arguments"] {
            Value::String(s) => serde_json::from_str(s).unwrap_or(Value::String(s.clone())),
            v => v.clone(),
        };
        let mono = cx.theme().mono_font_family.clone();
        let result = self.model.result_for(&id).cloned();
        let waiting = self.model.selected_bot().is_some_and(|b| b.status == BotStatus::WaitingItem);
        let err = result.as_ref().is_some_and(|r| r.payload["is_error"].as_bool() == Some(true));
        let icon = ico(tool_icon(&name), if err { c(pal::ROSE) } else { c(pal::FAINT) }).into_any_element();
        // 何に対してか。タスクの依頼は引数の prompt ではなく、相手と題
        let what = match name.as_str() {
            "create_shared_task" => format!("@{} · {}", args["target_bot"].as_str().unwrap_or(""), args["scope"].as_str().unwrap_or("")),
            _ => key_arg(&args),
        };
        // 複数行のコマンドでも 1 行に収める
        let what = match what.split_once('\n') {
            Some((first, _)) => format!("{first} …"),
            None => what,
        };
        let pending = result.is_none();
        let running = pending && !waiting;
        // 動詞は薄く、対象（コマンドやパス）は等幅で本文の色。行に乗せると対象だけ明るくなる
        let code = matches!(name.as_str(), "bash" | "fs_read" | "fs_write" | "fs_edit" | "view_image" | "browse" | "apply" | "expand");
        let verb_color = if err { c(pal::ROSE) } else { c(pal::FAINT) };
        let verb = |s: String| div().flex_none().text_color(verb_color).child(s).into_any_element();
        let what_el = |w: String| div().min_w_0().truncate().when(code, |d| d.font_family(mono.clone()).text_size(px(13.))).child(w).into_any_element();
        let mut parts = if running && name == "bash" {
            // 実行中のコマンドは「npm test を実行中」（英語は Running npm test）。コマンドが長くても動詞は切らない
            if crate::i18n::is_ja() {
                vec![what_el(what.clone()), verb(t("is running").into())]
            } else {
                vec![verb(t("Running").into()), what_el(what.clone())]
            }
        } else {
            let mut p = vec![verb(call_verb(&name))];
            if !what.is_empty() {
                p.push(what_el(what.clone()));
            }
            p
        };
        if pending && waiting {
            parts.push(div().flex_none().text_color(c(pal::AMBER)).child(format!("· {}", t("Waiting on you"))).into_any_element());
        }
        let color = if err { c(pal::ROSE) } else { c(pal::MUTED) };
        // 要約で文脈から外した（compacted）結果は中身が残っているので、そのまま見せる
        let body: Option<AnyElement> = result.map(|r| match superseded_reason(&r).filter(|r| r != "compacted") {
            Some(reason) => div().text_xs().italic().text_color(c(pal::FAINT)).child(cleared_reason(&reason)).into_any_element(),
            None => {
                let content = r.payload["content"].as_str().unwrap_or("").trim_end();
                // 巨大な出力で描画が重くならないように行数を抑える
                let lines: Vec<&str> = content.lines().collect();
                let mut text = lines[..lines.len().min(OUTPUT_LINES)].join("\n");
                if lines.len() > OUTPUT_LINES {
                    text.push_str(&format!("\n{}", tf("… {n} more lines", &[("n", &(lines.len() - OUTPUT_LINES))])));
                }
                div()
                    .pl_3()
                    .border_l_1()
                    .border_color(if err { c(pal::ROSE) } else { c(pal::LINE) })
                    .font_family(mono.clone())
                    .text_xs()
                    .line_height(relative(1.55))
                    .text_color(if err { c(pal::ROSE) } else { c(pal::MUTED) })
                    .child(if text.is_empty() { t("(no output)").to_string() } else { text })
                    .into_any_element()
            }
        });
        let row = self.fold_row(id.clone(), Some(icon), parts, color, running, body, cx);
        // 実行中のツールが流している出力は、行の下に末尾の数行（設定。既定 1 行）だけ出す
        let bot = self.model.selected.clone().unwrap_or_default();
        let live: Vec<String> = running
            .then(|| self.model.live_output.get(&bot))
            .flatten()
            .map(|s| crate::model::tail_lines(s, self.output_lines).into_iter().map(String::from).collect())
            .unwrap_or_default();
        let row = if live.is_empty() {
            row
        } else {
            // 長い行は折り返さず幅で切る（1 行の設定なら本当に 1 行に収める）
            let lines = v_flex()
                .ml(px(26.))
                .pl_3()
                .min_w_0()
                .border_l_1()
                .border_color(c(pal::LINE))
                .font_family(mono.clone())
                .text_xs()
                .line_height(relative(1.55))
                .text_color(c(pal::FAINT))
                .children(live.into_iter().map(|l| div().min_w_0().truncate().child(l)));
            v_flex().gap_0p5().child(row).child(lines).into_any_element()
        };
        // view_image の結果は、人にも画像をそのまま見せる（Bot が描いた図など）
        match self.model.result_for(&id).and_then(|r| r.payload.get("image").cloned()).and_then(|i| decode_image(&i)) {
            Some(image) => {
                v_flex().gap_1().child(row).child(div().pl(px(26.)).child(img(image).max_w(px(560.)).max_h(px(420.)).rounded(px(8.)))).into_any_element()
            }
            None => row,
        }
    }

    pub(super) fn render_entry(&self, e: &TimelineEntry, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match e.role.as_str() {
            "user" => {
                let text = e.payload["text"].as_str().unwrap_or("").to_string();
                if e.payload.get("after_seq").is_some() {
                    // 要約: 区切り線の上に小さく。クリックで中身を開く
                    let summary = text.split_once('\n').map(|(_, rest)| rest.to_string()).unwrap_or_default();
                    let key = format!("summary-{}", e.seq);
                    let open = self.expanded.contains(&key);
                    return v_flex()
                        .w_full()
                        .min_w_0()
                        .px(px(LANE_PAD))
                        .py_3()
                        .child(
                            h_flex()
                                .id(SharedString::from(key.clone()))
                                .gap_3()
                                .cursor_pointer()
                                .child(div().flex_1().h(px(1.)).bg(c(pal::LINE)))
                                .child(div().text_xs().text_color(c(pal::FAINT)).hover(|s| s.text_color(c(pal::TEXT))).child(if open {
                                    t("Hide summary")
                                } else {
                                    t("Earlier turns were summarized")
                                }))
                                .child(div().flex_1().h(px(1.)).bg(c(pal::LINE)))
                                .on_click(cx.listener(move |this, _, _, cx| this.toggle(key.clone(), cx))),
                        )
                        .when(open, |d| d.child(div().pt_3().text_sm().text_color(c(pal::MUTED)).child(summary)))
                        .into_any_element();
                }
                let source = e.payload["source"].as_str().unwrap_or("user");
                // 前に付いた共有コンテキストの更新（何件か数える）
                let (ctx, body) = split_context(&text, e.payload["context_len"].as_u64());
                let ctx = ctx.map(|c| {
                    (c.lines().filter(|l| l.strip_prefix('#').is_some_and(|r| r.starts_with(|ch: char| ch.is_ascii_digit()) && r.contains(" @"))).count(), c)
                });
                // 人の発言や答えの前に付いた更新は、発言と分けて畳んだ 1 行にする
                let ctx_row = |cx: &mut Context<Self>| {
                    ctx.clone().map(|(n, c)| {
                        self.system_row(format!("ctx-{}", e.seq), t("Shared context"), &tf("{n} update(s) from other bots", &[("n", &n)]), &c, false, None, cx)
                    })
                };
                if source == "answer" {
                    // async の質問への答え: 問いを小さく、答えを吹き出しで
                    let (q, a) = split_answer(&body);
                    // 人の答えなので、人の発言と同じ右寄せの吹き出し。上に何への答えかを小さく
                    let head = if q.is_empty() { source_label(source).to_string() } else { format!("{} · {q}", source_label(source)) };
                    let col = v_flex()
                        .w_full()
                        .items_end()
                        .gap_1()
                        .child(div().max_w(relative(0.8)).truncate().text_xs().text_color(c(pal::FAINT)).child(head))
                        .child(
                            div()
                                .max_w(relative(0.8))
                                .min_w_0()
                                .px_4()
                                .py_2p5()
                                .rounded(px(16.))
                                .bg(c(pal::SURFACE))
                                .border_1()
                                .border_color(c(pal::LINE))
                                .text_color(c(pal::TEXT))
                                .child(md_bubble(format!("md-ans-{}", e.seq), a, window, cx)),
                        );
                    return Self::turn(Some(e.created_at), None::<Div>, v_flex().w_full().min_w_0().gap_2().children(ctx_row(cx)).child(col))
                        .into_any_element();
                }
                if matches!(source, "user" | "deliverable_changes") {
                    // 人が書いた部分だけを出す（@path で添えたファイルの中身は Bot に渡すためのもので、本文の @path で分かる）
                    let body = typed_part(&body).to_string();
                    // 人の発言は右寄せの吹き出し（見出しは付けない）
                    let bubble = (!body.trim().is_empty()).then(|| {
                        h_flex().w_full().min_w_0().justify_end().child(
                            div()
                                .max_w(relative(0.8))
                                .min_w_0()
                                .px_4()
                                .py_2p5()
                                .rounded(px(16.))
                                .bg(c(pal::SURFACE))
                                .border_1()
                                .border_color(c(pal::LINE))
                                .text_color(c(pal::TEXT))
                                .child(md_bubble(format!("md-user-{}", e.seq), &body, window, cx)),
                        )
                    });
                    // @パス で添えた画像（貼り付けたスクリーンショットなど）は、吹き出しの下に右寄せで小さく並べる（T3 Code の発言の画像）
                    let shots: Vec<AnyElement> = self
                        .model
                        .selected
                        .clone()
                        .and_then(|b| self.model.msg_images.get(&(b, e.seq)))
                        .into_iter()
                        .flatten()
                        .filter_map(|im| image_from(&im.mime, &im.data))
                        // 幅を決めると、高さは画像の縦横比に合う（縦長のスクリーンショットは高さで抑える）
                        .map(|image| img(image).w(px(240.)).max_h(px(320.)).rounded(px(8.)).into_any_element())
                        .collect();
                    let bubble = bubble.map(|b| {
                        v_flex().gap_2().child(b).when(!shots.is_empty(), |d| d.child(h_flex().w_full().justify_end().flex_wrap().gap_2().children(shots)))
                    });
                    let who = (source != "user").then(|| div().text_xs().text_color(c(pal::MUTED)).child(source_label(source)));
                    // 行に乗せると、写すボタンと、ここまで戻すボタン（T3 Code の Edit from here。送る前に刻んだチェックポイントへ戻し、発言を入力欄に戻す）
                    let text = body.trim().to_string();
                    // 横に並べた右の欄でも、その欄の Bot を戻す（描いている間だけ selected がその Bot になっている）
                    let bot = self.model.selected.clone().unwrap_or_default();
                    let mut actions = vec![];
                    if !text.is_empty() {
                        actions.push(copy_button(format!("copy-user-{}", e.seq), text.clone(), "turn"));
                    }
                    if !text.is_empty() && source == "user" {
                        let (b, seq) = (bot.clone(), e.seq);
                        let rewind = Button::new(SharedString::from(format!("rewind-{seq}")))
                            .icon(IconName::Undo2)
                            .ghost()
                            .xsmall()
                            .tooltip(t("Rewind to here"))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.rewind_confirm = Some((b.clone(), seq));
                                cx.notify();
                            }));
                        actions.push(div().opacity(0.).group_hover("turn", |s| s.opacity(1.)).child(rewind).into_any_element());
                    }
                    // 押したら、会話だけ戻すか、ファイルも戻すかを選ぶ（戻した後の記録は消える）
                    let confirm = (self.rewind_confirm.as_ref() == Some(&(bot.clone(), e.seq))).then(|| {
                        let ask = |files: bool| {
                            let (b, seq, text) = (bot.clone(), e.seq, text.clone());
                            cx.listener(move |this, _, _, cx| this.rewind_from(b.clone(), seq, text.clone(), files, cx))
                        };
                        let id = |s: &str| SharedString::from(format!("{s}-{}", e.seq));
                        h_flex()
                            .justify_end()
                            .gap_1()
                            .child(button(id("rw-chat"), t("Rewind the conversation"), Kind::Danger).on_click(ask(false)))
                            .child(button(id("rw-files"), t("Rewind the files too"), Kind::Quiet).on_click(ask(true)))
                            .child(button(id("rw-cancel"), t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                                this.rewind_confirm = None;
                                cx.notify();
                            })))
                    });
                    return Self::turn_with(Some(e.created_at), who, v_flex().gap_2().children(ctx_row(cx)).children(bubble).children(confirm), actions)
                        .into_any_element();
                }
                // Bot への依頼や botness の注記は、畳んだ 1 行にする（開くと全文）。依頼の前に付いた更新は件数だけ添える
                let note = source == "system";
                // 人の判断を伝えた文も botness の注記と同じく、人の言葉に言い直す
                let preview = if note || source == "item_decision" { note_summary(&body) } else { first_line(&body) };
                let main = self.system_row(format!("sys-{}", e.seq), source_label(source), &preview, &body, !note, ctx, cx);
                Self::compact(Some(e.created_at), main).into_any_element()
            }
            _ => div().into_any_element(),
        }
    }

    /// 見出しの無い詰めた行。Bot への依頼は作業の始まりなので、上を空けて下の作業に寄せる。
    /// 時刻は T3 Code と同じく、行に乗せたときだけ右端に出す（いつも並べると時刻の列が目立つ）
    pub(super) fn compact(at: Option<i64>, body: impl IntoElement) -> Div {
        h_flex()
            .group("compact")
            .w_full()
            .min_w_0()
            .items_start()
            .px(px(LANE_PAD))
            .pt_4()
            .pb_0p5()
            .gap_3()
            .child(div().flex_1().min_w_0().child(body))
            .when_some(at, |d, at| d.child(hover_time(at, "compact").pt(px(3.))))
    }

    /// Bot や人ではない文（Bot への依頼、botness の注記、共有コンテキスト）を畳んだ 1 行。開くと全文。
    /// prompt は Bot への依頼で、作業の始まりなので注記より大きく濃く出す。ctx は依頼の前に付いた共有コンテキストの更新（件数と中身）
    #[allow(clippy::too_many_arguments)]
    pub(super) fn system_row(
        &self,
        key: String,
        kind: &str,
        preview: &str,
        full: &str,
        prompt: bool,
        ctx: Option<(usize, String)>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let icon = ico(IconName::Info, c(pal::FAINT)).into_any_element();
        // 種類は薄く、中身は行の色（乗せると明るくなる）。注記は小さい字
        let part = |d: Div| if prompt { d } else { d.text_xs() };
        let mut parts = vec![
            part(div().flex_none().text_color(c(pal::FAINT)).child(kind.to_string())).into_any_element(),
            part(div().min_w_0().truncate().child(preview.trim_start_matches("[botness] ").to_string())).into_any_element(),
        ];
        if let Some((n, _)) = &ctx {
            parts.push(div().flex_none().text_xs().text_color(c(pal::FAINT)).child(tf("· {n} shared updates", &[("n", n)])).into_any_element());
        }
        let text = |s: &str| div().text_xs().line_height(relative(1.55)).text_color(c(pal::MUTED)).child(s.trim().to_string());
        let body = v_flex()
            .gap_2()
            .child(text(full))
            .when_some(ctx, |d, (_, ctx)| d.child(div().pt_1().text_xs().text_color(c(pal::FAINT)).child(t("Shared context"))).child(text(&ctx)))
            .into_any_element();
        self.fold_row(key, Some(icon), parts, c(if prompt { pal::MUTED } else { pal::FAINT }), false, Some(body), cx)
    }

    /// 思考 1 つを畳んだ 1 行。脳のアイコンと書き出しだけを薄く出す（開くと全文）
    pub(super) fn thought_row(&self, seq: u64, thinking: &str, cx: &mut Context<Self>) -> AnyElement {
        let icon = ico(Ico::Brain, c(pal::FAINT)).into_any_element();
        let body = div().text_sm().italic().text_color(c(pal::FAINT)).child(thinking.to_string()).into_any_element();
        let first = thinking.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string();
        let parts = vec![div().min_w_0().truncate().child(first).into_any_element()];
        self.fold_row(format!("think-{seq}"), Some(icon), parts, c(pal::FAINT), false, Some(body), cx)
    }

    /// 続けて呼んだツールをまとめた 1 行（「3 個のコマンドを実行しました」）。開くと 1 つずつの行が並ぶ
    pub(super) fn calls_row(&self, calls: &[Value], cx: &mut Context<Self>) -> AnyElement {
        let name = |c: &Value| c["name"].as_str().unwrap_or("").to_string();
        let (mut ran, mut changed) = (0, 0);
        for c in calls {
            match name(c).as_str() {
                "bash" => ran += 1,
                "fs_edit" | "fs_write" | "apply" => changed += 1,
                _ => {}
            }
        }
        let other = calls.len() - ran - changed;
        let mut label = vec![];
        if ran > 0 {
            label.push(tf("Ran {n} command(s)", &[("n", &ran)]));
        }
        if changed > 0 {
            label.push(tf("Changed {n} file(s)", &[("n", &changed)]));
        }
        if other > 0 {
            label.push(tf("{n} other action(s)", &[("n", &other)]));
        }
        let results: Vec<Option<&TimelineEntry>> = calls.iter().map(|c| self.model.result_for(c["id"].as_str().unwrap_or(""))).collect();
        let pending = results.iter().any(Option::is_none);
        let err = results.iter().flatten().any(|r| r.payload["is_error"].as_bool() == Some(true));
        let waiting = self.model.selected_bot().is_some_and(|b| b.status == BotStatus::WaitingItem);
        let icon = if ran == calls.len() { IconName::SquareTerminal.into() } else { Icon::from(Ico::Wrench) };
        let icon = icon.size_4().text_color(if err { c(pal::ROSE) } else { c(pal::FAINT) }).into_any_element();
        let parts = vec![div().min_w_0().truncate().child(label.join(t(", "))).into_any_element()];
        let body = v_flex().gap_1().children(calls.iter().map(|c| self.render_call(c, cx))).into_any_element();
        let key = format!("calls-{}", calls[0]["id"].as_str().unwrap_or(""));
        self.fold_row(key, Some(icon), parts, c(pal::MUTED), pending && !waiting, Some(body), cx)
    }

    /// 作業で書き込んだファイルのまとめカード（T3 Code の Changed files カード）。
    /// 見出し行にファイル名プレビューと「差分を見る」ピルを置き、開くと各ファイル行から `Files` タイルへ直接飛べる
    fn edited_files_row(&self, key: u64, files: Vec<(String, usize)>, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let bot_opt = self.model.selected.clone();
        let focus_prefix =
            bot_opt.as_deref().and_then(|b| self.bot_ws(b)).map(|w| w.focus.trim_end_matches('/').to_string()).unwrap_or_else(|| "/workspace".into());
        let to_rel = |p: &str| -> String { p.strip_prefix(&format!("{focus_prefix}/")).or_else(|| p.strip_prefix("/workspace/")).unwrap_or(p).to_string() };
        let names = files.iter().map(|(p, _)| p.rsplit('/').next().unwrap_or(p)).collect::<Vec<_>>().join(", ");
        let fkey = format!("files-{key}");
        let open = self.expanded.contains(&fkey);
        let toggle_key = fkey.clone();
        let bot_diff = bot_opt.clone();
        let diff_btn = bot_diff.map(|b_id| {
            h_flex()
                .id(("turn-diff", key))
                .flex_none()
                .h(px(22.))
                .px_2()
                .gap_1()
                .items_center()
                .rounded(px(6.))
                .bg(c(pal::SURFACE))
                .border_1()
                .border_color(c(pal::LINE))
                .text_xs()
                .font_weight(FontWeight::MEDIUM)
                .text_color(c(pal::TEXT))
                .cursor_pointer()
                .hover(|s| s.bg(c(pal::LINE)))
                .child(Icon::from(Ico::FileDiff).size_3().text_color(c(pal::MUTED)))
                .child(t("View diff"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    let spec = this
                        .bot_ws(&b_id)
                        .and_then(|w| {
                            let cp = w.checkpoints.iter().filter(|c| c.entry_seq < key).max_by_key(|c| c.entry_seq)?;
                            let repo = cp.repos.first().cloned().or_else(|| w.repos.first().map(|r| r.path.clone())).unwrap_or_else(|| ".".into());
                            Some(AdeToolSpec::Diff { repo, scope: DiffScope::Checkpoint(cp.checkpoint_id.clone()) })
                        })
                        .unwrap_or_else(|| this.default_diff_spec(&b_id, None));
                    let from = this.pane_of_bot(&b_id);
                    this.open_or_focus_tool_pane(from, b_id.clone(), spec, SplitAxis::Horizontal, window, cx);
                }))
                .into_any_element()
        });

        let header = h_flex()
            .id(SharedString::from(fkey.clone()))
            .h(px(34.))
            .px_3()
            .gap_2()
            .items_center()
            .cursor_pointer()
            .hover(|s| s.bg(c(pal::HOVER)))
            .child(div().w(px(14.)).flex_none().flex().justify_center().child(self.chevron(&fkey, open, IconName::ChevronRight, 0.25, c(pal::FAINT))))
            .child(div().flex_none().text_xs().font_weight(FontWeight::MEDIUM).text_color(c(pal::TEXT)).child(tf("{n} files edited", &[("n", &files.len())])))
            .child(div().flex_1().min_w_0().truncate().text_color(c(pal::FAINT)).font_family(mono.clone()).text_xs().child(names))
            .children(diff_btn)
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(toggle_key.clone(), cx)));

        let body = open.then(|| {
            let list = v_flex().children(files.into_iter().enumerate().map(|(i, (path, n))| {
                let rel = to_rel(&path);
                let b_open = bot_opt.clone();
                h_flex()
                    .id(SharedString::from(format!("file-{key}-{i}")))
                    .h(px(28.))
                    .px_3()
                    .gap_2()
                    .min_w_0()
                    .items_center()
                    .border_t_1()
                    .border_color(c(pal::LINE))
                    .text_xs()
                    .cursor_pointer()
                    .text_color(c(pal::MUTED))
                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                    .child(Icon::from(Ico::FileText).size_3().text_color(c(pal::FAINT)))
                    .child(div().flex_1().min_w_0().truncate().font_family(mono.clone()).child(rel.clone()))
                    .when(n > 1, |d| d.child(div().flex_none().font_family(mono.clone()).text_color(c(pal::FAINT)).child(format!("×{n}"))))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(ref b_id) = b_open {
                            let from = this.pane_of_bot(b_id);
                            this.open_or_focus_tool_pane(from, b_id.clone(), AdeToolSpec::Files { path: Some(rel.clone()) }, SplitAxis::Horizontal, window, cx);
                        }
                    }))
            }));
            self.appear(&fkey, list)
        });

        v_flex()
            .mt_1p5()
            .rounded(px(10.))
            .bg(c(pal::SIDEBAR))
            .border_1()
            .border_color(c(pal::LINE))
            .overflow_hidden()
            .child(header)
            .children(body)
            .into_any_element()
    }

    /// 続けて動いた Bot の応答 1 まとまり。途中の発言はそのまま並べ、続けて呼んだツールは 1 行にまとめる。
    /// 今動いている作業は最近の手順だけを出す。終わった作業は「作業の記録」の 1 行に畳み、返答（ツールを呼ばずに返した最後の文）だけを出す。
    /// last はタイムラインの最後のまとまりか
    pub(super) fn render_group(&mut self, seqs: &[u64], live: bool, last: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        enum Seg {
            Calls(Vec<Value>),
            Other(AnyElement),
        }
        let bot = self.model.selected.clone().unwrap_or_default();
        // 流れている出力があるか、最後のまとまりで Bot が作業中・判断待ちなら、今動いている作業
        let active = live || (last && self.model.selected_bot().is_some_and(|b| matches!(b.status, BotStatus::Running | BotStatus::WaitingItem)));
        let entries: Vec<TimelineEntry> = seqs.iter().filter_map(|s| self.model.entry(*s).cloned()).collect();
        let answer = entries
            .last()
            .filter(|e| !active && e.role == "assistant" && e.payload["tool_calls"].as_array().is_none_or(|a| a.is_empty()))
            .map(|e| e.payload["text"].as_str().unwrap_or("").trim().to_string())
            .filter(|t| !t.is_empty());
        // 作業の途中に botness が入れた注記（プロバイダに切られた、など）は同じものが何度も入って作業の行を埋めるので、
        // 同じ注記は最後の 1 つだけを出して回数を添える
        let mut notes: HashMap<String, (usize, u64)> = HashMap::new();
        for e in entries.iter().filter(|e| e.role == "user") {
            let n = notes.entry(note_summary(e.payload["text"].as_str().unwrap_or(""))).or_default();
            *n = (n.0 + 1, e.seq);
        }
        let mut segs: Vec<Seg> = vec![];
        for (i, e) in entries.iter().enumerate() {
            if e.role == "user" {
                let text = e.payload["text"].as_str().unwrap_or("");
                let summary = note_summary(text);
                let (times, last) = notes.get(&summary).copied().unwrap_or((1, e.seq));
                if last != e.seq {
                    continue;
                }
                let preview = if times > 1 { tf("{note} ({n} times)", &[("note", &summary), ("n", &times)]) } else { summary };
                segs.push(Seg::Other(self.system_row(format!("sys-{}", e.seq), "botness", &preview, text, false, None, cx)));
                continue;
            }
            let thinking = e.payload["thinking"].as_str().unwrap_or("").trim();
            if !thinking.is_empty() {
                segs.push(Seg::Other(self.thought_row(e.seq, thinking, cx)));
            }
            let text = e.payload["text"].as_str().unwrap_or("").trim();
            if !text.is_empty() && !(answer.is_some() && i + 1 == entries.len()) {
                let el = div().py_0p5().text_sm().text_color(c(pal::MUTED)).child(md(format!("md-step-{}", e.seq), text, window, cx));
                segs.push(Seg::Other(el.into_any_element()));
            }
            let calls = e.payload["tool_calls"].as_array().cloned().unwrap_or_default();
            if !calls.is_empty() {
                match segs.last_mut() {
                    Some(Seg::Calls(v)) => v.extend(calls),
                    _ => segs.push(Seg::Calls(calls)),
                }
            }
        }
        let n_calls: usize = segs.iter().map(|s| if let Seg::Calls(v) = s { v.len() } else { 0 }).sum();
        let key = seqs.first().copied().unwrap_or(u64::MAX);
        let render_seg = |s: Seg, cx: &mut Context<Self>| match s {
            Seg::Calls(v) if v.len() == 1 => self.render_call(&v[0], cx),
            Seg::Calls(v) => self.calls_row(&v, cx),
            Seg::Other(el) => el,
        };
        let mut items: Vec<AnyElement> = vec![];
        if active {
            // 今の作業は最近の手順だけを出し、それより前は 1 行に畳む（開くとその行の下に出る）。畳むのは 3 手順以上
            let cut = segs.len().saturating_sub(RECENT_STEPS);
            if cut > 2 {
                let recent = segs.split_off(cut);
                let earlier_key = format!("earlier-{key}");
                let hidden: usize = segs.iter().map(|s| if let Seg::Calls(v) = s { v.len() } else { 1 }).sum();
                let body =
                    self.expanded.contains(&earlier_key).then(|| v_flex().gap_1().children(segs.into_iter().map(|s| render_seg(s, cx))).into_any_element());
                let parts = vec![div().min_w_0().truncate().child(tf("{n} earlier steps", &[("n", &hidden)])).into_any_element()];
                items.push(self.fold_row(earlier_key, None, parts, c(pal::FAINT), false, body, cx));
                items.extend(recent.into_iter().map(|s| render_seg(s, cx)));
            } else {
                items.extend(segs.into_iter().map(|s| render_seg(s, cx)));
            }
        } else if !segs.is_empty() {
            // 終わった作業は、かかった時間とツールの回数を添えた 1 行に畳む（T3 Code の「Worked for 2m」の行）。中の行は開いたときだけ作る
            let log_key = format!("log-{key}");
            let body = self.expanded.contains(&log_key).then(|| v_flex().gap_1().children(segs.into_iter().map(|s| render_seg(s, cx))).into_any_element());
            let secs = match (entries.first(), entries.last()) {
                (Some(a), Some(b)) => ((b.created_at - a.created_at).max(0) / 1000) as u64,
                _ => 0,
            };
            let time = fmt_secs(secs);
            let label = match (secs > 0, n_calls > 0) {
                (true, true) => tf("Work log ({time}, {n} tool calls)", &[("time", &time), ("n", &n_calls)]),
                (true, false) => tf("Work log ({time})", &[("time", &time)]),
                (false, true) => tf("Work log ({n} tool calls)", &[("n", &n_calls)]),
                (false, false) => t("Work log").to_string(),
            };
            let parts = vec![div().min_w_0().truncate().text_xs().child(label).into_any_element()];
            let log = self.fold_row(log_key, None, parts, c(pal::FAINT), false, body, cx);
            items.push(log);
        }
        // 流れている思考は、最新の 1 行だけを幅で切って出す（記録された思考と同じく、全文は確定後に開いて読む）
        let thought =
            live.then(|| self.model.live_thinking.get(&bot)).flatten().and_then(|t| t.lines().rev().map(str::trim).find(|l| !l.is_empty())).map(String::from);
        if let Some(line) = thought {
            items.push(
                h_flex()
                    .gap_1p5()
                    .py_0p5()
                    .text_sm()
                    .text_color(c(pal::FAINT))
                    .child(div().w(px(16.)).mr_0p5().flex_none().flex().justify_center().child(ico(Ico::Brain, c(pal::FAINT))))
                    .child(div().min_w_0().flex_1().truncate().child(line))
                    .into_any_element(),
            );
        }
        if live && self.model.live.get(&bot).is_some_and(|l| !l.is_empty()) {
            // 描画が重くならないように末尾だけ持つ
            let live_text = self.model.live.get(&bot).cloned().unwrap_or_default();
            let tail: Vec<&str> = live_text.lines().rev().take(LIVE_KEEP_LINES).collect::<Vec<_>>().into_iter().rev().collect();
            let caret = div().w(px(7.)).h(px(15.)).flex_none().bg(c(pal::TEXT)).with_animation(
                "caret",
                Animation::new(Duration::from_millis(1000)).repeat().with_easing(pulsating_between(0.0, 0.9)),
                |d, t| d.opacity(t),
            );
            // min_w_0 がないと、改行のない長い行が列の幅を押し広げて右にはみ出す
            items.push(
                h_flex().items_end().gap_1().child(div().min_w_0().text_sm().text_color(c(pal::MUTED)).child(tail.join("\n"))).child(caret).into_any_element(),
            );
        }
        if let Some(a) = answer {
            let skill_draft = skills::extract_skill_draft(&a);
            items.push(
                div().w_full().min_w_0().pt_2().pb_0p5().text_color(c(pal::TEXT)).child(md(format!("md-answer-{key}"), &a, window, cx)).into_any_element(),
            );
            // 返答を丸ごと写すボタン（行に乗せたときだけ）＋ SKILL.md ドラフト検出時はワンクリック保存ボタン
            let mut act_row = h_flex().gap_2().items_center().child(copy_button(format!("copy-answer-{key}"), a, "turn"));
            if let Some((slug, skill_md)) = skill_draft {
                let lbl = tf("+ Save skill `{name}`", &[("name", &slug)]);
                act_row = act_row.child(
                    div()
                        .id(SharedString::from(format!("save-skill-draft-{key}")))
                        .px_2p5()
                        .py_1()
                        .rounded(px(6.))
                        .bg(c(pal::GREEN).opacity(0.14))
                        .border_1()
                        .border_color(c(pal::GREEN).opacity(0.45))
                        .text_xs()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(c(pal::GREEN))
                        .cursor_pointer()
                        .hover(|s| s.bg(c(pal::GREEN).opacity(0.22)))
                        .child(lbl)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.open_skill_draft_in_studio(slug.clone(), skill_md.clone(), "global".into(), window, cx);
                        })),
                );
            }
            items.push(act_row.into_any_element());
        }
        if !active {
            // この作業で書き込んだファイル（T3 Code の「Changed files」）。畳んだ行に名前を並べ、開くとパス（押すとコピー）
            let calls: Vec<Value> = entries.iter().flat_map(|e| e.payload["tool_calls"].as_array().cloned().unwrap_or_default()).collect();
            let files = edited_files(&calls, |id| self.model.result_for(id).is_some_and(|r| r.payload["is_error"].as_bool() == Some(true)));
            if !files.is_empty() {
                items.push(self.edited_files_row(key, files, cx));
            }
            // 作業の中で見た画像は、記録を畳んでも下に出す
            items.extend(
                entries
                    .iter()
                    .flat_map(|e| e.payload["tool_calls"].as_array().cloned().unwrap_or_default())
                    .filter(|c| c["name"] == "view_image")
                    .filter_map(|c| self.model.result_for(c["id"].as_str().unwrap_or("")).and_then(|r| r.payload.get("image").cloned()))
                    .filter_map(|i| decode_image(&i))
                    .map(|image| img(image).max_w(px(560.)).max_h(px(420.)).rounded(px(8.)).into_any_element()),
            );
        }
        // 時刻は直前の依頼（作業の始まり）に出ているので、まとまりには出さない
        // 作業は直前の依頼や発言に寄せ、次の依頼との間を空ける
        Self::turn(None, None::<Div>, v_flex().w_full().min_w_0().gap_1p5().children(items)).pt_1p5().pb_2().into_any_element()
    }

    /// 選択中の Bot の会話を遡る目印
    // ponytail: 描くたびに作り直す。読む記録は 300 件までなので軽いが、重くなったら sync_rows で作って持つ
    pub(super) fn marks(&self) -> Vec<Mark> {
        let tl = self.model.selected.as_ref().and_then(|b| self.model.timelines.get(b));
        tl.map(|tl| human_marks(&self.rows, tl)).unwrap_or_default()
    }

    /// 目印を押したとき: その発言の行を会話の一番上まで送る
    pub(super) fn jump_to_mark(&mut self, row: usize, cx: &mut Context<Self>) {
        self.list.scroll_to(ListOffset { item_ix: row, offset_in_item: px(0.) });
        cx.notify();
    }

    /// 会話を遡る目印（M3 Code の会話の目印）。会話の右端に、人の発言ごとの短い線を縦に並べる。
    /// 乗るとその発言と Bot の返答の書き出しを左に出し、押すとその発言まで送る。一番上に出ている行のやり取りの目印は明るく長くする
    pub(super) fn render_marks(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let marks = self.marks();
        // 短い会話で右端に目盛りが並ぶと煩雑に見えるので、やり取りが増えてから（または目印操作中だけ）控えめに出す
        if marks.len() < 4 && self.mark_hover.is_none() {
            return None;
        }
        if marks.is_empty() {
            return None;
        }
        // いちばん下まで送っている間は行の数が返るので、最後の発言の目印になる
        let top = self.list.logical_scroll_top().item_ix;
        let cur = marks.iter().rposition(|m| m.row <= top);
        let rail =
            v_flex().absolute().top_0().bottom_0().right_0().w(px(MARK_W)).py_8().justify_center().children(marks.into_iter().enumerate().map(|(i, m)| {
                let (hover, on) = (self.mark_hover == Some(i), cur == Some(i));
                let row = m.row;
                // 発言は本文の色、返答は薄く
                let card = hover.then(|| {
                    deferred(
                        v_flex()
                            .absolute()
                            .right(px(MARK_W))
                            .top(px(-12.))
                            .w(px(MARK_CARD_W))
                            .px_3()
                            .py_2p5()
                            .gap_1p5()
                            .rounded(px(10.))
                            .bg(c(pal::SIDEBAR))
                            .border_1()
                            .border_color(gpui::white().opacity(0.10))
                            .shadow_lg()
                            .child(div().text_sm().text_color(c(pal::TEXT)).child(m.said))
                            .when(!m.reply.is_empty(), |d| d.child(div().text_xs().text_color(c(pal::MUTED)).child(m.reply))),
                    )
                    .with_priority(1)
                });
                h_flex()
                    .id(("mark", i))
                    .relative()
                    .flex_1()
                    .max_h(px(MARK_PITCH))
                    .w_full()
                    .pr_2()
                    .justify_end()
                    .items_center()
                    .cursor_pointer()
                    .child(div().h(px(2.)).w(px(if hover || on { 12. } else { 6. })).rounded_full().bg(if hover {
                        c(pal::TEXT)
                    } else if on {
                        c(pal::MUTED).opacity(0.6)
                    } else {
                        c(pal::FAINT).opacity(0.35)
                    }))
                    .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                        if *on {
                            this.mark_hover = Some(i);
                        } else if this.mark_hover == Some(i) {
                            this.mark_hover = None;
                        }
                        cx.notify();
                    }))
                    // 下の会話の行（畳んだ行など）に押したことを渡さない
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.jump_to_mark(row, cx);
                    }))
                    .children(card)
            }));
        Some(rail.into_any_element())
    }

    /// 人の発言から巻き戻す。チェックポイントの一覧を頼み、届いたらその発言を送る前の位置へ戻す（app.rs の Checkpoints と Rewound）
    pub(super) fn rewind_from(&mut self, bot_id: String, seq: u64, text: String, files: bool, cx: &mut Context<Self>) {
        self.rewind_confirm = None;
        self.rewind_ask = Some(RewindAsk { bot_id: bot_id.clone(), seq, text, files, label: None });
        self.send(TuiToDaemon::ListCheckpoints { bot_id });
        cx.notify();
    }

    /// 検索で選んだ発言まで送る。まだ読んでいない古い発言なら、その手前まで前の記録をまとめて読み足してから送る
    pub(super) fn try_jump(&mut self) {
        let Some((bot, seq)) = self.pending_jump.clone() else { return };
        if self.model.selected.as_ref() != Some(&bot) {
            return;
        }
        let Some(first) = self.model.timelines.get(&bot).and_then(|t| t.first()).map(|e| e.seq) else { return };
        if seq < first {
            if self.older_end.contains(&bot) {
                // 巻き戻しなどで消えた発言
                self.pending_jump = None;
            } else if !self.older_req.contains_key(&bot) {
                self.older_req.insert(bot.clone(), first);
                let limit = ((first - seq) as usize + 20).max(OLDER_PAGE);
                self.send(TuiToDaemon::GetBotTimeline { bot_id: bot, before_seq: Some(first), limit, include_superseded: true });
            }
            return;
        }
        if let Some(ix) = row_of(&self.rows, seq) {
            self.list.scroll_to(ListOffset { item_ix: ix, offset_in_item: px(0.) });
            self.pending_jump = None;
        }
    }

    /// 選んでいる Bot の前の記録を読み足す（頼んでいる間と、最初まで読んだ後は頼まない）
    pub(super) fn load_older(&mut self) {
        let Some(bot) = self.model.selected.clone() else { return };
        if self.older_req.contains_key(&bot) || self.older_end.contains(&bot) {
            return;
        }
        let Some(first) = self.model.timelines.get(&bot).and_then(|t| t.first()).map(|e| e.seq) else { return };
        self.older_req.insert(bot.clone(), first);
        self.send(TuiToDaemon::GetBotTimeline { bot_id: bot, before_seq: Some(first), limit: OLDER_PAGE, include_superseded: true });
    }

    /// 人の発言が @パス で画像を示していれば、その画像を一度だけ頼む（届いたら吹き出しの下に並べる）
    pub(super) fn want_images(&mut self, e: &TimelineEntry) {
        let Some(bot) = self.model.selected.clone() else { return };
        let text = e.payload["text"].as_str().unwrap_or("");
        let lower = text.to_ascii_lowercase();
        let maybe = e.role == "user"
            && e.payload["source"].as_str().unwrap_or("user") == "user"
            && text.contains('@')
            && [".png", ".jpg", ".jpeg", ".gif", ".webp"].iter().any(|x| lower.contains(x));
        let key = (bot, e.seq);
        if maybe && !self.model.msg_images.contains_key(&key) {
            self.model.msg_images.insert(key.clone(), vec![]);
            self.send(TuiToDaemon::GetMessageImages { bot_id: key.0, seq: key.1 });
        }
    }

    pub(super) fn render_row(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        // 一番上の行を描くのは、上の端が見える（先に描く分の範囲に入った）とき。前の記録を読み足しておく
        if ix == 0 {
            self.load_older();
        }
        let row = match self.rows.get(ix).cloned() {
            Some(Row::Entry(seq)) => match self.model.entry(seq).cloned() {
                Some(e) => {
                    self.want_images(&e);
                    self.render_entry(&e, window, cx)
                }
                None => div().into_any_element(),
            },
            Some(Row::Group { seqs, live }) => self.render_group(&seqs, live, ix + 1 == self.rows.len(), window, cx),
            None => div().into_any_element(),
        };
        // 検索で今見ている当たりの行は、背景を少し上げる
        let hit = self.find_open && self.find_hits.get(self.find_cur) == Some(&ix);
        centered(div().w_full().min_w_0().when(hit, |d| d.rounded(px(12.)).bg(c(pal::HOVER))).child(row)).into_any_element()
    }

    /// 判断待ちの帯（選択中の Bot の項目だけ、入力欄の直上に出す）
    pub(super) fn render_decision(&self, ix: usize, i: &BotItemSummary, in_panel: bool, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let id = i.item_id.clone();
        let p = &i.payload_json;
        let tool = p["tool_name"].as_str().map(String::from);
        let is_fuse = i.kind == "ask" && tool.is_none() && i.blocks_bot && p["question"].as_str().is_some_and(|q| q.contains("steps"));
        // 失敗した shared task の知らせ（Approve でやり直す）
        let failed = i.kind == "ask" && p["failed_task"].is_string();
        let mono = cx.theme().mono_font_family.clone();
        let who = self.model.name_of(&i.bot_id);
        let (lead, main): (String, String) = match i.kind.as_str() {
            "ask" if failed => (tf("{who}'s shared work failed", &[("who", &who)]), i.title.clone()),
            "approval" if tool.as_deref() == Some("propose_soul_edit") => {
                (tf("{who} wants to change its role (SOUL.md)", &[("who", &who)]), p["args"]["reason"].as_str().unwrap_or("").to_string())
            }
            "approval" => (tf("{who} wants to run", &[("who", &who)]), tool.clone().unwrap_or_default()),
            "ask" if is_fuse => (tf("{who} paused after many steps", &[("who", &who)]), p["question"].as_str().unwrap_or("").to_string()),
            "ask" if i.blocks_bot => (tf("{who} asks and waits", &[("who", &who)]), p["question"].as_str().unwrap_or(&i.title).to_string()),
            "ask" => (tf("{who} asks", &[("who", &who)]), p["question"].as_str().unwrap_or(&i.title).to_string()),
            "deliverable" => (tf("{who} submitted work for review", &[("who", &who)]), i.title.clone()),
            "gate" => (tf("{who}'s workflow is waiting for your approval", &[("who", &who)]), p["question"].as_str().unwrap_or(&i.title).to_string()),
            "secret" => (tf("{who} asks for a secret", &[("who", &who)]), i.title.clone()),
            "guest" => (
                tf("Guest {guest} wants to send this to {who}", &[("guest", &p["guest"].as_str().unwrap_or("")), ("who", &who)]),
                p["text"].as_str().unwrap_or("").to_string(),
            ),
            _ => (tf("{who} suggests", &[("who", &who)]), i.title.clone()),
        };
        let detail: Option<String> = match i.kind.as_str() {
            // bash はコマンドをそのまま見せる。ほかのツールは引数の JSON
            "approval" if tool.as_deref() == Some("bash") && p["args"]["cmd"].is_string() => {
                Some(format!("$ {}", p["args"]["cmd"].as_str().unwrap_or("").lines().take(12).collect::<Vec<_>>().join("\n")))
            }
            "approval" => p.get("args").filter(|a| a.as_object().is_some_and(|o| !o.is_empty())).map(|a| {
                let s = serde_json::to_string_pretty(a).unwrap_or_default();
                s.lines().take(8).collect::<Vec<_>>().join("\n")
            }),
            "deliverable" => p["summary"].as_str().map(String::from),
            "suggestion" => p["body"].as_str().map(String::from),
            "secret" => p["reason"].as_str().map(String::from),
            "ask" if failed => p["question"].as_str().map(String::from),
            // 作業の上限で止まったときは、取っていた shared task と最後のツール呼び出し（続けるかをその場で決める材料）
            "ask" if is_fuse => fuse_detail(p),
            _ => None,
        };
        // 承認を求められたコマンドや引数は、枠に入れて本文と分ける。成果物の説明などの文は Markdown として描き、
        // 長いときは最初の DETAIL_LINES 行だけを出して、残りは「続きを読む」で開く
        let more_key = format!("dec-more-{id}");
        let more_open = self.expanded.contains(&more_key);
        let mut more_lines = 0;
        let detail: Option<AnyElement> = detail.map(|text| {
            if i.kind == "approval" {
                return div()
                    .font_family(mono.clone())
                    .text_xs()
                    .line_height(relative(1.6))
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .bg(c(pal::BG))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .text_color(c(pal::TEXT))
                    .child(text)
                    .into_any_element();
            }
            let lines: Vec<&str> = text.lines().collect();
            let shown = if lines.len() > DETAIL_LINES + 2 && !more_open {
                more_lines = lines.len() - DETAIL_LINES;
                lines[..DETAIL_LINES].join("\n")
            } else {
                text.clone()
            };
            div().text_sm().text_color(c(pal::MUTED)).child(md(format!("md-dec-{id}-{more_open}"), &shown, window, cx)).into_any_element()
        });
        let long = more_open || more_lines > 0;
        let editing = matches!(&self.action, Some(Action::Reply(x) | Action::Deny(x) | Action::Edit(x)) if *x == id);
        let decide = |d: ItemDecision| {
            let id = id.clone();
            cx.listener(move |this, _, _, cx| this.resolve(id.clone(), d.clone(), cx))
        };
        let act = |mk: fn(String) -> Action, prefill: String| {
            let id = id.clone();
            cx.listener(move |this, _, window, cx| this.start_action(mk(id.clone()), prefill.clone(), window, cx))
        };
        let k = |s: &str| SharedString::from(format!("{s}-{ix}"));
        // 質問の選択肢。multiple ならチェックボックス、そうでなければラジオボタン。選ぶと自由回答の欄も開く
        let multiple = p["multiple"].as_bool().unwrap_or(false);
        let picked = self.picked.get(&id).cloned().unwrap_or_default();
        let options: Vec<AnyElement> = (i.kind == "ask" && !failed && !is_fuse)
            .then(|| p["options"].as_array())
            .flatten()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .enumerate()
            .map(|(n, label)| {
                let oid = id.clone();
                let click = cx.listener(move |this, _, window, cx| {
                    let sel = this.picked.entry(oid.clone()).or_default();
                    match sel.iter().position(|x| *x == n) {
                        Some(at) if multiple => _ = sel.remove(at),
                        _ if multiple => sel.push(n),
                        _ => *sel = vec![n],
                    }
                    if !matches!(&this.action, Some(Action::Reply(x)) if *x == oid) {
                        this.start_action(Action::Reply(oid.clone()), String::new(), window, cx);
                    }
                    cx.notify();
                });
                let (eid, on) = (k(&format!("opt{n}")), picked.contains(&n));
                // 選択肢は枠のない行。選んだ行は印を琥珀色にし、行の背景を少し上げる
                let mark = div()
                    .size(px(16.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_1()
                    .border_color(c(if on { pal::AMBER } else { pal::MUTED }))
                    .when(on, |d| d.bg(c(pal::AMBER)))
                    .when(!multiple, |d| d.rounded_full())
                    .when(multiple, |d| d.rounded(px(4.)))
                    .when(on && multiple, |d| d.child(Icon::new(IconName::Check).size_3().text_color(c(pal::BG))))
                    .when(on && !multiple, |d| d.child(div().size(px(6.)).rounded_full().bg(c(pal::BG))));
                h_flex()
                    .id(eid)
                    .gap_2p5()
                    .px_3()
                    // 印を題の左端に揃え、押せる範囲（背景）だけ左右にはみ出させる
                    .mx(px(-12.))
                    .h(px(32.))
                    .items_center()
                    .rounded(px(8.))
                    .when(on, |d| d.bg(c(pal::SURFACE)))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal::HOVER)))
                    .text_sm()
                    .text_color(c(pal::TEXT))
                    .child(mark)
                    .child(label.to_string())
                    .on_click(click)
                    .into_any_element()
            })
            .collect();
        let mut actions = h_flex().gap_1().flex_wrap().justify_end();
        match i.kind.as_str() {
            "approval" => {
                let args = p.get("args").map(|a| serde_json::to_string_pretty(a).unwrap_or_default()).unwrap_or_default();
                actions = actions
                    .child(button(k("approve"), t("Approve"), Kind::Primary).on_click(decide(ItemDecision::Approve)))
                    .child(button(k("edit"), t("Edit arguments"), Kind::Quiet).on_click(act(Action::Edit, args)))
                    .child(button(k("deny"), t("Deny"), Kind::Danger).on_click(act(Action::Deny, String::new())));
            }
            "ask" if failed => actions = actions.child(button(k("retry"), t("Retry"), Kind::Primary).on_click(decide(ItemDecision::Approve))),
            "ask" if is_fuse => {
                actions = actions
                    .child(button(k("continue"), t("Continue"), Kind::Primary).on_click(decide(ItemDecision::Approve)))
                    .child(button(k("reply"), t("Give new instructions"), Kind::Quiet).on_click(act(Action::Reply, String::new())))
                    .child(button(k("stop"), t("Stop here"), Kind::Danger).on_click(decide(ItemDecision::Deny { reason: None })));
            }
            // 質問は自由回答の欄をいつも出すので、返信のボタンは要らない
            "ask" => {}
            // 秘密は伏せ字の欄にだけ入れる（返信の欄を下に出す）
            // 値を手に入れるページがあれば、ブラウザで開くボタンを置く
            "secret" => {
                if let Some(url) = p["url"].as_str().filter(|u| u.starts_with("https://") || u.starts_with("http://")) {
                    let url = url.to_string();
                    actions = actions.child(button(k("open-url"), t("Open the page"), Kind::Quiet).on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url))));
                }
            }
            "gate" => {
                actions = actions
                    .child(button(k("pass"), t("Approve"), Kind::Primary).on_click(decide(ItemDecision::Approve)))
                    .child(button(k("stop"), t("Stop here"), Kind::Danger).on_click(decide(ItemDecision::Deny { reason: None })));
            }
            "guest" => actions = actions.child(button(k("pass"), t("Pass to the bot"), Kind::Primary).on_click(decide(ItemDecision::Approve))),
            "deliverable" => {
                actions = actions.child(button(k("accept"), t("Approve"), Kind::Primary).on_click(decide(ItemDecision::Approve)));
                if let Some(diff) = p["diff"].as_str().filter(|d| !d.is_empty()) {
                    let (rid, title, diff) = (id.clone(), i.title.clone(), diff.to_string());
                    actions = actions.child(button(k("review"), t("Review changes"), Kind::Quiet).on_click(cx.listener(move |this, _, _, cx| {
                        this.review = Some(Review { item_id: rid.clone(), title: title.clone(), lines: parse_diff(&diff), comments: vec![] });
                        this.action = None;
                        cx.notify();
                    })));
                }
                actions = actions.child(button(k("reply"), t("Reply"), Kind::Quiet).on_click(act(Action::Reply, String::new())));
            }
            _ => {
                actions = actions
                    .child(button(k("accept"), t("Go ahead"), Kind::Primary).on_click(decide(ItemDecision::Approve)))
                    .child(button(k("reply"), t("Reply"), Kind::Quiet).on_click(act(Action::Reply, String::new())))
            }
        }
        actions = actions.child(button(k("dismiss"), t("Dismiss"), Kind::Quiet).on_click(decide(ItemDecision::Dismiss)));

        // 承認の段と成果物には、前の仕事の受け渡し場所にある画像（browse の最後の画面など）と、Bot が成果物に添えた画像を並べる。
        // 入力欄の上では小さく、判断待ちのページ（in_panel）では大きく出す。枠の大きさを決めておき、画像は縦横比を保って収める
        let (tw, th) = if in_panel { (336., 224.) } else { (180., 120.) };
        let thumbs: Vec<AnyElement> = self
            .model
            .item_images
            .get(&id)
            .into_iter()
            .flatten()
            .filter_map(|im| image_from(&im.mime, &im.data).map(|image| (image, im.caption.clone())))
            .map(|(image, caption)| {
                v_flex()
                    .gap_1()
                    .w(px(tw))
                    .child(img(image).w(px(tw)).h(px(th)).rounded(px(6.)).border_1().border_color(c(pal::LINE)))
                    .when(!caption.is_empty(), |d| d.child(div().text_xs().text_color(c(pal::FAINT)).truncate().child(caption)))
                    .into_any_element()
            })
            .collect();
        // 成果物のブランチと置き場所（押すと写す）。どこを開けばよいかを、タイムラインを開かずに分かるように
        let meta: Vec<AnyElement> = if i.kind == "deliverable" {
            [(Icon::from(Ico::GitBranch), "branch"), (Icon::new(IconName::File), "artifact_path")]
                .into_iter()
                .filter_map(|(icon, key)| p[key].as_str().map(str::trim).filter(|s| !s.is_empty()).map(|s| (icon, key, s.to_string())))
                .map(|(icon, key, s)| {
                    let copy = s.clone();
                    h_flex()
                        .id(k(key))
                        .gap_1()
                        .min_w_0()
                        .items_center()
                        .cursor_pointer()
                        .text_color(c(pal::MUTED))
                        .hover(|st| st.text_color(c(pal::TEXT)))
                        .child(icon.size_3p5().text_color(c(pal::FAINT)))
                        .child(div().min_w_0().truncate().font_family(mono.clone()).child(s))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                            this.model.set_status(tf("Copied {copy}", &[("copy", &copy)]));
                            cx.notify();
                        }))
                        .into_any_element()
                })
                .collect()
        } else {
            vec![]
        };
        let card = v_flex()
            // 入力欄の中では、入力の上の区切られた段として出す
            .when(in_panel, |d| d.mx_3().rounded(px(12.)).bg(c(pal::SIDEBAR)).border_1().border_color(c(pal::LINE)))
            .when(!in_panel, |d| d.border_b_1().border_color(c(pal::LINE)))
            .p_4()
            .gap_2()
            .child(div().text_xs().text_color(c(pal::AMBER)).child(lead))
            .child(div().text_color(c(pal::TEXT)).when(main.chars().count() < 120, |d| d.font_weight(FontWeight::MEDIUM)).child(main))
            .when(!meta.is_empty(), |d| d.child(h_flex().gap_4().min_w_0().text_xs().children(meta)))
            .children(detail)
            .when(long, |d| {
                let key = more_key.clone();
                d.child(
                    div()
                        .id(k("more"))
                        .text_xs()
                        .text_color(c(pal::MUTED))
                        .cursor_pointer()
                        .hover(|s| s.text_color(c(pal::TEXT)))
                        .child(if more_open { t("Show less").to_string() } else { tf("Show the rest ({n} lines)", &[("n", &more_lines)]) })
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle(key.clone(), cx))),
                )
            })
            .when(!thumbs.is_empty(), |d| d.child(h_flex().flex_wrap().items_start().gap_3().py_1().children(thumbs)))
            .when(!options.is_empty(), |d| d.child(v_flex().gap_0p5().children(options)))
            // 入力欄は 1 つを使い回すので、書いていない質問には同じ見た目の欄を置き、押すと本物に替える
            .when((i.kind == "ask" && !failed && !is_fuse || i.kind == "secret") && !editing, |d| {
                d.child(
                    div()
                        .id(k("reply"))
                        .px_3()
                        .h(px(34.))
                        .flex()
                        .items_center()
                        .rounded(px(6.))
                        .border_1()
                        .border_color(c(pal::LINE))
                        .bg(c(pal::BG))
                        .text_sm()
                        .text_color(c(pal::FAINT))
                        .cursor_text()
                        .child(match self.secret_fields(&id).as_slice() {
                            [] => t("Write a reply").to_string(),
                            f => secret_prompt(f, 0),
                        })
                        .on_click(act(Action::Reply, String::new())),
                )
            })
            .when(editing, |d| {
                let label = match &self.action {
                    Some(Action::Deny(_)) => t("Deny"),
                    Some(Action::Edit(_)) => t("Approve with these arguments"),
                    _ => t("Send reply"),
                };
                // 入力欄は選択肢の行と同じ枠で 1 行使い、ボタンは普段のボタンと同じ位置に置く
                d.child(
                    div()
                        .rounded(px(6.))
                        .border_1()
                        .border_color(c(pal::LINE))
                        .bg(c(pal::BG))
                        .text_sm()
                        .child(Input::new(&self.action_input).appearance(false)),
                )
                .child(
                    h_flex()
                        .gap_1()
                        .justify_end()
                        .child(button(k("submit"), label, Kind::Primary).on_click(cx.listener(|this, _, window, cx| this.submit_action(window, cx))))
                        .child(button(k("cancel"), t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                            this.action = None;
                            cx.notify();
                        }))),
                )
            })
            .when(!editing, |d| d.child(actions))
            .into_any_element();
        // 現れるときは高さを伸ばしながら（上の会話もそれに合わせて押し上がる）
        self.grow(SharedString::from(format!("card-{id}-{in_panel}")), &format!("card-{id}-{in_panel}"), card)
    }

    /// 最初の設定画面で、選んだプロバイダのモデル一覧を daemon に頼む。API キー（custom は URL も）が無ければ頼まない
    pub(super) fn fetch_models(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let s = &mut self.setup;
        let key = s.key.read(cx).value().trim().to_string();
        let url = s.url.read(cx).value().trim().to_string();
        let custom = s.provider == "custom";
        let what = format!("{}\n{}\n{key}", s.provider, if custom { url.as_str() } else { "" });
        if s.models_req.as_ref().is_some_and(|(_, w)| *w == what) {
            return; // 同じ条件で頼んだばかり
        }
        s.models = None;
        s.models_sub = None;
        s.models_note = None;
        s.models_req = None;
        if key.is_empty() || (custom && url.is_empty()) {
            cx.notify();
            return;
        }
        let id = request_id();
        let msg = TuiToDaemon::ListModels { request_id: id.clone(), provider: s.provider.into(), base_url: custom.then_some(url), api_key: key };
        s.models_req = Some((id, what));
        s.models_note = Some(t("Loading models…").into());
        self.send(msg);
        cx.notify();
    }

    /// API キーや URL の欄が変わったら、打つのが 0.6 秒止まってからモデル一覧を頼む
    pub(super) fn typed_setup(&mut self, ev: &InputEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(ev, InputEvent::Change) {
            return;
        }
        self.setup.typed += 1;
        let n = self.setup.typed;
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(600)).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.setup.typed == n {
                    this.fetch_models(window, cx);
                }
            });
        })
        .detach();
    }

    /// 取れたモデル一覧を選択式の欄にする。今の Model の値が一覧にあれば、それを選んでおく
    pub(super) fn show_models(&mut self, models: Vec<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.setup.models_note = None;
        if models.is_empty() {
            self.setup.models_note = Some(t("The provider returned no models. Type the model id.").into());
            return;
        }
        let cur = self.setup.model.read(cx).value().to_string();
        let ix = models.iter().position(|m| *m == cur);
        let sel =
            cx.new(|cx| SelectState::new(SearchableVec::new(models), ix.map(|i| gpui_component::IndexPath::default().row(i)), window, cx).searchable(true));
        self.setup.models_sub = Some(cx.subscribe_in(&sel, window, |this, _, ev: &SelectEvent<SearchableVec<String>>, window, cx| {
            let SelectEvent::Confirm(Some(v)) = ev else { return };
            this.setup.model.update(cx, |m, cx| m.set_value(v.clone(), window, cx));
        }));
        self.setup.models = Some(sel);
    }

    /// 画面の言語を変えて覚える。作ってある入力欄の placeholder も付け直す
    pub(super) fn set_language(&mut self, l: crate::i18n::Lang, window: &mut Window, cx: &mut Context<Self>) {
        crate::i18n::save(l);
        // 次の描画で、メッセージ欄の placeholder を付け直させる
        self.placeholder_for = Some(String::new());
        self.summary_input.update(cx, |s, cx| s.set_placeholder(t("What should change overall? (optional)"), window, cx));
        // 作るときに placeholder を付けた欄も付け直す
        for (input, text) in [
            (&self.palette_input, t("Type a command or a bot name")),
            (&self.find_input, t("Find in conversation")),
            (&self.new_bot_input, t("bot id (a-z 0-9 _ -)")),
            (&self.diff_comment_input, t("Comment on this line (Enter to add)")),
            (&self.model_picker_input, t("Model id (Enter to switch)")),
            (&self.env_name_input, t("Blank: the daemon's machine name")),
            (&self.env_addr_input, t("Pairing link or host:port")),
            (&self.env_token_input, t("daemon.token, for host:port")),
        ] {
            input.update(cx, |s, cx| s.set_placeholder(text, window, cx));
        }
        for p in self.extra_panes.values_mut() {
            p.placeholder_for = None;
        }
        for (f, input) in settings::fields().zip(&self.form_inputs) {
            input.update(cx, |s, cx| s.set_placeholder(t(f.hint), window, cx));
        }
        cx.notify();
    }

    /// 空のまま Enter で入力をやめる。id の検査は daemon に任せる
    pub(super) fn create_bot(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.new_bot_input.read(cx).value().trim().to_string();
        self.adding_bot = false;
        self.new_bot_input.update(cx, |s, cx| s.set_value("", window, cx));
        if !id.is_empty() {
            self.send(TuiToDaemon::CreateBot { bot_id: id.clone(), name: None, template: None, provider: None, replicas: None, max_replicas: None });
            self.creating = Some(id);
        }
        cx.notify();
    }

    pub(super) fn open_settings(&mut self, bot: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings_tab(bot, 0, window, cx);
    }

    pub(super) fn open_settings_tab(&mut self, bot: String, tab: u8, window: &mut Window, cx: &mut Context<Self>) {
        self.fill_settings(String::new(), window, cx);
        self.bot_files = (String::new(), String::new(), String::new());
        self.bot_file_input.update(cx, |s, cx| s.set_value("", window, cx));
        self.routines.items.clear();
        self.routines.errors.clear();
        self.routines.selected = None;
        self.routines.creating_new = false;
        self.routines.preview = true;
        self.routines.confirm_delete = None;
        self.routines.name_input.update(cx, |s, cx| s.set_value("", window, cx));
        self.routines.body_input.update(cx, |s, cx| s.set_value("", window, cx));
        self.triggers.items.clear();
        self.triggers.recent_calls.clear();
        self.triggers.selected = None;
        self.triggers.creating_new = false;
        self.triggers.confirm_delete = None;
        self.triggers.revealed_secret = None;
        self.send(TuiToDaemon::GetBotConfig { bot_id: bot.clone() });
        self.send(TuiToDaemon::ListSecrets { bot_id: bot.clone() });
        self.send(TuiToDaemon::GetBotFiles { bot_id: bot.clone() });
        self.send(TuiToDaemon::ListSkills);
        self.send(TuiToDaemon::ListWebhooks { bot_id: bot.clone() });
        self.settings_scroll.set_offset(point(px(0.), px(0.)));
        self.secret_names.clear();
        self.secret_saving = None;
        for input in [&self.secret_name_input, &self.secret_value_input] {
            input.update(cx, |s, cx| s.set_value("", window, cx));
        }
        self.settings = Some(bot);
        self.settings_tab = tab;
        self.bot_file_preview = true;
        self.settings_raw = false;
        self.saving = false;
        self.review = None;
        self.action = None;
        cx.notify();
    }

    pub(super) fn bot_file_name_for_tab(tab: u8) -> &'static str {
        match tab {
            1 => "SOUL.md",
            2 => "MEMORY.md",
            3 => "AGENTS.md",
            _ => "bot.toml",
        }
    }

    pub(super) fn bot_file_content_for_tab(&self, tab: u8) -> &str {
        match tab {
            1 => &self.bot_files.0,
            2 => &self.bot_files.1,
            3 => &self.bot_files.2,
            _ => "",
        }
    }

    pub(super) fn switch_settings_tab(&mut self, tab: u8, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_tab = tab;
        if tab == 5 {
            self.send(TuiToDaemon::ListSkills);
        }
        if tab == 6 {
            if let Some(b) = self.settings.clone() {
                self.send(TuiToDaemon::ListWebhooks { bot_id: b });
            }
        }
        if tab > 0 && tab < 4 {
            let txt = self.bot_file_content_for_tab(tab).to_string();
            let is_empty = txt.trim().is_empty();
            self.bot_file_preview = !is_empty;
            let inp = self.bot_file_input.clone();
            inp.update(cx, |s, cx| {
                set_text_end(s, txt, window, cx);
                if is_empty {
                    s.focus(window, cx);
                }
            });
        }
        cx.notify();
    }

    pub(super) fn save_current_bot_file(&mut self, cx: &mut Context<Self>) {
        let Some(bot_id) = self.settings.clone() else { return };
        if self.settings_tab == 0 || self.settings_tab >= 4 {
            return;
        }
        let file = Self::bot_file_name_for_tab(self.settings_tab).to_string();
        let content = self.bot_file_input.read(cx).value().to_string();
        match self.settings_tab {
            1 => self.bot_files.0 = content.clone(),
            2 => self.bot_files.1 = content.clone(),
            3 => self.bot_files.2 = content.clone(),
            _ => {}
        }
        self.bot_file_preview = !content.trim().is_empty();
        self.send(TuiToDaemon::SaveBotFile { bot_id, file, content });
        cx.notify();
    }

    /// 読んだ bot.toml をフォームと TOML 欄の両方に入れる。フォームで読めない内容なら TOML 欄で開く
    pub(super) fn fill_settings(&mut self, toml: String, window: &mut Window, cx: &mut Context<Self>) {
        match toml.parse::<toml_edit::DocumentMut>() {
            Ok(doc) => {
                for (i, f) in settings::fields().enumerate() {
                    let v = settings::read(&doc, f);
                    match f.kind {
                        settings::Kind::Choice(_) => self.form_vals[i] = v,
                        _ => self.form_inputs[i].update(cx, |s, cx| s.set_value(v, window, cx)),
                    }
                }
            }
            Err(_) => self.settings_raw = true,
        }
        self.settings_input.update(cx, |s, cx| s.set_value(toml.clone(), window, cx));
        self.settings_src = toml;
    }

    /// 今の画面の内容から作った bot.toml
    pub(super) fn settings_toml(&self, cx: &App) -> Result<String, String> {
        if self.settings_raw {
            return Ok(self.settings_input.read(cx).value().to_string());
        }
        let values: Vec<(&'static settings::Field, String)> = settings::fields()
            .enumerate()
            .map(|(i, f)| {
                let v = match f.kind {
                    settings::Kind::Choice(_) => self.form_vals[i].clone(),
                    _ => self.form_inputs[i].read(cx).value().to_string(),
                };
                (f, v)
            })
            .collect();
        settings::apply(&self.settings_src, &values)
    }

    pub(super) fn toggle_settings_raw(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.settings_toml(cx) {
            Ok(toml) if self.settings_raw => {
                if let Err(e) = toml.parse::<toml_edit::DocumentMut>() {
                    self.model.set_status(tf("Fix the TOML before going back to the form: {e}", &[("e", &e)]));
                } else {
                    self.settings_raw = false;
                    self.fill_settings(toml, window, cx);
                }
            }
            Ok(toml) => {
                self.settings_input.update(cx, |s, cx| s.set_value(toml.clone(), window, cx));
                self.settings_src = toml;
                self.settings_raw = true;
            }
            Err(e) => self.model.set_status(e),
        }
        cx.notify();
    }

    pub(super) fn save_settings(&mut self, cx: &mut Context<Self>) {
        let Some(bot) = self.settings.clone() else { return };
        match self.settings_toml(cx) {
            Ok(toml) => {
                self.send(TuiToDaemon::SaveBotConfig { bot_id: bot, toml });
                self.saving = true;
            }
            Err(e) => self.model.set_status(e),
        }
        cx.notify();
    }

    /// 秘密の値を secrets.env に入れる。欄が空ならそこへ移るだけ
    pub(super) fn save_secret(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bot) = self.settings.clone() else { return };
        let name = self.secret_name_input.read(cx).value().trim().to_string();
        let value = self.secret_value_input.read(cx).value().trim().to_string();
        if name.is_empty() || value.is_empty() {
            let empty = if name.is_empty() { &self.secret_name_input } else { &self.secret_value_input };
            window.focus(&empty.focus_handle(cx));
            return;
        }
        self.send(TuiToDaemon::SetSecret { bot_id: bot, name: name.clone(), value });
        self.secret_saving = Some(name);
        cx.notify();
    }

    pub(super) fn render_form(&self, cx: &mut Context<Self>) -> Div {
        let mut i = 0;
        let mut col = v_flex().gap_6().pb_6();
        for (title, fields) in settings::SECTIONS {
            let mut sec = v_flex().gap_3().child(div().text_xs().text_color(c(pal::FAINT)).child(t(title)));
            for f in fields.iter() {
                let ix = i;
                i += 1;
                let control: AnyElement = match f.kind {
                    // 全体の設定の選択肢と同じ、枠に入れた並び
                    settings::Kind::Choice(opts) => h_flex()
                        .child(segmented(opts.iter().enumerate().map(|(oi, o)| {
                            let on = self.form_vals[ix] == *o;
                            let o = o.to_string();
                            segment(SharedString::from(format!("form-choice-{ix}-{oi}")), on)
                                .child(o.clone())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.form_vals[ix] = o.clone();
                                    cx.notify();
                                }))
                                .into_any_element()
                        })))
                        .into_any_element(),
                    _ => Input::new(&self.form_inputs[ix]).into_any_element(),
                };
                sec = sec.child(
                    h_flex()
                        .gap_6()
                        .items_start()
                        .child(
                            v_flex()
                                .w(px(220.))
                                .flex_none()
                                .gap_0p5()
                                .child(div().text_sm().child(t(f.label)))
                                .when(matches!(f.kind, settings::Kind::Choice(_)), |d| d.child(div().text_xs().text_color(c(pal::FAINT)).child(t(f.hint)))),
                        )
                        .child(div().flex_1().min_w_0().child(control)),
                );
            }
            col = col.child(sec);
        }
        col = col.child(self.render_secrets(cx));
        col.child(
            div()
                .text_xs()
                .text_color(c(pal::FAINT))
                .child(t("Anything not shown here: use Edit as TOML. Scheduled routines are files in routines/ next to bot.toml.")),
        )
    }

    /// 秘密の値は bot.toml ではなく secrets.env に入れ、画面には名前だけを出す。名前を押すと、その名前で入れ直せる
    fn render_secrets(&self, cx: &mut Context<Self>) -> Div {
        let row = |label: &'static str, control: AnyElement| {
            h_flex().gap_6().items_start().child(div().w(px(220.)).flex_none().text_sm().child(label)).child(div().flex_1().min_w_0().child(control))
        };
        let mono = cx.theme().mono_font_family.clone();
        let stored = h_flex().flex_wrap().gap_1p5().children(self.secret_names.iter().enumerate().map(|(ix, name)| {
            let n = name.clone();
            div()
                .id(("secret-name", ix))
                .px_2()
                .py_0p5()
                .rounded(px(6.))
                .border_1()
                .border_color(c(pal::LINE))
                .font_family(mono.clone())
                .text_xs()
                .cursor_pointer()
                .hover(|s| s.bg(c(pal::HOVER)))
                .child(name.clone())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.secret_name_input.update(cx, |s, cx| s.set_value(n.clone(), window, cx));
                    window.focus(&this.secret_value_input.focus_handle(cx));
                }))
        }));
        let save = button("save-secret", if self.secret_saving.is_some() { t("Saving…") } else { t("Save secret") }, Kind::Quiet)
            .on_click(cx.listener(|this, _, window, cx| this.save_secret(window, cx)));
        v_flex()
            .gap_3()
            .child(div().text_xs().text_color(c(pal::FAINT)).child(t("Secrets")))
            .when(!self.secret_names.is_empty(), |d| d.child(row(t("Stored"), stored.into_any_element())))
            .child(row(t("Name"), Input::new(&self.secret_name_input).into_any_element()))
            .child(row(t("Value"), h_flex().gap_2().child(div().flex_1().child(Input::new(&self.secret_value_input))).child(save).into_any_element()))
    }

    /// bot.toml（フォーム / TOML）および SOUL.md / MEMORY.md / AGENTS.md（リッチプレビュー / インライン編集）を扱う設定スタジオ
    pub(super) fn render_settings(&self, bot: &str, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mono = cx.theme().mono_font_family.clone();
        let tab = self.settings_tab;
        let file_name = Self::bot_file_name_for_tab(tab);
        let subtitle = if tab == 0 {
            tf("~/.botness/bots/{bot}/bot.toml. Saving reloads the bot; invalid settings are rolled back.", &[("bot", &bot)])
        } else if tab == 4 {
            tf("Schedule recurring or watched tasks in ~/.botness/bots/{bot}/routines/<name>.md.", &[("bot", &bot)])
        } else if tab == 5 {
            let base = self.bot_base_scope(bot);
            tf("Shared ~/.botness/skills and per-bot ~/.botness/bots/{bot}/skills/<id>/SKILL.md playbooks.", &[("bot", &base)])
        } else if tab == 6 {
            let base = self.bot_base_scope(bot);
            tf("Receive external HTTP webhooks via E2EE relay (~/.botness/bots/{bot}/webhooks.json).", &[("bot", &base)])
        } else {
            tf("~/.botness/bots/{bot}/{file}. Changes take effect on the bot's next turn.", &[("bot", &bot), ("file", &file_name)])
        };

        let routines_label: SharedString = if self.routines.items.is_empty() {
            t("Routines").into()
        } else {
            let on = self.routines.items.iter().filter(|r| r.enabled).count();
            let total = self.routines.items.len();
            tf("Routines ({on}/{total})", &[("on", &on), ("total", &total)]).into()
        };
        let active_sk_count = crate::model::active_skills_for_bot(&self.skills.skills, &self.model.bots, Some(bot)).len();
        let skills_label: SharedString = if active_sk_count == 0 {
            t("Skills").into()
        } else {
            tf("Skills ({n})", &[("n", &active_sk_count)]).into()
        };
        let triggers_label: SharedString = if self.triggers.items.is_empty() {
            t("Triggers").into()
        } else {
            tf("Triggers ({n})", &[("n", &self.triggers.items.len())]).into()
        };

        let tab_pill = |id: &'static str, label: SharedString, ix: u8| {
            let on = tab == ix;
            div()
                .id(id)
                .h(px(28.))
                .px_2p5()
                .flex()
                .items_center()
                .rounded(px(6.))
                .text_xs()
                .cursor_pointer()
                .when(on, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)).font_weight(FontWeight::SEMIBOLD))
                .when(!on, |d| d.text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                .child(label)
                .on_click(cx.listener(move |this, _, window, cx| this.switch_settings_tab(ix, window, cx)))
        };

        let tabs_row = h_flex()
            .px_8()
            .pb_3()
            .items_center()
            .gap_3()
            .child(
                h_flex()
                    .flex_wrap()
                    .p_0p5()
                    .gap_0p5()
                    .rounded(px(8.))
                    .bg(c(pal::SIDEBAR))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .child(tab_pill("st-tab-toml", t("Config (bot.toml)").into(), 0))
                    .child(tab_pill("st-tab-soul", t("SOUL.md (Role)").into(), 1))
                    .child(tab_pill("st-tab-mem", t("MEMORY.md (Memory)").into(), 2))
                    .child(tab_pill("st-tab-agents", t("AGENTS.md (Rules)").into(), 3))
                    .child(tab_pill("st-tab-routines", routines_label, 4))
                    .child(tab_pill("st-tab-skills", skills_label, 5))
                    .child(tab_pill("st-tab-triggers", triggers_label, 6)),
            )
            .child(div().flex_1())
            .when(tab > 0 && tab < 4, |d| {
                let preview = self.bot_file_preview;
                d.child(
                    h_flex()
                        .p_0p5()
                        .gap_0p5()
                        .rounded(px(7.))
                        .bg(c(pal::SIDEBAR))
                        .border_1()
                        .border_color(c(pal::LINE))
                        .child(
                            div()
                                .id("bf-mode-preview")
                                .px_2p5()
                                .py_1()
                                .rounded(px(5.))
                                .text_xs()
                                .cursor_pointer()
                                .when(preview, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                                .when(!preview, |el| el.text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                                .child(t("Preview"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.bot_file_preview = true;
                                    cx.notify();
                                })),
                        )
                        .child(
                            div()
                                .id("bf-mode-edit")
                                .px_2p5()
                                .py_1()
                                .rounded(px(5.))
                                .text_xs()
                                .cursor_pointer()
                                .when(!preview, |el| el.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                                .when(preview, |el| el.text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                                .child(t("Edit"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.bot_file_preview = false;
                                    let inp = this.bot_file_input.clone();
                                    inp.update(cx, |s, cx| s.focus(window, cx));
                                    cx.notify();
                                })),
                        ),
                )
            });

        let body: AnyElement = if tab == 6 {
            div()
                .id("bot-triggers-scroll")
                .size_full()
                .child(self.render_bot_triggers_studio(bot, cx))
                .overflow_y_scrollbar()
                .into_any_element()
        } else if tab == 5 {
            div()
                .id("bot-skills-scroll")
                .size_full()
                .child(self.render_bot_skills_studio(bot, window, cx))
                .overflow_y_scrollbar()
                .into_any_element()
        } else if tab == 4 {
            self.render_routines_studio(bot, window, cx)
        } else if tab > 0 {
            if self.bot_file_preview {
                let current_md = self.bot_file_input.read(cx).value().to_string();
                let view = if current_md.trim().is_empty() {
                    div()
                        .p_5()
                        .text_sm()
                        .text_color(c(pal::FAINT))
                        .child(tf("(Empty — click Edit to write {file})", &[("file", &file_name)]))
                        .into_any_element()
                } else {
                    div()
                        .px_6()
                        .py_5()
                        .w_full()
                        .min_w_0()
                        .text_color(c(pal::TEXT))
                        .child(md(format!("bot-file-md-{bot}-{tab}"), &current_md, window, cx))
                        .into_any_element()
                };
                div()
                    .id("bot-file-preview-scroll")
                    .size_full()
                    .rounded(px(10.))
                    .bg(c(pal::SIDEBAR))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .child(view)
                    .overflow_y_scrollbar()
                    .into_any_element()
            } else {
                div()
                    .id("bot-file-editor-wrap")
                    .size_full()
                    .p_2()
                    .rounded(px(10.))
                    .bg(c(pal::SIDEBAR))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                        let k = &ev.keystroke;
                        if (k.modifiers.control || k.modifiers.platform) && k.key.eq_ignore_ascii_case("s") {
                            this.save_current_bot_file(cx);
                            cx.stop_propagation();
                        }
                    }))
                    .child(Input::new(&self.bot_file_input).font_family(mono).text_sm().h_full().appearance(false))
                    .into_any_element()
            }
        } else if self.settings_raw {
            div().size_full().child(Input::new(&self.settings_input).font_family(mono).text_sm().h_full()).into_any_element()
        } else {
            div()
                .size_full()
                .relative()
                .child(
                    div()
                        .id("settings-form")
                        .flex()
                        .flex_col()
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.settings_scroll)
                        .child(self.render_form(cx).flex_1()),
                )
                .vertical_scrollbar(&self.settings_scroll)
                .into_any_element()
        };

        let footer = if tab == 0 {
            h_flex()
                .px_8()
                .py_4()
                .gap_3()
                .border_t_1()
                .border_color(c(pal::LINE))
                .child(
                    button("settings-mode", if self.settings_raw { t("Back to the form") } else { t("Edit as TOML") }, Kind::Quiet)
                        .on_click(cx.listener(|this, _, window, cx| this.toggle_settings_raw(window, cx))),
                )
                .child(div().flex_1())
                .child(
                    button("save-settings", if self.saving { t("Saving…") } else { t("Save and reload") }, Kind::Primary)
                        .on_click(cx.listener(|this, _, _, cx| this.save_settings(cx))),
                )
        } else if tab == 6 {
            h_flex()
                .px_8()
                .py_4()
                .gap_3()
                .border_t_1()
                .border_color(c(pal::LINE))
                .child(div().text_xs().text_color(c(pal::FAINT)).child(t("Ctrl+S to save · Payloads arrive via the E2EE relay without opening local ports")))
                .child(div().flex_1())
        } else if tab == 5 {
            h_flex()
                .px_8()
                .py_4()
                .gap_3()
                .border_t_1()
                .border_color(c(pal::LINE))
                .child(div().text_xs().text_color(c(pal::FAINT)).child(t("Ctrl+S to save · Type @skill:<id> in chat or let the bot call load_skill")))
                .child(div().flex_1())
        } else if tab == 4 {
            let can_save = self.routines.creating_new || self.routines.selected.is_some();
            h_flex()
                .px_8()
                .py_4()
                .gap_3()
                .border_t_1()
                .border_color(c(pal::LINE))
                .child(div().text_xs().text_color(c(pal::FAINT)).child(t("Ctrl+S to save · Changes sync to the scheduler immediately")))
                .child(div().flex_1())
                .when(can_save, |d| {
                    d.child(button("save-routine", t("Save routine"), Kind::Primary).on_click(cx.listener(|this, _, _, cx| this.save_current_routine(cx))))
                })
        } else {
            h_flex()
                .px_8()
                .py_4()
                .gap_3()
                .border_t_1()
                .border_color(c(pal::LINE))
                .child(div().flex_1())
                .child(button("save-bot-file", t("Save"), Kind::Primary).on_click(cx.listener(|this, _, _, cx| this.save_current_bot_file(cx))))
        };

        v_flex()
            .size_full()
            .child(
                h_flex()
                    .px_8()
                    .pt(px(SIDE_TOP))
                    .pb_3()
                    .gap_4()
                    .items_end()
                    .child(
                        v_flex()
                            .flex_1()
                            .gap_1()
                            .child(
                                div()
                                    .text_2xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .line_height(rems(1.9))
                                    .child(tf("{name} settings", &[("name", &self.model.name_of(bot))])),
                            )
                            .child(div().text_sm().text_color(c(pal::MUTED)).child(subtitle)),
                    )
                    .child(button("close-settings", t("Back to conversation"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                        this.settings = None;
                        this.saving = false;
                        cx.notify();
                    }))),
            )
            .child(tabs_row)
            .child(div().flex_1().min_h_0().px_8().pb_4().child(body))
            .child(footer)
    }

    pub(super) fn render_review(&self, r: &Review, cx: &mut Context<Self>) -> impl IntoElement {
        let mono = cx.theme().mono_font_family.clone();
        let current = match &self.action {
            Some(Action::Comment { path, line }) => Some((path.clone(), *line)),
            _ => None,
        };
        let lines = r.lines.iter().enumerate().map(|(ix, l)| {
            let add = l.text.starts_with('+') && !l.text.starts_with("+++");
            let del = l.text.starts_with('-') && !l.text.starts_with("---");
            let meta = l.text.starts_with("@@") || l.text.starts_with("+++") || l.text.starts_with("---") || l.text.starts_with("diff ");
            let target = l.target.clone();
            let note = target.as_ref().and_then(|(p, n)| r.comments.iter().find(|c| &c.path == p && c.line == *n)).map(|c| c.comment.clone());
            let editing_here = target.is_some() && target == current;
            let gutter = match &target {
                Some((_, n)) if !meta && !del => n.to_string(),
                _ => String::new(),
            };
            v_flex()
                .child(
                    h_flex()
                        .id(("diff", ix))
                        .font_family(mono.clone())
                        .text_xs()
                        .line_height(relative(1.8))
                        .when(add, |d| d.bg(c(pal::ADD_BG)))
                        .when(del, |d| d.bg(c(pal::DEL_BG)))
                        .when(meta, |d| d.text_color(c(pal::FAINT)))
                        .when(!meta, |d| d.text_color(c(pal::TEXT)))
                        .child(div().w(px(44.)).flex_none().pr_3().text_right().text_color(c(pal::FAINT)).child(gutter))
                        .child(div().flex_1().min_w_0().pr_3().child(l.text.clone()))
                        .when_some(target.clone(), |d, (path, line)| {
                            let prefill = note.clone().unwrap_or_default();
                            d.cursor_pointer().hover(|s| s.bg(c(pal::HOVER))).on_click(cx.listener(move |this, _, window, cx| {
                                this.start_action(Action::Comment { path: path.clone(), line }, prefill.clone(), window, cx)
                            }))
                        }),
                )
                .when_some(note.filter(|_| !editing_here), |d, n| {
                    d.child(div().ml(px(44.)).my_1().px_3().py_1p5().border_l_2().border_color(c(pal::AMBER)).bg(c(pal::AMBER_BG)).text_sm().child(n))
                })
                .when(editing_here, |d| {
                    d.child(h_flex().ml(px(44.)).my_1p5().mr_3().gap_2().child(div().flex_1().child(Input::new(&self.action_input))).child(
                        button("comment-save", t("Save comment"), Kind::Quiet).on_click(cx.listener(|this, _, window, cx| this.submit_action(window, cx))),
                    ))
                })
        });
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .px_8()
                    .pt(px(SIDE_TOP))
                    .pb_4()
                    .gap_4()
                    .items_end()
                    .child(
                        v_flex()
                            .flex_1()
                            .gap_1()
                            .child(div().text_2xl().font_weight(FontWeight::SEMIBOLD).line_height(rems(1.9)).child(r.title.clone()))
                            .child(div().text_sm().text_color(c(pal::MUTED)).child(match r.comments.len() {
                                0 => t("Click a line to leave a comment.").to_string(),
                                n => tf("{n} comment(s)", &[("n", &n)]),
                            })),
                    )
                    .child(button("close-review", t("Back to conversation"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                        this.review = None;
                        this.action = None;
                        cx.notify();
                    }))),
            )
            .child(
                div().flex_1().min_h_0().child(
                    v_flex()
                        .px_8()
                        .pb_4()
                        .child(v_flex().rounded(px(12.)).bg(c(pal::SIDEBAR)).border_1().border_color(c(pal::LINE)).py_2().children(lines))
                        .overflow_y_scrollbar(),
                ),
            )
            .child(h_flex().px_8().py_4().gap_3().border_t_1().border_color(c(pal::LINE)).child(div().flex_1().child(Input::new(&self.summary_input))).child(
                button("request-changes", t("Request changes"), Kind::Primary).on_click(cx.listener(|this, _, window, cx| this.request_changes(window, cx))),
            ))
    }
}
