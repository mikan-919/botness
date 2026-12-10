use super::*;

/// 12.3k / 1.23M
pub(super) fn fmt_tokens(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..1_000_000 => format!("{:.1}k", n as f64 / 1e3),
        _ => format!("{:.2}M", n as f64 / 1e6),
    }
}

pub(super) fn fmt_cost(c: Option<f64>) -> String {
    c.map(|c| format!("${c:.2}")).unwrap_or_default()
}

/// サイドバーに出す一言。値段が分かれば費用、無ければトークン数（入力 + 出力）
pub(super) fn usage_short(s: &UsageSum) -> String {
    match s.cost {
        Some(_) => fmt_cost(s.cost),
        None => fmt_tokens(s.input + s.output),
    }
}

/// 使用量の表。1 列目は head、残りは呼び出し数・トークン数・費用。値段の分かる行が 1 つも無ければ費用の列は出さない
pub(super) fn usage_table(head: &'static str, rows: Vec<(String, UsageSum)>) -> Div {
    let with_cost = rows.iter().any(|(_, s)| s.cost.is_some());
    let line = |mut cells: Vec<String>, strong: bool| {
        if !with_cost {
            cells.pop();
        }
        let name = cells.remove(0);
        h_flex()
            .mx_3()
            .py_1()
            .gap_3()
            .text_sm()
            .border_b_1()
            .border_color(c(pal::LINE))
            .text_color(if strong { c(pal::TEXT) } else { c(pal::MUTED) })
            .child(div().flex_1().min_w_0().truncate().child(name))
            .children(cells.into_iter().map(|v| div().w(px(84.)).flex_none().text_right().child(v)))
    };
    v_flex()
        .child(line(vec![head.into(), t("Calls").into(), t("Input").into(), t("Output").into(), t("Cache read").into(), t("Cost").into()], false).text_xs())
        .children(rows.into_iter().map(|(k, s)| {
            line(vec![k, s.calls.to_string(), fmt_tokens(s.input), fmt_tokens(s.output), fmt_tokens(s.cache_read), fmt_cost(s.cost)], true)
        }))
}

/// 数を入れた丸い札。判断待ちの数は琥珀
pub(super) fn badge(n: usize, amber: bool) -> Div {
    div()
        .flex_none()
        .min_w(px(18.))
        .h(px(18.))
        .px_1p5()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .text_xs()
        .when(amber, |d| d.bg(c(pal::AMBER_BG)).text_color(c(pal::AMBER)))
        .when(!amber, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::MUTED)))
        .child(n.to_string())
}

/// 選択肢を枠に入れて並べる（設定の言語・テーマ・承認モードなど）。中身は segment で作る
pub(super) fn segmented(options: impl IntoIterator<Item = AnyElement>) -> Div {
    h_flex().p_0p5().gap_0p5().rounded(px(8.)).bg(c(pal::SIDEBAR)).border_1().border_color(c(pal::LINE)).children(options)
}

/// segmented の選択肢 1 つ。選んでいるものは背景を上げる
pub(super) fn segment(id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(28.))
        .px_3()
        .flex()
        .items_center()
        .gap_2()
        .rounded(px(6.))
        .text_sm()
        .cursor_pointer()
        .when(on, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
        .when(!on, |d| d.text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
}

/// 入力欄の右に置くアイコンだけのボタン（30px 角）。送信は明るい色で塗る（琥珀は判断待ちだけに使う）。何のボタンかはツールチップで出す
pub(super) fn composer_button(id: &'static str, icon: impl Into<Icon>, tip: &'static str, primary: bool) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(30.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .cursor_pointer()
        .when(primary, |d| d.bg(c(pal::TEXT)).text_color(c(pal::BG)).hover(|s| s.bg(c(pal::MUTED))))
        .when(!primary, |d| d.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::SURFACE)).text_color(c(pal::TEXT))))
        .child(Icon::new(icon).size_4())
        .tooltip(move |window, cx| gpui_component::tooltip::Tooltip::new(tip).build(window, cx))
}

/// 文字だけの控えめなボタン。主操作だけ明るい色で塗る
pub(super) fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, kind: Kind) -> Stateful<Div> {
    let base = div().id(id).px_3().py_1().rounded(px(6.)).text_sm().cursor_pointer().whitespace_nowrap();
    match kind {
        Kind::Primary => base.bg(c(pal::TEXT)).text_color(c(pal::BG)).font_weight(FontWeight::MEDIUM).hover(|s| s.bg(c(pal::MUTED))),
        Kind::Quiet => base.text_color(c(pal::MUTED)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))),
        Kind::Danger => base.text_color(c(pal::ROSE)).hover(|s| s.bg(c(pal::DEL_BG))),
    }
    .child(label.into())
}

/// OS のタイトルバーの代わりに、上端の帯をつかむ場所にする（動かす、ダブルクリックで最大化、右クリックでウィンドウのメニュー）。
/// gpui は、この場所が指の下にあれば上に重なった要素より先にこちらを選ぶので、帯の中の押せる要素は occlude にして手前に重ねる。
/// この場所自身も occlude にして、後ろの一番外の要素に押したことを渡さない。一番外の要素は track_focus で押されると
/// prevent_default するので、渡すと gpui が処理済みとみなし、Windows に移動を任せない。
/// 上端の RESIZE_EDGE は大きさを変える場所に残す（最大化中は縁が無いので残さない）
pub(super) fn titlebar_drag(window: &Window) -> Div {
    let top = if window.is_maximized() { 0. } else { RESIZE_EDGE };
    div().occlude().absolute().top(px(top)).left_0().right_0().h(px(SIDE_TOP - top)).window_control_area(WindowControlArea::Drag)
}

/// 右上の最小化・最大化（最大化中は元に戻す）・閉じるのボタン。押したときの動きは gpui が Windows に任せるので、
/// 最大化のボタンに乗せると Snap Layouts も出る。高さは見出しの下線を隠さないように帯より 1px 低くする
pub(super) fn caption_buttons(window: &Window) -> Div {
    let button = |id: &'static str, icon: IconName, area: WindowControlArea| {
        let close = area == WindowControlArea::Close;
        div()
            .id(id)
            .occlude()
            .window_control_area(area)
            .w(px(CAPTION_W))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(c(pal::TEXT))
            // 色は Windows 11 のタイトルバーのボタンと同じ（閉じるは赤）
            .when(close, |d| d.hover(|s| s.bg(c(0xC42B1C)).text_color(gpui::white())).active(|s| s.bg(c(0xC42B1C).opacity(0.9))))
            .when(!close, |d| d.hover(|s| s.bg(gpui::white().opacity(0.06))).active(|s| s.bg(gpui::white().opacity(0.04))))
            .child(Icon::new(icon).size_3p5())
    };
    let max = if window.is_maximized() { IconName::WindowRestore } else { IconName::WindowMaximize };
    h_flex()
        .absolute()
        .top_0()
        .right_0()
        .h(px(SIDE_TOP - 1.))
        .child(button("caption-min", IconName::WindowMinimize, WindowControlArea::Min))
        .child(button("caption-max", max, WindowControlArea::Max))
        .child(button("caption-close", IconName::WindowClose, WindowControlArea::Close))
}

/// 状態の印。処理中は回るアイコン、判断待ちは挙手、エラーは警告。待機中と停止中は何も出さない（幅だけ取る）
pub(super) fn status_dot(id: impl Into<ElementId>, s: BotStatus) -> AnyElement {
    let slot = div().w(px(16.)).flex_none().flex().justify_center();
    match s {
        BotStatus::Running => slot
            .child(Icon::new(IconName::LoaderCircle).size_3p5().text_color(c(pal::MUTED)).with_animation(
                id,
                Animation::new(Duration::from_millis(900)).repeat(),
                |i, t| i.transform(Transformation::rotate(percentage(t))),
            ))
            .into_any_element(),
        BotStatus::WaitingItem => slot.child(ico(Ico::Hand, c(pal::AMBER))).into_any_element(),
        BotStatus::Error => slot.child(ico(IconName::TriangleAlert, c(pal::ROSE))).into_any_element(),
        BotStatus::Sleeping => slot.child(div().size(px(6.)).rounded_full().bg(c(pal::FAINT).opacity(0.6))).into_any_element(),
        BotStatus::Idle | BotStatus::Stopped => slot.into_any_element(),
    }
}

/// Bot の最新の返答の時刻が、見た時刻 seen（無ければ fallback）より新しければ、その時刻。
/// 時刻は出来事の at（daemon の時計）なので、別のマシンの daemon につないでもずれない
pub(super) fn unseen_reply(events: &[botness_protocol::ActivityEvent], id: &str, seen: Option<i64>, fallback: i64) -> Option<i64> {
    events.iter().filter(|e| e.bot_id == id && e.kind == "replied").map(|e| e.at).max().filter(|at| *at > seen.unwrap_or(fallback))
}

/// 未読の印（見た後に Bot が返答した）。状態の印と同じ幅に、明るい点を 1 つ
pub(super) fn unread_dot() -> AnyElement {
    div().w(px(16.)).flex_none().flex().justify_center().child(div().size(px(6.)).rounded_full().bg(c(pal::TEXT))).into_any_element()
}

pub(super) fn status_word(s: BotStatus) -> &'static str {
    match s {
        BotStatus::Running => t("Working"),
        BotStatus::WaitingItem => t("Waiting on you"),
        BotStatus::Error => t("Stopped on an error"),
        BotStatus::Idle => t("Idle"),
        BotStatus::Sleeping => t("Sleeping (auto-wakes)"),
        BotStatus::Stopped => t("Container stopped"),
    }
}

/// Supersede の理由を人の言葉に
pub(super) fn cleared_reason(r: &str) -> &'static str {
    match r {
        "re_read" => t("Output cleared from context: the file was read again later"),
        "mutated" => t("Output cleared from context: the file changed afterwards"),
        "ttl_expired" => t("Output trimmed from context after a few turns"),
        "task_completed" => t("Unloaded from context when the task finished"),
        _ => t("Cleared from context"),
    }
}

/// Markdown として描く文（Bot の発言や人の発言）。選択してコピーできる。コードの枠には右上に写すボタンを置く
pub(super) fn md(id: String, text: &str, window: &mut Window, cx: &mut App) -> TextView {
    let style = TextViewStyle { is_dark: true, highlight_theme: cx.theme().highlight_theme.clone(), ..Default::default() }.paragraph_gap(rems(0.6));
    TextView::markdown(SharedString::from(id), text.to_string(), window, cx).style(style).selectable(true).code_block_actions(|code, _, _| {
        // 同じ文の中の枠ごとに、押した印を分ける
        let code = code.code();
        let mut h = std::hash::DefaultHasher::new();
        std::hash::Hash::hash(&code, &mut h);
        gpui_component::clipboard::Clipboard::new(SharedString::from(format!("code-{}", std::hash::Hasher::finish(&h)))).value(code)
    })
}

/// 行（group）に乗せたときだけ出す、文を写すボタン。押すと 2 秒だけチェックの印になる（T3 Code の発言の下のボタン）
pub(super) fn copy_button(id: String, text: String, group: &'static str) -> AnyElement {
    div().opacity(0.).group_hover(group, |s| s.opacity(1.)).child(gpui_component::clipboard::Clipboard::new(SharedString::from(id)).value(text)).into_any_element()
}

/// Bot に渡した文を、botness が前に付けた共有コンテキストの更新と、依頼の本文に分ける。
/// context_len は daemon が記録した前置きの長さ。無い古い記録は最後の空行で分ける
/// （更新の中身にも空行があるので、最初の空行では分けられない）
pub(super) fn split_context(text: &str, context_len: Option<u64>) -> (Option<String>, String) {
    let Some(rest) = text.strip_prefix("[shared_context updates]\n") else { return (None, text.to_string()) };
    let at = match context_len.map(|n| n as usize).filter(|&n| text.is_char_boundary(n)) {
        Some(n) => n,
        None => match rest.rfind("\n\n") {
            Some(i) => text.len() - rest.len() + i + 2,
            None => text.len(),
        },
    };
    let ctx = text[..at].trim_start_matches("[shared_context updates]\n").trim_end().to_string();
    (Some(ctx), text[at..].to_string())
}

/// 依頼の本文の書き出し。[shared_task …] のような botness が付けた行を飛ばした最初の行。共有タスクの `scope: ` は外して題だけにする
pub(super) fn first_line(body: &str) -> String {
    let l = body.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('[')).unwrap_or("");
    l.strip_prefix("scope: ").unwrap_or(l).to_string()
}

/// 会話を遡る目印 1 つ。row は会話の行の番号、said は人の発言、reply は Bot の返答の書き出し（まだ無ければ空）
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Mark {
    pub row: usize,
    pub said: String,
    pub reply: String,
}

/// 人の発言（吹き出しで出す行）ごとの目印。tl は seq の順に並んだタイムライン。
/// 返答は、発言の後で文のある最初の作業のまとまりの返答（ツールを呼ばずに返した最後の文）で、無ければその作業の最初の文
pub(super) fn human_marks(rows: &[Row], tl: &[TimelineEntry]) -> Vec<Mark> {
    let entry = |seq: u64| tl.binary_search_by_key(&seq, |e| e.seq).ok().map(|i| &tl[i]);
    let text = |e: &TimelineEntry| e.payload["text"].as_str().unwrap_or("").trim().to_string();
    let mut out: Vec<Mark> = vec![];
    for (row, r) in rows.iter().enumerate() {
        match r {
            Row::Entry(seq) => {
                let Some(e) = entry(*seq).filter(|e| e.role == "user" && e.payload.get("after_seq").is_none()) else { continue };
                let body = split_context(e.payload["text"].as_str().unwrap_or(""), e.payload["context_len"].as_u64()).1;
                // 発言はカードの 3 行、返答は 2 行ほどに切る
                let said = match e.payload["source"].as_str().unwrap_or("user") {
                    "user" | "deliverable_changes" => gist(&body, 105),
                    "answer" => gist(split_answer(&body).1, 105),
                    _ => continue,
                };
                if !said.is_empty() {
                    out.push(Mark { row, said, reply: String::new() });
                }
            }
            Row::Group { seqs, .. } => {
                let Some(m) = out.last_mut().filter(|m| m.reply.is_empty()) else { continue };
                let es: Vec<&TimelineEntry> = seqs.iter().filter_map(|s| entry(*s)).collect();
                let answer = es.last().filter(|e| e.role == "assistant" && e.payload["tool_calls"].as_array().is_none_or(|a| a.is_empty())).map(|e| text(e));
                let first = || es.iter().filter(|e| e.role == "assistant").map(|e| text(e)).find(|t| !t.is_empty());
                m.reply = answer.filter(|t| !t.is_empty()).or_else(first).map(|t| gist(&t, 80)).unwrap_or_default();
            }
        }
    }
    out
}

/// 目印に出す短い文。Markdown の行頭の記号（見出し・引用・箇条書き）と強調を外して行をつなぎ、幅 cols で切る。
/// 幅は ASCII を 1、ほかの文字を 2 と数える（gpui の行数の制限は、最後の行に残りを詰めて切るだけなので、文の側で短くする）
pub(super) fn gist(text: &str, cols: usize) -> String {
    let s = text
        .lines()
        .map(|l| l.trim().trim_start_matches(['#', '>', '-', '*']).trim().replace("**", "").replace('`', ""))
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let mut w = 0;
    for (i, ch) in s.char_indices() {
        w += if ch.is_ascii() { 1 } else { 2 };
        if w > cols {
            return format!("{}…", &s[..i]);
        }
    }
    s
}

/// bot.toml に color が無い Bot の色。bot_id から決め、同じ Bot はいつも同じ色になる
const BOT_COLORS: [u32; 8] = [0x6CA0DC, 0x8FBF8A, 0xB48EDB, 0x5FB8B0, 0xD7727C, 0xD99A62, 0xD9C26C, 0x9AA7B8];

/// Bot の色: bot.toml の "#rrggbb"、無ければ bot_id のハッシュで BOT_COLORS から選ぶ
pub fn bot_color(id: &str, color: Option<&str>) -> Hsla {
    if let Some(hex) = color.map(|s| s.trim().trim_start_matches('#')).filter(|s| s.len() == 6).and_then(|s| u32::from_str_radix(s, 16).ok()) {
        return c(hex);
    }
    // FNV-1a（Rust のバージョンをまたいでも値が変わらない）
    let h = id.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    c(BOT_COLORS[(h % BOT_COLORS.len() as u64) as usize])
}

/// アイコンが無いときの 2 文字。単語に分かれる名前（空白・- ・_）は最初の 2 語の頭文字、1 語なら最初の 2 文字
pub(super) fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split([' ', '-', '_']).filter(|w| !w.is_empty()).collect();
    let s: String = match words.as_slice() {
        [a, b, ..] => a.chars().take(1).chain(b.chars().take(1)).collect(),
        [a] => a.chars().take(2).collect(),
        [] => String::new(),
    };
    s.to_uppercase()
}

/// Bot のアバター。その Bot の色を薄く敷いた角の丸い四角に、アイコン（絵文字など）か名前の 2 文字をその色で置く。
/// 濃く塗ると、Bot が並ぶ場所が色とりどりの四角で埋まってうるさい
pub(super) fn avatar(color: Hsla, icon: Option<&str>, name: &str, size: f32) -> Div {
    let mark = match icon.map(str::trim).filter(|s| !s.is_empty()) {
        Some(i) => i.to_string(),
        None => initials(name),
    };
    // 2 文字なら少し小さくする
    let scale = if mark.chars().count() >= 2 { 0.42 } else { 0.56 };
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(size * 0.24))
        .bg(color.opacity(0.16))
        .text_color(color)
        .text_size(px(size * scale))
        .font_weight(FontWeight::SEMIBOLD)
        .child(mark)
}

/// 行の頭に置く小さいアイコン（Lucide、文字と同じ高さ）
pub(super) fn ico(i: impl Into<Icon>, color: Hsla) -> Icon {
    Icon::new(i).size_3p5().text_color(color)
}

/// ツールの種類ごとのアイコン
pub(super) fn tool_icon(name: &str) -> Icon {
    match name {
        "bash" => IconName::SquareTerminal.into(),
        "fs_read" | "expand" => Ico::FileText.into(),
        "fs_write" | "fs_edit" | "apply" => Ico::FilePen.into(),
        "load_skill" => IconName::BookOpen.into(),
        "search_history" | "read_history" | "condense" | "web_search" => IconName::Search.into(),
        "read_memory" | "update_memory" => Ico::Brain.into(),
        "mention" => Ico::AtSign.into(),
        "create_shared_task" => Ico::Package.into(),
        "finish_task" => IconName::CircleCheck.into(),
        "ask_user" | "suggest" => IconName::Inbox.into(),
        "publish_fact" | "publish_correction" => IconName::Globe.into(),
        "submit_deliverable" => IconName::Star.into(),
        "browse" => IconName::Eye.into(),
        _ => Ico::Wrench.into(),
    }
}

/// botness の注記を 1 行で言うと何か
pub(super) fn note_summary(text: &str) -> String {
    // condense が差し込んだ要約: `[condensed turns 1..56 (seq …); originals via read_history(seq)]`
    if let Some(range) = text.strip_prefix("[condensed turns ").and_then(|r| r.split_whitespace().next()) {
        return tf("Condensed turns {range} into a summary", &[("range", &range.replace("..", "–"))]);
    }
    // コンテキストの使用量の知らせ: `[context] Your context is about 51k of 200k tokens (25%). Condense …`
    if let Some(pct) = text.strip_prefix("[context] ").and_then(|r| r.split_once("tokens (")).and_then(|(_, r)| r.split_once("%)")).map(|(p, _)| p) {
        return tf("Context is {pct}% full; asked to condense old turns", &[("pct", &pct)]);
    }
    // 人の判断を Bot に伝えた文: `The human approved the approval step "ship" (t-…) in your workflow.` など
    for (prefix, key) in [
        ("The human approved the approval step \"", "You approved the step \"{title}\""),
        ("The human stopped the approval step \"", "You stopped the step \"{title}\""),
        ("The human approved your deliverable \"", "You approved the deliverable \"{title}\""),
        ("The human accepted your suggestion \"", "You accepted the suggestion \"{title}\""),
        ("The human requested changes on your deliverable \"", "You requested changes on \"{title}\""),
    ] {
        if let Some((title, _)) = text.strip_prefix(prefix).and_then(|r| r.split_once('"')) {
            return tf(key, &[("title", &title)]);
        }
    }
    if text.contains("not called `finish_task`") || text.contains("You replied without calling a tool") {
        t("Stopped without a tool call; asked to continue or call finish_task")
    } else if text.contains("cut off by the output token limit") {
        t("Reply was cut off by the output limit; asked to continue")
    } else if text.contains("cut off your reply while you were still thinking") {
        t("The provider cut the reply mid-thought; asked to think briefly and act")
    } else if text.contains("connection to the model provider dropped") {
        t("Connection to the model dropped mid-reply; asked to send it again")
    } else {
        text.lines().map(|l| l.trim().trim_start_matches("[botness]").trim()).find(|l| !l.is_empty()).unwrap_or("")
    }
    .to_string()
}

/// 入力欄に文を入れ、カーソルを末尾に置く（複数行の入力欄の set_value はカーソルを先頭に置く）
pub(super) fn set_text_end(s: &mut InputState, text: impl Into<SharedString>, window: &mut Window, cx: &mut Context<InputState>) {
    let text: SharedString = text.into();
    let end = text.len();
    s.set_value(text, window, cx);
    let pos = s.text().offset_to_position(end);
    s.set_cursor_position(pos, window, cx);
}

/// モデルの切り替えで並べる順（今のモデル、前に選んだもの、プロバイダの一覧）。重なりを除き、打った文字（大文字小文字を区別しない）で絞り、
/// 打った文字と同じものがあれば先頭に置く
/// 作業の上限で止まった知らせに添える、取っていた shared task と最後のツール呼び出し（daemon が task と recent に入れる）
pub(super) fn fuse_detail(p: &Value) -> Option<String> {
    let mut parts = vec![];
    if let Some(task) = p["task"].as_str().filter(|s| !s.is_empty()) {
        parts.push(tf("Shared task: {task}", &[("task", &task)]));
    }
    let calls: Vec<String> = p["recent"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|c| match c["arg"].as_str().filter(|s| !s.is_empty()) {
            Some(arg) => format!("- {} `{}`", c["name"].as_str().unwrap_or(""), arg.replace('`', "'")),
            None => format!("- {}", c["name"].as_str().unwrap_or("")),
        })
        .collect();
    if !calls.is_empty() {
        parts.push(format!("{}\n\n{}", t("Last tool calls (newest first):"), calls.join("\n")));
    }
    (!parts.is_empty()).then(|| parts.join("\n\n"))
}

/// 作業の中で fs_write / fs_edit が書き込んだファイルと回数（初めて書いた順）。失敗した呼び出しは数えない。
/// bash で変えたファイルは分からないので入らない
pub(super) fn edited_files(calls: &[Value], failed: impl Fn(&str) -> bool) -> Vec<(String, usize)> {
    let mut files: Vec<(String, usize)> = vec![];
    for c in calls.iter().filter(|c| matches!(c["name"].as_str(), Some("fs_write" | "fs_edit"))) {
        let args = match &c["arguments"] {
            Value::String(s) => serde_json::from_str(s).unwrap_or_default(),
            v => v.clone(),
        };
        let Some(path) = args["path"].as_str().map(str::trim).filter(|p| !p.is_empty()) else { continue };
        if failed(c["id"].as_str().unwrap_or("")) {
            continue;
        }
        match files.iter_mut().find(|(p, _)| p == path) {
            Some(f) => f.1 += 1,
            None => files.push((path.to_string(), 1)),
        }
    }
    files
}

pub(super) fn pick_models(cur: &str, recent: &[String], fetched: &[String], typed: &str) -> Vec<String> {
    let typed = typed.to_lowercase();
    let mut seen = HashSet::new();
    let mut v: Vec<String> = std::iter::once(cur)
        .chain(recent.iter().map(String::as_str))
        .chain(fetched.iter().map(String::as_str))
        .filter(|m| !m.is_empty() && seen.insert(*m) && m.to_lowercase().contains(&typed))
        .take(200)
        .map(String::from)
        .collect();
    if let Some(i) = v.iter().position(|m| m.to_lowercase() == typed) {
        let exact = v.remove(i);
        v.insert(0, exact);
    }
    v
}

/// 人の発言のうち、人が書いた部分。daemon は `@path` で示したファイルの中身を `<attached_file>` として後ろに足して Bot に渡す
pub(super) fn typed_part(text: &str) -> &str {
    text.split("\n\n<attached_file path=").next().unwrap_or(text)
}

/// seq の記録を含む会話の行（行に出ない記録、ツールの結果などは、その前の行）
pub(super) fn row_of(rows: &[Row], seq: u64) -> Option<usize> {
    rows.iter().rposition(|r| match r {
        Row::Entry(s) => *s <= seq,
        Row::Group { seqs, .. } => seqs.first().is_some_and(|s| *s <= seq),
    })
}

/// 会話の行の先頭に行が足されただけなら、足した数。前の先頭の行は、前に足された作業と 1 つになって変わることがあるので、
/// 2 行目から後が新しい行の末尾にそろえば足しただけとみる
pub(super) fn prepended(old: &[Row], new: &[Row]) -> Option<usize> {
    let tail = old.iter().rev().zip(new.iter().rev()).take_while(|(a, b)| a == b).count();
    (!old.is_empty() && old.first() != new.first() && new.len() >= old.len() && tail + 1 >= old.len()).then(|| new.len() - old.len())
}

/// ↑（up）か ↓ で入力欄に出す、前に送った発言。hist は古い順。入力欄が空なら ↑ で最後の発言、
/// 入力欄が履歴の発言そのものなら 1 つ前か後（後が無ければ空）。それ以外は None（書きかけの文は替えない）
pub(super) fn recall(hist: &[String], cur: &str, up: bool) -> Option<String> {
    match (cur.is_empty(), hist.iter().rposition(|h| h == cur), up) {
        (true, _, true) => hist.last().cloned(),
        (false, Some(i), true) => i.checked_sub(1).map(|i| hist[i].clone()),
        (false, Some(i), false) => Some(hist.get(i + 1).cloned().unwrap_or_default()),
        _ => None,
    }
}

/// 経過時間（45s、3m 05s、2h 10m）
pub(super) fn fmt_secs(s: u64) -> String {
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m {:02}s", s / 60, s % 60),
        _ => format!("{}h {:02}m", s / 3600, s % 3600 / 60),
    }
}

/// サイドバーに出す短い経過時間（45s、12m、1h 5m）。分より細かい数字が並んで動かないようにする
pub(super) fn fmt_mins(s: u64) -> String {
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m", s / 60),
        _ => format!("{}h {}m", s / 3600, s % 3600 / 60),
    }
}

/// UNIX ミリ秒の時刻が今からどれだけ前か（30 秒前、5 分前）
pub(super) fn ago(ms: i64) -> String {
    let now = chrono::Utc::now().timestamp_millis();
    let s = ((now - ms).max(0) / 1000) as u64;
    match s {
        0..60 => tf("{n}s ago", &[("n", &s)]),
        60..3600 => tf("{n}m ago", &[("n", &(s / 60))]),
        3600..86_400 => tf("{n}h ago", &[("n", &(s / 3600))]),
        _ => tf("{n}d ago", &[("n", &(s / 86_400))]),
    }
}

/// 共有タスクの状態の語と色
pub(super) fn task_status(s: &str) -> (&'static str, Hsla) {
    match s {
        "done" => (t("done"), c(pal::GREEN)),
        "failed" => (t("failed"), c(pal::ROSE)),
        "claimed" => (t("in progress"), c(pal::MUTED)),
        _ => (t("queued"), c(pal::FAINT)),
    }
}

/// ツールの結果の画像（{"mime", "data"}）を描ける形にする
pub(super) fn decode_image(v: &Value) -> Option<std::sync::Arc<gpui::Image>> {
    image_from(v["mime"].as_str()?, v["data"].as_str()?)
}

/// mime と base64 から描ける画像を作る。同じ画像は 1 回だけ読み解く
pub(super) fn image_from(mime: &str, data: &str) -> Option<std::sync::Arc<gpui::Image>> {
    use base64::Engine as _;
    thread_local! {
        static CACHE: std::cell::RefCell<HashMap<u64, std::sync::Arc<gpui::Image>>> = Default::default();
    }
    let key = { use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); data.len().hash(&mut h); data.get(..256).hash(&mut h); h.finish() };
    if let Some(i) = CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return Some(i);
    }
    let format = match mime {
        "image/png" => gpui::ImageFormat::Png,
        "image/jpeg" => gpui::ImageFormat::Jpeg,
        "image/gif" => gpui::ImageFormat::Gif,
        "image/webp" => gpui::ImageFormat::Webp,
        _ => return None,
    };
    let bytes = base64::engine::general_purpose::STANDARD.decode(data).ok()?;
    let image = std::sync::Arc::new(gpui::Image::from_bytes(format, bytes));
    CACHE.with(|c| c.borrow_mut().insert(key, image.clone()));
    Some(image)
}

/// 前に保存した画面の状態（設定の値）
pub(super) fn saved(name: &str) -> Option<String> {
    botness_client::setting(name).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// 会話の行の時刻。group の行に乗せたときだけ見える（見えない間も場所は取る）
pub(super) fn hover_time(at: i64, group: &'static str) -> Div {
    div().flex_none().text_xs().text_color(c(pal::FAINT)).whitespace_nowrap().opacity(0.).group_hover(group, |s| s.opacity(1.)).child(clock_hm(at))
}

/// 出来事の時刻。今日なら時:分、それより前なら月/日
pub(super) fn clock_hm(ms: i64) -> String {
    use chrono::TimeZone;
    let Some(t) = chrono::Local.timestamp_millis_opt(ms).single() else { return String::new() };
    if t.date_naive() == chrono::Local::now().date_naive() { t.format("%H:%M").to_string() } else { t.format("%m/%d").to_string() }
}

/// 受信箱の項目の閉じ方
pub(super) fn status_word_item(status: &str) -> &'static str {
    match status {
        "approved" => t("approved"),
        "denied" => t("denied"),
        "commented" => t("commented"),
        _ => t("dismissed"),
    }
}

/// 受信箱の項目の種類
pub(super) fn item_label(kind: &str) -> &'static str {
    match kind {
        "approval" => t("Approval needed"),
        "ask" => t("Question"),
        "deliverable" => t("Deliverable"),
        "suggestion" => t("Suggestion"),
        "secret" => t("Secret"),
        "gate" => t("Approval step"),
        "guest" => t("Guest message"),
        _ => t("Waiting on you"),
    }
}

/// OS の通知を出す。通知の仕組みが応えるまで待つことがあるので、別のスレッドで出す
pub(super) fn notify(title: String, body: String) {
    std::thread::spawn(move || {
        let _ = notify_rust::Notification::new().appname("botness").summary(&title).body(&body).show();
    });
}

pub(super) fn source_label(source: &str) -> &'static str {
    match source {
        "mention" => t("Mention"),
        "schedule" => t("Scheduled"),
        "shared_task" => t("Shared task"),
        "deliverable_changes" => t("Changes requested"),
        "answer" => t("Answer"),
        "background" => t("Background task"),
        "webhook" => "Webhook",
        "guest" => t("Guest message"),
        "system" | "item_decision" => "botness",
        _ => t("You"),
    }
}

/// engine が書く `The human answered your question "{title}" ({item_id}): {answer}` を問いと答えに分ける
pub(super) fn split_answer(text: &str) -> (&str, &str) {
    text.strip_prefix("The human answered your question \"")
        .and_then(|r| r.split_once("\" (item-"))
        .and_then(|(q, r)| r.split_once("): ").map(|(_, a)| (q, a)))
        .unwrap_or(("", text))
}

/// ツール呼び出しで一番知りたい引数（パス、コマンド、名前など）
/// 畳んだ行の動詞（`Ran ls -la` のように key_arg の前に付ける）
/// 処理中の表示の動詞（今していること）
/// `provider_down:<空振りの回数>:<次の確かめまでの秒数>` の知らせを文にする。elapsed は知らせが届いてからの秒数
pub(super) fn provider_down_text(notice: &str, elapsed: u64) -> Option<String> {
    let mut p = notice.strip_prefix("provider_down:")?.split(':');
    let tries: u64 = p.next()?.parse().ok()?;
    let left = p.next()?.parse::<u64>().ok()?.saturating_sub(elapsed);
    Some(if left == 0 {
        tf("The model provider is not responding ({n} failed tries); checking now", &[("n", &tries)])
    } else {
        tf("The model provider is not responding ({n} failed tries); next check in {when}", &[("n", &tries), ("when", &fmt_secs(left))])
    })
}

pub(super) fn active_verb(name: &str) -> String {
    match name {
        "bash" => t("Running").into(),
        "fs_read" => t("Reading").into(),
        "view_image" => t("Looking at an image").into(),
        "browse" => t("Opening in a browser").into(),
        "fs_edit" => t("Editing").into(),
        "fs_write" => t("Writing").into(),
        "subagent" => t("Waiting for a subagent").into(),
        "web_search" => t("Searching the web").into(),
        "ask_user" => t("Asking you").into(),
        _ => tf("Using {tool}", &[("tool", &name.strip_prefix("mcp__").map(|n| n.replacen("__", " · ", 1)).unwrap_or_else(|| name.to_string()))]),
    }
}

pub(super) fn call_verb(name: &str) -> String {
    match name {
        "bash" => t("Ran"),
        "fs_read" => t("Read"),
        "view_image" => t("Viewed image"),
        "browse" => t("Opened in a browser"),
        "fs_edit" => t("Edited"),
        "fs_write" => t("Wrote"),
        "load_skill" => t("Loaded skill"),
        "search_history" => t("Searched history for"),
        "web_search" => t("Searched the web for"),
        "read_history" => t("Read history"),
        "read_memory" => t("Read memory"),
        "update_memory" => t("Updated memory"),
        "condense" => t("Condensed turns"),
        "subagent" => t("Asked a subagent"),
        "create_shared_task" => t("Queued a task for"),
        "publish_fact" => t("Shared a fact"),
        "publish_correction" => t("Posted a correction"),
        "submit_deliverable" => t("Submitted"),
        "ask_user" => t("Asked you"),
        "mention" => t("Mentioned"),
        "expand" => t("Opened artifacts of"),
        "apply" => t("Applied artifact"),
        "finish_task" => t("Finished the task"),
        _ => return name.strip_prefix("mcp__").map(|n| n.replacen("__", " · ", 1)).unwrap_or_else(|| name.to_string()),
    }
    .to_string()
}

pub(super) fn key_arg(args: &Value) -> String {
    // condense は要約したやり取りの範囲（1–56）
    if let (Some(from), Some(to)) = (args["from_turn"].as_u64(), args["to_turn"].as_u64()) {
        return format!("{from}–{to}");
    }
    for k in ["path", "cmd", "name", "query", "objective", "prompt", "task_id", "target_bot", "title", "content", "summary", "url"] {
        if let Some(v) = args[k].as_str() {
            return short(v, 140);
        }
    }
    match args {
        Value::String(s) => short(s, 140),
        Value::Object(m) if m.is_empty() => String::new(),
        v => short(&v.to_string(), 140),
    }
}
