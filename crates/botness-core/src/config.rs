//! `~/.botness/config.toml` と `bots/<bot_id>/bot.toml` の読込（仕様 3 章）。bot.toml の値が config.toml の [defaults] に優先する。
// ponytail: .env の読込は未実装。API キーはプロセスの環境変数から取る。

use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, Deserialize)]
pub struct Settings {
    pub model_provider: Option<String>,
    pub model_id: Option<String>,
    pub docker_image: Option<String>,
    pub max_steps_per_wake: Option<usize>,
}

impl Settings {
    fn or(self, base: Settings) -> Settings {
        Settings {
            model_provider: self.model_provider.or(base.model_provider),
            model_id: self.model_id.or(base.model_id),
            docker_image: self.docker_image.or(base.docker_image),
            max_steps_per_wake: self.max_steps_per_wake.or(base.max_steps_per_wake),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Provider {
    pub kind: String,
    pub base_url: String,
    pub api_key_env: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct Global {
    #[serde(default)]
    defaults: Settings,
    #[serde(default)]
    providers: HashMap<String, Provider>,
}

#[derive(Debug)]
pub struct Resolved {
    pub settings: Settings,
    pub provider: Option<(String, Provider)>,
}

pub fn home() -> PathBuf {
    match std::env::var_os("BOTNESS_HOME") {
        Some(h) => h.into(),
        None => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".botness"),
    }
}

fn read_toml<T: for<'de> Deserialize<'de> + Default>(path: &Path, required: bool) -> Result<T, String> {
    match std::fs::read_to_string(path) {
        Ok(s) => toml::from_str(&s).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if !required && e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

pub fn load(home: &Path, bot_id: Option<&str>) -> Result<Resolved, String> {
    let global: Global = read_toml(&home.join("config.toml"), false)?;
    let mut settings = global.defaults;
    if let Some(id) = bot_id {
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-') {
            return Err(format!("bad bot_id `{id}`: only [a-z0-9_-] allowed"));
        }
        let bot: Settings = read_toml(&home.join("bots").join(id).join("bot.toml"), true)?;
        settings = bot.or(settings);
    }
    let provider = match &settings.model_provider {
        Some(name) => {
            let p = global.providers.get(name).ok_or_else(|| format!("provider `{name}` not defined in config.toml"))?;
            if p.kind != "openai_compat" {
                return Err(format!("provider kind `{}` is not supported yet (only openai_compat)", p.kind));
            }
            Some((name.clone(), p.clone()))
        }
        None => None,
    };
    Ok(Resolved { settings, provider })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bot_overrides_defaults() {
        let home = std::env::temp_dir().join(format!("botness-cfg-test-{}", std::process::id()));
        std::fs::create_dir_all(home.join("bots/coder")).unwrap();
        std::fs::write(
            home.join("config.toml"),
            "[defaults]\nmodel_provider = \"a\"\nmodel_id = \"m1\"\ndocker_image = \"img\"\n\
             [providers.a]\nkind = \"openai_compat\"\nbase_url = \"http://a/v1\"\n\
             [providers.b]\nkind = \"openai_compat\"\nbase_url = \"http://b/v1\"\napi_key_env = \"K\"\n",
        )
        .unwrap();
        std::fs::write(home.join("bots/coder/bot.toml"), "name = \"coder\"\nmodel_provider = \"b\"\nmodel_id = \"m2\"\n[routines]\nlook_around_enabled = true\n").unwrap();

        let r = load(&home, Some("coder")).unwrap();
        assert_eq!(r.settings.model_id.as_deref(), Some("m2"));
        assert_eq!(r.settings.docker_image.as_deref(), Some("img"));
        assert_eq!(r.provider.unwrap().1.base_url, "http://b/v1");
        assert_eq!(load(&home, None).unwrap().settings.model_id.as_deref(), Some("m1"));
        assert!(load(&home, Some("missing")).is_err());
        assert!(load(&home, Some("Bad/id")).is_err());
        std::fs::remove_dir_all(&home).unwrap();
    }
}
