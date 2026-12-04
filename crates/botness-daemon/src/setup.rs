//! 初回の設定（デスクトップアプリの最初の画面）。プロバイダと既定のモデルを config.toml に、API キーを .env に書く

use anyhow::{bail, ensure, Context, Result};
use toml_edit::{value, DocumentMut, Item, Table};

/// 画面で選ぶプロバイダ → (config.toml の [providers.<名前>]、kind、API キーの環境変数)
pub fn provider(choice: &str) -> Result<(&'static str, &'static str, &'static str)> {
    Ok(match choice {
        "anthropic" => ("anthropic", "anthropic", "ANTHROPIC_API_KEY"),
        "openai" => ("openai", "openai_compat", "OPENAI_API_KEY"),
        "gemini" => ("gemini", "gemini", "GEMINI_API_KEY"),
        "custom" => ("custom", "openai_compat", "CUSTOM_API_KEY"),
        _ => bail!("unknown provider `{choice}`"),
    })
}

/// [providers.<name>] を置き換え、[defaults] の model_provider と model_id をそれに向ける。ほかの項目とコメントは残す
pub fn config_toml(src: &str, name: &str, kind: &str, base_url: Option<&str>, key_env: &str, model_id: &str) -> Result<String> {
    let mut doc: DocumentMut = src.parse().context("config.toml")?;
    let mut p = Table::new();
    p.insert("kind", value(kind));
    if let Some(u) = base_url {
        p.insert("base_url", value(u));
    }
    p.insert("api_key_env", value(key_env));
    let providers = doc.entry("providers").or_insert(Item::Table(Table::new())).as_table_mut().context("config.toml: `providers` is not a table")?;
    providers.set_implicit(true);
    providers.insert(name, Item::Table(p));
    let defaults = doc.entry("defaults").or_insert(Item::Table(Table::new())).as_table_mut().context("config.toml: `defaults` is not a table")?;
    defaults.insert("model_provider", value(name));
    defaults.insert("model_id", value(model_id));
    Ok(doc.to_string())
}

/// .env の key の行を置き換える（無ければ足す）
pub fn env_file(src: &str, key: &str, val: &str) -> Result<String> {
    ensure!(!val.is_empty() && !val.contains(['\n', '\r']), "the API key must be one line");
    let line = format!("{key}={val}");
    let mut found = false;
    let mut out: Vec<String> = src
        .lines()
        .map(|l| match l.trim().strip_prefix("export ").unwrap_or(l.trim()).split_once('=') {
            Some((k, _)) if k.trim() == key => {
                found = true;
                line.clone()
            }
            _ => l.to_string(),
        })
        .collect();
    if !found {
        out.push(line);
    }
    Ok(out.join("\n") + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_provider_and_defaults() {
        let src = "daemon_tcp = \"127.0.0.1:7878\"\n# mine\n[defaults]\ndocker_image = \"img\"\nmodel_id = \"old\"\n";
        let out = config_toml(src, "custom", "openai_compat", Some("http://x/v1"), "CUSTOM_API_KEY", "m1").unwrap();
        let g: botness_core::config::GlobalConfig = toml::from_str(&out).unwrap();
        let p = &g.providers["custom"];
        assert_eq!((p.kind.as_str(), p.base_url.as_deref(), p.api_key_env.as_deref()), ("openai_compat", Some("http://x/v1"), Some("CUSTOM_API_KEY")));
        assert_eq!(g.defaults["model_id"].as_str(), Some("m1"));
        assert_eq!(g.defaults["docker_image"].as_str(), Some("img"));
        assert!(out.contains("# mine") && out.starts_with("daemon_tcp"), "{out}");
        assert!(config_toml("providers = 1", "a", "anthropic", None, "K", "m").is_err());
    }

    #[test]
    fn replaces_or_appends_env_line() {
        assert_eq!(env_file("", "K", "v").unwrap(), "K=v\n");
        assert_eq!(env_file("# c\nexport K=\"old\"\nX=1", "K", "new").unwrap(), "# c\nK=new\nX=1\n");
        assert!(env_file("", "K", "a\nb").is_err());
    }
}
