//! 定期ルーチン（bots/<bot_id>/routines/<name>.md）。フロントマターに起こす時刻と使えるツールの組を書き、本文を起こすときのメッセージにする。
//! 人間も Bot（write_routine）も書き換えられる。daemon はファイルが変わるたびに schedules へ同期する。
//!
//! ```markdown
//! ---
//! cron: 0 23 * * *
//! mode: memory_upkeep        # normal（既定）| look_around（読取専用）| memory_upkeep（読取専用 + update_memory）
//! only_on_active_days: true  # その日に Bot が動いていなければ起こさない（既定 false）
//! enabled: true              # 既定 true
//! watch: gh run list -L1      # 書けば時刻ごとにこのコマンドを走らせ、出力が前回と変わったときだけ起こす（初回は基準を覚えるだけ）
//! ---
//! Review today's timeline ...
//! ```

use crate::config::{valid_bot_id, Home};
use crate::prefix::Mode;
use anyhow::{anyhow, bail, Context, Result};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub struct Routine {
    pub name: String,
    pub cron: String,
    pub mode: Mode,
    pub only_on_active_days: bool,
    pub enabled: bool,
    pub prompt: String,
    /// 見張るコマンド。あれば出力が変わったときだけ起こす
    pub watch: Option<String>,
}

pub fn dir(home: &Home, bot_id: &str) -> PathBuf {
    home.bot_dir(bot_id).join("routines")
}

/// cron 式（5 項目、ローカル時刻）の次の実行時刻（ミリ秒）
pub fn next_run(expr: &str) -> Result<i64> {
    let cron = croner::Cron::new(expr).parse().with_context(|| format!("bad cron `{expr}`"))?;
    let next = cron.find_next_occurrence(&chrono::Local::now(), false).with_context(|| format!("cron `{expr}` has no next run"))?;
    Ok(next.timestamp_millis())
}

pub fn parse(name: &str, text: &str) -> Result<Routine> {
    let text = text.replace("\r\n", "\n");
    let (fm, body) = text.strip_prefix("---\n").and_then(|r| r.split_once("\n---")).ok_or_else(|| anyhow!("missing --- front matter ---"))?;
    let mut r = Routine { name: name.into(), cron: String::new(), mode: Mode::Normal, only_on_active_days: false, enabled: true, prompt: String::new(), watch: None };
    for line in fm.lines() {
        let line = line.split_once(" #").map_or(line, |(l, _)| l).trim();
        let Some((k, v)) = line.split_once(':') else { continue };
        let v = v.trim().trim_matches('"').trim_matches('\'');
        let flag = || match v {
            "true" => Ok(true),
            "false" => Ok(false),
            _ => Err(anyhow!("`{}` must be true or false", k.trim())),
        };
        match k.trim() {
            "cron" => r.cron = v.into(),
            "mode" => r.mode = Mode::parse(v).ok_or_else(|| anyhow!("unknown mode `{v}` (normal, look_around, memory_upkeep)"))?,
            "only_on_active_days" => r.only_on_active_days = flag()?,
            "enabled" => r.enabled = flag()?,
            "watch" if !v.is_empty() => r.watch = Some(v.into()),
            k => bail!("unknown key `{k}`"),
        }
    }
    if r.cron.is_empty() {
        bail!("`cron` is required");
    }
    next_run(&r.cron)?;
    // 閉じの --- の行の残りを捨てる
    r.prompt = body.split_once('\n').map_or("", |(_, b)| b).trim().to_string();
    if r.prompt.is_empty() {
        bail!("the body (the message sent when the routine fires) is empty");
    }
    Ok(r)
}

/// 読めたものと、読めなかったファイルのエラー
pub fn load_all(home: &Home, bot_id: &str) -> (Vec<Routine>, Vec<String>) {
    let (mut ok, mut errs) = (Vec::new(), Vec::new());
    for e in std::fs::read_dir(dir(home, bot_id)).into_iter().flatten().flatten() {
        let p = e.path();
        let Some(name) = p.file_stem().filter(|_| p.extension().is_some_and(|x| x == "md")).map(|s| s.to_string_lossy().to_string()) else { continue };
        match std::fs::read_to_string(&p).map_err(anyhow::Error::from).and_then(|t| parse(&name, &t)) {
            Ok(r) => ok.push(r),
            Err(e) => errs.push(format!("routines/{name}.md: {e:#}")),
        }
    }
    ok.sort_by(|a, b| a.name.cmp(&b.name));
    (ok, errs)
}

pub fn load(home: &Home, bot_id: &str, name: &str) -> Result<Option<Routine>> {
    match std::fs::read_to_string(dir(home, bot_id).join(format!("{name}.md"))) {
        Ok(t) => parse(name, &t).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// 中身を検査してから書く。content が空なら消す。戻り値は Bot に返す文
pub fn write(home: &Home, bot_id: &str, name: &str, content: &str) -> Result<String> {
    if !valid_bot_id(name) {
        bail!("bad routine name `{name}`: use only a-z, 0-9, _ and -");
    }
    let path = dir(home, bot_id).join(format!("{name}.md"));
    if content.trim().is_empty() {
        return Ok(match std::fs::remove_file(&path) {
            Ok(()) => format!("deleted routine `{name}`"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => format!("no routine `{name}` to delete"),
            Err(e) => return Err(e.into()),
        });
    }
    let r = parse(name, content)?;
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(&path, content)?;
    let when = chrono::DateTime::from_timestamp_millis(next_run(&r.cron)?).unwrap().with_timezone(&chrono::Local);
    Ok(format!("saved routine `{name}` (mode {}, next run {})", r.mode.as_str(), when.format("%Y-%m-%d %H:%M")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_watch() {
        let r = parse("ci", "---\ncron: */5 * * * *\nwatch: gh run list -L1 --json conclusion\n---\nCheck CI.\n").unwrap();
        assert_eq!(r.watch.as_deref(), Some("gh run list -L1 --json conclusion"));
        assert_eq!(parse("x", "---\ncron: 0 9 * * *\n---\nHi.\n").unwrap().watch, None);
    }

    #[test]
    fn parse_write_and_delete() {
        let r = parse("m", "---\ncron: \"0 23 * * *\"\nmode: memory_upkeep  # night\nonly_on_active_days: true\n---\nTidy MEMORY.md.\n").unwrap();
        assert_eq!((r.cron.as_str(), r.mode, r.only_on_active_days, r.enabled, r.prompt.as_str()), ("0 23 * * *", Mode::MemoryUpkeep, true, true, "Tidy MEMORY.md."));
        assert_eq!(parse("n", "---\ncron: 0 9 * * 1\n---\nhi").unwrap().mode, Mode::Normal);
        for bad in ["no front matter", "---\nmode: normal\n---\nx", "---\ncron: nope\n---\nx", "---\ncron: 0 9 * * *\nmode: god\n---\nx", "---\ncron: 0 9 * * *\n---\n"] {
            assert!(parse("x", bad).is_err(), "{bad}");
        }

        let home = Home::new(std::env::temp_dir().join(format!("botness-routine-{}", std::process::id())));
        assert!(write(&home, "b", "../x", "---\ncron: 0 9 * * *\n---\nhi").is_err());
        assert!(write(&home, "b", "daily", "---\ncron: bad\n---\nhi").is_err());
        write(&home, "b", "daily", "---\ncron: 0 9 * * *\n---\nhi").unwrap();
        std::fs::write(dir(&home, "b").join("broken.md"), "oops").unwrap();
        let (ok, errs) = load_all(&home, "b");
        assert_eq!((ok.len(), errs.len()), (1, 1));
        assert_eq!(load(&home, "b", "daily").unwrap().unwrap().prompt, "hi");
        assert!(write(&home, "b", "daily", "").unwrap().starts_with("deleted"));
        assert!(load(&home, "b", "daily").unwrap().is_none());
        let _ = std::fs::remove_dir_all(&home.root);
    }
}
