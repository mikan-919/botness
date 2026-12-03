//! bot.toml の項目とフォームの値の対応。toml_edit で書き換えるので、フォームに無い項目やコメントは残る。

use toml_edit::{value, Array, DocumentMut, Item, Table};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Text,
    Int,
    Bool,
    /// カンマ区切りの文字列配列
    List,
    Choice(&'static [&'static str]),
}

pub struct Field {
    /// "routines.look_around_cron" のように . で表をたどる
    pub path: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub kind: Kind,
}

const fn f(path: &'static str, label: &'static str, hint: &'static str, kind: Kind) -> Field {
    Field { path, label, hint, kind }
}

/// 見出しと、その下に並べる項目
pub const SECTIONS: &[(&str, &[Field])] = &[
    (
        "Model",
        &[
            f("name", "Name", "Defaults to the bot id", Kind::Text),
            f("model_provider", "Provider", "A [providers.*] name in config.toml; empty uses the default", Kind::Text),
            f("model_id", "Model", "Empty uses the default in config.toml", Kind::Text),
            f("context_window", "Context window", "Tokens; empty uses the default", Kind::Int),
            f("max_steps_per_wake", "Max steps per wake", "Pauses and asks you after this many steps", Kind::Int),
        ],
    ),
    (
        "Look",
        &[
            f("color", "Color", "#rrggbb; empty picks one from the bot id", Kind::Text),
            f("icon", "Icon", "An emoji or 1-2 letters; empty uses the first letter of the name", Kind::Text),
        ],
    ),
    ("Container", &[f("docker_image", "Docker image", "Used the next time the container is created", Kind::Text)]),
    (
        "Routines",
        &[
            f("routines.look_around_enabled", "Look around", "Patrol the workspace read-only and leave suggestions", Kind::Bool),
            f("routines.look_around_cron", "Look-around schedule", "cron; default 0 */4 * * *", Kind::Text),
            f("routines.memory_upkeep_enabled", "Memory upkeep", "Tidy MEMORY.md at night on days the bot worked", Kind::Bool),
            f("routines.memory_upkeep_cron", "Memory-upkeep schedule", "cron; default 0 23 * * *", Kind::Text),
        ],
    ),
    (
        "Approval",
        &[
            f("approval.mcp_default", "MCP tools", "What to do with MCP tools not listed below", Kind::Choice(&["ask", "allow", "deny"])),
            f("approval.allow", "Always allow", "Comma separated, wildcards ok: mcp__github__get_*", Kind::List),
            f("approval.deny", "Always deny", "Comma separated", Kind::List),
        ],
    ),
];

pub fn fields() -> impl Iterator<Item = &'static Field> {
    SECTIONS.iter().flat_map(|(_, fs)| fs.iter())
}

fn split(path: &str) -> (Option<&str>, &str) {
    match path.split_once('.') {
        Some((t, k)) => (Some(t), k),
        None => (None, path),
    }
}

/// フォームに出す文字列。未設定は空、Bool は "true" / "false"、Choice は既定の先頭
pub fn read(doc: &DocumentMut, f: &Field) -> String {
    let (table, key) = split(f.path);
    let item = match table {
        Some(t) => doc.get(t).and_then(|t| t.get(key)),
        None => doc.get(key),
    };
    let Some(v) = item.and_then(|i| i.as_value()) else {
        return match f.kind {
            Kind::Bool => "false".into(),
            Kind::Choice(c) => c[0].into(),
            _ => String::new(),
        };
    };
    match v {
        toml_edit::Value::String(s) => s.value().clone(),
        toml_edit::Value::Array(a) => a.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "),
        other => other.to_string().trim().to_string(),
    }
}

/// 空文字は項目を消す（config.toml の既定に戻す）。Bool は false も書く（既定が true でも切れるように）
pub fn write(doc: &mut DocumentMut, f: &Field, v: &str) -> Result<(), String> {
    let v = v.trim();
    let (table, key) = split(f.path);
    let t: &mut Table = match table {
        Some(name) => {
            if !doc.contains_key(name) {
                doc.insert(name, Item::Table(Table::new()));
            }
            doc[name].as_table_mut().ok_or_else(|| format!("`{name}` is not a table"))?
        }
        None => doc.as_table_mut(),
    };
    let off = match f.kind {
        Kind::Bool => false,
        _ => v.is_empty(),
    };
    if off {
        t.remove(key);
        return Ok(());
    }
    let item = match f.kind {
        Kind::Text | Kind::Choice(_) => value(v),
        Kind::Bool => value(v == "true"),
        Kind::Int => value(v.parse::<i64>().ok().filter(|n| *n > 0).ok_or_else(|| format!("{} must be a positive whole number", f.label))?),
        Kind::List => value(v.split(',').map(str::trim).filter(|s| !s.is_empty()).collect::<Array>()),
    };
    t.insert(key, item);
    // [[routines.cron]] だけがあると [routines] は暗黙の表になり、ここで入れた値が書き出されない
    t.set_implicit(false);
    Ok(())
}

/// 元の TOML にフォームの値を重ねる。変えていない項目は書かない（[defaults] や extends の値を受け継いだままにする）
pub fn apply(toml: &str, values: &[(&'static Field, String)]) -> Result<String, String> {
    let mut doc: DocumentMut = toml.parse().map_err(|e| format!("bot.toml: {e}"))?;
    for (f, v) in values {
        if read(&doc, f) == v.trim() {
            continue;
        }
        write(&mut doc, f, v)?;
    }
    Ok(doc.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(path: &str) -> &'static Field {
        fields().find(|f| f.path == path).unwrap()
    }

    #[test]
    fn round_trip_keeps_unknown_keys_and_comments() {
        let src = "# coder\nname = \"coder\"\nmodel_id = \"m1\"\n\n[[routines.cron]]\ncron = \"0 9 * * *\"\nprompt = \"hi\"\n";
        let doc: DocumentMut = src.parse().unwrap();
        assert_eq!(read(&doc, field("model_id")), "m1");
        assert_eq!(read(&doc, field("routines.look_around_enabled")), "false");
        assert_eq!(read(&doc, field("approval.mcp_default")), "ask");

        let out = apply(
            src,
            &[
                (field("model_id"), "".into()),
                (field("context_window"), "100000".into()),
                (field("routines.look_around_enabled"), "true".into()),
                (field("approval.allow"), "mcp__a__*, mcp__b__get".into()),
                // 変えていない項目は書かない
                (field("routines.memory_upkeep_enabled"), "false".into()),
                (field("approval.mcp_default"), "ask".into()),
            ],
        )
        .unwrap();
        assert!(!out.contains("memory_upkeep_enabled") && !out.contains("mcp_default"), "{out}");
        let off = apply(&out, &[(field("routines.look_around_enabled"), "false".into())]).unwrap();
        assert!(off.contains("look_around_enabled = false"), "{off}");
        assert!(out.starts_with("# coder\n"), "{out}");
        assert!(!out.contains("model_id") && out.contains("context_window = 100000") && out.contains("prompt = \"hi\""), "{out}");
        let doc: DocumentMut = out.parse().unwrap();
        assert_eq!(read(&doc, field("routines.look_around_enabled")), "true");
        assert_eq!(read(&doc, field("approval.allow")), "mcp__a__*, mcp__b__get");
        assert!(apply(src, &[(field("context_window"), "lots".into())]).is_err());
        assert!(apply("x = [", &[]).is_err());
    }
}
