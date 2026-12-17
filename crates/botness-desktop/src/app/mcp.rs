//! `Settings → MCP` スタジオ。ホスト側で稼働する MCP サーバー（全体 `~/.botness/mcp.json` / Bot 個別 `bots/<id>/mcp.json`）の
//! ワンクリックプリセット追加、有効／無効切替、`.env` シークレット分離保存、ライブ接続テスト・公開ツール一覧を提供する。

use super::*;
use botness_protocol::{McpPresetSummary, McpServerSummary, McpServerUpsert};

pub(super) struct McpStudio {
    pub servers: Vec<McpServerSummary>,
    pub presets: Vec<McpPresetSummary>,
    pub probing: bool,
    /// `(scope, name)`
    pub selected: Option<(String, String)>,
    pub pending_select: Option<(String, String)>,
    pub creating_new: bool,
    pub preset_id: String,
    pub confirm_delete: Option<(String, String)>,
    pub form_error: Option<String>,
    pub edit_scope: String,
    pub edit_transport: String,
    pub edit_enabled: bool,
    pub name_input: Entity<InputState>,
    pub command_input: Entity<InputState>,
    pub args_input: Entity<InputState>,
    pub env_input: Entity<InputState>,
    pub url_input: Entity<InputState>,
    pub headers_input: Entity<InputState>,
    pub secret_env_input: Entity<InputState>,
    pub secret_val_input: Entity<InputState>,
}

impl McpStudio {
    pub fn new(window: &mut Window, cx: &mut Context<BotnessApp>) -> Self {
        Self {
            servers: vec![],
            presets: vec![],
            probing: false,
            selected: None,
            pending_select: None,
            creating_new: false,
            preset_id: "gbabelea".into(),
            confirm_delete: None,
            form_error: None,
            edit_scope: "global".into(),
            edit_transport: "stdio".into(),
            edit_enabled: true,
            name_input: cx.new(|cx| InputState::new(window, cx).placeholder("gbabelea")),
            command_input: cx.new(|cx| InputState::new(window, cx).placeholder("gbabelea / npx")),
            args_input: cx.new(|cx| InputState::new(window, cx).multi_line(true).placeholder("mcp\n--vault")),
            env_input: cx.new(|cx| InputState::new(window, cx).multi_line(true).placeholder("KEY=VALUE")),
            url_input: cx.new(|cx| InputState::new(window, cx).placeholder("http://127.0.0.1:8090/mcp")),
            headers_input: cx.new(|cx| InputState::new(window, cx).multi_line(true).placeholder("Authorization: Bearer ${MCP_BEARER_TOKEN}")),
            secret_env_input: cx.new(|cx| InputState::new(window, cx).placeholder("GITHUB_PERSONAL_ACCESS_TOKEN")),
            secret_val_input: cx.new(|cx| InputState::new(window, cx).masked(true).placeholder(t("Paste API key or token to save in .env"))),
        }
    }
}

pub(super) fn parse_mcp_args(raw: &str) -> Vec<String> {
    if raw.contains('\n') {
        raw.lines().map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
    } else {
        let mut out = Vec::new();
        let mut cur = String::new();
        let mut quote: Option<char> = None;
        for ch in raw.chars() {
            match (quote, ch) {
                (Some(q), c) if c == q => quote = None,
                (None, '"' | '\'') => quote = Some(ch),
                (None, c) if c.is_whitespace() => {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                }
                (_, c) => cur.push(c),
            }
        }
        if !cur.is_empty() {
            out.push(cur);
        }
        out
    }
}

pub(super) fn parse_kv_lines(raw: &str, sep: char) -> Vec<(String, String)> {
    raw.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (k, v) = l.split_once(sep).or_else(|| (sep == ':').then(|| l.split_once('=')).flatten())?;
            let k = k.trim();
            (!k.is_empty()).then(|| (k.to_string(), v.trim().to_string()))
        })
        .collect()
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
    pub(super) fn receive_mcp_servers(
        &mut self,
        servers: Vec<McpServerSummary>,
        presets: Vec<McpPresetSummary>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.mcp.probing = false;
        self.mcp.servers = servers;
        if !presets.is_empty() {
            self.mcp.presets = presets;
        }
        // 保存完了で目的のサーバーが一覧に現れたら、新規作成フォームからそのカード選択へ遷移する
        if let Some((psc, pnm)) = self.mcp.pending_select.take() {
            if self.mcp.servers.iter().any(|s| s.scope == psc && s.name == pnm) {
                self.mcp.form_error = None;
                self.select_mcp_card(&psc, &pnm, window, cx);
                return;
            }
        }
        if self.mcp.servers.is_empty() && !self.mcp.creating_new {
            let default_preset = self.mcp.presets.first().map(|p| p.id.clone()).unwrap_or_else(|| "gbabelea".into());
            self.start_new_mcp_from_preset(&default_preset, window, cx);
            return;
        }
        if !self.mcp.creating_new {
            let keep = self
                .mcp
                .selected
                .as_ref()
                .filter(|(sc, nm)| self.mcp.servers.iter().any(|s| &s.scope == sc && &s.name == nm))
                .cloned();
            let next = keep.or_else(|| self.mcp.servers.first().map(|s| (s.scope.clone(), s.name.clone())));
            if let Some((sc, nm)) = next {
                if self.mcp.selected.as_ref() != Some(&(sc.clone(), nm.clone())) {
                    self.select_mcp_card(&sc, &nm, window, cx);
                } else {
                    self.mcp.secret_val_input.update(cx, |s, cx| s.set_value("", window, cx));
                }
            }
        }
    }

    pub(super) fn select_mcp_card(&mut self, scope: &str, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(srv) = self.mcp.servers.iter().find(|s| s.scope == scope && s.name == name).cloned() else { return };
        self.mcp.creating_new = false;
        self.mcp.confirm_delete = None;
        self.mcp.form_error = None;
        self.mcp.selected = Some((srv.scope.clone(), srv.name.clone()));
        self.mcp.edit_scope = srv.scope.clone();
        self.mcp.edit_transport = if srv.transport.is_empty() { "stdio".into() } else { srv.transport.clone() };
        self.mcp.edit_enabled = srv.enabled;
        self.mcp.name_input.update(cx, |s, cx| s.set_value(srv.name.clone(), window, cx));
        self.mcp.command_input.update(cx, |s, cx| s.set_value(srv.command.clone(), window, cx));
        self.mcp.args_input.update(cx, |s, cx| s.set_value(srv.args.join("\n"), window, cx));
        let env_str = srv.env.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n");
        self.mcp.env_input.update(cx, |s, cx| s.set_value(env_str, window, cx));
        self.mcp.url_input.update(cx, |s, cx| s.set_value(srv.url.clone(), window, cx));
        let hdr_str = srv.headers.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n");
        self.mcp.headers_input.update(cx, |s, cx| s.set_value(hdr_str, window, cx));

        // 既に ${VAR} 参照があれば変数名を補完しておく
        let inferred_secret = srv
            .env
            .iter()
            .chain(srv.headers.iter())
            .find_map(|(_, v)| v.split("${").nth(1).and_then(|r| r.split('}').next()).map(String::from))
            .unwrap_or_default();
        self.mcp.secret_env_input.update(cx, |s, cx| s.set_value(inferred_secret, window, cx));
        self.mcp.secret_val_input.update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    pub(super) fn start_new_mcp_from_preset(&mut self, preset_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let preset = self.mcp.presets.iter().find(|p| p.id == preset_id).or_else(|| self.mcp.presets.first()).cloned();
        self.mcp.creating_new = true;
        self.mcp.confirm_delete = None;
        self.mcp.form_error = None;
        self.mcp.preset_id = preset.as_ref().map(|p| p.id.clone()).unwrap_or_else(|| preset_id.to_string());
        self.mcp.edit_scope = "global".into();
        self.mcp.edit_enabled = true;

        if let Some(p) = preset {
            self.mcp.edit_transport = p.transport.clone();
            let base_name = if p.id == "custom-stdio" || p.id == "remote-http" { "my-mcp" } else { p.id.as_str() };
            let mut candidate = base_name.to_string();
            let mut n = 2usize;
            while self.mcp.servers.iter().any(|s| s.scope == self.mcp.edit_scope && s.name == candidate) {
                candidate = format!("{base_name}-{n}");
                n += 1;
            }
            self.mcp.name_input.update(cx, |s, cx| s.set_value(candidate, window, cx));
            self.mcp.command_input.update(cx, |s, cx| s.set_value(p.command, window, cx));
            self.mcp.args_input.update(cx, |s, cx| s.set_value(p.args.join("\n"), window, cx));
            let env_str = p.env.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n");
            self.mcp.env_input.update(cx, |s, cx| s.set_value(env_str, window, cx));
            self.mcp.url_input.update(cx, |s, cx| s.set_value(p.url, window, cx));
            let hdr_str = p.headers.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n");
            self.mcp.headers_input.update(cx, |s, cx| s.set_value(hdr_str, window, cx));
            self.mcp.secret_env_input.update(cx, |s, cx| s.set_value(p.secret_env, window, cx));
        } else {
            self.mcp.edit_transport = "stdio".into();
            self.mcp.name_input.update(cx, |s, cx| s.set_value("gbabelea", window, cx));
            self.mcp.command_input.update(cx, |s, cx| s.set_value("gbabelea", window, cx));
            self.mcp.args_input.update(cx, |s, cx| s.set_value("mcp\n--vault", window, cx));
            self.mcp.env_input.update(cx, |s, cx| s.set_value("", window, cx));
            self.mcp.url_input.update(cx, |s, cx| s.set_value("", window, cx));
            self.mcp.headers_input.update(cx, |s, cx| s.set_value("", window, cx));
            self.mcp.secret_env_input.update(cx, |s, cx| s.set_value("", window, cx));
        }
        self.mcp.secret_val_input.update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    pub(super) fn quick_toggle_mcp(&mut self, scope: &str, name: &str, enabled: bool, cx: &mut Context<Self>) {
        let Some(srv) = self.mcp.servers.iter().find(|s| s.scope == scope && s.name == name).cloned() else { return };
        if !self.mcp.creating_new && self.mcp.selected.as_ref() == Some(&(scope.to_string(), name.to_string())) {
            self.mcp.edit_enabled = enabled;
        }
        let spec = McpServerUpsert {
            scope: srv.scope.clone(),
            previous_scope: Some(srv.scope),
            previous_name: Some(srv.name.clone()),
            name: srv.name,
            transport: srv.transport,
            enabled,
            command: (!srv.command.is_empty()).then_some(srv.command),
            args: srv.args,
            env: srv.env,
            url: (!srv.url.is_empty()).then_some(srv.url),
            headers: srv.headers,
            secret_env_name: None,
            secret_value: None,
        };
        self.send(TuiToDaemon::UpsertMcpServer { spec: Box::new(spec) });
        cx.notify();
    }

    pub(super) fn quick_add_mcp_preset(&mut self, preset_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.start_new_mcp_from_preset(preset_id, window, cx);
        self.save_current_mcp_server(window, cx);
    }

    pub(super) fn save_current_mcp_server(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.mcp.name_input.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.mcp.form_error = Some(t("Enter a server ID (e.g. gbabelea).").into());
            self.mcp.name_input.update(cx, |s, cx| s.focus(window, cx));
            cx.notify();
            return;
        }
        let transport = self.mcp.edit_transport.clone();
        let command = self.mcp.command_input.read(cx).value().trim().to_string();
        let args = parse_mcp_args(&self.mcp.args_input.read(cx).value());
        let env = parse_kv_lines(&self.mcp.env_input.read(cx).value(), '=');
        let url = self.mcp.url_input.read(cx).value().trim().to_string();
        let headers = parse_kv_lines(&self.mcp.headers_input.read(cx).value(), ':');
        let sec_env = self.mcp.secret_env_input.read(cx).value().trim().to_string();
        let sec_val = self.mcp.secret_val_input.read(cx).value().trim().to_string();

        if transport == "streamable_http" {
            if url.is_empty() {
                self.mcp.form_error = Some(t("Enter an HTTP endpoint URL.").into());
                self.mcp.url_input.update(cx, |s, cx| s.focus(window, cx));
                cx.notify();
                return;
            }
        } else if command.is_empty() {
            self.mcp.form_error = Some(t("Enter a command to execute on the host.").into());
            self.mcp.command_input.update(cx, |s, cx| s.focus(window, cx));
            cx.notify();
            return;
        }

        let (previous_scope, previous_name) = if self.mcp.creating_new {
            (None, None)
        } else {
            match &self.mcp.selected {
                Some((sc, nm)) => (Some(sc.clone()), Some(nm.clone())),
                None => (None, None),
            }
        };

        let spec = McpServerUpsert {
            scope: self.mcp.edit_scope.clone(),
            previous_scope,
            previous_name,
            name: name.clone(),
            transport,
            enabled: self.mcp.edit_enabled,
            command: (!command.is_empty()).then_some(command),
            args,
            env,
            url: (!url.is_empty()).then_some(url),
            headers,
            secret_env_name: (!sec_env.is_empty()).then_some(sec_env),
            secret_value: (!sec_val.is_empty()).then_some(sec_val),
        };
        self.mcp.form_error = None;
        self.saving = true;
        self.mcp.probing = self.mcp.edit_enabled;
        self.mcp.pending_select = Some((self.mcp.edit_scope.clone(), name));
        self.send(TuiToDaemon::UpsertMcpServer { spec: Box::new(spec) });
        cx.notify();
    }

    pub(super) fn render_mcp_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();

        let toolbar = h_flex()
            .px_8()
            .pb_3()
            .gap_3()
            .flex_wrap()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w(px(280.))
                    .text_sm()
                    .text_color(c(pal::MUTED))
                    .child(t("Host-side MCP servers run in botnessd (secrets never enter containers) and are available to both builtin and ACP bots.")),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .items_center()
                    .child(
                        button("mcp-probe", if self.mcp.probing { t("Testing…") } else { t("Test connections") }, Kind::Quiet).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.mcp.probing = true;
                                this.send(TuiToDaemon::ListMcpServers { probe: true });
                                cx.notify();
                            },
                        )),
                    )
                    .when(!self.mcp.creating_new, |d| {
                        d.child(
                            button("mcp-add", t("+ New MCP server"), Kind::Primary).on_click(cx.listener(|this, _, window, cx| {
                                let first = this.mcp.presets.first().map(|p| p.id.clone()).unwrap_or_else(|| "gbabelea".into());
                                this.start_new_mcp_from_preset(&first, window, cx);
                                this.mcp.name_input.update(cx, |s, cx| s.focus(window, cx));
                            })),
                        )
                    }),
            );

        let mut left_col = v_flex().w(px(300.)).flex_none().gap_2();
        left_col = left_col.child(div().px_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::MUTED)).child(t("Configured servers")));

        if self.mcp.servers.is_empty() {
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
                    .child(t("No MCP servers")),
            );
        } else {
            for (ix, srv) in self.mcp.servers.iter().enumerate() {
                let selected = !self.mcp.creating_new && self.mcp.selected.as_ref() == Some(&(srv.scope.clone(), srv.name.clone()));
                let (dot_col, status_txt) = if !srv.enabled {
                    (c(pal::FAINT), t("Disabled").to_string())
                } else if srv.error.is_some() {
                    (c(pal::ROSE), t("Failed").to_string())
                } else if srv.alive {
                    (c(pal::GREEN), tf("{n} tools", &[("n", &srv.tool_count.to_string())]))
                } else {
                    (c(pal::MUTED), t("Idle").to_string())
                };
                let scope_badge = if srv.scope == "global" { t("All bots").to_string() } else { format!("@{}", srv.scope) };
                let sub = if srv.transport == "streamable_http" {
                    format!("HTTP · {}", srv.url.trim_start_matches("https://").trim_start_matches("http://"))
                } else if srv.args.is_empty() {
                    srv.command.clone()
                } else {
                    format!("{} {}", srv.command, srv.args.join(" "))
                };
                let (sc_sel, nm_sel) = (srv.scope.clone(), srv.name.clone());
                let (sc_tog, nm_tog) = (srv.scope.clone(), srv.name.clone());
                let next_en = !srv.enabled;

                left_col = left_col.child(
                    v_flex()
                        .id(("mcp-card", ix))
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
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(c(pal::TEXT))
                                        .child(srv.name.clone()),
                                )
                                .child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded(px(4.))
                                        .bg(c(pal::BG))
                                        .text_size(px(10.))
                                        .text_color(c(pal::MUTED))
                                        .child(scope_badge),
                                )
                                .child(
                                    div()
                                        .id(("mcp-en-tog", ix))
                                        .px_2()
                                        .py_0p5()
                                        .rounded(px(5.))
                                        .text_size(px(11.))
                                        .when(srv.enabled, |d| d.bg(c(pal::ADD_BG)).text_color(c(pal::GREEN)))
                                        .when(!srv.enabled, |d| d.bg(c(pal::BG)).text_color(c(pal::FAINT)).hover(|s| s.text_color(c(pal::TEXT))))
                                        .child(if srv.enabled { t("On") } else { t("Off") })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.quick_toggle_mcp(&sc_tog, &nm_tog, next_en, cx);
                                            cx.stop_propagation();
                                        })),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .text_xs()
                                .child(div().flex_1().min_w_0().truncate().font_family(mono.clone()).text_color(c(pal::FAINT)).child(sub))
                                .child(div().flex_none().text_color(dot_col).child(status_txt)),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.select_mcp_card(&sc_sel, &nm_sel, window, cx);
                        })),
                );
            }
        }

        if !self.mcp.presets.is_empty() {
            left_col =
                left_col.child(div().pt_2().px_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::MUTED)).child(t("Quick-add presets")));
            for (pix, p) in self.mcp.presets.iter().enumerate() {
                let active_preset = self.mcp.creating_new && self.mcp.preset_id == p.id;
                let pid = p.id.clone();
                let pid_quick = p.id.clone();
                let can_quick_add = p.detected
                    && ((p.transport == "stdio" && !p.command.is_empty()) || (p.transport == "streamable_http" && !p.url.is_empty()))
                    && p.secret_env.is_empty();
                left_col = left_col.child(
                    v_flex()
                        .id(("mcp-preset", pix))
                        .px_3()
                        .py_2()
                        .gap_0p5()
                        .rounded(px(8.))
                        .border_1()
                        .cursor_pointer()
                        .when(active_preset, |d| d.bg(c(pal::SURFACE)).border_color(c(pal::FAINT)))
                        .when(!active_preset, |d| d.bg(c(pal::SIDEBAR)).border_color(c(pal::LINE)).hover(|s| s.bg(c(pal::HOVER))))
                        .child(
                            h_flex()
                                .gap_1p5()
                                .items_center()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(c(pal::TEXT))
                                        .child(crate::i18n::td(&p.label)),
                                )
                                .when(p.detected && p.id != "custom-stdio" && p.id != "remote-http", |d| {
                                    d.child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded(px(4.))
                                            .bg(c(pal::ADD_BG))
                                            .text_size(px(10.))
                                            .text_color(c(pal::GREEN))
                                            .child(t("Detected")),
                                    )
                                })
                                .when(can_quick_add, |d| {
                                    d.child(
                                        div()
                                            .id(("mcp-preset-quick", pix))
                                            .occlude()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded(px(4.))
                                            .bg(c(pal::BG))
                                            .border_1()
                                            .border_color(c(pal::LINE))
                                            .text_size(px(10.))
                                            .text_color(c(pal::TEXT))
                                            .hover(|s| s.bg(c(pal::HOVER)).border_color(c(pal::FAINT)))
                                            .child(t("+ Add"))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                this.quick_add_mcp_preset(&pid_quick, window, cx);
                                            })),
                                    )
                                }),
                        )
                        .child(div().min_w_0().text_size(px(11.)).text_color(c(pal::FAINT)).child(crate::i18n::td(&p.hint)))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.start_new_mcp_from_preset(&pid, window, cx);
                        })),
                );
            }
        }

        let right_col = self.render_mcp_inspector(cx);

        v_flex()
            .pb_8()
            .gap_2()
            .child(toolbar)
            .child(h_flex().px_8().gap_5().items_start().child(left_col).child(div().flex_1().min_w_0().child(right_col)))
            .into_any_element()
    }

    fn render_mcp_inspector(&self, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let creating = self.mcp.creating_new;
        let current = (!creating)
            .then(|| self.mcp.selected.as_ref().and_then(|(sc, nm)| self.mcp.servers.iter().find(|s| &s.scope == sc && &s.name == nm)))
            .flatten();

        let title = if creating { t("New MCP server").to_string() } else { current.map(|s| s.name.clone()).unwrap_or_else(|| t("New MCP server").into()) };

        // Scope 選択肢: All bots (global) + 各ルート Bot
        let mut seen_roots = std::collections::HashSet::new();
        let mut scopes: Vec<(String, String)> = vec![("global".into(), t("All bots").into())];
        for b in &self.model.bots {
            let root = if !b.group.is_empty() { b.group.clone() } else { b.bot_id.clone() };
            if seen_roots.insert(root.clone()) {
                scopes.push((root.clone(), format!("@{root}")));
            }
        }
        let scope_pills: Vec<AnyElement> = scopes
            .into_iter()
            .enumerate()
            .map(|(ix, (sc_val, sc_lbl))| {
                let on = self.mcp.edit_scope == sc_val;
                segment(SharedString::from(format!("mcp-scope-{ix}")), on)
                    .child(sc_lbl)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.mcp.edit_scope = sc_val.clone();
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();

        let transport_opts: Vec<AnyElement> = [("stdio", t("Local stdio")), ("streamable_http", t("Streamable HTTP"))]
            .into_iter()
            .map(|(tr_val, tr_lbl)| {
                let on = self.mcp.edit_transport == tr_val;
                segment(SharedString::from(format!("mcp-tr-{tr_val}")), on)
                    .child(tr_lbl)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.mcp.edit_transport = tr_val.into();
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();

        let en_toggle = div()
            .id("mcp-insp-en")
            .px_2p5()
            .py_1()
            .rounded(px(6.))
            .cursor_pointer()
            .text_xs()
            .when(self.mcp.edit_enabled, |d| d.bg(c(pal::ADD_BG)).text_color(c(pal::GREEN)))
            .when(!self.mcp.edit_enabled, |d| d.bg(c(pal::BG)).text_color(c(pal::FAINT)))
            .child(if self.mcp.edit_enabled { t("On") } else { t("Off") })
            .on_click(cx.listener(|this, _, _, cx| {
                this.mcp.edit_enabled = !this.mcp.edit_enabled;
                cx.notify();
            }));

        let submit_label = if self.saving {
            if creating { t("Adding…") } else { t("Saving…") }
        } else if creating {
            t("Add MCP server")
        } else {
            t("Save MCP server")
        };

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
                    .child(div().flex_1().min_w_0().truncate().text_base().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::TEXT)).child(title))
                    .child(en_toggle)
                    .child(
                        button("mcp-save-top", submit_label, Kind::Primary)
                            .on_click(cx.listener(|this, _, window, cx| this.save_current_mcp_server(window, cx))),
                    ),
            );

        if let Some(ref ferr) = self.mcp.form_error {
            pane = pane.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .bg(c(pal::DEL_BG))
                    .text_xs()
                    .text_color(c(pal::ROSE))
                    .child(ferr.clone()),
            );
        }

        if let Some(err) = current.and_then(|s| s.error.as_ref()) {
            pane = pane.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .bg(c(pal::DEL_BG))
                    .font_family(mono.clone())
                    .text_xs()
                    .text_color(c(pal::ROSE))
                    .child(err.clone()),
            );
        }

        pane = pane
            .child(field_row(
                t("Scope"),
                Some(t("Global (~/.botness/mcp.json) applies to every bot; choosing a bot scopes it to that bot").into()),
                h_flex().flex_wrap().gap_1p5().children(scope_pills).into_any_element(),
            ))
            .child(field_row(t("Transport"), None, segmented(transport_opts).into_any_element()))
            .child(field_row(
                t("Server ID"),
                Some(t("Used in tool prefixes (mcp__<id>__<tool>); letters, digits, - and _").into()),
                Input::new(&self.mcp.name_input).font_family(mono.clone()).text_xs().into_any_element(),
            ));

        if self.mcp.edit_transport == "streamable_http" {
            pane = pane
                .child(field_row(
                    t("Endpoint URL"),
                    Some(t("Streamable HTTP MCP endpoint URL (http:// or https://)").into()),
                    Input::new(&self.mcp.url_input).font_family(mono.clone()).text_xs().into_any_element(),
                ))
                .child(field_row(
                    t("HTTP headers"),
                    Some(t("Header: Value per line (e.g. Authorization: Bearer ${MCP_BEARER_TOKEN})").into()),
                    div().h(px(84.)).child(Input::new(&self.mcp.headers_input).font_family(mono.clone()).text_xs().h_full()).into_any_element(),
                ));
        } else {
            pane = pane
                .child(field_row(
                    t("Command"),
                    Some(t("Executable path or command name on the host (e.g. gbabelea, npx)").into()),
                    Input::new(&self.mcp.command_input).font_family(mono.clone()).text_xs().into_any_element(),
                ))
                .child(field_row(
                    t("Arguments"),
                    Some(t("One argument per line or space-separated (e.g. mcp --vault)").into()),
                    div().h(px(84.)).child(Input::new(&self.mcp.args_input).font_family(mono.clone()).text_xs().h_full()).into_any_element(),
                ))
                .child(field_row(
                    t("Environment"),
                    Some(t("KEY=VALUE per line; reference secrets via ${VAR}").into()),
                    div().h(px(84.)).child(Input::new(&self.mcp.env_input).font_family(mono.clone()).text_xs().h_full()).into_any_element(),
                ));
        }

        pane = pane.child(field_row(
            t("Secret (.env)"),
            Some(t("Optional: writes KEY=VALUE to ~/.botness/.env (0600) and links ${KEY} automatically").into()),
            h_flex()
                .gap_2()
                .child(div().w(px(230.)).flex_none().child(Input::new(&self.mcp.secret_env_input).font_family(mono.clone()).text_xs()))
                .child(div().flex_1().min_w_0().child(Input::new(&self.mcp.secret_val_input).text_xs()))
                .into_any_element(),
        ));

        if let Some(srv) = current.filter(|s| !s.tool_names.is_empty()) {
            let total = srv.tool_names.len();
            let chips = srv.tool_names.iter().enumerate().map(|(ix, tn)| {
                div()
                    .id(("mcp-tool-chip", ix))
                    .px_2()
                    .py_0p5()
                    .rounded(px(5.))
                    .bg(c(pal::BG))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .font_family(mono.clone())
                    .text_size(px(11.))
                    .text_color(c(pal::TEXT))
                    .child(tn.clone())
            });
            pane = pane.child(field_row(
                t("Discovered tools"),
                Some(tf("{n} tools exposed by this MCP server", &[("n", &total.to_string())])),
                h_flex().flex_wrap().gap_1p5().children(chips).into_any_element(),
            ));
        }

        let mut footer = h_flex().pt_2().border_t_1().border_color(c(pal::LINE)).gap_2().items_center();
        if creating {
            if !self.mcp.servers.is_empty() {
                footer = footer.child(button("mcp-cancel-new", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, window, cx| {
                    this.mcp.creating_new = false;
                    if let Some((sc, nm)) = this.mcp.selected.clone() {
                        this.select_mcp_card(&sc, &nm, window, cx);
                    }
                    cx.notify();
                })));
            }
        } else if let Some(cur) = current {
            let key = (cur.scope.clone(), cur.name.clone());
            let confirming = self.mcp.confirm_delete.as_ref() == Some(&key);
            if confirming {
                let (d_sc, d_nm) = key;
                footer = footer
                    .child(button("mcp-del-confirm", t("Confirm delete"), Kind::Danger).on_click(cx.listener(move |this, _, _, cx| {
                        this.mcp.confirm_delete = None;
                        this.mcp.selected = None;
                        this.send(TuiToDaemon::DeleteMcpServer { scope: d_sc.clone(), name: d_nm.clone() });
                        cx.notify();
                    })))
                    .child(button("mcp-del-cancel", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                        this.mcp.confirm_delete = None;
                        cx.notify();
                    })));
            } else {
                footer = footer.child(button("mcp-del-ask", t("Delete server"), Kind::Quiet).on_click(cx.listener(move |this, _, _, cx| {
                    this.mcp.confirm_delete = Some(key.clone());
                    cx.notify();
                })));
            }
        }

        footer = footer.child(div().flex_1()).child(
            button("mcp-save", submit_label, Kind::Primary)
                .on_click(cx.listener(|this, _, window, cx| this.save_current_mcp_server(window, cx))),
        );

        pane.child(footer).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_kv_lines, parse_mcp_args};

    #[test]
    fn parses_mcp_args_and_kv_headers_cleanly() {
        assert_eq!(parse_mcp_args("mcp --vault --root \"/home/user/my vault\""), vec!["mcp", "--vault", "--root", "/home/user/my vault"]);
        assert_eq!(parse_mcp_args("mcp\n--vault\n"), vec!["mcp", "--vault"]);
        assert_eq!(
            parse_kv_lines("Authorization: Bearer ${TOKEN}\n# comment\nX-Custom = 1", ':'),
            vec![("Authorization".to_string(), "Bearer ${TOKEN}".to_string()), ("X-Custom".to_string(), "1".to_string())]
        );
    }
}
