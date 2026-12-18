//! `Settings → Skills` および Bot スタジオ `Skills` タブ。
//! 全体共通（`~/.botness/skills/<id>/SKILL.md`）と Bot 個別（`bots/<id>/skills/<id>/SKILL.md`）の 2 階層スキル管理、
//! ホスト上の `~/.claude/skills` / `~/.codex/skills` / `~/.agents/skills` 自動検出・ワンクリック取込、
//! GFM Markdown プレビュー／インライン編集、および `@skill:<id>` メンション連携を提供する。

use super::*;
use botness_protocol::{HostSkillSummary, SkillSummary, SkillUpsert};

pub(super) struct SkillStudio {
    pub skills: Vec<SkillSummary>,
    pub host_skills: Vec<HostSkillSummary>,
    /// `(scope, slug)`
    pub selected: Option<(String, String)>,
    pub pending_select: Option<(String, String)>,
    pub creating_new: bool,
    pub preview_mode: bool,
    pub confirm_delete: Option<(String, String)>,
    pub form_error: Option<String>,
    pub edit_scope: String,
    pub edit_enabled: bool,
    pub slug_input: Entity<InputState>,
    pub content_input: Entity<InputState>,
    pub host_filter_input: Entity<InputState>,
}

struct SkillStarter {
    id: &'static str,
    title: &'static str,
    desc: &'static str,
    markdown: &'static str,
}

const STARTERS: &[SkillStarter] = &[
    SkillStarter {
        id: "code-review",
        title: "Code Review",
        desc: "Structured bug, security, and regression review checklist",
        markdown: "---\nname: code-review\ndescription: Structured bug, security, and regression review checklist\n---\n\n# Code Review\n\n1. Inspect changed files and surrounding call sites (`git diff`, tests, types).\n2. Check invariants: error handling, concurrency/locking, resource leaks, and auth/secret boundaries.\n3. Report concrete defects with file:line references and minimal fix suggestions.\n",
    },
    SkillStarter {
        id: "tdd-workflow",
        title: "TDD Workflow",
        desc: "Red-green-refactor loop with failing test first",
        markdown: "---\nname: tdd-workflow\ndescription: Red-green-refactor loop with failing test first\n---\n\n# Test-Driven Workflow\n\n1. Write or extend a minimal failing test reproducing the requirement or bug.\n2. Run the targeted test suite to confirm the expected failure.\n3. Implement the smallest clean change that makes the test pass, then refactor.\n",
    },
    SkillStarter {
        id: "custom-skill",
        title: "Blank SKILL.md",
        desc: "Empty skill template with YAML frontmatter",
        markdown: "---\nname: custom-skill\ndescription: Describe when the bot should load this skill\n---\n\n# Instructions\n\nWrite step-by-step domain rules, commands, or checklists here.\n",
    },
];

impl SkillStudio {
    pub fn new(window: &mut Window, cx: &mut Context<BotnessApp>) -> Self {
        Self {
            skills: vec![],
            host_skills: vec![],
            selected: None,
            pending_select: None,
            creating_new: false,
            preview_mode: true,
            confirm_delete: None,
            form_error: None,
            edit_scope: "global".into(),
            edit_enabled: true,
            slug_input: cx.new(|cx| InputState::new(window, cx).placeholder("code-review")),
            content_input: cx.new(|cx| {
                InputState::new(window, cx)
                    .multi_line(true)
                    .placeholder("---\nname: my-skill\ndescription: When to load this skill\n---\n\n# Instructions\n")
            }),
            host_filter_input: cx.new(|cx| InputState::new(window, cx).placeholder(t("Filter host skills…"))),
        }
    }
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

/// プレビュー用に YAML フロントマターと本文を分離する
fn split_skill_frontmatter(raw: &str) -> (Option<(String, String)>, &str) {
    if let Some(rest) = raw.strip_prefix("---\n").or_else(|| raw.strip_prefix("---\r\n")) {
        if let Some((fm, body)) = rest.split_once("\n---") {
            let mut name = String::new();
            let mut desc = String::new();
            for line in fm.lines() {
                let clean = line.trim();
                if let Some(v) = clean.strip_prefix("name:") {
                    name = v.trim().trim_matches('"').trim_matches('\'').to_string();
                } else if let Some(v) = clean.strip_prefix("description:") {
                    desc = v.trim().trim_matches('"').trim_matches('\'').to_string();
                }
            }
            let body = body.strip_prefix("\r\n").or_else(|| body.strip_prefix('\n')).unwrap_or(body);
            return (Some((name, desc)), body);
        }
    }
    (None, raw)
}

fn short_host_source(source: &str) -> &str {
    if source.contains(".claude") {
        "claude"
    } else if source.contains(".codex") {
        "codex"
    } else if source.contains(".agents") {
        "agents"
    } else if source.contains("ghq") {
        "ghq"
    } else {
        source
    }
}

impl BotnessApp {
    pub(super) fn bot_base_scope(&self, bot_id: &str) -> String {
        self.model
            .bots
            .iter()
            .find(|b| b.bot_id == bot_id)
            .and_then(|b| (!b.group.is_empty()).then(|| b.group.clone()))
            .unwrap_or_else(|| bot_id.to_string())
    }

    pub(super) fn receive_skills(
        &mut self,
        skills: Vec<SkillSummary>,
        host_skills: Vec<HostSkillSummary>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.skills.skills = skills;
        self.skills.host_skills = host_skills;

        if let Some((psc, psl)) = self.skills.pending_select.take() {
            if self.skills.skills.iter().any(|s| s.scope == psc && s.slug == psl) {
                self.skills.form_error = None;
                self.select_skill_card(&psc, &psl, window, cx);
                return;
            }
        }

        let preferred_bot = self.settings.as_deref().map(|b| self.bot_base_scope(b));
        if self.skills.skills.is_empty() && !self.skills.creating_new {
            let default_scope = preferred_bot.unwrap_or_else(|| "global".into());
            self.start_new_skill_from_starter("code-review", &default_scope, window, cx);
            return;
        }

        if !self.skills.creating_new {
            let keep = self
                .skills
                .selected
                .as_ref()
                .filter(|(sc, sl)| self.skills.skills.iter().any(|s| &s.scope == sc && &s.slug == sl))
                .cloned();
            let next = keep
                .or_else(|| {
                    preferred_bot.as_ref().and_then(|b| {
                        self.skills
                            .skills
                            .iter()
                            .find(|s| &s.scope == b || s.scope == "global")
                            .map(|s| (s.scope.clone(), s.slug.clone()))
                    })
                })
                .or_else(|| self.skills.skills.first().map(|s| (s.scope.clone(), s.slug.clone())));
            if let Some((sc, sl)) = next {
                if self.skills.selected.as_ref() != Some(&(sc.clone(), sl.clone())) {
                    self.select_skill_card(&sc, &sl, window, cx);
                }
            }
        }
    }

    pub(super) fn select_skill_card(&mut self, scope: &str, slug: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sk) = self.skills.skills.iter().find(|s| s.scope == scope && s.slug == slug).cloned() else { return };
        self.skills.creating_new = false;
        self.skills.preview_mode = !sk.content.trim().is_empty();
        self.skills.confirm_delete = None;
        self.skills.form_error = None;
        self.skills.selected = Some((sk.scope.clone(), sk.slug.clone()));
        self.skills.edit_scope = sk.scope.clone();
        self.skills.edit_enabled = sk.enabled;
        self.skills.slug_input.update(cx, |s, cx| s.set_value(sk.slug.clone(), window, cx));
        self.skills.content_input.update(cx, |s, cx| s.set_value(sk.content, window, cx));
        cx.notify();
    }

    pub(super) fn start_new_skill_from_starter(&mut self, starter_id: &str, scope: &str, window: &mut Window, cx: &mut Context<Self>) {
        let st = STARTERS.iter().find(|s| s.id == starter_id).unwrap_or(&STARTERS[0]);
        self.skills.creating_new = true;
        self.skills.preview_mode = false;
        self.skills.confirm_delete = None;
        self.skills.form_error = None;
        self.skills.edit_scope = scope.to_string();
        self.skills.edit_enabled = true;

        let mut candidate = st.id.to_string();
        let mut n = 2usize;
        while self.skills.skills.iter().any(|s| s.scope == self.skills.edit_scope && s.slug == candidate) {
            candidate = format!("{}-{n}", st.id);
            n += 1;
        }
        let md_text = st.markdown.replacen(&format!("name: {}", st.id), &format!("name: {candidate}"), 1);
        self.skills.slug_input.update(cx, |s, cx| s.set_value(candidate, window, cx));
        self.skills.content_input.update(cx, |s, cx| s.set_value(md_text, window, cx));
        cx.notify();
    }

    pub(super) fn save_current_skill(&mut self, cx: &mut Context<Self>) {
        let slug = self.skills.slug_input.read(cx).value().trim().to_string();
        if slug.is_empty() {
            let msg = t("Enter a skill ID before saving.").to_string();
            self.skills.form_error = Some(msg.clone());
            self.model.set_status(msg);
            cx.notify();
            return;
        }
        if !slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            let msg = t("Skill ID may only contain letters, digits, `-`, and `_`.").to_string();
            self.skills.form_error = Some(msg.clone());
            self.model.set_status(msg);
            cx.notify();
            return;
        }
        let content = self.skills.content_input.read(cx).value().to_string();
        let (previous_scope, previous_slug) = if self.skills.creating_new {
            (None, None)
        } else {
            self.skills.selected.clone().map_or((None, None), |(sc, sl)| (Some(sc), Some(sl)))
        };
        let scope = self.skills.edit_scope.clone();
        self.skills.form_error = None;
        self.skills.pending_select = Some((scope.clone(), slug.clone()));
        self.send(TuiToDaemon::UpsertSkill {
            spec: Box::new(SkillUpsert {
                scope,
                previous_scope,
                previous_slug,
                slug: slug.clone(),
                enabled: self.skills.edit_enabled,
                content,
            }),
        });
        self.model.set_status(tf("Saved skill `{name}`", &[("name", &slug)]));
        cx.notify();
    }

    pub(super) fn toggle_skill_card(&mut self, scope: &str, slug: &str, enabled: bool, cx: &mut Context<Self>) {
        let Some(sk) = self.skills.skills.iter().find(|s| s.scope == scope && s.slug == slug).cloned() else { return };
        if self.skills.selected.as_ref() == Some(&(scope.to_string(), slug.to_string())) && !self.skills.creating_new {
            self.skills.edit_enabled = enabled;
        }
        self.send(TuiToDaemon::UpsertSkill {
            spec: Box::new(SkillUpsert {
                scope: sk.scope.clone(),
                previous_scope: Some(sk.scope),
                previous_slug: Some(sk.slug.clone()),
                slug: sk.slug,
                enabled,
                content: sk.content,
            }),
        });
        cx.notify();
    }

    pub(super) fn render_skills_tab(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.render_skills_studio_inner(None, window, cx)
    }

    pub(super) fn render_bot_skills_studio(&self, bot: &str, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.render_skills_studio_inner(Some(bot), window, cx)
    }

    fn render_skills_studio_inner(&self, fixed_bot: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let fixed_base = fixed_bot.map(|b| self.bot_base_scope(b));
        let default_new_scope = fixed_base.clone().unwrap_or_else(|| "global".into());

        let visible_skills: Vec<&SkillSummary> = self
            .skills
            .skills
            .iter()
            .filter(|s| match fixed_base.as_deref() {
                Some(base) => s.scope == base || s.scope == "global",
                None => true,
            })
            .collect();

        let toolbar = h_flex()
            .when(fixed_bot.is_none(), |d| d.px_8())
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
                    .child(t("Reusable SKILL.md playbooks work across builtin and ACP bots via load_skill or @skill:<id> in chat.")),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap_2()
                    .items_center()
                    .child(
                        button("skills-refresh", t("Refresh"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                            this.send(TuiToDaemon::ListSkills);
                            cx.notify();
                        })),
                    )
                    .when(!self.skills.creating_new, |d| {
                        let sc = default_new_scope.clone();
                        d.child(
                            button("skills-add", t("+ New skill"), Kind::Primary).on_click(cx.listener(move |this, _, window, cx| {
                                this.start_new_skill_from_starter("custom-skill", &sc, window, cx);
                                this.skills.slug_input.update(cx, |s, cx| s.focus(window, cx));
                            })),
                        )
                    }),
            );

        let mut left_col = v_flex().w(px(248.)).flex_none().gap_2();
        left_col = left_col.child(div().px_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::MUTED)).child(t("Configured skills")));

        if visible_skills.is_empty() {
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
                    .child(t("No skills configured yet")),
            );
        } else {
            for (ix, sk) in visible_skills.iter().enumerate() {
                let selected = !self.skills.creating_new && self.skills.selected.as_ref() == Some(&(sk.scope.clone(), sk.slug.clone()));
                let dot_col = if sk.enabled { c(pal::GREEN) } else { c(pal::FAINT) };
                let scope_badge = if sk.scope == "global" { t("All bots").to_string() } else { format!("@{}", sk.scope) };
                let (sc_sel, sl_sel) = (sk.scope.clone(), sk.slug.clone());
                let (sc_tog, sl_tog) = (sk.scope.clone(), sk.slug.clone());
                let next_en = !sk.enabled;

                left_col = left_col.child(
                    v_flex()
                        .id(("skill-card", ix))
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
                                        .font_family(mono.clone())
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c(pal::TEXT))
                                        .child(sk.slug.clone()),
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
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(11.))
                                        .text_color(c(pal::FAINT))
                                        .child(if sk.description.is_empty() { sk.name.clone() } else { sk.description.clone() }),
                                )
                                .child(
                                    div()
                                        .id(("skill-toggle", ix))
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded(px(4.))
                                        .text_size(px(10.))
                                        .cursor_pointer()
                                        .bg(c(pal::BG))
                                        .text_color(if sk.enabled { c(pal::TEXT) } else { c(pal::FAINT) })
                                        .hover(|s| s.bg(c(pal::HOVER)))
                                        .child(if sk.enabled { t("On") } else { t("Off") })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.toggle_skill_card(&sc_tog, &sl_tog, next_en, cx);
                                            cx.stop_propagation();
                                        })),
                                ),
                        )
                        .on_click(cx.listener(move |this, _, window, cx| this.select_skill_card(&sc_sel, &sl_sel, window, cx))),
                );
            }
        }

        left_col = left_col.child(div().pt_2().px_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::MUTED)).child(t("Starter templates")));
        for (ix, st) in STARTERS.iter().enumerate() {
            let sid = st.id;
            let sc = default_new_scope.clone();
            left_col = left_col.child(
                v_flex()
                    .id(("skill-starter", ix))
                    .px_3()
                    .py_2()
                    .gap_0p5()
                    .rounded(px(9.))
                    .border_1()
                    .cursor_pointer()
                    .bg(c(pal::SIDEBAR))
                    .border_color(c(pal::LINE))
                    .hover(|s| s.bg(c(pal::HOVER)))
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(div().flex_1().min_w_0().truncate().text_xs().font_weight(FontWeight::MEDIUM).text_color(c(pal::TEXT)).child(t(st.title)))
                            .child(
                                div()
                                    .px_1p5()
                                    .py_0p5()
                                    .rounded(px(4.))
                                    .bg(c(pal::BG))
                                    .text_size(px(10.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c(pal::TEXT))
                                    .child(t("+ New")),
                            ),
                    )
                    .child(div().min_w_0().truncate().text_size(px(11.)).text_color(c(pal::FAINT)).child(t(st.desc)))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.start_new_skill_from_starter(sid, &sc, window, cx);
                        this.skills.slug_input.update(cx, |s, cx| s.focus(window, cx));
                    })),
            );
        }

        if !self.skills.host_skills.is_empty() {
            let import_scope = if self.skills.creating_new {
                self.skills.edit_scope.clone()
            } else {
                fixed_base.clone().unwrap_or_else(|| "global".into())
            };
            let filter_q = self.skills.host_filter_input.read(cx).value().trim().to_lowercase();
            let matching: Vec<&HostSkillSummary> = self
                .skills
                .host_skills
                .iter()
                .filter(|h| {
                    filter_q.is_empty()
                        || h.slug.to_lowercase().contains(&filter_q)
                        || h.name.to_lowercase().contains(&filter_q)
                        || h.description.to_lowercase().contains(&filter_q)
                        || h.source.to_lowercase().contains(&filter_q)
                })
                .collect();
            let total_matches = matching.len();
            const MAX_HOST_SHOWN: usize = 12;

            left_col = left_col
                .child(
                    h_flex()
                        .pt_2()
                        .px_1()
                        .items_center()
                        .child(div().flex_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::MUTED)).child(t("Import from host")))
                        .child(div().text_size(px(10.)).text_color(c(pal::FAINT)).child(self.skills.host_skills.len().to_string())),
                )
                .child(Input::new(&self.skills.host_filter_input).text_xs());

            for (ix, hs) in matching.iter().take(MAX_HOST_SHOWN).enumerate() {
                let already = self.skills.skills.iter().any(|s| s.scope == import_scope && s.slug == hs.slug);
                let src_path = hs.source_path.clone();
                let slug = hs.slug.clone();
                let sc_imp = import_scope.clone();
                let sc_open = import_scope.clone();
                let slug_open = hs.slug.clone();

                left_col = left_col.child(
                    v_flex()
                        .id(("host-skill", ix))
                        .px_3()
                        .py_2()
                        .gap_0p5()
                        .rounded(px(9.))
                        .border_1()
                        .cursor_pointer()
                        .bg(c(pal::SIDEBAR))
                        .border_color(c(pal::LINE))
                        .hover(|s| s.bg(c(pal::HOVER)))
                        .child(
                            h_flex()
                                .gap_1p5()
                                .items_center()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .font_family(mono.clone())
                                        .text_xs()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(c(pal::TEXT))
                                        .child(hs.slug.clone()),
                                )
                                .child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded(px(4.))
                                        .bg(c(pal::BG))
                                        .text_size(px(10.))
                                        .text_color(c(pal::FAINT))
                                        .child(short_host_source(&hs.source).to_string()),
                                )
                                .child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded(px(4.))
                                        .text_size(px(10.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .when(already, |d| d.bg(c(pal::GREEN).opacity(0.16)).text_color(c(pal::GREEN)).child(t("Imported")))
                                        .when(!already, |d| d.bg(c(pal::BG)).text_color(c(pal::TEXT)).child(t("+ Import"))),
                                ),
                        )
                        .when(!hs.description.is_empty(), |d| {
                            d.child(div().min_w_0().truncate().text_size(px(11.)).text_color(c(pal::FAINT)).child(hs.description.clone()))
                        })
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if already {
                                this.select_skill_card(&sc_open, &slug_open, window, cx);
                            } else {
                                this.skills.pending_select = Some((sc_imp.clone(), slug.clone()));
                                this.send(TuiToDaemon::ImportHostSkill {
                                    scope: sc_imp.clone(),
                                    source_path: src_path.clone(),
                                    slug: Some(slug.clone()),
                                });
                                this.model.set_status(tf("Imported skill `{name}`", &[("name", &slug)]));
                                cx.notify();
                            }
                        })),
                );
            }
            if total_matches > MAX_HOST_SHOWN {
                left_col = left_col.child(
                    div().px_1().text_size(px(11.)).text_color(c(pal::FAINT)).child(tf(
                        "Showing {shown} of {total} — filter above to narrow",
                        &[("shown", &MAX_HOST_SHOWN), ("total", &total_matches)],
                    )),
                );
            }
        }

        let right_col = self.render_skill_editor(&mono, fixed_base.as_deref(), window, cx);

        v_flex()
            .pb_6()
            .child(toolbar)
            .child(
                h_flex()
                    .when(fixed_bot.is_none(), |d| d.px_8())
                    .gap_4()
                    .items_start()
                    .child(left_col)
                    .child(div().flex_1().min_w_0().child(right_col)),
            )
            .into_any_element()
    }

    fn render_skill_editor(&self, mono: &SharedString, fixed_base: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let creating = self.skills.creating_new || self.skills.selected.is_none();
        let current = (!creating)
            .then(|| {
                self.skills
                    .selected
                    .as_ref()
                    .and_then(|(sc, sl)| self.skills.skills.iter().find(|s| &s.scope == sc && &s.slug == sl))
            })
            .flatten();

        let title = if creating {
            t("New skill").to_string()
        } else {
            current.map(|s| s.slug.clone()).unwrap_or_else(|| t("Skill").to_string())
        };
        let submit_label = if creating { t("Add skill") } else { t("Save changes") };
        let preview = self.skills.preview_mode;

        let mut scope_choices: Vec<(String, String)> = vec![("global".into(), t("All bots").into())];
        if let Some(base) = fixed_base {
            scope_choices.push((base.to_string(), format!("@{base}")));
        } else {
            let mut seen_bases = std::collections::BTreeSet::new();
            for b in &self.model.bots {
                let base = if b.group.is_empty() { b.bot_id.clone() } else { b.group.clone() };
                if seen_bases.insert(base.clone()) {
                    scope_choices.push((base.clone(), format!("@{base}")));
                }
            }
        }
        let scope_pills = scope_choices
            .into_iter()
            .enumerate()
            .map(|(ix, (val, label))| {
                let on = self.skills.edit_scope == val;
                div()
                    .id(("skill-scope", ix))
                    .px_2p5()
                    .py_1()
                    .rounded(px(6.))
                    .text_xs()
                    .cursor_pointer()
                    .when(on, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)).font_weight(FontWeight::MEDIUM))
                    .when(!on, |d| d.text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.skills.edit_scope = val.clone();
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect::<Vec<_>>();

        let mode_switch = h_flex()
            .p_0p5()
            .gap_0p5()
            .rounded(px(7.))
            .bg(c(pal::BG))
            .border_1()
            .border_color(c(pal::LINE))
            .child(
                div()
                    .id("skill-mode-preview")
                    .px_2()
                    .py_0p5()
                    .rounded(px(5.))
                    .text_xs()
                    .cursor_pointer()
                    .when(preview, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(!preview, |d| d.text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                    .child(t("Preview"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.skills.preview_mode = true;
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .id("skill-mode-edit")
                    .px_2()
                    .py_0p5()
                    .rounded(px(5.))
                    .text_xs()
                    .cursor_pointer()
                    .when(!preview, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(preview, |d| d.text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                    .child(t("Edit"))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.skills.preview_mode = false;
                        this.skills.content_input.update(cx, |s, cx| s.focus(window, cx));
                        cx.notify();
                    })),
            );

        let cur_slug = self.skills.slug_input.read(cx).value().trim().to_string();
        let mention_hint = (!cur_slug.is_empty()).then(|| format!("@skill:{cur_slug}"));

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
                    .flex_wrap()
                    .items_center()
                    .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::TEXT)).child(title))
                    .when_some(mention_hint, |d, mh| {
                        d.child(
                            div()
                                .px_2()
                                .py_0p5()
                                .rounded(px(5.))
                                .bg(c(pal::BG))
                                .border_1()
                                .border_color(c(pal::LINE))
                                .font_family(mono.clone())
                                .text_size(px(11.))
                                .text_color(c(pal::MUTED))
                                .child(mh),
                        )
                    })
                    .child(div().flex_1())
                    .child(mode_switch)
                    .child(
                        div()
                            .id("skill-edit-enabled")
                            .px_2p5()
                            .py_1()
                            .rounded(px(6.))
                            .text_xs()
                            .cursor_pointer()
                            .border_1()
                            .when(self.skills.edit_enabled, |d| {
                                d.bg(c(pal::GREEN).opacity(0.14)).border_color(c(pal::GREEN).opacity(0.45)).text_color(c(pal::GREEN))
                            })
                            .when(!self.skills.edit_enabled, |d| d.bg(c(pal::BG)).border_color(c(pal::LINE)).text_color(c(pal::MUTED)))
                            .child(if self.skills.edit_enabled { t("Enabled") } else { t("Disabled") })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.skills.edit_enabled = !this.skills.edit_enabled;
                                cx.notify();
                            })),
                    ),
            );

        if let Some(err) = self.skills.form_error.as_ref() {
            pane = pane.child(
                div()
                    .px_3()
                    .py_2()
                    .rounded(px(8.))
                    .bg(c(pal::ROSE).opacity(0.14))
                    .border_1()
                    .border_color(c(pal::ROSE).opacity(0.45))
                    .text_xs()
                    .text_color(c(pal::ROSE))
                    .child(err.clone()),
            );
        }

        pane = pane
            .child(field_row(
                t("Scope"),
                Some(t("Global (~/.botness/skills) applies to every bot; choosing a bot scopes or overrides it for that bot").into()),
                h_flex().flex_wrap().p_0p5().gap_0p5().rounded(px(8.)).bg(c(pal::BG)).border_1().border_color(c(pal::LINE)).children(scope_pills).into_any_element(),
            ))
            .child(field_row(
                t("Skill ID"),
                Some(t("Folder name under skills/<id>/SKILL.md — type @skill:<id> in chat or call load_skill").into()),
                Input::new(&self.skills.slug_input).font_family(mono.clone()).text_xs().into_any_element(),
            ));

        let raw_md = self.skills.content_input.read(cx).value().to_string();
        let editor_box: AnyElement = if preview {
            let (fm_meta, body_md) = split_skill_frontmatter(&raw_md);
            let preview_inner = if raw_md.trim().is_empty() {
                div().p_4().text_xs().text_color(c(pal::FAINT)).child(t("(Empty — switch to Edit to write SKILL.md)")).into_any_element()
            } else {
                v_flex()
                    .p_4()
                    .gap_3()
                    .w_full()
                    .min_w_0()
                    .when_some(fm_meta.filter(|(n, d)| !n.is_empty() || !d.is_empty()), |el, (nm, ds)| {
                        el.child(
                            v_flex()
                                .px_3()
                                .py_2()
                                .gap_0p5()
                                .rounded(px(7.))
                                .bg(c(pal::SIDEBAR))
                                .border_1()
                                .border_color(c(pal::LINE))
                                .when(!nm.is_empty(), |d| d.child(div().font_family(mono.clone()).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::TEXT)).child(nm)))
                                .when(!ds.is_empty(), |d| d.child(div().text_xs().text_color(c(pal::MUTED)).child(ds))),
                        )
                    })
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .text_color(c(pal::TEXT))
                            .child(md(format!("skill-md-preview-{}", cur_slug), body_md, window, cx)),
                    )
                    .into_any_element()
            };
            div()
                .id("skill-md-preview-scroll")
                .h(px(340.))
                .w_full()
                .rounded(px(8.))
                .bg(c(pal::BG))
                .border_1()
                .border_color(c(pal::LINE))
                .child(preview_inner)
                .overflow_y_scrollbar()
                .into_any_element()
        } else {
            div()
                .id("skill-md-edit-box")
                .h(px(340.))
                .w_full()
                .rounded(px(8.))
                .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| {
                    let k = &ev.keystroke;
                    if (k.modifiers.control || k.modifiers.platform) && k.key.eq_ignore_ascii_case("s") {
                        this.save_current_skill(cx);
                        cx.stop_propagation();
                    }
                }))
                .child(Input::new(&self.skills.content_input).font_family(mono.clone()).text_xs().h_full())
                .into_any_element()
        };

        pane = pane.child(field_row(
            "SKILL.md",
            Some(t("YAML frontmatter (`name`, `description`) followed by Markdown instructions (Ctrl+S to save)").into()),
            editor_box,
        ));

        let mut footer = h_flex().pt_2().border_t_1().border_color(c(pal::LINE)).gap_2().items_center();
        if creating {
            if !self.skills.skills.is_empty() {
                footer = footer.child(button("skill-cancel-new", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, window, cx| {
                    this.skills.creating_new = false;
                    if let Some((sc, sl)) = this.skills.selected.clone() {
                        this.select_skill_card(&sc, &sl, window, cx);
                    }
                    cx.notify();
                })));
            }
        } else if let Some(cur) = current {
            let key = (cur.scope.clone(), cur.slug.clone());
            let confirming = self.skills.confirm_delete.as_ref() == Some(&key);
            if confirming {
                let (d_sc, d_sl) = key;
                footer = footer
                    .child(button("skill-del-confirm", t("Confirm delete"), Kind::Danger).on_click(cx.listener(move |this, _, _, cx| {
                        this.skills.confirm_delete = None;
                        this.skills.selected = None;
                        this.send(TuiToDaemon::DeleteSkill { scope: d_sc.clone(), slug: d_sl.clone() });
                        cx.notify();
                    })))
                    .child(button("skill-del-cancel", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                        this.skills.confirm_delete = None;
                        cx.notify();
                    })));
            } else {
                footer = footer.child(button("skill-del-ask", t("Delete skill"), Kind::Quiet).on_click(cx.listener(move |this, _, _, cx| {
                    this.skills.confirm_delete = Some(key.clone());
                    cx.notify();
                })));
            }
        }

        footer = footer
            .child(div().flex_1())
            .child(button("skill-save", submit_label, Kind::Primary).on_click(cx.listener(|this, _, _, cx| this.save_current_skill(cx))));

        pane.child(footer).into_any_element()
    }

    pub(super) fn open_skill_draft_in_studio(&mut self, slug: String, markdown: String, scope: String, window: &mut Window, cx: &mut Context<Self>) {
        self.open_app_settings(Some(6), cx);
        self.skills.creating_new = true;
        self.skills.preview_mode = true;
        self.skills.confirm_delete = None;
        self.skills.form_error = None;
        self.skills.edit_scope = scope;
        self.skills.edit_enabled = true;
        self.skills.slug_input.update(cx, |s, cx| s.set_value(slug, window, cx));
        self.skills.content_input.update(cx, |s, cx| s.set_value(markdown, window, cx));
        cx.notify();
    }
}

/// Bot の返答内にある `SKILL.md` 形式のコードブロック（または本文）から `(slug, markdown)` を抽出する
pub(super) fn extract_skill_draft(answer: &str) -> Option<(String, String)> {
    let sanitize = |raw: &str| -> String {
        raw.trim()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c.to_ascii_lowercase() } else { '-' })
            .collect::<String>()
            .trim_matches('-')
            .to_string()
    };
    let check_candidate = |block: &str| -> Option<(String, String)> {
        let trimmed = block.trim();
        let (Some((name, _)), body) = split_skill_frontmatter(trimmed) else { return None };
        if name.is_empty() || body.trim().is_empty() {
            return None;
        }
        let slug = sanitize(&name);
        if slug.is_empty() {
            return None;
        }
        Some((slug, format!("{trimmed}\n")))
    };

    // まず ```...``` コードブロック内を探す（4 バッククォート以上にも対応）
    let mut in_fence: Option<usize> = None;
    let mut buf = String::new();
    for line in answer.lines() {
        let t = line.trim_start();
        let ticks = t.chars().take_while(|&c| c == '`').count();
        if let Some(open_ticks) = in_fence {
            if ticks >= open_ticks && t[ticks..].trim().is_empty() {
                if let Some(found) = check_candidate(&buf) {
                    return Some(found);
                }
                buf.clear();
                in_fence = None;
                continue;
            }
            buf.push_str(line);
            buf.push('\n');
        } else if ticks >= 3 {
            in_fence = Some(ticks);
            buf.clear();
        }
    }
    check_candidate(answer)
}

#[cfg(test)]
mod tests {
    use super::{extract_skill_draft, split_skill_frontmatter};

    #[test]
    fn splits_yaml_frontmatter_for_preview() {
        let (meta, body) = split_skill_frontmatter("---\nname: tdd\ndescription: \"Write tests first\"\n---\n\n# Steps\n1. Red\n");
        assert_eq!(meta, Some(("tdd".into(), "Write tests first".into())));
        assert_eq!(body, "\n# Steps\n1. Red\n");

        let reply = "Here is the distilled skill:\n\n```markdown\n---\nname: fix-flaky-test\ndescription: Reproduce and eliminate test flakiness\n---\n\n# Steps\n1. Loop 50x\n```\n";
        let (slug, md) = extract_skill_draft(reply).expect("extracts fenced SKILL.md");
        assert_eq!(slug, "fix-flaky-test");
        assert!(md.starts_with("---\nname: fix-flaky-test\n"));
    }
}
