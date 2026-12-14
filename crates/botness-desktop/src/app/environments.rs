//! つなぐ先の daemon（環境）。設定の「環境」のタブで一覧し、足し、消し、つなぎ替える（M3 Code の Linked environments）

use super::*;
use botness_client::pairing::Pairing;

impl BotnessApp {
    /// 環境の表示名。名前が無ければ、この PC か接続先
    fn env_label(e: &Env) -> String {
        match &e.at {
            _ if !e.name.is_empty() => e.name.clone(),
            At::Local => t("This PC").into(),
            _ => e.describe(),
        }
    }

    /// Bot の作業場所をこの PC のエディタで開けるときの WSL のディストリビューション（Some(None) はこの PC のもの）。
    /// 別のマシンの daemon と BOTNESS_DAEMON の接続先では、パスがこの PC に無いので None
    pub(super) fn editor_distro(&self) -> Option<Option<String>> {
        match &self.env_active.as_ref().and_then(|id| self.envs.iter().find(|e| &e.id == id))?.at {
            At::Local => Some(None),
            At::Wsl { distro, .. } => Some(Some(distro.clone())),
            _ => None,
        }
    }

    /// 作業場所をエディタで開く（起動に時間がかかることがあるので、裏で開く）
    pub(super) fn open_in_editor(&mut self, editor: crate::local::Editor, distro: Option<String>, path: String, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let r = cx.background_executor().spawn(async move { crate::local::open_in_editor(editor, distro.as_deref(), &path) }).await;
            if let Err(e) = r {
                let _ = this.update(cx, |this, cx| {
                    this.model.set_status(tf("Couldn't open it: {e}", &[("e", &e)]));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// サイドバーの上に出す、つないでいる環境の名前。この PC と BOTNESS_DAEMON の接続先は、つないだ daemon のマシン名
    pub(super) fn active_env_label(&self) -> String {
        match self.env_active.as_ref().and_then(|id| self.envs.iter().find(|e| &e.id == id)) {
            Some(e) if e.at != At::Local => Self::env_label(e),
            Some(_) => self.model.daemon_host.clone().unwrap_or_else(|| t("This PC").into()),
            None => self.model.daemon_host.clone().unwrap_or_else(|| "BOTNESS_DAEMON".into()),
        }
    }

    /// つなぐ先を替える。前の daemon の Bot・判断待ち・出来事は捨て、新しい daemon から取り直す
    pub(super) fn switch_env(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(env) = self.envs.iter().find(|e| e.id == id).cloned() else { return };
        if self.env_active.as_ref() == Some(&id) {
            return;
        }
        let _ = botness_client::save_setting("environment", &id);
        self.env_active = Some(id);
        self.env_switching = true;
        let _ = self.ctl.send(Control::Switch(Some(env)));
        self.model = Model::new();
        self.activity.clear();
        self.older_req.clear();
        self.older_end.clear();
        self.ws = None;
        self.ws_by_bot.clear();
        self.diff_pane = None;
        self.terms.clear();
        self.term_tab.clear();
        self.term_shown.clear();
        self.term_synced_on_connect = false;
        self.reset_splits();
        self.review = None;
        self.settings = None;
        self.action = None;
        self.task_preview = None;
        self.task_detail = None;
        self.expanded.clear();
        self.mark_hover = None;
        self.sync_rows();
        cx.notify();
    }

    /// 足す欄の内容で環境を足し、そこにつなぎ替える。接続先がペアリングのリンクなら、ペアリングしてから（結果は paired）
    pub(super) fn add_env(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let v = |e: &Entity<InputState>, cx: &App| e.read(cx).value().trim().to_string();
        let (name, addr, token) = (v(&self.env_name_input, cx), v(&self.env_addr_input, cx), v(&self.env_token_input, cx));
        if botness_client::pairing::parse_link(&addr).is_ok() {
            let _ = self.ctl.send(Control::Pair(addr));
            self.env_pairing = Some(name);
        } else if !addr.is_empty() && !token.is_empty() {
            let at = At::Tcp { addr: addr.trim_start_matches("tcp://").to_string(), token };
            self.push_env(Env { id: envs::new_id(), name, at }, cx);
        } else {
            self.model.set_status(t("Paste a pairing link, or enter host:port and its daemon.token").into());
            cx.notify();
            return;
        }
        for input in [&self.env_name_input, &self.env_addr_input, &self.env_token_input] {
            input.update(cx, |s, cx| s.set_value("", window, cx));
        }
        cx.notify();
    }

    fn push_env(&mut self, env: Env, cx: &mut Context<Self>) {
        let id = env.id.clone();
        self.envs.push(env);
        self.save_envs();
        self.switch_env(id, cx);
    }

    /// ペアリングの結果（足す欄か botness:// のリンクから）。できたらリレーの環境として足し、そこにつなぎ替える
    pub(super) fn paired(&mut self, r: Result<Pairing, String>, cx: &mut Context<Self>) {
        let name = self.env_pairing.take().unwrap_or_default();
        match r {
            Ok(p) => {
                self.model.set_status(tf("paired with the daemon through {relay}", &[("relay", &p.relay)]));
                self.push_env(Env { id: envs::new_id(), name, at: At::Relay(p) }, cx);
            }
            Err(e) => self.model.set_status(tf("pairing failed: {error}", &[("error", &e)])),
        }
        cx.notify();
    }

    /// 名前の無い環境に、つないだ daemon のマシン名を付ける
    pub(super) fn name_env(&mut self, host: &str) {
        let Some(e) = self.env_active.as_ref().and_then(|id| self.envs.iter_mut().find(|e| &e.id == id)) else { return };
        if e.name.is_empty() && e.at != At::Local && !host.is_empty() {
            e.name = host.to_string();
            self.save_envs();
        }
    }

    /// 環境のタブを開いたときに、WSL のディストリビューションの一覧を取り直す（wsl.exe を待つので裏で）
    pub(super) fn load_wsl_distros(&mut self, cx: &mut Context<Self>) {
        if !cfg!(windows) {
            return;
        }
        let task = cx.background_executor().spawn(async { crate::local::distros().unwrap_or_default() });
        cx.spawn(async move |this, cx| {
            let list = task.await;
            let _ = this.update(cx, |this, cx| {
                this.wsl_distros = list;
                cx.notify();
            });
        })
        .detach();
    }

    /// その環境が WSL のディストリビューション d の daemon か。この PC は、覚えたディストリビューション（無ければ WSL の既定）
    fn covers(e: &Env, d: &crate::local::Distro) -> bool {
        match &e.at {
            At::Local => botness_client::wsl_distro().map_or(d.default, |n| n == d.name),
            At::Wsl { distro, .. } => *distro == d.name,
            _ => false,
        }
    }

    /// WSL のディストリビューションを押したとき。その daemon の環境がもうあればつなぎ替え、無ければ足してつなぎ替える。
    /// ポートはディストリビューションの config.toml を読んで決めるので、裏で待つ
    pub(super) fn add_wsl(&mut self, d: crate::local::Distro, cx: &mut Context<Self>) {
        if let Some(id) = self.envs.iter().find(|e| Self::covers(e, &d)).map(|e| e.id.clone()) {
            self.switch_env(id, cx);
            return;
        }
        if self.wsl_adding.is_some() {
            return;
        }
        self.wsl_adding = Some(d.name.clone());
        // この PC は 7878（DEFAULT_TCP）
        let used: Vec<u16> = self
            .envs
            .iter()
            .filter_map(|e| match &e.at {
                At::Local => Some(7878),
                At::Wsl { port, .. } => Some(*port),
                _ => None,
            })
            .collect();
        let distro = d.name.clone();
        let task = cx.background_executor().spawn(async move { crate::local::wsl_port(&distro, &used) });
        cx.spawn(async move |this, cx| {
            let port = task.await;
            let _ = this.update(cx, |this, cx| {
                this.wsl_adding = None;
                this.push_env(Env { id: envs::new_id(), name: d.name.clone(), at: At::Wsl { distro: d.name, port } }, cx);
            });
        })
        .detach();
        cx.notify();
    }

    fn save_envs(&mut self) {
        if let Err(e) = envs::save(&self.envs) {
            self.model.set_status(tf("Could not save the environments: {error}", &[("error", &format!("{e:#}"))]));
        }
    }

    /// 設定の「環境」のタブ。つなぐ先の一覧（押すとそこにつなぎ替える）と、足す欄
    pub(super) fn render_envs_tab(&self, cx: &mut Context<Self>) -> Div {
        // つないでいる環境の行にだけ、つながっているかを出す
        let status = || match &self.model.conn {
            Conn::Connected => (t("Connected").to_string(), pal::GREEN),
            Conn::Connecting => (t("Connecting…").to_string(), pal::MUTED),
            Conn::Disconnected(why) => (tf("Can't connect: {reason}", &[("reason", why)]), pal::ROSE),
        };
        let line = |label: String, place: String, on: bool| {
            h_flex()
                .px_4()
                .py_2p5()
                .gap_3()
                .items_center()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(div().text_sm().child(label))
                        .child(div().text_xs().text_color(c(pal::FAINT)).truncate().child(place)),
                )
                .when(on, |d| {
                    let (s, col) = status();
                    d.child(div().max_w(px(320.)).truncate().text_xs().text_color(c(col)).child(s))
                })
        };
        // 環境変数 BOTNESS_DAEMON でつないでいる間は、その接続先を先頭に出す
        let from_var =
            self.env_active.is_none().then(|| line("BOTNESS_DAEMON".into(), std::env::var("BOTNESS_DAEMON").unwrap_or_default(), true).into_any_element());
        let first_border = from_var.is_some();
        let rows = self.envs.iter().enumerate().map(|(ix, e)| {
            let on = self.env_active.as_deref() == Some(e.id.as_str());
            let (id, del) = (e.id.clone(), e.id.clone());
            let confirming = self.confirm_env_remove.as_deref() == Some(e.id.as_str());
            let row = div()
                .id(("env", ix))
                .when(!on, |d| d.cursor_pointer().hover(|s| s.bg(c(pal::HOVER))).on_click(cx.listener(move |this, _, _, cx| this.switch_env(id.clone(), cx))))
                .child(line(Self::env_label(e), e.describe(), on).when(!on && e.at != At::Local, |d| {
                    // 消すのは、つないでいない、足した環境だけ。押すと確かめる
                    if confirming {
                        d.child(button(("env-remove-confirm", ix), t("Delete"), Kind::Primary).bg(c(pal::ROSE)).on_click(cx.listener(move |this, _, _, cx| {
                            this.envs.retain(|e| e.id != del);
                            this.confirm_env_remove = None;
                            this.save_envs();
                            cx.stop_propagation();
                            cx.notify();
                        })))
                        .child(button(("env-remove-cancel", ix), t("Cancel"), Kind::Quiet).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.confirm_env_remove = None;
                                cx.stop_propagation();
                                cx.notify();
                            },
                        )))
                    } else {
                        d.child(button(("env-remove", ix), t("Delete"), Kind::Quiet).on_click(cx.listener(move |this, _, _, cx| {
                            this.confirm_env_remove = Some(del.clone());
                            cx.stop_propagation();
                            cx.notify();
                        })))
                    }
                }));
            div().when(ix > 0 || first_border, |d| d.border_t_1().border_color(c(pal::LINE))).child(row).into_any_element()
        });
        let field = |label: &'static str, input: &Entity<InputState>| {
            h_flex().gap_6().items_center().child(div().w(px(140.)).flex_none().text_sm().child(label)).child(div().flex_1().min_w_0().child(Input::new(input)))
        };
        let add = button("env-add", if self.env_pairing.is_some() { t("Pairing…") } else { t("Add and connect") }, Kind::Primary)
            .on_click(cx.listener(|this, _, window, cx| this.add_env(window, cx)));
        // WSL のディストリビューションは押すだけで足す（つないでいる環境のものは選んだ見た目にする）
        let active = self.env_active.as_ref().and_then(|id| self.envs.iter().find(|e| &e.id == id));
        let wsl = (!self.wsl_distros.is_empty()).then(|| {
            h_flex().gap_6().items_center().child(div().w(px(140.)).flex_none().text_sm().child("WSL")).child(segmented(
                self.wsl_distros.iter().enumerate().map(|(ix, d)| {
                    let on = active.is_some_and(|e| Self::covers(e, d));
                    let label = if self.wsl_adding.as_deref() == Some(d.name.as_str()) { format!("{}…", d.name) } else { d.name.clone() };
                    let d = d.clone();
                    segment(("wsl", ix), on).child(label).on_click(cx.listener(move |this, _, _, cx| this.add_wsl(d.clone(), cx))).into_any_element()
                }),
            ))
        });
        v_flex()
            .px_8()
            .pb_8()
            .gap_6()
            .child(v_flex().rounded(px(12.)).overflow_hidden().bg(c(pal::SIDEBAR)).border_1().border_color(c(pal::LINE)).children(from_var).children(rows))
            .child(
                v_flex()
                    .gap_3()
                    .child(div().text_xs().text_color(c(pal::FAINT)).child(t("Add an environment")))
                    .children(wsl)
                    .child(field(t("Name"), &self.env_name_input))
                    .child(field(t("Address"), &self.env_addr_input))
                    .child(field(t("Token"), &self.env_token_input))
                    .child(h_flex().child(div().flex_1()).child(add)),
            )
    }
}
