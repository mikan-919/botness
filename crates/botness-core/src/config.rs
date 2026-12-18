//! `~/.botness/` 配下の設定（仕様 3 章）。config.toml / bots/<bot_id>/bot.toml / mcp.json / .env。

use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// webhooks.json の 1 件。secret も filter も無いものは ID の文字列だけで書く（前からの形）。
/// secret は署名の検査に使う（GitHub は X-Hub-Signature-256、Slack は X-Slack-Signature）。filter は届いた本文の値の条件
#[derive(Debug, Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(untagged)]
pub enum Hook {
    Id(String),
    Full {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        secret: Option<String>,
        /// 本文の場所（a.b.c、ヘッダーは header.x-github-event）→ 値（配列ならどれか）。すべて合えば起こす
        #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
        filter: std::collections::BTreeMap<String, serde_json::Value>,
    },
}

impl Hook {
    pub fn id(&self) -> &str {
        match self {
            Hook::Id(id) | Hook::Full { id, .. } => id,
        }
    }
    pub fn secret(&self) -> Option<&str> {
        match self {
            Hook::Full { secret, .. } => secret.as_deref(),
            Hook::Id(_) => None,
        }
    }
    /// 中身から作り直す。secret も filter も無ければ ID の文字列だけの形にする
    pub fn new(id: String, secret: Option<String>, filter: std::collections::BTreeMap<String, serde_json::Value>) -> Hook {
        if secret.is_none() && filter.is_empty() {
            Hook::Id(id)
        } else {
            Hook::Full { id, secret, filter }
        }
    }
    pub fn filter(&self) -> std::collections::BTreeMap<String, serde_json::Value> {
        match self {
            Hook::Full { filter, .. } => filter.clone(),
            Hook::Id(_) => Default::default(),
        }
    }
    /// filter の条件をすべて満たすか。場所が header. で始まればヘッダー、それ以外は本文の JSON を a.b.c でたどる。
    /// 条件の値が配列ならどれか 1 つと合えばよい。文字列と数・真偽は文字にして比べる
    pub fn accepts(&self, headers: &serde_json::Value, body: &serde_json::Value) -> bool {
        let text = |v: &serde_json::Value| match v {
            serde_json::Value::String(s) => s.clone(),
            v => v.to_string(),
        };
        self.filter().iter().all(|(path, want)| {
            let got = match path.strip_prefix("header.") {
                Some(h) => headers.get(h.to_ascii_lowercase()),
                None => path.split('.').try_fold(body, |v, k| v.get(k)),
            };
            let Some(got) = got else { return false };
            match want {
                serde_json::Value::Array(any) => any.iter().any(|w| text(w) == text(got)),
                w => text(w) == text(got),
            }
        })
    }
}

/// `~/.botness/` のレイアウト
#[derive(Debug, Clone)]
pub struct Home {
    pub root: PathBuf,
}

impl Home {
    pub fn new(root: impl Into<PathBuf>) -> Home {
        Home { root: root.into() }
    }
    /// BOTNESS_HOME、なければ ~/.botness
    pub fn default_location() -> Home {
        match std::env::var_os("BOTNESS_HOME") {
            Some(h) => Home::new(h),
            None => Home::new(PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".botness")),
        }
    }
    pub fn config_toml(&self) -> PathBuf {
        self.root.join("config.toml")
    }
    pub fn env_file(&self) -> PathBuf {
        self.root.join(".env")
    }
    /// Bot ごとの秘密の値（request_secret で人が渡したもの）。NAME=値 の行で、0600
    pub fn secrets_file(&self, bot: &str) -> PathBuf {
        self.bot_dir(bot).join("secrets.env")
    }
    /// Bot の秘密の値（名前と値）。bash の環境変数にし、ツールの出力からは伏せる
    pub fn secrets(&self, bot: &str) -> Vec<(String, String)> {
        std::fs::read_to_string(self.secrets_file(bot))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.trim().to_string(), v.to_string()))
            .filter(|(k, _)| !k.is_empty())
            .collect()
    }
    /// 秘密の値を足す（同じ名前は置き換える）。名前は環境変数として使える形（A-Z、0-9、_）だけ
    pub fn save_secret(&self, bot: &str, name: &str, value: &str) -> anyhow::Result<()> {
        anyhow::ensure!(valid_secret_name(name), "`{name}` is not a valid name (use A-Z, 0-9 and _)");
        anyhow::ensure!(!value.is_empty() && !value.contains('\n'), "the value must be a single non-empty line");
        let mut all: Vec<(String, String)> = self.secrets(bot).into_iter().filter(|(k, _)| k != name).collect();
        all.push((name.to_string(), value.to_string()));
        let body: String = all.iter().map(|(k, v)| format!("{k}={v}\n")).collect();
        let path = self.secrets_file(bot);
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
        std::io::Write::write_all(&mut o.open(&path)?, body.as_bytes())?;
        Ok(())
    }
    pub fn daemon_sock(&self) -> PathBuf {
        self.root.join("daemon.sock")
    }
    pub fn daemon_token(&self) -> PathBuf {
        self.root.join("daemon.token")
    }
    pub fn db(&self) -> PathBuf {
        self.root.join("botness.db")
    }
    pub fn run_dir(&self, bot: &str) -> PathBuf {
        self.root.join("run").join(bot)
    }
    pub fn workspace(&self, bot: &str) -> PathBuf {
        self.root.join("workspaces").join(bot)
    }
    pub fn shared(&self) -> PathBuf {
        self.root.join("shared")
    }
    pub fn artifacts(&self) -> PathBuf {
        self.root.join("artifacts")
    }
    pub fn traces(&self) -> PathBuf {
        self.root.join("traces")
    }
    pub fn bots_dir(&self) -> PathBuf {
        self.root.join("bots")
    }
    pub fn groups_dir(&self) -> PathBuf {
        self.root.join("groups")
    }
    /// 旧 `groups/<g>/bot.toml` の台数 (workers, max_workers)
    fn group_size(&self, group: &str) -> Option<(usize, usize)> {
        if !valid_bot_id(group) {
            return None;
        }
        let t: toml::Table = toml::from_str(&std::fs::read_to_string(self.groups_dir().join(group).join("bot.toml")).ok()?).ok()?;
        let min = t.get("workers").or_else(|| t.get("replicas"))?.as_integer().filter(|n| *n > 0)? as usize;
        let max = t.get("max_workers").or_else(|| t.get("max_replicas")).and_then(|m| m.as_integer()).map_or(min, |m| (m.max(0) as usize).max(min));
        Some((min, max))
    }
    /// 統合 Bot Deployment (`bots/<base>/bot.toml` が実ファイル) の `(replicas, max_replicas)` を返す（未指定時は `(1, 1)`）
    pub fn deployment_spec(&self, base: &str) -> Option<(usize, usize)> {
        if !valid_bot_id(base) {
            return None;
        }
        let path = self.bot_dir(base).join("bot.toml");
        if !std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_file()) {
            return None;
        }
        let t: toml::Table = toml::from_str(&std::fs::read_to_string(&path).ok()?).ok()?;
        let min = t.get("replicas").or_else(|| t.get("workers")).and_then(|v| v.as_integer()).map_or(1, |n| n.clamp(1, 32) as usize);
        let max = t
            .get("max_replicas")
            .or_else(|| t.get("max_workers"))
            .and_then(|v| v.as_integer())
            .map_or(min, |n| (n.clamp(1, 32) as usize).max(min));
        Some((min, max))
    }
    /// `bots/<bot_id>/bot.toml` が `../<base>/bot.toml` へのシンボリックリンクである追加レプリカ（2 号機以降）なら `(base, index)` を返す
    pub fn replica_parent_of(&self, bot_id: &str) -> Option<(String, usize)> {
        let target = std::fs::read_link(self.bot_dir(bot_id).join("bot.toml")).ok()?;
        let s = target.to_str()?;
        let base = s.strip_prefix("../")?.strip_suffix("/bot.toml")?;
        if !valid_bot_id(base) {
            return None;
        }
        let idx = bot_id.strip_prefix(&format!("{base}-"))?.parse::<usize>().ok().filter(|&i| i >= 2)?;
        self.deployment_spec(base)?;
        Some((base.to_string(), idx))
    }
    /// `bots/` 内に現存する `<base>-<i>`（2 号機以降のシンボリックリンクレプリカ）の番号一覧（昇順）
    pub fn existing_deployment_replica_indices(&self, base: &str) -> Vec<usize> {
        let prefix = format!("{base}-");
        let mut idx: Vec<usize> = std::fs::read_dir(self.bots_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|name| name.starts_with(&prefix))
            .filter_map(|name| self.replica_parent_of(&name).filter(|(b, _)| b == base).map(|(_, i)| i))
            .collect();
        idx.sort_unstable();
        idx.dedup();
        idx
    }
    /// Deployment `<base>` の全メンバー一覧（1 号機 `<base>` + 2 号機以降 `<base>-2..`）
    pub fn deployment_members(&self, base: &str) -> Option<Vec<String>> {
        let (min, _max) = self.deployment_spec(base)?;
        let mut extra = self.existing_deployment_replica_indices(base);
        let mut next_i = 2usize;
        while 1 + extra.len() < min {
            if !extra.contains(&next_i) {
                extra.push(next_i);
            }
            next_i += 1;
        }
        extra.sort_unstable();
        let mut out = Vec::with_capacity(1 + extra.len());
        out.push(base.to_string());
        out.extend(extra.into_iter().map(|i| format!("{base}-{i}")));
        Some(out)
    }
    /// 任意の `bot_id` について `(親名, 1始まりのレプリカ番号, replicas, max_replicas)` を返す
    pub fn deployment_of(&self, bot_id: &str) -> Option<(String, usize, usize, usize)> {
        if let Some((g, i, min)) = self.legacy_group_of(bot_id) {
            let max = self.group_size(&g).map_or(min, |(_, mx)| mx);
            return Some((g, i, min, max));
        }
        if let Some((base, idx)) = self.replica_parent_of(bot_id) {
            let (min, max) = self.deployment_spec(&base)?;
            return Some((base, idx, min, max));
        }
        if let Some((min, max)) = self.deployment_spec(bot_id) {
            return Some((bot_id.to_string(), 1, min, max));
        }
        None
    }
    /// サイドバー上でグループ見出しに束ねる名前（レプリカが 2 台以上稼働しているときのみ親名を返し、1 台のときは単体行として空文字を返す）
    pub fn ui_group_name(&self, bot_id: &str) -> String {
        if let Some((g, _, _)) = self.legacy_group_of(bot_id) {
            return g;
        }
        if let Some((base, _, _, _)) = self.deployment_of(bot_id) {
            if self.deployment_members(&base).is_some_and(|m| m.len() >= 2) {
                return base;
            }
        }
        String::new()
    }
    /// `bots/` 内に現存する旧 `<group>-<i>` メンバーの番号一覧（昇順）
    fn existing_group_member_indices(&self, group: &str) -> Vec<usize> {
        let prefix = format!("{group}-");
        let mut idx: Vec<usize> = std::fs::read_dir(self.bots_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| {
                let bt = e.path().join("bot.toml");
                bt.is_file() || bt.symlink_metadata().is_ok()
            })
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|name| self.replica_parent_of(name).is_none())
            .filter_map(|name| name.strip_prefix(&prefix)?.parse::<usize>().ok())
            .filter(|&i| i >= 1)
            .collect();
        idx.sort_unstable();
        idx.dedup();
        idx
    }
    fn legacy_group_members(&self, group: &str) -> Option<Vec<String>> {
        let (min, _max) = self.group_size(group)?;
        let mut idx = self.existing_group_member_indices(group);
        let mut next_i = 1usize;
        while idx.len() < min {
            if !idx.contains(&next_i) {
                idx.push(next_i);
            }
            next_i += 1;
        }
        idx.sort_unstable();
        Some(idx.into_iter().map(|i| format!("{group}-{i}")).collect())
    }
    fn legacy_group_of(&self, bot_id: &str) -> Option<(String, usize, usize)> {
        let (g, i) = bot_id.rsplit_once('-')?;
        let i: usize = i.parse().ok()?;
        let (min, _) = self.group_size(g)?;
        self.legacy_group_members(g)?.iter().any(|m| m == bot_id).then(|| (g.to_string(), i, min))
    }
    /// 複数レプリカを持つ Bot（または旧ワーカーグループ）のメンバー一覧。単体（1 台かつ max_replicas == 1）なら None
    pub fn group_members(&self, group: &str) -> Option<Vec<String>> {
        if let Some(m) = self.legacy_group_members(group) {
            return Some(m);
        }
        let (min, max) = self.deployment_spec(group)?;
        if min > 1 || max > 1 || !self.existing_deployment_replica_indices(group).is_empty() {
            return self.deployment_members(group);
        }
        None
    }
    /// グループメンバー削除後の後始末（旧 `groups/` および統合レプリカの両対応）
    pub fn on_group_member_deleted(&self, group: &str, trash_dir: &Path) -> std::io::Result<bool> {
        let g_dir = self.groups_dir().join(group);
        if g_dir.exists() {
            let remaining = self.existing_group_member_indices(group).len();
            if remaining == 0 {
                std::fs::rename(&g_dir, trash_dir.join("group"))?;
                return Ok(true);
            }
            if let Some((min, _)) = self.group_size(group) {
                if min > remaining {
                    rewrite_toml_int_key(&g_dir.join("bot.toml"), "workers", remaining)?;
                }
            }
            return Ok(false);
        }
        if let Some((min, _)) = self.deployment_spec(group) {
            let remaining = 1 + self.existing_deployment_replica_indices(group).len();
            if min > remaining {
                let toml_path = self.bot_dir(group).join("bot.toml");
                rewrite_toml_int_key(&toml_path, "replicas", remaining)?;
                rewrite_toml_int_key(&toml_path, "workers", remaining)?;
            }
        }
        Ok(false)
    }
    /// bot_id が複数レプリカ Deployment（または旧ワーカーグループ）のメンバーなら `(親名, 番号, 最小レプリカ数)`
    pub fn group_of(&self, bot_id: &str) -> Option<(String, usize, usize)> {
        if let Some(x) = self.legacy_group_of(bot_id) {
            return Some(x);
        }
        let (base, idx, min, max) = self.deployment_of(bot_id)?;
        if min > 1 || max > 1 || idx >= 2 || !self.existing_deployment_replica_indices(&base).is_empty() {
            Some((base, idx, min))
        } else {
            None
        }
    }
    /// スケール管理対象の全 Deployment / 旧ワーカーグループ名一覧
    pub fn groups(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.groups_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|g| self.group_size(g).is_some())
            .collect();
        for e in std::fs::read_dir(self.bots_dir()).into_iter().flatten().flatten() {
            let Ok(id) = e.file_name().into_string() else { continue };
            if let Some((min, max)) = self.deployment_spec(&id) {
                if (min > 1 || max > 1 || !self.existing_deployment_replica_indices(&id).is_empty()) && !v.contains(&id) {
                    v.push(id);
                }
            }
        }
        v.sort();
        v
    }
    /// 旧 `groups/<g>` メンバーのシンボリックリンクを作る
    fn link_member(&self, group: &str, id: &str) -> std::io::Result<()> {
        let dir = self.bot_dir(id);
        std::fs::create_dir_all(&dir)?;
        for f in ["bot.toml", "SOUL.md", "AGENTS.md", "MEMORY.md", "skills"] {
            let link = dir.join(f);
            if link.symlink_metadata().is_err() {
                std::os::unix::fs::symlink(Path::new("../../groups").join(group).join(f), &link)?;
            }
        }
        Ok(())
    }
    /// 統合 Deployment `<base>` の追加レプリカ `bots/<base>-<i>/` を作り、1 号機のファイルを相対シンボリックリンクで共有する
    pub fn link_replica(&self, base: &str, id: &str) -> std::io::Result<()> {
        if id == base {
            return Ok(());
        }
        let dir = self.bot_dir(id);
        std::fs::create_dir_all(&dir)?;
        for f in ["bot.toml", "SOUL.md", "AGENTS.md", "MEMORY.md", "skills"] {
            let link = dir.join(f);
            if link.symlink_metadata().is_err() {
                std::os::unix::fs::symlink(Path::new("..").join(base).join(f), &link)?;
            }
        }
        Ok(())
    }
    /// 各 Deployment / 旧グループのメンバーディレクトリを `bots/` に同期する
    pub fn sync_groups(&self) -> std::io::Result<()> {
        for g in self.groups() {
            if self.group_size(&g).is_some() {
                for m in self.legacy_group_members(&g).unwrap_or_default() {
                    self.link_member(&g, &m)?;
                }
            } else if let Some(members) = self.deployment_members(&g) {
                for m in members {
                    self.link_replica(&g, &m)?;
                }
            }
        }
        Ok(())
    }
    /// レプリカ間で共有する CLI 認証ディレクトリ（`.claude`・`.codex`・`.config/gh`）のマウント一覧
    pub fn group_auth_mounts(&self, bot_id: &str) -> Vec<String> {
        let Some((g, _, _)) = self.group_of(bot_id) else { return vec![] };
        let auth_base = if self.group_size(&g).is_some() { self.groups_dir().join(&g).join("auth") } else { self.bot_dir(&g).join("auth") };
        let mut out = vec![];
        for d in [".claude", ".codex", ".config/gh"] {
            let host = auth_base.join(d);
            if std::fs::create_dir_all(&host).is_err() {
                continue;
            }
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&host, std::fs::Permissions::from_mode(0o2770));
            out.push(format!("{}:/workspace/.botness-home/{d}", host.display()));
        }
        out
    }
    /// グループまたは Deployment にレプリカを 1 台足す（`max_replicas` / `max_workers` まで）。足した `bot_id` を返す
    pub fn scale_up_group(&self, group: &str) -> std::io::Result<Option<String>> {
        if let (Some((_, max)), Some(members)) = (self.group_size(group), self.legacy_group_members(group)) {
            if members.len() >= max {
                return Ok(None);
            }
            let Some(i) = (1..=max).find(|i| !members.iter().any(|m| m == &format!("{group}-{i}"))) else { return Ok(None) };
            let id = format!("{group}-{i}");
            self.link_member(group, &id)?;
            return Ok(Some(id));
        }
        let (Some((_, max)), Some(members)) = (self.deployment_spec(group), self.deployment_members(group)) else { return Ok(None) };
        if members.len() >= max {
            return Ok(None);
        }
        let Some(i) = (2..=max).find(|i| !members.iter().any(|m| m == &format!("{group}-{i}"))) else { return Ok(None) };
        let id = format!("{group}-{i}");
        self.link_replica(group, &id)?;
        Ok(Some(id))
    }
    /// 旧 `~/.botness/groups/<g>/` を統合 Deployment `~/.botness/bots/<g>/` へ無停止移行する。
    /// 移行した `(旧1号機ID "<g>-1", 新本体ID "<g>")` の組を返す
    pub fn migrate_legacy_groups(&self) -> std::io::Result<Vec<(String, String)>> {
        let mut migrated = Vec::new();
        let Ok(rd) = std::fs::read_dir(self.groups_dir()) else { return Ok(migrated) };
        for entry in rd.flatten() {
            let Ok(g) = entry.file_name().into_string() else { continue };
            if self.group_size(&g).is_none() || self.bot_dir(&g).exists() {
                continue;
            }
            let g_dir = self.groups_dir().join(&g);
            let toml_path = g_dir.join("bot.toml");
            if let Ok(src) = std::fs::read_to_string(&toml_path) {
                let converted = rename_legacy_replica_keys(&src);
                std::fs::write(&toml_path, converted)?;
            }
            let first_id = format!("{g}-1");
            let first_dir = self.bot_dir(&first_id);
            if first_dir.exists() {
                if let Ok(frd) = std::fs::read_dir(&first_dir) {
                    for fe in frd.flatten() {
                        let p = fe.path();
                        let is_link = std::fs::symlink_metadata(&p).is_ok_and(|m| m.file_type().is_symlink());
                        if !is_link {
                            let dst = g_dir.join(fe.file_name());
                            if !dst.exists() {
                                let _ = std::fs::rename(&p, dst);
                            }
                        }
                    }
                }
                let _ = std::fs::remove_dir_all(&first_dir);
            }
            std::fs::create_dir_all(self.bots_dir())?;
            std::fs::rename(&g_dir, self.bot_dir(&g))?;
            let ws_first = self.workspace(&first_id);
            let ws_base = self.workspace(&g);
            if ws_first.exists() && !ws_base.exists() {
                let _ = std::fs::rename(&ws_first, &ws_base);
            }
            // 既存の 2 号機以降 `<g>-2..` があればシンボリックリンク先を `../<g>/*` に張り替える
            let prefix = format!("{g}-");
            for be in std::fs::read_dir(self.bots_dir()).into_iter().flatten().flatten() {
                let Ok(bname) = be.file_name().into_string() else { continue };
                let Some(idx) = bname.strip_prefix(&prefix).and_then(|s| s.parse::<usize>().ok()).filter(|&i| i >= 2) else {
                    continue;
                };
                let bdir = self.bot_dir(&format!("{g}-{idx}"));
                for f in ["bot.toml", "SOUL.md", "AGENTS.md", "MEMORY.md", "skills"] {
                    let lp = bdir.join(f);
                    if std::fs::read_link(&lp).ok().and_then(|p| p.to_str().map(String::from)).is_some_and(|s| s.contains("../../groups/")) {
                        let _ = std::fs::remove_file(&lp);
                        let _ = std::os::unix::fs::symlink(Path::new("..").join(&g).join(f), &lp);
                    }
                }
            }
            migrated.push((first_id, g));
        }
        if std::fs::read_dir(self.groups_dir()).is_ok_and(|mut r| r.next().is_none()) {
            let _ = std::fs::remove_dir(self.groups_dir());
        }
        Ok(migrated)
    }
    pub fn bot_dir(&self, bot: &str) -> PathBuf {
        self.bots_dir().join(bot)
    }
    /// /focuson（人）か focus_on（Bot）で決めた作業場所（コンテナ内の絶対パス）。無ければ /workspace。
    /// bash の既定の cwd、相対パスの基点、ワークスペース欄で走査する場所に使う
    pub fn focus(&self, bot: &str) -> String {
        std::fs::read_to_string(self.bot_dir(bot).join("focus"))
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| self.container_to_host(bot, s).is_some())
            .unwrap_or("/workspace".into())
    }
    /// コンテナ内の /workspace と /shared の下の場所を、ホスト側の場所に直す。それ以外は None
    pub fn container_to_host(&self, bot: &str, path: &str) -> Option<PathBuf> {
        [("/workspace", self.workspace(bot)), ("/shared", self.shared())].into_iter().find_map(|(root, host)| {
            let rest = path.strip_prefix(root)?;
            match rest.strip_prefix('/') {
                _ if rest.is_empty() => Some(host),
                Some(rel) => Some(host.join(rel)),
                None => None,
            }
        })
    }
    /// 作業場所を変える。path は /workspace からの相対パスか、/workspace・/shared の下の絶対パス。None で /workspace に戻す。戻り値は新しい作業場所
    pub fn set_focus(&self, bot: &str, path: Option<&str>) -> anyhow::Result<String> {
        let file = self.bot_dir(bot).join("focus");
        let Some(p) = path.map(str::trim).filter(|p| !p.is_empty()) else {
            let _ = std::fs::remove_file(&file);
            return Ok("/workspace".into());
        };
        let f = crate::tools::norm_path("/workspace", p);
        let host = self.container_to_host(bot, &f).ok_or_else(|| anyhow::anyhow!("`{p}` is outside /workspace and /shared"))?;
        anyhow::ensure!(host.is_dir(), "`{f}` is not a directory");
        std::fs::write(&file, &f)?;
        Ok(f)
    }
    /// focus をホスト側の場所に直す
    pub fn focus_host(&self, bot: &str) -> PathBuf {
        self.container_to_host(bot, &self.focus(bot)).unwrap_or_else(|| self.workspace(bot))
    }

    /// Bot が作った Webhook（名前 → 推測できない ID と、あれば署名の secret）。bots/<bot_id>/webhooks.json
    pub fn webhooks(&self, bot: &str) -> std::collections::BTreeMap<String, Hook> {
        std::fs::read_to_string(self.bot_dir(bot).join("webhooks.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
    }
    pub fn save_webhooks(&self, bot: &str, hooks: &std::collections::BTreeMap<String, Hook>) -> anyhow::Result<()> {
        std::fs::write(self.bot_dir(bot).join("webhooks.json"), serde_json::to_string_pretty(hooks)?)?;
        Ok(())
    }
    /// Webhook の ID から (bot_id, 名前, Webhook) を引く
    pub fn find_webhook(&self, id: &str) -> Option<(String, String, Hook)> {
        self.list_bots().into_iter().find_map(|b| self.webhooks(&b).into_iter().find(|(_, h)| h.id() == id).map(|(n, h)| (b, n, h)))
    }

    /// 永続コンテナ名。既定の ~/.botness なら botness-<bot_id>、別の場所なら場所のハッシュを挟んで衝突を避ける
    pub fn container_name(&self, bot: &str) -> String {
        let default = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".botness");
        if self.root == default {
            return format!("botness-{bot}");
        }
        // FNV-1a（Rust のバージョンをまたいでも値が変わらない）
        let h = self.root.to_string_lossy().bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
        format!("botness-{:08x}-{bot}", h as u32)
    }

    /// bots/ 以下のディレクトリ名（= bot_id）一覧
    pub fn list_bots(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(self.bots_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().join("bot.toml").is_file())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|id| valid_bot_id(id))
            .collect();
        v.sort();
        v
    }
}

pub fn valid_bot_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

#[derive(Debug, Clone, Deserialize)]
pub struct Provider {
    /// "openai_compat" | "anthropic" | "gemini" | "acp"
    pub kind: String,
    pub base_url: Option<String>,
    pub api_key_env: Option<String>,
    /// T3 Code 式の表示名（例: "Claude Work", "Claude OpenRouter", "Local Qwenling"）
    #[serde(default)]
    pub display_name: Option<String>,
    /// プロバイダーの有効・無効（省略時は true）
    #[serde(default)]
    pub enabled: Option<bool>,
    /// `kind = "acp"` のときのドライバ（"claude" | "codex" | "opencode" | "gemini" | "pi" | "kiro" | "custom"）
    #[serde(default)]
    pub driver: Option<String>,
    /// `kind = "acp"` のバイナリパス上書き（PATH 外の CLI や任意ローカル ACP コマンド用）
    #[serde(default)]
    pub binary_path: Option<String>,
    /// `kind = "acp"` の追加起動引数
    #[serde(default)]
    pub args: Vec<String>,
    /// `kind = "acp"` に渡す非秘匿の環境変数（`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `ANTHROPIC_BASE_URL` など）
    #[serde(default)]
    pub env: std::collections::BTreeMap<String, String>,
    /// `~/.botness/.env` からこの ACP インスタンスに引き渡す秘匿環境変数名のリスト
    #[serde(default)]
    pub secret_envs: Vec<String>,
    /// モデルピッカーに追加表示するカスタムモデル ID のリスト（T3 Code の Custom models 相当）
    #[serde(default)]
    pub custom_models: Vec<String>,
    /// openai_compat で、ツールの呼び出しと結果を普通の文として送る。
    /// role = "tool" や tool_calls の履歴をモデルに渡さないプロバイダ向け（渡らないとモデルは同じツールを呼び続ける）
    #[serde(default)]
    pub tool_history_as_text: bool,
    /// 1 回の応答の出力トークン上限（思考を含む）。省略時、openai_compat は送らない（プロバイダの既定値になる）、
    /// anthropic は 16000
    pub max_tokens: Option<u64>,
    /// 1 分あたりのリクエスト上限。この daemon でこのプロバイダを使う全 Bot で分け合う（無料枠などの上限に合わせる）
    pub requests_per_minute: Option<u32>,
    /// anthropic で拡張思考（thinking）を使うときのトークン数（1024 以上）。省略すると使わない
    pub thinking_budget: Option<u32>,
    /// LLM ストリームで次のチャンクが届かないまま打ち切って再試行するまでの秒数（既定 180 秒）
    pub stream_idle_timeout_secs: Option<u64>,
}

impl Default for Provider {
    fn default() -> Self {
        Provider {
            kind: "openai_compat".into(),
            base_url: None,
            api_key_env: None,
            display_name: None,
            enabled: None,
            driver: None,
            binary_path: None,
            args: vec![],
            env: Default::default(),
            secret_envs: vec![],
            custom_models: vec![],
            tool_history_as_text: false,
            max_tokens: None,
            requests_per_minute: None,
            thinking_budget: None,
            stream_idle_timeout_secs: None,
        }
    }
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct GlobalConfig {
    /// 全 Bot の既定。bot.toml と同じ形で書く（[defaults.approval] なども可）
    #[serde(default)]
    pub defaults: toml::Table,
    /// 名前付きの設定の束。bot.toml の `extends = "<名前>"` で受け継ぐ。[defaults] の上、bot.toml の下に重なる
    #[serde(default)]
    pub profiles: HashMap<String, toml::Table>,
    #[serde(default)]
    pub providers: HashMap<String, Provider>,
    /// botness-runner（musl 静的バイナリ）の場所。省略時は実行ファイルと同じディレクトリ
    pub runner_path: Option<PathBuf>,
    /// 指定すると daemon.sock に加えて TCP でも待ち受ける（例 "127.0.0.1:7878"）。Windows のデスクトップアプリ用
    pub daemon_tcp: Option<String>,
    /// 指定するとリレー（例 "https://relay.example.com"）に接続し、ペアリングした端末からの E2EE の接続を受ける
    pub relay_url: Option<String>,
    /// モデル ID ごとの値段（USD / 100 万トークン）。使用量の画面で費用を出すのに使う。無いモデルはトークン数だけ出す
    #[serde(default)]
    pub prices: HashMap<String, Price>,
    /// 管理者の制限。全 Bot に効き、bot.toml・[defaults]・[profiles] では緩められない
    #[serde(default)]
    pub policy: Policy,
}

/// config.toml の [policy]
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Policy {
    /// どの Bot も使えないツール（glob）。approval.deny に足す
    #[serde(default)]
    pub deny_tools: Vec<String>,
    /// どの Bot でも必ず人の承認を求めるツール（glob）。approval.allow に挙げても効かない
    #[serde(default)]
    pub ask_tools: Vec<String>,
    /// 使ってよいプロバイダ（[providers] の名前）。空なら制限しない
    #[serde(default)]
    pub allowed_providers: Vec<String>,
    /// 使ってよい Docker イメージ（末尾の * で前方一致）。空なら制限しない
    #[serde(default)]
    pub allowed_images: Vec<String>,
    /// true なら run_as_root を使えない
    #[serde(default)]
    pub forbid_root: bool,
    /// true なら unattended（人が答えない前提で動かす）を使えない
    #[serde(default)]
    pub forbid_unattended: bool,
    /// true なら全 Bot のコンテナでネットワークを切る（--network=none）
    #[serde(default)]
    pub forbid_network: bool,
    /// コンテナのメモリ上限（例 "4g", "512m"）。Bot 側でこれより大きくできない
    pub max_memory: Option<String>,
    /// コンテナの CPU 上限（例 2.0）。Bot 側でこれより大きくできない
    pub max_cpus: Option<f64>,
    /// コンテナのプロセス数上限（例 512）。Bot 側でこれより大きくできない
    pub max_pids: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Price {
    pub input: f64,
    pub output: f64,
    /// 省略時は input と同じ
    pub cache_read: Option<f64>,
    pub cache_write: Option<f64>,
}

impl Price {
    /// input はキャッシュ分を含む入力トークン総数
    pub fn cost(&self, input: u64, output: u64, cache_read: u64, cache_write: u64) -> f64 {
        let plain = input.saturating_sub(cache_read + cache_write) as f64;
        (plain * self.input
            + cache_read as f64 * self.cache_read.unwrap_or(self.input)
            + cache_write as f64 * self.cache_write.unwrap_or(self.input)
            + output as f64 * self.output)
            / 1e6
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Approval {
    #[serde(default = "ask")]
    pub mcp_default: String,
    #[serde(default)]
    pub allow: Vec<String>,
    #[serde(default)]
    pub deny: Vec<String>,
    /// config.toml の [policy] ask_tools（allow より強い）
    #[serde(skip)]
    pub force_ask: Vec<String>,
}

fn ask() -> String {
    "ask".into()
}

impl Default for Approval {
    fn default() -> Self {
        Approval { mcp_default: ask(), allow: vec![], deny: vec![], force_ask: vec![] }
    }
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct BotToml {
    pub name: Option<String>,
    pub model_provider: Option<String>,
    pub model_id: Option<String>,
    pub context_window: Option<u64>,
    pub docker_image: Option<String>,
    pub max_steps_per_wake: Option<usize>,
    /// 画面での色（"#rrggbb"）とアイコン（絵文字や 1〜2 文字）。省略時は bot_id から色を決め、名前の頭文字を出す
    pub color: Option<String>,
    pub icon: Option<String>,
    /// ベンチマーク用。ほかの Bot（bot_id）のコンテナと作業領域を共有する
    pub container: Option<String>,
    /// ベンチマーク用。Docker 既定の権限で起動し、コマンドを root で実行する
    pub run_as_root: Option<bool>,
    /// ベンチマーク用。承認は自動で通し、ask_user には「人がいない」と返す
    pub unattended: Option<bool>,
    /// condense と促す注記を使うか（既定 true）。false で自動の Compaction を 75% で動かす
    pub condense: Option<bool>,
    /// コンテナのメモリ上限（Docker の --memory と同じ形式、例 "2g", "512m"）
    pub memory_limit: Option<String>,
    /// コンテナの CPU 上限（Docker の --cpus、例 2.0）
    pub cpus: Option<f64>,
    /// コンテナのプロセス数上限（Docker の --pids-limit、例 256）
    pub pids_limit: Option<u64>,
    /// コンテナのネットワーク（例 "none", "bridge"。"host" は不可）
    pub network: Option<String>,
    /// 実行権限モード: "ask"（既定）| "auto"（承認を自動で通す）| "plan"（読取専用・カーネルで書込禁止）
    pub permission_mode: Option<String>,
    /// 指定した分数だけアイドル状態が続いたらコンテナを自動休止し、次の仕事で自動復帰する（0 または省略で無効）
    pub idle_stop_minutes: Option<u64>,
    /// コンテナに足すバインドマウント（docker -v の形式、例 "~/.gitconfig:/etc/gitconfig:ro"）。コンテナを作り直すと効く
    #[serde(default)]
    pub mounts: Vec<String>,
    /// 省略時 "builtin"。"acp:claude" / "acp:codex" / "acp:gemini" か "acp:<コマンド>" でコンテナ内の ACP エージェントに任せる
    pub harness: Option<String>,
    /// ACP エージェントのモデル（エージェントが選ばせる値。デスクトップアプリのモデルの切り替えで書く）。省略時はエージェントの既定
    pub agent_model: Option<String>,
    #[serde(default)]
    pub approval: Approval,
    /// 秘密の値の確かめ方（名前 → コンテナ内で走らせるコマンド）。人が入れた値は、これが 0 で終わったときだけ保存する
    #[serde(default)]
    pub secret_checks: std::collections::BTreeMap<String, String>,
}

/// config.toml と bot.toml を重ねた結果
#[derive(Debug, Clone)]
pub struct BotConfig {
    pub bot_id: String,
    pub name: String,
    pub provider_name: String,
    pub provider: Provider,
    pub model_id: String,
    pub context_window: u64,
    pub docker_image: String,
    pub max_steps_per_wake: usize,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub container: Option<String>,
    pub run_as_root: bool,
    pub unattended: bool,
    pub condense: bool,
    pub memory_limit: Option<String>,
    pub cpus: Option<f64>,
    pub pids_limit: Option<u64>,
    pub network: Option<String>,
    /// "ask" | "auto" | "plan"
    pub permission_mode: String,
    /// アイドル自動休止（分）。None または Some(0) なら無効
    pub idle_stop_minutes: Option<u64>,
    pub mounts: Vec<String>,
    /// Bot を動かす仕組み: "builtin"（botness 自前のループ）か "acp:<agent>"（コンテナ内の ACP エージェント）
    pub harness: String,
    /// ACP エージェントの起動コマンド（`harness` が `"acp:..."` のとき解決済み、`builtin` は `None`）
    pub acp_cmd: Option<String>,
    /// ACP エージェントに追加で渡す環境変数（`[providers.<id>]` と `.env` から解決）
    pub acp_env: Vec<(String, String)>,
    /// ACP エージェントのモデル（bot.toml の agent_model）。None ならエージェントの既定
    pub agent_model: Option<String>,
    /// bash の root（apt など）を使えるか。[policy] forbid_root で false
    pub allow_root: bool,
    pub approval: Approval,
    pub secret_checks: std::collections::BTreeMap<String, String>,
}

fn read_toml<T: for<'de> Deserialize<'de> + Default>(path: &Path, required: bool) -> Result<T, String> {
    match std::fs::read_to_string(path) {
        Ok(s) => toml::from_str(&s).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if !required && e.kind() == std::io::ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

pub fn load_global(home: &Home) -> Result<GlobalConfig, String> {
    read_toml(&home.config_toml(), false)
}

/// bot_id が None なら bot.toml を使わずに config.toml だけで組み立てる（ヘッドレス実行用）
pub fn load_bot(home: &Home, bot_id: Option<&str>) -> Result<BotConfig, String> {
    let g = load_global(home)?;
    // [defaults] → [profiles.<extends>] → bot.toml の順に重ねる
    let mut merged = g.defaults.clone();
    for k in ["name", "replicas", "max_replicas", "workers", "max_workers"] {
        merged.remove(k);
    }
    if let Some(id) = bot_id {
        if !valid_bot_id(id) {
            return Err(format!("bad bot_id `{id}`: only [a-z0-9_-] allowed"));
        }
        let mut own: toml::Table = read_toml(&home.bot_dir(id).join("bot.toml"), true)?;
        let had_legacy_workers = own.remove("workers").is_some();
        own.remove("max_workers");
        own.remove("replicas");
        own.remove("max_replicas");
        if let Some((base, idx)) = home.replica_parent_of(id) {
            // 2 号機以降のレプリカは 1 号機と bot.toml を共有するため、SQLite の UNIQUE(name) を満たす一意名にする
            match own.get("name").and_then(|v| v.as_str()).map(str::trim) {
                Some(n) if !n.is_empty() && n != base => {
                    own.insert("name".into(), toml::Value::String(format!("{n} #{idx}")));
                }
                _ => {
                    own.remove("name");
                }
            }
        } else if had_legacy_workers && home.legacy_group_of(id).is_some() {
            // 旧 groups/<g>/bot.toml メンバーは従来通り bot_id を名前にする
            own.remove("name");
        }
        if let Some(p) = own.remove("extends") {
            let p = p.as_str().ok_or("bot.toml: extends must be a string")?;
            let profile = g.profiles.get(p).ok_or_else(|| format!("profile `{p}` not defined in config.toml"))?;
            let mut prof = profile.clone();
            for k in ["replicas", "max_replicas", "workers", "max_workers"] {
                prof.remove(k);
            }
            merge(&mut merged, prof);
        }
        merge(&mut merged, own);
    }
    let bot: BotToml = merged.try_into().map_err(|e| format!("bot config: {e}"))?;
    let harness = bot.harness.map(|h| h.trim().to_string()).filter(|h| !h.is_empty()).unwrap_or_else(|| "builtin".into());
    let dotenv = load_env(home);
    let (acp_cmd, acp_env) = if harness == "builtin" {
        (None, vec![])
    } else {
        match crate::acp::resolve_acp_harness(&harness, &g.providers, &dotenv) {
            Some((cmd, env)) => (Some(cmd), env),
            None => return Err(format!("unknown harness `{harness}` (expected builtin or acp:<agent>, e.g. acp:claude)")),
        }
    };
    let provider_name = bot.model_provider;
    let provider = match &provider_name {
        Some(n) => match g.providers.get(n).cloned() {
            Some(pr) if pr.kind == "acp" && harness != "builtin" => Provider::default(),
            Some(pr) => pr,
            None if harness != "builtin" => Provider::default(),
            None => return Err(format!("provider `{n}` not defined in config.toml")),
        },
        None => Provider::default(),
    };
    if harness == "builtin" && !["openai_compat", "anthropic", "gemini"].contains(&provider.kind.as_str()) {
        return Err(format!("unknown provider kind `{}`", provider.kind));
    }
    let id = bot_id.unwrap_or("headless").to_string();
    // 管理者の制限（[policy]）。破る設定の Bot は動かさない
    let p = &g.policy;
    let pname = provider_name.clone().unwrap_or_else(|| "default".into());
    if !p.allowed_providers.is_empty() && !p.allowed_providers.contains(&pname) {
        return Err(format!("provider `{pname}` is not allowed by [policy] allowed_providers in config.toml"));
    }
    let image = bot.docker_image.clone().unwrap_or_else(|| "ubuntu:24.04".into());
    let image_ok = |pat: &String| match pat.strip_suffix('*') {
        Some(prefix) => image.starts_with(prefix),
        None => *pat == image,
    };
    if !p.allowed_images.is_empty() && !p.allowed_images.iter().any(image_ok) {
        return Err(format!("docker_image `{image}` is not allowed by [policy] allowed_images in config.toml"));
    }
    if p.forbid_root && bot.run_as_root == Some(true) {
        return Err("run_as_root is forbidden by [policy] in config.toml".into());
    }
    if p.forbid_unattended && bot.unattended == Some(true) {
        return Err("unattended is forbidden by [policy] in config.toml".into());
    }
    let permission_mode = match bot.permission_mode.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some("ask") => "ask".to_string(),
        Some("auto") => {
            if p.forbid_unattended {
                return Err("permission_mode = \"auto\" is forbidden by [policy] forbid_unattended in config.toml".into());
            }
            "auto".to_string()
        }
        Some("plan") => "plan".to_string(),
        Some(other) => return Err(format!("unknown permission_mode `{other}` (expected ask, auto, or plan)")),
        None => {
            if bot.unattended == Some(true) {
                "auto".into()
            } else {
                "ask".into()
            }
        }
    };
    let idle_stop_minutes = bot.idle_stop_minutes.filter(|&m| m > 0);
    let network = match (p.forbid_network, bot.network) {
        (true, Some(n)) if n != "none" => return Err(format!("network `{n}` is forbidden by [policy] forbid_network in config.toml")),
        (true, _) => Some("none".into()),
        (false, Some(n)) => {
            if n == "host" || n.starts_with("container:") {
                return Err(format!("network `{n}` is not allowed"));
            }
            Some(n)
        }
        (false, None) => None,
    };
    let memory_limit = match (&p.max_memory, bot.memory_limit) {
        (Some(max), Some(want)) => {
            let max_b = parse_memory_bytes(max).ok_or_else(|| format!("[policy] max_memory `{max}` is invalid"))?;
            let want_b = parse_memory_bytes(&want).ok_or_else(|| format!("memory_limit `{want}` is invalid"))?;
            if want_b > max_b {
                return Err(format!("memory_limit `{want}` exceeds [policy] max_memory `{max}`"));
            }
            Some(want)
        }
        (Some(max), None) => {
            let _ = parse_memory_bytes(max).ok_or_else(|| format!("[policy] max_memory `{max}` is invalid"))?;
            Some(max.clone())
        }
        (None, Some(want)) => {
            let _ = parse_memory_bytes(&want).ok_or_else(|| format!("memory_limit `{want}` is invalid"))?;
            Some(want)
        }
        (None, None) => None,
    };
    let cpus = match (p.max_cpus, bot.cpus) {
        (Some(max), Some(want)) => {
            if want <= 0.0 || !want.is_finite() {
                return Err(format!("cpus `{want}` must be positive"));
            }
            if want > max {
                return Err(format!("cpus `{want}` exceeds [policy] max_cpus `{max}`"));
            }
            Some(want)
        }
        (Some(max), None) => Some(max),
        (None, Some(want)) => {
            if want <= 0.0 || !want.is_finite() {
                return Err(format!("cpus `{want}` must be positive"));
            }
            Some(want)
        }
        (None, None) => None,
    };
    let pids_limit = match (p.max_pids, bot.pids_limit) {
        (Some(max), Some(want)) => {
            if want == 0 || want > max {
                return Err(format!("pids_limit `{want}` exceeds [policy] max_pids `{max}`"));
            }
            Some(want)
        }
        (Some(max), None) => Some(max),
        (None, Some(want)) => {
            if want == 0 {
                return Err("pids_limit must be positive".into());
            }
            Some(want)
        }
        (None, None) => None,
    };
    let mut approval = bot.approval;
    approval.deny.extend(p.deny_tools.iter().cloned());
    approval.force_ask = p.ask_tools.clone();
    Ok(BotConfig {
        name: bot.name.unwrap_or_else(|| id.clone()),
        bot_id: id,
        provider_name: provider_name.unwrap_or_else(|| "default".into()),
        provider,
        model_id: bot.model_id.unwrap_or_else(|| "gpt-6.3-astra".into()),
        context_window: bot.context_window.unwrap_or(200_000),
        docker_image: bot.docker_image.unwrap_or_else(|| "ubuntu:24.04".into()),
        max_steps_per_wake: bot.max_steps_per_wake.unwrap_or(150),
        color: bot.color,
        icon: bot.icon,
        container: bot.container,
        run_as_root: bot.run_as_root.unwrap_or(false),
        unattended: bot.unattended.unwrap_or(false),
        condense: bot.condense.unwrap_or(true),
        memory_limit,
        cpus,
        pids_limit,
        network,
        permission_mode,
        idle_stop_minutes,
        mounts: bot.mounts,
        harness,
        acp_cmd,
        acp_env,
        agent_model: bot.agent_model.map(|m| m.trim().to_string()).filter(|m| !m.is_empty()),
        allow_root: !p.forbid_root,
        approval,
        secret_checks: bot.secret_checks,
    })
}

/// リポジトリ内の `.botness/project.toml`（T3 Code の `t3.json` 相当）
#[derive(Debug, Default, Clone)]
pub struct ProjectConfig {
    pub worktree_setup: Option<String>,
    pub scripts: Vec<ProjectScriptDef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectScriptDef {
    pub name: String,
    pub cmd: String,
    pub description: String,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawScript {
    Cmd(String),
    Table {
        cmd: String,
        #[serde(default)]
        description: String,
    },
}

#[derive(Debug, Default, Deserialize)]
struct RawProjectToml {
    worktree_setup: Option<String>,
    #[serde(default)]
    scripts: std::collections::BTreeMap<String, RawScript>,
}

/// `<repo_dir>/.botness/project.toml` を読む。無ければ None、壊れていれば None（安全側）
pub fn load_project_config(repo_dir: &Path) -> Option<ProjectConfig> {
    let text = std::fs::read_to_string(repo_dir.join(".botness").join("project.toml")).ok()?;
    parse_project_toml(&text).ok()
}

pub fn parse_project_toml(text: &str) -> Result<ProjectConfig, String> {
    let raw: RawProjectToml = toml::from_str(text).map_err(|e| format!("project.toml: {e}"))?;
    let scripts = raw
        .scripts
        .into_iter()
        .map(|(name, s)| match s {
            RawScript::Cmd(cmd) => ProjectScriptDef { name, cmd, description: String::new() },
            RawScript::Table { cmd, description } => ProjectScriptDef { name, cmd, description },
        })
        .filter(|s| !s.cmd.trim().is_empty())
        .collect();
    Ok(ProjectConfig { worktree_setup: raw.worktree_setup.filter(|s| !s.trim().is_empty()), scripts })
}

/// Docker の --memory 形式（例 "512m", "4g", "1024k", "1048576"）をバイト数に直す
pub fn parse_memory_bytes(s: &str) -> Option<u64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let (num, mult) = match s.as_bytes().last().map(|b| b.to_ascii_lowercase()) {
        Some(b'k') => (&s[..s.len() - 1], 1024u64),
        Some(b'm') => (&s[..s.len() - 1], 1024u64 * 1024),
        Some(b'g') => (&s[..s.len() - 1], 1024u64 * 1024 * 1024),
        Some(b'b') => (&s[..s.len() - 1], 1u64),
        _ => (s, 1u64),
    };
    let v: u64 = num.parse().ok()?;
    (v > 0).then(|| v.checked_mul(mult)).flatten()
}

/// over で base を上書きする。テーブルは中身ごとに重ね、それ以外（配列も）は丸ごと置き換える
fn merge(base: &mut toml::Table, over: toml::Table) {
    for (k, v) in over {
        match (base.get_mut(&k), v) {
            (Some(toml::Value::Table(b)), toml::Value::Table(o)) => merge(b, o),
            (_, v) => {
                base.insert(k, v);
            }
        }
    }
}

/// `.env`（KEY=VALUE 行）とプロセス環境変数。プロセス側が優先
pub fn load_env(home: &Home) -> HashMap<String, String> {
    let mut m: HashMap<String, String> = HashMap::new();
    if let Ok(s) = std::fs::read_to_string(home.env_file()) {
        for line in s.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let line = line.strip_prefix("export ").unwrap_or(line);
            if let Some((k, v)) = line.split_once('=') {
                let v = v.trim();
                let v = v.strip_prefix('"').and_then(|v| v.strip_suffix('"')).unwrap_or(v);
                m.insert(k.trim().to_string(), v.to_string());
            }
        }
    }
    m.extend(std::env::vars());
    m
}

/// `${VAR}` を展開する。未定義はエラー
pub fn expand_env(s: &str, env: &HashMap<String, String>) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("${") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let j = after.find('}').ok_or_else(|| format!("unterminated ${{ in `{s}`"))?;
        let name = &after[..j];
        out.push_str(env.get(name).ok_or_else(|| format!("environment variable `{name}` is not set"))?);
        rest = &after[j + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, Deserialize)]
pub struct McpServerConfig {
    #[serde(default = "stdio")]
    pub transport: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub env: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub headers: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
}

fn stdio() -> String {
    "stdio".into()
}

#[derive(Debug, Default, Clone, PartialEq, Eq, serde::Serialize, Deserialize)]
pub struct McpJson {
    #[serde(default, rename = "mcpServers")]
    pub mcp_servers: HashMap<String, McpServerConfig>,
}

impl Home {
    /// 全 Bot 共通の `~/.botness/mcp.json`
    pub fn global_mcp_json(&self) -> PathBuf {
        self.root.join("mcp.json")
    }

    /// Bot 個別（複数レプリカの場合は親 `<base>` と共有）の `bots/<base>/mcp.json`
    pub fn bot_mcp_json(&self, bot_id: &str) -> PathBuf {
        let base = self.deployment_of(bot_id).map(|(b, _, _, _)| b).unwrap_or_else(|| bot_id.to_string());
        self.bot_dir(&base).join("mcp.json")
    }

    /// 全 Bot 共通の `~/.botness/skills/`
    pub fn global_skills_dir(&self) -> PathBuf {
        self.root.join("skills")
    }

    /// Bot 個別（複数レプリカの場合は親 `<base>` と共有）の `bots/<base>/skills/`
    pub fn bot_skills_dir(&self, bot_id: &str) -> PathBuf {
        let base = self.deployment_of(bot_id).map(|(b, _, _, _)| b).unwrap_or_else(|| bot_id.to_string());
        self.bot_dir(&base).join("skills")
    }
}

pub fn load_mcp_file(path: &Path) -> Result<McpJson, String> {
    match std::fs::read_to_string(path) {
        Ok(s) if s.trim().is_empty() => Ok(McpJson::default()),
        Ok(s) => serde_json::from_str(&s).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(McpJson::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

pub fn save_mcp_file(path: &Path, doc: &McpJson) -> Result<(), String> {
    if doc.mcp_servers.is_empty() {
        match std::fs::remove_file(path) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(_) => {}
        }
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    // キー順を安定させて保存する
    let mut servers = serde_json::Map::new();
    let mut keys: Vec<&String> = doc.mcp_servers.keys().collect();
    keys.sort();
    for k in keys {
        let v = serde_json::to_value(&doc.mcp_servers[k]).map_err(|e| e.to_string())?;
        servers.insert(k.clone(), v);
    }
    let root = serde_json::json!({ "mcpServers": servers });
    let pretty = serde_json::to_string_pretty(&root).map_err(|e| e.to_string())?;
    std::fs::write(path, format!("{pretty}\n")).map_err(|e| format!("{}: {e}", path.display()))
}

/// 全体 `~/.botness/mcp.json` と Bot 個別 `bots/<base>/mcp.json` を合成して有効な MCP サーバーのみ返す
pub fn load_mcp(home: &Home, bot_id: &str) -> Result<McpJson, String> {
    let global = load_mcp_file(&home.global_mcp_json())?;
    let mut merged: HashMap<String, McpServerConfig> = global.mcp_servers.into_iter().filter(|(_, c)| !c.disabled).collect();
    let per_bot = load_mcp_file(&home.bot_mcp_json(bot_id))?;
    for (name, cfg) in per_bot.mcp_servers {
        if cfg.disabled {
            merged.remove(&name);
        } else {
            merged.insert(name, cfg);
        }
    }
    Ok(McpJson { mcp_servers: merged })
}

fn rewrite_toml_int_key(path: &Path, target_key: &str, new_val: usize) -> std::io::Result<()> {
    let Ok(src) = std::fs::read_to_string(path) else { return Ok(()) };
    let mut changed = false;
    let updated: Vec<String> = src
        .lines()
        .map(|line| {
            let trimmed = line.trim_start();
            if !trimmed.starts_with('#') {
                if let Some((k, rest)) = trimmed.split_once('=') {
                    if k.trim() == target_key {
                        changed = true;
                        let comment = rest.find('#').map(|idx| format!(" {}", &rest[idx..])).unwrap_or_default();
                        return format!("{target_key} = {new_val}{comment}");
                    }
                }
            }
            line.to_string()
        })
        .collect();
    if changed {
        let mut out = updated.join("\n");
        if src.ends_with('\n') {
            out.push('\n');
        }
        std::fs::write(path, out)?;
    }
    Ok(())
}

fn rename_legacy_replica_keys(src: &str) -> String {
    let updated: Vec<String> = src
        .lines()
        .map(|line| {
            let trimmed = line.trim_start();
            if !trimmed.starts_with('#') {
                if let Some((k, rest)) = trimmed.split_once('=') {
                    let key = k.trim();
                    if key == "workers" {
                        return format!("replicas ={rest}");
                    } else if key == "max_workers" {
                        return format!("max_replicas ={rest}");
                    }
                }
            }
            line.to_string()
        })
        .collect();
    let mut out = updated.join("\n");
    if src.ends_with('\n') {
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn focus_maps_workspace_and_shared() {
        let dir = std::env::temp_dir().join(format!("bn-focus-{}", std::process::id()));
        let h = Home::new(&dir);
        std::fs::create_dir_all(h.shared().join("Leibniz")).unwrap();
        std::fs::create_dir_all(h.workspace("b").join("proj")).unwrap();
        std::fs::create_dir_all(h.bot_dir("b")).unwrap();
        assert_eq!(h.container_to_host("b", "/shared/Leibniz"), Some(h.shared().join("Leibniz")));
        assert_eq!(h.container_to_host("b", "/workspace"), Some(h.workspace("b")));
        assert_eq!(h.container_to_host("b", "/workspacefoo"), None);
        assert_eq!(h.container_to_host("b", "/etc"), None);
        assert_eq!(h.set_focus("b", Some("/shared/Leibniz")).unwrap(), "/shared/Leibniz");
        assert_eq!(h.focus_host("b"), h.shared().join("Leibniz"));
        assert_eq!(h.set_focus("b", Some("proj")).unwrap(), "/workspace/proj");
        assert!(h.set_focus("b", Some("../../etc")).is_err() && h.set_focus("b", Some("/shared/none")).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn bot_overrides_defaults_and_env_expands() {
        let home = Home::new(std::env::temp_dir().join(format!("botness-cfg-test-{}", std::process::id())));
        std::fs::create_dir_all(home.bot_dir("coder")).unwrap();
        std::fs::write(
            home.config_toml(),
            "[defaults]\nmodel_provider = \"a\"\nmodel_id = \"m1\"\ndocker_image = \"img\"\n\
             [defaults.approval]\nmcp_default = \"deny\"\n\
             [profiles.web]\ndocker_image = \"node\"\n[profiles.web.approval]\nallow = [\"mcp__w__*\"]\n\
             [providers.a]\nkind = \"openai_compat\"\nbase_url = \"http://a/v1\"\n\
             [providers.b]\nkind = \"anthropic\"\napi_key_env = \"K\"\n",
        )
        .unwrap();
        std::fs::write(
            home.bot_dir("coder").join("bot.toml"),
            "name = \"coder\"\nmodel_provider = \"b\"\nmodel_id = \"m2\"\n[approval]\nallow = [\"mcp__x__*\"]\n",
        )
        .unwrap();
        std::fs::write(home.env_file(), "# c\nFOO_TEST_VAR=\"bar\"\n").unwrap();

        let c = load_bot(&home, Some("coder")).unwrap();
        assert_eq!((c.model_id.as_str(), c.docker_image.as_str(), c.provider.kind.as_str()), ("m2", "img", "anthropic"));
        // [approval] は丸ごとではなく項目ごとに既定と重なる
        assert_eq!((c.approval.mcp_default.as_str(), c.approval.allow.as_slice()), ("deny", ["mcp__x__*".to_string()].as_slice()));
        std::fs::create_dir_all(home.bot_dir("web1")).unwrap();
        std::fs::write(home.bot_dir("web1").join("bot.toml"), "extends = \"web\"\nmodel_id = \"m3\"\n").unwrap();
        let w = load_bot(&home, Some("web1")).unwrap();
        assert_eq!((w.model_id.as_str(), w.docker_image.as_str(), w.name.as_str()), ("m3", "node", "web1"));
        assert_eq!(w.approval.allow, vec!["mcp__w__*"]);
        std::fs::write(home.bot_dir("web1").join("bot.toml"), "extends = \"nope\"\n").unwrap();
        assert!(load_bot(&home, Some("web1")).is_err());
        std::fs::remove_dir_all(home.bot_dir("web1")).unwrap();
        assert_eq!(load_bot(&home, None).unwrap().model_id, "m1");
        assert!(load_bot(&home, Some("missing")).is_err());
        assert!(load_bot(&home, Some("Bad/id")).is_err());
        assert_eq!(home.list_bots(), vec!["coder"]);
        assert!(
            home.container_name("coder").starts_with("botness-")
                && home.container_name("coder").ends_with("-coder")
                && home.container_name("coder") != "botness-coder"
        );
        let env = load_env(&home);
        assert_eq!(expand_env("Bearer ${FOO_TEST_VAR}!", &env).unwrap(), "Bearer bar!");
        assert!(expand_env("${NOPE_NOT_SET_X}", &env).is_err());
        std::fs::remove_dir_all(&home.root).unwrap();
    }
}

/// 環境変数として使える名前か（英大文字・数字・_、先頭は数字以外）
pub fn valid_secret_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit()) && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

#[cfg(test)]
mod secret_tests {
    #[test]
    fn secrets_round_trip_and_replace() {
        let dir = std::env::temp_dir().join(format!("bn-sec-{}", std::process::id()));
        let home = super::Home::new(&dir);
        std::fs::create_dir_all(home.bot_dir("b")).unwrap();
        home.save_secret("b", "API_KEY", "abc=1").unwrap();
        home.save_secret("b", "OTHER", "x").unwrap();
        home.save_secret("b", "API_KEY", "def").unwrap();
        assert_eq!(home.secrets("b"), vec![("OTHER".into(), "x".into()), ("API_KEY".into(), "def".into())]);
        assert!(home.save_secret("b", "bad name", "x").is_err());
        assert!(home.save_secret("b", "OK", "two\nlines").is_err());
        assert!(home.save_secret("b", "OK", "").is_err());
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(home.secrets_file("b")).unwrap().permissions()) & 0o777, 0o600);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[cfg(test)]
mod hook_tests {
    use super::Hook;
    use serde_json::json;

    #[test]
    fn filter_matches_body_paths_headers_and_lists() {
        let f = json!({"action": ["opened", "reopened"], "pull_request.base.ref": "main", "header.x-github-event": "pull_request", "number": 7});
        let h = Hook::new("id".into(), None, serde_json::from_value(f).unwrap());
        let headers = json!({"x-github-event": "pull_request"});
        let body = json!({"action": "reopened", "number": 7, "pull_request": {"base": {"ref": "main"}}});
        assert!(h.accepts(&headers, &body));
        assert!(!h.accepts(&headers, &json!({"action": "closed", "number": 7, "pull_request": {"base": {"ref": "main"}}})));
        assert!(!h.accepts(&json!({"x-github-event": "push"}), &body));
        assert!(!h.accepts(&headers, &json!({"action": "opened"})), "a missing path does not match");
        assert!(Hook::new("id".into(), None, Default::default()).accepts(&headers, &json!({})));
        // 古い形（{id, secret}）も読める
        let old: Hook = serde_json::from_value(json!({"id": "x", "secret": "s"})).unwrap();
        assert_eq!((old.id(), old.secret()), ("x", Some("s")));
    }
}

#[cfg(test)]
mod policy_tests {
    use super::*;

    #[test]
    fn policy_restricts_bots_and_cannot_be_loosened() {
        let dir = std::env::temp_dir().join(format!("bn-pol-{}", std::process::id()));
        let home = Home::new(&dir);
        std::fs::create_dir_all(home.bot_dir("b")).unwrap();
        std::fs::write(
            home.config_toml(),
            "[providers.main]\nkind = \"anthropic\"\n[providers.other]\nkind = \"gemini\"\n[policy]\ndeny_tools = [\"bash\"]\nask_tools = [\"slack_*\"]\nallowed_providers = [\"main\"]\nallowed_images = [\"ubuntu:*\"]\nforbid_root = true\n",
        )
        .unwrap();
        let bot = |s: &str| {
            std::fs::write(home.bot_dir("b").join("bot.toml"), s).unwrap();
            load_bot(&home, Some("b"))
        };
        let cfg = bot("model_provider = \"main\"\n[approval]\nallow = [\"*\"]\n").unwrap();
        assert!(cfg.approval.deny.contains(&"bash".to_string()));
        assert_eq!(crate::tools::policy(&cfg, "bash", &serde_json::json!({})), crate::tools::Policy::Deny);
        assert_eq!(crate::tools::policy(&cfg, "slack_post", &serde_json::json!({})), crate::tools::Policy::Ask, "allow = * does not loosen ask_tools");
        assert!(bot("model_provider = \"other\"\n").is_err(), "provider not allowed");
        assert!(bot("model_provider = \"main\"\ndocker_image = \"node:22\"\n").is_err(), "image not allowed");
        assert!(bot("model_provider = \"main\"\nrun_as_root = true\n").is_err(), "root forbidden");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn policy_enforces_resource_and_network_limits() {
        let dir = std::env::temp_dir().join(format!("bn-pol-res-{}", std::process::id()));
        let home = Home::new(&dir);
        std::fs::create_dir_all(home.bot_dir("b")).unwrap();
        std::fs::write(
            home.config_toml(),
            "[providers.main]\nkind = \"anthropic\"\n[policy]\nforbid_network = true\nmax_memory = \"2g\"\nmax_cpus = 2.0\nmax_pids = 256\n",
        )
        .unwrap();
        let bot = |s: &str| {
            std::fs::write(home.bot_dir("b").join("bot.toml"), s).unwrap();
            load_bot(&home, Some("b"))
        };
        // 未指定なら [policy] の上限と network=none がそのまま入る
        let cfg = bot("model_provider = \"main\"\n").unwrap();
        assert_eq!(cfg.network.as_deref(), Some("none"));
        assert_eq!(cfg.memory_limit.as_deref(), Some("2g"));
        assert_eq!(cfg.cpus, Some(2.0));
        assert_eq!(cfg.pids_limit, Some(256));
        // 上限以下なら Bot 側でさらに絞れる
        let tighter = bot("model_provider = \"main\"\nmemory_limit = \"512m\"\ncpus = 1.0\npids_limit = 128\nnetwork = \"none\"\n").unwrap();
        assert_eq!(tighter.memory_limit.as_deref(), Some("512m"));
        assert_eq!(tighter.cpus, Some(1.0));
        assert_eq!(tighter.pids_limit, Some(128));
        // 上限超え・ネットワーク解放は拒否
        assert!(bot("model_provider = \"main\"\nmemory_limit = \"4g\"\n").is_err());
        assert!(bot("model_provider = \"main\"\ncpus = 4.0\n").is_err());
        assert!(bot("model_provider = \"main\"\npids_limit = 512\n").is_err());
        assert!(bot("model_provider = \"main\"\nnetwork = \"bridge\"\n").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn permission_mode_policy_and_project_toml() {
        let dir = std::env::temp_dir().join(format!("bn-pmode-{}", std::process::id()));
        let home = Home::new(&dir);
        std::fs::create_dir_all(home.bot_dir("b")).unwrap();
        std::fs::write(home.config_toml(), "[providers.main]\nkind = \"anthropic\"\n[policy]\nforbid_unattended = true\n").unwrap();
        std::fs::write(home.bot_dir("b").join("bot.toml"), "model_provider = \"main\"\npermission_mode = \"plan\"\nidle_stop_minutes = 30\n").unwrap();
        let cfg = load_bot(&home, Some("b")).unwrap();
        assert_eq!(cfg.permission_mode, "plan");
        assert_eq!(cfg.idle_stop_minutes, Some(30));
        std::fs::write(home.bot_dir("b").join("bot.toml"), "model_provider = \"main\"\npermission_mode = \"auto\"\n").unwrap();
        assert!(load_bot(&home, Some("b")).is_err(), "forbid_unattended must block permission_mode = auto");
        std::fs::remove_dir_all(&dir).unwrap();

        let proj = parse_project_toml(
            "worktree_setup = \"npm ci\"\n[scripts]\ntest = \"cargo test\"\n[scripts.dev]\ncmd = \"npm run dev\"\ndescription = \"Dev server\"\n",
        )
        .unwrap();
        assert_eq!(proj.worktree_setup.as_deref(), Some("npm ci"));
        assert_eq!(proj.scripts.len(), 2);
        assert_eq!(proj.scripts[0].name, "dev");
        assert_eq!(proj.scripts[0].description, "Dev server");
        assert_eq!(proj.scripts[1].name, "test");
        assert_eq!(proj.scripts[1].cmd, "cargo test");
    }

    #[test]
    fn worker_group_expands_into_bots_sharing_soul_and_memory() {
        let home = Home::new(std::env::temp_dir().join(format!("botness-group-test-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&home.root);
        let g = home.groups_dir().join("web");
        std::fs::create_dir_all(&g).unwrap();
        std::fs::write(home.config_toml(), "[providers.a]\nkind = \"openai_compat\"\n").unwrap();
        std::fs::write(g.join("bot.toml"), "workers = 2\nmax_workers = 3\nname = \"web\"\nmodel_provider = \"a\"\n").unwrap();
        std::fs::write(g.join("SOUL.md"), "frontend worker").unwrap();
        // web-2 は自分の AGENTS.md を持っている（上書き）
        std::fs::create_dir_all(home.bot_dir("web-2")).unwrap();
        std::fs::write(home.bot_dir("web-2").join("AGENTS.md"), "own").unwrap();
        home.sync_groups().unwrap();
        home.sync_groups().unwrap(); // 2 回目は何もしない
        assert_eq!(home.group_members("web"), Some(vec!["web-1".into(), "web-2".into()]));
        assert_eq!(home.group_members("web-1"), None);
        assert_eq!(home.list_bots(), vec!["web-1", "web-2"]);
        assert_eq!(std::fs::read_to_string(home.bot_dir("web-2").join("SOUL.md")).unwrap(), "frontend worker");
        assert_eq!(std::fs::read_to_string(home.bot_dir("web-2").join("AGENTS.md")).unwrap(), "own");
        // MEMORY.md はまだ無いが、メンバーが書くとグループのファイルになり全員に見える
        std::fs::write(home.bot_dir("web-1").join("MEMORY.md"), "learned").unwrap();
        assert_eq!(std::fs::read_to_string(home.bot_dir("web-2").join("MEMORY.md")).unwrap(), "learned");
        // 名前は一意でなければならないので bot_id になる
        assert_eq!(load_bot(&home, Some("web-1")).unwrap().name, "web-1");
        // 自動で増やす: max_workers まで 1 台ずつ
        assert_eq!(home.scale_up_group("web").unwrap().as_deref(), Some("web-3"));
        assert_eq!(home.scale_up_group("web").unwrap(), None);
        assert_eq!(home.group_members("web").unwrap().len(), 3);
        assert_eq!(home.group_of("web-3"), Some(("web".into(), 3, 2)));
        assert_eq!(home.group_of("web-4"), None);
        // 認証情報のディレクトリはグループで 1 つ（メンバーには同じ場所がマウントされる）
        let m = home.group_auth_mounts("web-3");
        assert_eq!(m, home.group_auth_mounts("web-1"));
        assert!(m[0].ends_with("/groups/web/auth/.claude:/workspace/.botness-home/.claude"), "{m:?}");
        assert!(home.groups_dir().join("web/auth/.config/gh").is_dir());
        assert!(home.group_auth_mounts("solo").is_empty());

        // メンバーを 1 台ずつ削除: 残り 1 台になると workers が 1 に縮み、最後の 1 台を消すと groups/web ごと trash へ移って復活しない
        let trash1 = home.root.join("trash/t1");
        let trash2 = home.root.join("trash/t2");
        let trash3 = home.root.join("trash/t3");
        for td in [&trash1, &trash2, &trash3] {
            std::fs::create_dir_all(td).unwrap();
        }
        std::fs::remove_dir_all(home.bot_dir("web-3")).unwrap();
        assert!(!home.on_group_member_deleted("web", &trash1).unwrap());
        std::fs::remove_dir_all(home.bot_dir("web-1")).unwrap();
        assert!(!home.on_group_member_deleted("web", &trash2).unwrap());
        home.sync_groups().unwrap();
        assert_eq!(home.list_bots(), vec!["web-2"]);
        std::fs::remove_dir_all(home.bot_dir("web-2")).unwrap();
        assert!(home.on_group_member_deleted("web", &trash3).unwrap());
        assert!(trash3.join("group/bot.toml").is_file());
        home.sync_groups().unwrap();
        assert!(home.list_bots().is_empty());
        assert!(home.groups().is_empty());
        std::fs::remove_dir_all(&home.root).unwrap();
    }

    #[test]
    fn k8s_replicas_scale_out_in_and_migrate_legacy_groups() {
        let home = Home::new(std::env::temp_dir().join(format!("botness-k8s-replicas-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&home.root);
        std::fs::create_dir_all(home.bot_dir("builder")).unwrap();
        std::fs::write(home.config_toml(), "[providers.a]\nkind = \"openai_compat\"\n").unwrap();
        std::fs::write(home.bot_dir("builder").join("bot.toml"), "name = \"Feature Builder\"\nmodel_provider = \"a\"\nreplicas = 1\nmax_replicas = 1\n").unwrap();
        std::fs::write(home.bot_dir("builder").join("SOUL.md"), "ship clean code").unwrap();
        home.sync_groups().unwrap();
        assert_eq!(home.list_bots(), vec!["builder"]);
        assert_eq!(home.ui_group_name("builder"), "");
        assert_eq!(home.group_members("builder"), None);

        // Scale out 1 -> 3 (like `kubectl scale --replicas=3`)
        std::fs::write(home.bot_dir("builder").join("bot.toml"), "name = \"Feature Builder\"\nmodel_provider = \"a\"\nreplicas = 3\nmax_replicas = 4\n").unwrap();
        home.sync_groups().unwrap();
        assert_eq!(home.list_bots(), vec!["builder", "builder-2", "builder-3"]);
        assert_eq!(home.ui_group_name("builder"), "builder");
        assert_eq!(home.ui_group_name("builder-2"), "builder");
        assert_eq!(load_bot(&home, Some("builder")).unwrap().name, "Feature Builder");
        assert_eq!(load_bot(&home, Some("builder-2")).unwrap().name, "Feature Builder #2");
        assert_eq!(load_bot(&home, Some("builder-3")).unwrap().name, "Feature Builder #3");
        assert_eq!(home.scale_up_group("builder").unwrap().as_deref(), Some("builder-4"));
        assert_eq!(home.scale_up_group("builder").unwrap(), None);

        // Selective scale-in (removing middle replica `builder-2` and `builder-4`, keeping `builder` + `builder-3`)
        std::fs::remove_dir_all(home.bot_dir("builder-2")).unwrap();
        std::fs::remove_dir_all(home.bot_dir("builder-4")).unwrap();
        std::fs::write(home.bot_dir("builder").join("bot.toml"), "name = \"Feature Builder\"\nmodel_provider = \"a\"\nreplicas = 2\nmax_replicas = 4\n").unwrap();
        home.sync_groups().unwrap();
        assert_eq!(home.list_bots(), vec!["builder", "builder-3"]);
        assert_eq!(home.ui_group_name("builder-3"), "builder");
        assert_eq!(home.scale_up_group("builder").unwrap().as_deref(), Some("builder-2"));
        assert_eq!(home.list_bots(), vec!["builder", "builder-2", "builder-3"]);

        // Legacy groups/<g>/ auto-migration to bots/<g>/
        let lg = home.groups_dir().join("arcade");
        std::fs::create_dir_all(&lg).unwrap();
        std::fs::write(lg.join("bot.toml"), "# keep comment\nworkers = 1\nmax_workers = 3\nmodel_provider = \"a\"\n").unwrap();
        home.sync_groups().unwrap();
        std::fs::create_dir_all(home.workspace("arcade-1")).unwrap();
        std::fs::write(home.workspace("arcade-1").join("index.html"), "ok").unwrap();
        let migrated = home.migrate_legacy_groups().unwrap();
        assert_eq!(migrated, vec![("arcade-1".into(), "arcade".into())]);
        assert!(!home.bot_dir("arcade-1").exists());
        assert!(home.bot_dir("arcade").join("bot.toml").is_file());
        assert_eq!(home.deployment_spec("arcade"), Some((1, 3)));
        assert_eq!(home.ui_group_name("arcade"), "");
        assert!(home.workspace("arcade").join("index.html").is_file());

        std::fs::remove_dir_all(&home.root).unwrap();
    }
}
