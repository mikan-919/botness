//! T3 Code 流の統合プロバイダー管理（`Settings → Providers`）と、コンポーザーのプロバイダー横断モデルピッカー。
//! ACP コーディングエージェント（Claude Code / Codex / OpenCode / Gemini CLI / Pi / Kiro / 任意コマンド）と
//! Direct API プロバイダー（Anthropic / OpenAI互換 / Gemini / OpenRouter / ローカル推論サーバー）を 1 つの画面とピッカーに束ねる。

use super::*;
use botness_protocol::{ProviderSummary, ProviderUpsert};

pub(super) struct ProviderStudio {
    pub items: Vec<ProviderSummary>,
    pub probed_bot_id: Option<String>,
    pub probing: bool,
    pub selected: Option<String>,
    pub creating_new: bool,
    pub preset_ix: usize,
    pub confirm_delete: Option<String>,
    /// `"acp"` | `"openai_compat"` | `"anthropic"` | `"gemini"`
    pub edit_kind: String,
    pub edit_driver: String,
    pub edit_enabled: bool,
    pub edit_make_default: bool,
    pub id_input: Entity<InputState>,
    pub display_name_input: Entity<InputState>,
    pub base_url_input: Entity<InputState>,
    pub key_env_input: Entity<InputState>,
    pub key_val_input: Entity<InputState>,
    pub binary_input: Entity<InputState>,
    pub args_input: Entity<InputState>,
    pub env_input: Entity<InputState>,
    pub models_input: Entity<InputState>,
}

pub(super) struct ProviderTemplate {
    pub label: &'static str,
    pub suggested_id: &'static str,
    pub display_name: &'static str,
    pub kind: &'static str,
    pub driver: &'static str,
    pub base_url: &'static str,
    pub key_env: &'static str,
    pub env_lines: &'static str,
    pub models: &'static str,
}

pub(super) const PROVIDER_TEMPLATES: &[ProviderTemplate] = &[
    ProviderTemplate {
        label: "Claude Code (Account / Router)",
        suggested_id: "claude-alt",
        display_name: "Claude Code (Alt)",
        kind: "acp",
        driver: "claude",
        base_url: "",
        key_env: "ANTHROPIC_AUTH_TOKEN",
        env_lines: "CLAUDE_CONFIG_DIR=/workspace/.botness-home/.claude_alt",
        models: "default, opus, sonnet, fable, claude-opus-5-5, claude-sonnet-5-5",
    },
    ProviderTemplate {
        label: "Codex (Account / Router)",
        suggested_id: "codex-alt",
        display_name: "Codex (Alt)",
        kind: "acp",
        driver: "codex",
        base_url: "",
        key_env: "OPENAI_API_KEY",
        env_lines: "CODEX_HOME=/workspace/.botness-home/.codex_alt",
        models: "default, gpt-6.3-astra, gpt-6.2-sol, gpt-6-luna",
    },
    ProviderTemplate {
        label: "Local ACP command",
        suggested_id: "custom-acp",
        display_name: "Custom ACP Agent",
        kind: "acp",
        driver: "custom",
        base_url: "",
        key_env: "",
        env_lines: "",
        models: "default",
    },
    ProviderTemplate {
        label: "OpenRouter API",
        suggested_id: "openrouter",
        display_name: "OpenRouter",
        kind: "openai_compat",
        driver: "",
        base_url: "https://openrouter.ai/api/v1",
        key_env: "OPENROUTER_API_KEY",
        env_lines: "",
        models: "anthropic/claude-sonnet-5-5, openai/gpt-6.3-astra, google/gemini-4-neon, deepseek/deepseek-v4.1-flash",
    },
    ProviderTemplate {
        label: "Anthropic API",
        suggested_id: "anthropic",
        display_name: "Anthropic API",
        kind: "anthropic",
        driver: "",
        base_url: "",
        key_env: "ANTHROPIC_API_KEY",
        env_lines: "",
        models: "claude-sonnet-5-5, claude-opus-5-5, claude-fable-5-2, claude-haiku-5-5",
    },
    ProviderTemplate {
        label: "OpenAI API",
        suggested_id: "openai",
        display_name: "OpenAI API",
        kind: "openai_compat",
        driver: "",
        base_url: "",
        key_env: "OPENAI_API_KEY",
        env_lines: "",
        models: "gpt-6.3-astra, gpt-6.2-sol, gpt-6.1-terra, gpt-6-luna",
    },
    ProviderTemplate {
        label: "Gemini API",
        suggested_id: "gemini",
        display_name: "Gemini API",
        kind: "gemini",
        driver: "",
        base_url: "",
        key_env: "GEMINI_API_KEY",
        env_lines: "",
        models: "gemini-4-carbon, gemini-4-neon, gemini-4-hydrogen, gemini-3.8-flash",
    },
    ProviderTemplate {
        label: "xAI (Grok) API",
        suggested_id: "xai",
        display_name: "xAI (Grok)",
        kind: "openai_compat",
        driver: "",
        base_url: "https://api.x.ai/v1",
        key_env: "XAI_API_KEY",
        env_lines: "",
        models: "grok-4.7, grok-4.6",
    },
    ProviderTemplate {
        label: "Local OpenAI-compatible",
        suggested_id: "local-llm",
        display_name: "Local LLM",
        kind: "openai_compat",
        driver: "",
        base_url: "http://127.0.0.1:8080/v1",
        key_env: "LOCAL_LLM_API_KEY",
        env_lines: "",
        models: "",
    },
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PickerChoice {
    pub provider_id: String,
    pub provider_label: String,
    pub provider_status: String,
    pub is_acp: bool,
    pub harness: Option<String>,
    pub api_provider: Option<String>,
    pub model_id: String,
    pub display_model: String,
    pub is_active: bool,
}

pub(super) fn parse_list_items(raw: &str) -> Vec<String> {
    raw.split([',', '\n']).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}

pub(super) fn parse_args_items(raw: &str) -> Vec<String> {
    raw.split_whitespace().map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}

pub(super) fn parse_env_lines(raw: &str) -> Vec<(String, String)> {
    raw.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .filter(|(k, _)| !k.is_empty())
        .collect()
}

fn status_badge_meta(status: &str) -> (Hsla, &'static str) {
    match status {
        "ready" => (c(pal::GREEN), "Ready"),
        "needs_auth" => (c(pal::AMBER), "Needs auth"),
        "not_installed" => (c(pal::FAINT), "Not installed"),
        _ => (c(pal::FAINT), "Disabled"),
    }
}

fn kind_subtitle(p: &ProviderSummary) -> String {
    if p.kind == "acp" {
        match p.driver.as_str() {
            "claude" => "ACP · Anthropic".into(),
            "codex" => "ACP · OpenAI".into(),
            "opencode" => "ACP · OpenCode".into(),
            "gemini" => "ACP · Google".into(),
            "pi" => "ACP · Pi".into(),
            "kiro" => "ACP · Kiro".into(),
            _ => "ACP · Local command".into(),
        }
    } else {
        match p.kind.as_str() {
            "anthropic" => "API · Anthropic".into(),
            "gemini" => "API · Gemini".into(),
            _ => match p.base_url.as_deref() {
                Some(u) => format!("API · {}", u.trim_start_matches("https://").trim_start_matches("http://")),
                None => "API · OpenAI".into(),
            },
        }
    }
}

impl ProviderStudio {
    pub fn new(window: &mut Window, cx: &mut Context<BotnessApp>) -> Self {
        Self {
            items: vec![],
            probed_bot_id: None,
            probing: false,
            selected: None,
            creating_new: false,
            preset_ix: 0,
            confirm_delete: None,
            edit_kind: "acp".into(),
            edit_driver: "claude".into(),
            edit_enabled: true,
            edit_make_default: false,
            id_input: cx.new(|cx| InputState::new(window, cx).placeholder("provider-id (a-z 0-9 _ -)")),
            display_name_input: cx.new(|cx| InputState::new(window, cx).placeholder("Claude Work / OpenRouter / Local Qwenling")),
            base_url_input: cx.new(|cx| InputState::new(window, cx).placeholder("https://openrouter.ai/api/v1")),
            key_env_input: cx.new(|cx| InputState::new(window, cx).placeholder("OPENAI_API_KEY")),
            key_val_input: cx.new(|cx| InputState::new(window, cx).masked(true).placeholder(t("Paste API key or token to save in .env"))),
            binary_input: cx.new(|cx| InputState::new(window, cx).placeholder(t("Leave empty to use default CLI / adapter on PATH"))),
            args_input: cx.new(|cx| InputState::new(window, cx).placeholder("--no-chrome")),
            env_input: cx.new(|cx| InputState::new(window, cx).multi_line(true).placeholder("CLAUDE_CONFIG_DIR=/workspace/.botness-home/.claude_work")),
            models_input: cx.new(|cx| InputState::new(window, cx).multi_line(true).placeholder("claude-opus-5-5, gpt-6.3-astra, gemini-4-neon")),
        }
    }
}

impl BotnessApp {
    pub(super) fn receive_providers(&mut self, providers: Vec<ProviderSummary>, probed_bot_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.providers.probing = false;
        self.providers.probed_bot_id = probed_bot_id;
        self.providers.items = providers;
        if !self.providers.creating_new {
            let keep = self.providers.selected.as_ref().filter(|id| self.providers.items.iter().any(|p| &p.id == *id)).cloned();
            let next = keep.or_else(|| self.providers.items.iter().find(|p| p.is_default).or_else(|| self.providers.items.first()).map(|p| p.id.clone()));
            if let Some(id) = next {
                if self.providers.selected.as_deref() != Some(id.as_str()) {
                    self.select_provider_card(&id, window, cx);
                } else {
                    // 秘匿入力欄をクリアしつつ最新状態を反映
                    self.providers.key_val_input.update(cx, |s, cx| s.set_value("", window, cx));
                }
            }
        }
    }

    pub(super) fn select_provider_card(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = self.providers.items.iter().find(|p| p.id == id).cloned() else { return };
        self.providers.creating_new = false;
        self.providers.confirm_delete = None;
        self.providers.selected = Some(p.id.clone());
        self.providers.edit_kind = p.kind.clone();
        self.providers.edit_driver = if p.driver.is_empty() { "claude".into() } else { p.driver.clone() };
        self.providers.edit_enabled = p.enabled;
        self.providers.edit_make_default = false;
        self.providers.id_input.update(cx, |s, cx| s.set_value(p.id.clone(), window, cx));
        self.providers.display_name_input.update(cx, |s, cx| s.set_value(p.display_name.clone(), window, cx));
        self.providers.base_url_input.update(cx, |s, cx| s.set_value(p.base_url.unwrap_or_default(), window, cx));
        let key_env = p.api_key_env.or_else(|| p.secret_envs.first().map(|(k, _)| k.clone())).unwrap_or_default();
        self.providers.key_env_input.update(cx, |s, cx| s.set_value(key_env, window, cx));
        self.providers.key_val_input.update(cx, |s, cx| s.set_value("", window, cx));
        self.providers.binary_input.update(cx, |s, cx| s.set_value(p.binary_path.unwrap_or_default(), window, cx));
        self.providers.args_input.update(cx, |s, cx| s.set_value(p.args.join(" "), window, cx));
        let env_str = p.env.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("\n");
        self.providers.env_input.update(cx, |s, cx| s.set_value(env_str, window, cx));
        self.providers.models_input.update(cx, |s, cx| s.set_value(p.custom_models.join(", "), window, cx));
        cx.notify();
    }

    pub(super) fn start_new_provider(&mut self, preset_ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let ix = preset_ix.min(PROVIDER_TEMPLATES.len().saturating_sub(1));
        let tpl = &PROVIDER_TEMPLATES[ix];
        self.providers.creating_new = true;
        self.providers.preset_ix = ix;
        self.providers.confirm_delete = None;
        self.providers.edit_kind = tpl.kind.into();
        self.providers.edit_driver = if tpl.driver.is_empty() { "custom".into() } else { tpl.driver.into() };
        self.providers.edit_enabled = true;
        self.providers.edit_make_default = false;
        let mut candidate = tpl.suggested_id.to_string();
        let mut n = 2usize;
        while self.providers.items.iter().any(|p| p.id == candidate) {
            candidate = format!("{}-{n}", tpl.suggested_id);
            n += 1;
        }
        self.providers.id_input.update(cx, |s, cx| s.set_value(candidate, window, cx));
        self.providers.display_name_input.update(cx, |s, cx| s.set_value(tpl.display_name, window, cx));
        self.providers.base_url_input.update(cx, |s, cx| s.set_value(tpl.base_url, window, cx));
        self.providers.key_env_input.update(cx, |s, cx| s.set_value(tpl.key_env, window, cx));
        self.providers.key_val_input.update(cx, |s, cx| s.set_value("", window, cx));
        self.providers.binary_input.update(cx, |s, cx| s.set_value("", window, cx));
        self.providers.args_input.update(cx, |s, cx| s.set_value("", window, cx));
        self.providers.env_input.update(cx, |s, cx| s.set_value(tpl.env_lines, window, cx));
        self.providers.models_input.update(cx, |s, cx| s.set_value(tpl.models, window, cx));
        cx.notify();
    }

    pub(super) fn quick_toggle_provider(&mut self, id: &str, enabled: bool, cx: &mut Context<Self>) {
        let Some(p) = self.providers.items.iter().find(|p| p.id == id).cloned() else { return };
        if self.providers.selected.as_deref() == Some(id) && !self.providers.creating_new {
            self.providers.edit_enabled = enabled;
        }
        let upsert = ProviderUpsert {
            id: p.id,
            display_name: Some(p.display_name),
            kind: p.kind,
            driver: (!p.driver.is_empty()).then_some(p.driver),
            enabled,
            make_default: false,
            default_model: None,
            base_url: p.base_url,
            api_key_env: p.api_key_env,
            api_key_value: None,
            binary_path: p.binary_path,
            args: p.args,
            env: p.env,
            secret_env_names: p.secret_envs.into_iter().map(|(k, _)| k).collect(),
            secret_values: vec![],
            custom_models: p.custom_models,
        };
        let probe_bot_id = self.providers.probed_bot_id.clone().or_else(|| self.model.selected.clone());
        self.send(TuiToDaemon::SaveProvider { provider: Box::new(upsert), probe_bot_id });
        cx.notify();
    }

    pub(super) fn save_current_provider(&mut self, force_default: bool, cx: &mut Context<Self>) {
        let id = if self.providers.creating_new {
            self.providers.id_input.read(cx).value().trim().to_string()
        } else {
            self.providers.selected.clone().unwrap_or_default()
        };
        if id.is_empty() {
            self.model.set_status(t("Enter a provider id").into());
            cx.notify();
            return;
        }
        let display_name = Some(self.providers.display_name_input.read(cx).value().trim().to_string()).filter(|s| !s.is_empty());
        let base_url = Some(self.providers.base_url_input.read(cx).value().trim().to_string()).filter(|s| !s.is_empty());
        let key_env = Some(self.providers.key_env_input.read(cx).value().trim().to_string()).filter(|s| !s.is_empty());
        let key_val = Some(self.providers.key_val_input.read(cx).value().trim().to_string()).filter(|s| !s.is_empty());
        let binary_path = Some(self.providers.binary_input.read(cx).value().trim().to_string()).filter(|s| !s.is_empty());
        let args = parse_args_items(&self.providers.args_input.read(cx).value());
        let env = parse_env_lines(&self.providers.env_input.read(cx).value());
        let custom_models = parse_list_items(&self.providers.models_input.read(cx).value());

        let mut secret_env_names: Vec<String> =
            self.providers.items.iter().find(|p| p.id == id).map(|p| p.secret_envs.iter().map(|(k, _)| k.clone()).collect()).unwrap_or_default();
        let mut secret_values = Vec::new();
        if self.providers.edit_kind == "acp" {
            if let Some(k) = &key_env {
                if !secret_env_names.contains(k) {
                    secret_env_names.push(k.clone());
                }
                if let Some(v) = &key_val {
                    secret_values.push((k.clone(), v.clone()));
                }
            }
        }

        let default_model =
            custom_models.first().cloned().or_else(|| self.providers.items.iter().find(|p| p.id == id).and_then(|p| p.cached_models.first().cloned()));

        let upsert = ProviderUpsert {
            id: id.clone(),
            display_name,
            kind: self.providers.edit_kind.clone(),
            driver: (self.providers.edit_kind == "acp").then(|| self.providers.edit_driver.clone()),
            enabled: self.providers.edit_enabled,
            make_default: force_default || self.providers.edit_make_default,
            default_model,
            base_url,
            api_key_env: key_env,
            api_key_value: (self.providers.edit_kind != "acp").then_some(key_val).flatten(),
            binary_path,
            args,
            env,
            secret_env_names,
            secret_values,
            custom_models,
        };
        let probe_bot_id = self.providers.probed_bot_id.clone().or_else(|| self.model.selected.clone());
        self.saving = true;
        self.providers.creating_new = false;
        self.providers.selected = Some(id);
        self.send(TuiToDaemon::SaveProvider { provider: Box::new(upsert), probe_bot_id });
        cx.notify();
    }

    /// ACP エージェントのログインコマンドを対象 Bot の内蔵ターミナルで起動する（T3 Code の Terminal sign-in）
    pub(super) fn run_provider_terminal_login(&mut self, login_cmd: String, extra_env: Vec<(String, String)>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bot_id) = self.providers.probed_bot_id.clone().or_else(|| self.model.selected.clone()) else {
            return;
        };
        self.app_settings = false;
        self.select_bot(bot_id.clone(), window, cx);
        let tid = if let Some((existing_id, focus)) = self.cur_term(&bot_id).map(|t| (t.id.clone(), t.focus.clone())) {
            self.term_shown.insert(bot_id.clone());
            window.focus(&focus);
            existing_id
        } else {
            self.spawn_bot_term(bot_id.clone(), true, window, cx)
        };
        let mut env_prefix = String::new();
        for (k, v) in extra_env {
            if !k.is_empty() && !v.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                let escaped = v.replace('\'', "'\\''");
                env_prefix.push_str(&format!("{k}='{escaped}' "));
            }
        }
        let full_cmd = if env_prefix.is_empty() { format!("{login_cmd}\r") } else { format!("{env_prefix}{login_cmd}\r") };
        let cmd_tx = self.cmd.clone();
        cx.spawn(async move |_, cx| {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            use base64::Engine as _;
            let data = base64::engine::general_purpose::STANDARD.encode(full_cmd.as_bytes());
            let _ = cmd_tx.send(TuiToDaemon::TermInput { term_id: tid, data });
        })
        .detach();
        self.model.set_status(tf("Started provider sign-in in @{bot}'s terminal", &[("bot", &bot_id)]));
        cx.notify();
    }

    /// 選択中の Bot にこのプロバイダーを即座に適用する
    pub(super) fn use_provider_on_selected_bot(&mut self, provider_id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bot_id) = self.model.selected.clone() else { return };
        let Some(p) = self.providers.items.iter().find(|p| p.id == provider_id).cloned() else { return };
        let (harness, api_prov, model) = if p.kind == "acp" {
            let m = p.custom_models.first().cloned().unwrap_or_else(|| "default".into());
            (Some(format!("acp:{}", p.id)), None, m)
        } else {
            let m = p.custom_models.first().or_else(|| p.cached_models.first()).cloned().unwrap_or_else(|| "gpt-6.3-astra".into());
            (Some("builtin".into()), Some(p.id.clone()), m)
        };
        self.apply_provider_model_choice(bot_id, harness, api_prov, model, p.display_name, window, cx);
    }

    /// コンポーザーピッカーのグループ化選択肢を組み立てる（現在の Bot のプロバイダーが先頭、続けて他の有効な全プロバイダー）
    pub(super) fn build_picker_choices(&self, cx: &App) -> Vec<PickerChoice> {
        let query = self.model_picker_input.read(cx).value().trim().to_lowercase();
        let Some(bot) = self.model.selected_bot() else { return vec![] };
        let cur_acp_id = bot.harness.strip_prefix("acp:").map(str::trim);
        let cur_prov_id = cur_acp_id.unwrap_or(bot.provider_name.as_str());
        let cur_model = if cur_acp_id.is_some() && bot.model_id.is_empty() { "default" } else { bot.model_id.as_str() };

        let live_fetched: &[String] = match &self.picker_models {
            Some((_, Some(Ok(list)))) => list.as_slice(),
            _ => &[],
        };

        let mut ordered_providers: Vec<&ProviderSummary> = self.providers.items.iter().filter(|p| p.enabled || p.id == cur_prov_id).collect();
        ordered_providers.sort_by_key(|p| {
            if p.id == cur_prov_id {
                0
            } else if p.kind == "acp" {
                1
            } else {
                2
            }
        });

        let mut choices = Vec::new();

        if ordered_providers.is_empty() {
            // まだ `Providers` イベントが届く前のフォールバック
            let is_acp = cur_acp_id.is_some();
            let list = super::pick_models(cur_model, if is_acp { &[] } else { &self.recent_models }, live_fetched, &query);
            for m in list {
                choices.push(PickerChoice {
                    provider_id: cur_prov_id.to_string(),
                    provider_label: bot.provider_display(),
                    provider_status: "ready".into(),
                    is_acp,
                    harness: Some(bot.harness.clone()),
                    api_provider: (!is_acp && !bot.provider_name.is_empty()).then(|| bot.provider_name.clone()),
                    display_model: if is_acp && m == "default" { t("Default (Agent choice)").into() } else { m.clone() },
                    is_active: m == cur_model,
                    model_id: m,
                });
            }
            return choices;
        }

        for p in ordered_providers {
            let is_cur_prov = p.id == cur_prov_id || (cur_acp_id == Some("gemini") && p.id == "gemini-cli");
            let is_acp = p.kind == "acp";
            let mut models: Vec<String> = Vec::new();
            let mut push_m = |s: &str| {
                let s = s.trim();
                if !s.is_empty() && !models.iter().any(|x| x == s) {
                    models.push(s.to_string());
                }
            };
            if is_cur_prov {
                push_m(cur_model);
            }
            for m in &p.custom_models {
                push_m(m);
            }
            if is_cur_prov {
                if !is_acp {
                    for rm in &self.recent_models {
                        if let Some((rp, rmod)) = rm.split_once('/') {
                            if rp == p.id {
                                push_m(rmod);
                            } else if !self.providers.items.iter().any(|op| op.id == rp) {
                                push_m(rm);
                            }
                        } else {
                            push_m(rm);
                        }
                    }
                }
                for m in live_fetched {
                    push_m(m);
                }
            }
            for m in &p.cached_models {
                push_m(m);
            }
            if is_acp && models.is_empty() {
                models.push("default".to_string());
            }

            let limit = if query.is_empty() {
                if is_cur_prov {
                    300
                } else {
                    80
                }
            } else {
                300
            };
            let mut count_for_p = 0usize;
            for m in models {
                let disp = if is_acp && m == "default" { t("Default (Agent choice)").to_string() } else { m.clone() };
                let hay = format!("{} {} {} {}", p.id, p.display_name, m, disp).to_lowercase();
                if !query.is_empty() && !query.split_whitespace().all(|w| hay.contains(w)) {
                    continue;
                }
                choices.push(PickerChoice {
                    provider_id: p.id.clone(),
                    provider_label: p.display_name.clone(),
                    provider_status: p.status.clone(),
                    is_acp,
                    harness: Some(if is_acp { format!("acp:{}", p.id) } else { "builtin".into() }),
                    api_provider: (!is_acp).then(|| p.id.clone()),
                    is_active: is_cur_prov && m == cur_model,
                    model_id: m,
                    display_model: disp,
                });
                count_for_p += 1;
                if count_for_p >= limit {
                    break;
                }
            }
        }
        choices
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn apply_provider_model_choice(
        &mut self,
        bot_id: String,
        harness: Option<String>,
        api_provider: Option<String>,
        model_id: String,
        provider_label: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let is_acp = harness.as_deref().is_some_and(|h| h.starts_with("acp:"));
        self.send(TuiToDaemon::SetBotModel { bot_id: bot_id.clone(), harness, provider: api_provider.clone(), model_id: model_id.clone() });
        self.model_picker_open = false;
        if !is_acp {
            let spec = match &api_provider {
                Some(p) => format!("{p}/{model_id}"),
                None => model_id.clone(),
            };
            self.recent_models.retain(|m| *m != spec);
            self.recent_models.insert(0, spec);
            self.recent_models.truncate(5);
            if let Ok(j) = serde_json::to_string(&self.recent_models) {
                let _ = botness_client::save_setting("recent_models", &j);
            }
        }
        let shown = if is_acp && (model_id.is_empty() || model_id == "default") { provider_label } else { format!("{provider_label} · {model_id}") };
        self.model.set_status(tf("Switching {bot} to {model}…", &[("bot", &bot_id), ("model", &shown)]));
        self.prompt.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    /// `Settings → Providers` タブ本体を描画する
    pub(super) fn render_providers_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let probed_bot = self.providers.probed_bot_id.clone().or_else(|| self.model.selected.clone());

        // 上部バー: チェック対象コンテナ切替 + Refresh + Add provider
        let bot_pills = self.model.bots.iter().take(6).enumerate().map(|(ix, b)| {
            let on = probed_bot.as_deref() == Some(b.bot_id.as_str());
            let bid = b.bot_id.clone();
            h_flex()
                .id(("prov-probe-bot", ix))
                .h(px(24.))
                .px_2()
                .gap_1()
                .items_center()
                .rounded(px(6.))
                .text_xs()
                .cursor_pointer()
                .when(on, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                .when(!on, |d| d.text_color(c(pal::FAINT)).hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT))))
                .child(div().size(px(6.)).rounded_full().bg(if matches!(b.status, BotStatus::Running | BotStatus::Idle | BotStatus::WaitingItem) {
                    c(pal::GREEN)
                } else {
                    c(pal::FAINT)
                }))
                .child(format!("@{}", b.bot_id))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.providers.probing = true;
                    this.providers.probed_bot_id = Some(bid.clone());
                    this.send(TuiToDaemon::GetProviders { probe_bot_id: Some(bid.clone()), refresh_probe: true });
                    cx.notify();
                }))
        });

        let probe_for_refresh = probed_bot.clone();
        let toolbar = h_flex()
            .px_8()
            .pb_3()
            .gap_2()
            .flex_wrap()
            .items_center()
            .child(div().text_xs().text_color(c(pal::FAINT)).child(t("Environment:")))
            .children(bot_pills)
            .child(div().flex_1())
            .child(button("prov-refresh", if self.providers.probing { t("Checking…") } else { t("Refresh") }, Kind::Quiet).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.providers.probing = true;
                    this.send(TuiToDaemon::GetProviders { probe_bot_id: probe_for_refresh.clone(), refresh_probe: true });
                    cx.notify();
                },
            )))
            .child(button("prov-add", t("+ Add provider"), Kind::Primary).on_click(cx.listener(|this, _, window, cx| {
                this.start_new_provider(0, window, cx);
            })));

        // 左カラム: ACP Agents / Direct API の 2 セクションカードリスト
        let render_card = |ix: usize, p: &ProviderSummary, cx: &mut Context<Self>| -> AnyElement {
            let selected = !self.providers.creating_new && self.providers.selected.as_deref() == Some(p.id.as_str());
            let (dot_col, status_short) = status_badge_meta(&p.status);
            let pid_sel = p.id.clone();
            let pid_tog = p.id.clone();
            let next_en = !p.enabled;
            v_flex()
                .id(("prov-card", ix))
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
                                .child(p.display_name.clone()),
                        )
                        .when(p.is_default, |d| {
                            d.child(div().px_1p5().py_0p5().rounded(px(4.)).bg(c(pal::BG)).text_size(px(10.)).text_color(c(pal::TEXT)).child(t("Default")))
                        })
                        .child(
                            div()
                                .id(("prov-en-tog", ix))
                                .px_2()
                                .py_0p5()
                                .rounded(px(5.))
                                .text_size(px(11.))
                                .when(p.enabled, |d| d.bg(c(pal::ADD_BG)).text_color(c(pal::GREEN)))
                                .when(!p.enabled, |d| d.bg(c(pal::BG)).text_color(c(pal::FAINT)).hover(|s| s.text_color(c(pal::TEXT))))
                                .child(if p.enabled { t("On") } else { t("Off") })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.quick_toggle_provider(&pid_tog, next_en, cx);
                                    cx.stop_propagation();
                                })),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .text_xs()
                        .child(div().flex_1().min_w_0().truncate().font_family(mono.clone()).text_color(c(pal::FAINT)).child(kind_subtitle(p)))
                        .child(div().flex_none().text_color(dot_col).child(t(status_short))),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.select_provider_card(&pid_sel, window, cx);
                }))
                .into_any_element()
        };

        let mut left_col = v_flex().w(px(300.)).flex_none().gap_2();
        let acp_cards: Vec<(usize, &ProviderSummary)> = self.providers.items.iter().enumerate().filter(|(_, p)| p.kind == "acp").collect();
        let api_cards: Vec<(usize, &ProviderSummary)> = self.providers.items.iter().enumerate().filter(|(_, p)| p.kind != "acp").collect();

        if !acp_cards.is_empty() {
            left_col = left_col.child(div().px_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::MUTED)).child(t("Coding agents (ACP)")));
            for (ix, p) in acp_cards {
                left_col = left_col.child(render_card(ix, p, cx));
            }
        }
        if !api_cards.is_empty() {
            left_col =
                left_col.child(div().pt_2().px_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(c(pal::MUTED)).child(t("Direct API providers")));
            for (ix, p) in api_cards {
                left_col = left_col.child(render_card(ix, p, cx));
            }
        }

        let right_col = self.render_provider_inspector(cx);

        v_flex()
            .pb_8()
            .gap_2()
            .child(toolbar)
            .child(h_flex().px_8().gap_5().items_start().child(left_col).child(div().flex_1().min_w_0().child(right_col)))
            .into_any_element()
    }

    fn render_provider_inspector(&self, cx: &mut Context<Self>) -> AnyElement {
        let mono = cx.theme().mono_font_family.clone();
        let creating = self.providers.creating_new;
        let current = (!creating).then(|| self.providers.selected.as_ref().and_then(|id| self.providers.items.iter().find(|p| &p.id == id))).flatten();

        if !creating && current.is_none() {
            return div()
                .p_6()
                .rounded(px(12.))
                .bg(c(pal::SIDEBAR))
                .border_1()
                .border_color(c(pal::LINE))
                .text_sm()
                .text_color(c(pal::MUTED))
                .child(t("Select a provider on the left, or click + Add provider."))
                .into_any_element();
        }

        let is_acp = self.providers.edit_kind == "acp";
        let field_row = |label: &'static str, hint: Option<SharedString>, control: AnyElement| -> Div {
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
        };

        let mut pane = v_flex().p_5().gap_4().rounded(px(12.)).bg(c(pal::SIDEBAR)).border_1().border_color(c(pal::LINE));

        if creating {
            let tpl_pills = PROVIDER_TEMPLATES.iter().enumerate().map(|(ix, tpl)| {
                let on = self.providers.preset_ix == ix;
                div()
                    .id(("prov-tpl", ix))
                    .px_2p5()
                    .py_1()
                    .rounded(px(6.))
                    .text_xs()
                    .cursor_pointer()
                    .border_1()
                    .when(on, |d| d.bg(c(pal::SURFACE)).border_color(c(pal::FAINT)).text_color(c(pal::TEXT)))
                    .when(!on, |d| d.bg(c(pal::BG)).border_color(c(pal::LINE)).text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                    .child(t(tpl.label))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.start_new_provider(ix, window, cx);
                    }))
            });
            pane = pane
                .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child(t("Add provider")))
                .child(h_flex().flex_wrap().gap_1p5().children(tpl_pills))
                .child(field_row(
                    t("Instance ID"),
                    Some(t("Used in config.toml [providers.<id>] and acp:<id>").into()),
                    Input::new(&self.providers.id_input).font_family(mono.clone()).text_xs().into_any_element(),
                ));
        } else if let Some(p) = current {
            let (dot_col, _) = status_badge_meta(&p.status);
            let use_id = p.id.clone();
            let login_action = p.login_cmd.clone().map(|lcmd| {
                let env_cl = p.env.clone();
                button("prov-term-login", t("Sign in in terminal"), Kind::Primary).on_click(cx.listener(move |this, _, window, cx| {
                    this.run_provider_terminal_login(lcmd.clone(), env_cl.clone(), window, cx);
                }))
            });

            pane = pane.child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                h_flex().gap_2().items_center().child(div().text_base().font_weight(FontWeight::SEMIBOLD).child(p.display_name.clone())).child(
                                    div().font_family(mono.clone()).text_xs().text_color(c(pal::FAINT)).child(if p.kind == "acp" {
                                        format!("acp:{}", p.id)
                                    } else {
                                        format!("[providers.{}]", p.id)
                                    }),
                                ),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .text_xs()
                                    .child(div().size(px(7.)).rounded_full().bg(dot_col))
                                    .child(div().text_color(c(pal::MUTED)).child(p.status_detail.clone())),
                            ),
                    )
                    .when(self.model.selected.is_some(), |d| {
                        d.child(button("prov-use-on-bot", t("Use on current bot"), Kind::Quiet).on_click(cx.listener(move |this, _, window, cx| {
                            this.use_provider_on_selected_bot(&use_id, window, cx);
                        })))
                    })
                    .when(!p.is_default, |d| {
                        d.child(button("prov-make-def", t("Set as default"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                            this.save_current_provider(true, cx);
                        })))
                    })
                    .children(login_action),
            );
        }

        pane = pane.child(field_row(t("Display name"), None, Input::new(&self.providers.display_name_input).text_xs().into_any_element()));

        if is_acp {
            let drivers = [
                ("claude", "Claude Code"),
                ("codex", "Codex"),
                ("opencode", "OpenCode"),
                ("gemini", "Gemini CLI"),
                ("pi", "Pi"),
                ("kiro", "Kiro"),
                ("custom", "Custom command"),
            ];
            let driver_pills = drivers.into_iter().enumerate().map(|(ix, (drv, label))| {
                let on = self.providers.edit_driver == drv;
                div()
                    .id(("prov-drv", ix))
                    .px_2p5()
                    .py_1()
                    .rounded(px(6.))
                    .text_xs()
                    .cursor_pointer()
                    .when(on, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(!on, |d| d.bg(c(pal::BG)).text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                    .child(label)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.providers.edit_driver = drv.into();
                        cx.notify();
                    }))
            });

            let env_snippets: &[(&str, &str)] = &[
                ("+ CLAUDE_CONFIG_DIR", "CLAUDE_CONFIG_DIR=/workspace/.botness-home/.claude_alt"),
                ("+ CODEX_HOME", "CODEX_HOME=/workspace/.botness-home/.codex_alt"),
                ("+ OpenRouter (Claude)", "ANTHROPIC_BASE_URL=https://openrouter.ai/api\nANTHROPIC_API_KEY="),
                ("+ Todo Tools", "CLAUDE_CODE_ENABLE_TODO_TOOLS=1"),
            ];
            let snippet_chips = env_snippets.iter().enumerate().map(|(ix, (lbl, line))| {
                let add_line = (*line).to_string();
                div()
                    .id(("prov-env-chip", ix))
                    .px_2()
                    .py_0p5()
                    .rounded(px(5.))
                    .bg(c(pal::BG))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .font_family(mono.clone())
                    .text_size(px(11.))
                    .text_color(c(pal::MUTED))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal::HOVER)).text_color(c(pal::TEXT)))
                    .child(*lbl)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let cur = this.providers.env_input.read(cx).value().trim().to_string();
                        let next = if cur.is_empty() { add_line.clone() } else { format!("{cur}\n{add_line}") };
                        this.providers.env_input.update(cx, |s, cx| s.set_value(next, window, cx));
                        cx.notify();
                    }))
            });

            let key_already_set = current.is_some_and(|p| p.api_key_set);
            let key_hint: SharedString = if key_already_set {
                t("● Saved in ~/.botness/.env (leave value blank to keep)").into()
            } else {
                t("Optional if signed in via CLI; stored in ~/.botness/.env (0600)").into()
            };

            pane = pane
                .child(field_row(t("ACP driver"), None, h_flex().flex_wrap().gap_1().children(driver_pills).into_any_element()))
                .child(field_row(
                    t("Binary path"),
                    Some(t("Override executable when CLI is outside PATH or using a custom ACP command").into()),
                    Input::new(&self.providers.binary_input).font_family(mono.clone()).text_xs().into_any_element(),
                ))
                .child(field_row(
                    t("Launch arguments"),
                    Some(t("Extra flags passed to the agent command").into()),
                    Input::new(&self.providers.args_input).font_family(mono.clone()).text_xs().into_any_element(),
                ))
                .child(
                    v_flex()
                        .gap_1p5()
                        .child(field_row(
                            t("Environment variables"),
                            Some(t("One KEY=VALUE per line (account isolation, custom base URLs, feature flags)").into()),
                            div().h(px(76.)).child(Input::new(&self.providers.env_input).font_family(mono.clone()).text_xs().h_full()).into_any_element(),
                        ))
                        .child(h_flex().flex_wrap().gap_1p5().children(snippet_chips)),
                )
                .child(field_row(
                    t("Sensitive token (.env)"),
                    Some(key_hint),
                    h_flex()
                        .gap_2()
                        .child(div().w(px(210.)).flex_none().child(Input::new(&self.providers.key_env_input).font_family(mono.clone()).text_xs()))
                        .child(div().flex_1().min_w_0().child(Input::new(&self.providers.key_val_input).text_xs()))
                        .into_any_element(),
                ));
        } else {
            let kinds = [("openai_compat", "OpenAI compatible"), ("anthropic", "Anthropic"), ("gemini", "Gemini")];
            let kind_pills = kinds.into_iter().enumerate().map(|(ix, (k, label))| {
                let on = self.providers.edit_kind == k;
                div()
                    .id(("prov-api-kind", ix))
                    .px_2p5()
                    .py_1()
                    .rounded(px(6.))
                    .text_xs()
                    .cursor_pointer()
                    .when(on, |d| d.bg(c(pal::SURFACE)).text_color(c(pal::TEXT)))
                    .when(!on, |d| d.bg(c(pal::BG)).text_color(c(pal::MUTED)).hover(|s| s.text_color(c(pal::TEXT))))
                    .child(t(label))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.providers.edit_kind = k.into();
                        cx.notify();
                    }))
            });

            let key_already_set = current.is_some_and(|p| p.api_key_set);
            let key_hint: SharedString = if key_already_set {
                t("● Saved in ~/.botness/.env (leave value blank to keep)").into()
            } else {
                t("Variable name in config.toml and secret value in ~/.botness/.env").into()
            };

            pane = pane
                .child(field_row(t("API format"), None, h_flex().gap_1().children(kind_pills).into_any_element()))
                .child(field_row(
                    t("Base URL"),
                    Some(t("Leave empty for official endpoint, or enter OpenRouter / local server URL").into()),
                    Input::new(&self.providers.base_url_input).font_family(mono.clone()).text_xs().into_any_element(),
                ))
                .child(field_row(
                    t("API key (.env)"),
                    Some(key_hint),
                    h_flex()
                        .gap_2()
                        .child(div().w(px(210.)).flex_none().child(Input::new(&self.providers.key_env_input).font_family(mono.clone()).text_xs()))
                        .child(div().flex_1().min_w_0().child(Input::new(&self.providers.key_val_input).text_xs()))
                        .into_any_element(),
                ));
        }

        if let Some(p) = current.filter(|p| !p.cached_models.is_empty()) {
            let total = p.cached_models.len();
            let preview_cap = 18usize;
            let pid = p.id.clone();
            let plabel = p.display_name.clone();
            let p_is_acp = p.kind == "acp";
            let chips = p.cached_models.iter().take(preview_cap).enumerate().map(|(ix, m)| {
                let m_id = m.clone();
                let pid_c = pid.clone();
                let plbl_c = plabel.clone();
                div()
                    .id(("prov-det-m", ix))
                    .px_2()
                    .py_0p5()
                    .rounded(px(5.))
                    .bg(c(pal::BG))
                    .border_1()
                    .border_color(c(pal::LINE))
                    .font_family(mono.clone())
                    .text_size(px(11.))
                    .text_color(c(pal::TEXT))
                    .cursor_pointer()
                    .hover(|s| s.bg(c(pal::HOVER)).border_color(c(pal::FAINT)))
                    .child(m.clone())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(bot_id) = this.model.selected.clone() {
                            let harness = Some(if p_is_acp { format!("acp:{pid_c}") } else { "builtin".into() });
                            let api_prov = (!p_is_acp).then(|| pid_c.clone());
                            this.apply_provider_model_choice(bot_id, harness, api_prov, m_id.clone(), plbl_c.clone(), window, cx);
                        }
                    }))
            });
            let mut wrap = h_flex().flex_wrap().gap_1p5().children(chips);
            if total > preview_cap {
                wrap = wrap.child(
                    div()
                        .px_2()
                        .py_0p5()
                        .rounded(px(5.))
                        .font_family(mono.clone())
                        .text_size(px(11.))
                        .text_color(c(pal::FAINT))
                        .child(format!("+{}", total - preview_cap)),
                );
            }
            pane = pane.child(field_row(
                t("Available models"),
                Some(tf("{n} models ready (click to switch active bot)", &[("n", &total.to_string())]).into()),
                wrap.into_any_element(),
            ));
        }

        pane = pane.child(field_row(
            t("Custom models"),
            Some(t("Comma or newline separated model IDs shown in the composer model picker").into()),
            div().h(px(64.)).child(Input::new(&self.providers.models_input).font_family(mono).text_xs().h_full()).into_any_element(),
        ));

        // 下部保存・削除バー
        let can_delete = current.is_some_and(|p| p.defined_in_config && !["claude", "codex", "opencode", "gemini-cli", "pi", "kiro"].contains(&p.id.as_str()));
        let del_id = current.map(|p| p.id.clone()).unwrap_or_default();
        let confirming = self.providers.confirm_delete.as_deref() == Some(del_id.as_str()) && !del_id.is_empty();

        let mut footer = h_flex().pt_2().border_t_1().border_color(c(pal::LINE)).gap_2().items_center();
        if creating {
            footer = footer.child(button("prov-cancel-new", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, window, cx| {
                this.providers.creating_new = false;
                if let Some(id) = this.providers.selected.clone() {
                    this.select_provider_card(&id, window, cx);
                }
                cx.notify();
            })));
        } else if can_delete {
            if confirming {
                let d_id = del_id.clone();
                let probe_b = self.providers.probed_bot_id.clone();
                footer = footer
                    .child(button("prov-del-confirm", t("Confirm delete"), Kind::Danger).on_click(cx.listener(move |this, _, _, cx| {
                        this.providers.confirm_delete = None;
                        this.providers.selected = None;
                        this.send(TuiToDaemon::DeleteProvider { id: d_id.clone(), probe_bot_id: probe_b.clone() });
                        cx.notify();
                    })))
                    .child(button("prov-del-cancel", t("Cancel"), Kind::Quiet).on_click(cx.listener(|this, _, _, cx| {
                        this.providers.confirm_delete = None;
                        cx.notify();
                    })));
            } else {
                let d_id = del_id.clone();
                footer = footer.child(button("prov-del-ask", t("Delete instance"), Kind::Quiet).on_click(cx.listener(move |this, _, _, cx| {
                    this.providers.confirm_delete = Some(d_id.clone());
                    cx.notify();
                })));
            }
        }
        footer = footer.child(div().flex_1()).child(
            button("prov-save", if self.saving { t("Saving…") } else { t("Save provider") }, Kind::Primary)
                .on_click(cx.listener(|this, _, _, cx| this.save_current_provider(false, cx))),
        );

        pane.child(footer).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_args_items, parse_env_lines, parse_list_items};

    #[test]
    fn parses_env_args_and_custom_model_lists_cleanly() {
        assert_eq!(parse_list_items("gpt-5.2, o3\nclaude-opus-4-6 , "), vec!["gpt-5.2", "o3", "claude-opus-4-6"]);
        assert_eq!(parse_args_items("  --no-chrome   --verbose "), vec!["--no-chrome", "--verbose"]);
        assert_eq!(
            parse_env_lines("# comment\nCLAUDE_CONFIG_DIR = /workspace/.c\nANTHROPIC_API_KEY=\n"),
            vec![("CLAUDE_CONFIG_DIR".to_string(), "/workspace/.c".to_string()), ("ANTHROPIC_API_KEY".to_string(), String::new()),]
        );
    }
}
