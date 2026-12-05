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
//! tz: Asia/Tokyo             # cron と at を読む時間帯（IANA 名）。既定は PC のローカル時刻
//! max_failures: 3            # 続けてこの回数失敗したら enabled: false にして人間に知らせる（0 で止めない。既定 3）
//! ---
//! Review today's timeline ...
//! ```
//!
//! cron の代わりに `at: 2026-12-06T09:00`（`+09:00` のような時差も書ける）と書くと一度だけ起こし、取り込んだときに enabled: false にする。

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
    /// 一度だけ起こす日時。cron とどちらか一方
    pub at: Option<String>,
    pub tz: Option<String>,
    pub max_failures: u32,
}

impl Routine {
    /// schedules.cron_expr に入れる予定。cron 式か `at <日時>` に、tz があれば ` TZ=<名前>` を足す
    pub fn spec(&self) -> String {
        let base = self.at.as_ref().map_or(self.cron.clone(), |a| format!("at {a}"));
        self.tz.as_ref().map_or(base.clone(), |tz| format!("{base} TZ={tz}"))
    }
}

pub fn dir(home: &Home, bot_id: &str) -> PathBuf {
    home.bot_dir(bot_id).join("routines")
}

/// 予定（Routine::spec）の次の実行時刻（ミリ秒）。`at` が過ぎていれば i64::MAX（もう起こさない）
pub fn next_run(spec: &str) -> Result<i64> {
    match spec.rsplit_once(" TZ=") {
        Some((expr, tz)) => next_in(expr, chrono::Utc::now().with_timezone(&tz.parse::<chrono_tz::Tz>().map_err(|_| anyhow!("unknown tz `{tz}`"))?)),
        None => next_in(spec, chrono::Local::now()),
    }
}

fn next_in<Z: chrono::TimeZone>(expr: &str, now: chrono::DateTime<Z>) -> Result<i64> {
    if let Some(at) = expr.strip_prefix("at ") {
        let t = parse_at(at, &now.timezone())?;
        return Ok(if t > now.timestamp_millis() { t } else { i64::MAX });
    }
    let cron = croner::Cron::new(expr).parse().with_context(|| format!("bad cron `{expr}`"))?;
    let next = cron.find_next_occurrence(&now, false).with_context(|| format!("cron `{expr}` has no next run"))?;
    Ok(next.timestamp_millis())
}

/// 2026-12-06T09:00、秒付き、時差付き（+09:00 / Z）を受ける。時差が無ければ tz の時刻として読む
fn parse_at<Z: chrono::TimeZone>(at: &str, tz: &Z) -> Result<i64> {
    let at = at.replacen(' ', "T", 1);
    if let Ok(t) = chrono::DateTime::parse_from_rfc3339(&at).or_else(|_| chrono::DateTime::parse_from_str(&at, "%Y-%m-%dT%H:%M%:z")) {
        return Ok(t.timestamp_millis());
    }
    let n = chrono::NaiveDateTime::parse_from_str(&at, "%Y-%m-%dT%H:%M")
        .or_else(|_| chrono::NaiveDateTime::parse_from_str(&at, "%Y-%m-%dT%H:%M:%S"))
        .map_err(|_| anyhow!("bad `at` `{at}` (use 2026-12-06T09:00, optionally with +09:00)"))?;
    let t = tz.from_local_datetime(&n).earliest().ok_or_else(|| anyhow!("`at` `{at}` does not exist in that time zone"))?;
    Ok(t.timestamp_millis())
}

pub fn parse(name: &str, text: &str) -> Result<Routine> {
    let text = text.replace("\r\n", "\n");
    let (fm, body) = text.strip_prefix("---\n").and_then(|r| r.split_once("\n---")).ok_or_else(|| anyhow!("missing --- front matter ---"))?;
    let mut r = Routine { name: name.into(), cron: String::new(), mode: Mode::Normal, only_on_active_days: false, enabled: true, prompt: String::new(), watch: None, at: None, tz: None, max_failures: 3 };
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
            "at" if !v.is_empty() => r.at = Some(v.into()),
            "tz" if !v.is_empty() => r.tz = Some(v.into()),
            "max_failures" => r.max_failures = v.parse().map_err(|_| anyhow!("`max_failures` must be a whole number"))?,
            k => bail!("unknown key `{k}`"),
        }
    }
    match (r.cron.is_empty(), r.at.is_some()) {
        (true, false) => bail!("`cron` or `at` is required"),
        (false, true) => bail!("write either `cron` or `at`, not both"),
        _ => {}
    }
    if r.at.is_some() && r.watch.is_some() {
        bail!("`watch` needs `cron`");
    }
    next_run(&r.spec())?;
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
    let next = next_run(&r.spec())?;
    if next == i64::MAX && r.enabled {
        bail!("`at` is in the past");
    }
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(&path, content)?;
    let when = chrono::DateTime::from_timestamp_millis(next).map(|t| t.with_timezone(&chrono::Local).format("%Y-%m-%d %H:%M").to_string()).unwrap_or_default();
    Ok(format!("saved routine `{name}` (mode {}, next run {when} local time)", r.mode.as_str()))
}

/// フロントマターの enabled を false にする（一度きりのものを取り込んだあとと、失敗が続いたとき）
pub fn disable(home: &Home, bot_id: &str, name: &str) -> Result<()> {
    let path = dir(home, bot_id).join(format!("{name}.md"));
    let text = std::fs::read_to_string(&path)?.replace("\r\n", "\n");
    let (fm, body) = text.strip_prefix("---\n").and_then(|r| r.split_once("\n---")).ok_or_else(|| anyhow!("missing --- front matter ---"))?;
    let fm: Vec<&str> = fm.lines().filter(|l| l.split_once(':').is_none_or(|(k, _)| k.trim() != "enabled")).collect();
    std::fs::write(&path, format!("---\n{}\nenabled: false\n---{body}", fm.join("\n")))?;
    Ok(())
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
    fn parses_at_tz_and_max_failures() {
        let r = parse("once", "---\nat: 2099-12-06T09:00\ntz: Asia/Tokyo\nmax_failures: 5\n---\nRemind.\n").unwrap();
        assert_eq!((r.spec().as_str(), r.max_failures), ("at 2099-12-06T09:00 TZ=Asia/Tokyo", 5));
        // 2099-12-06 09:00 JST = 00:00 UTC
        let utc = chrono::DateTime::parse_from_rfc3339("2099-12-06T00:00:00Z").unwrap().timestamp_millis();
        assert_eq!(next_run(&r.spec()).unwrap(), utc);
        assert_eq!(next_run("at 2099-12-06T09:00+09:00").unwrap(), utc);
        assert_eq!(next_run("at 2000-01-01T00:00").unwrap(), i64::MAX);
        assert_eq!(parse("x", "---\ncron: 0 9 * * *\ntz: Europe/Paris\n---\nHi.\n").unwrap().spec(), "0 9 * * * TZ=Europe/Paris");
        assert_eq!(parse("x", "---\ncron: 0 9 * * *\n---\nHi.\n").unwrap().max_failures, 3);
        for bad in [
            "---\ncron: 0 9 * * *\nat: 2099-01-01T00:00\n---\nx",
            "---\nat: tomorrow\n---\nx",
            "---\ncron: 0 9 * * *\ntz: Mars/Base\n---\nx",
            "---\nat: 2099-01-01T00:00\nwatch: ls\n---\nx",
            "---\ncron: 0 9 * * *\nmax_failures: -1\n---\nx",
        ] {
            assert!(parse("x", bad).is_err(), "{bad}");
        }

        let home = Home::new(std::env::temp_dir().join(format!("botness-routine-at-{}", std::process::id())));
        assert!(write(&home, "b", "old", "---\nat: 2000-01-01T00:00\n---\nhi").is_err());
        write(&home, "b", "once", "---\nat: 2099-01-01T00:00\nenabled: true\n---\nhi\n").unwrap();
        disable(&home, "b", "once").unwrap();
        let r = load(&home, "b", "once").unwrap().unwrap();
        assert_eq!((r.enabled, r.prompt.as_str(), r.at.as_deref()), (false, "hi", Some("2099-01-01T00:00")));
        let _ = std::fs::remove_dir_all(&home.root);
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
