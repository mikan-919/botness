//! `Settings → Skills` および Bot スタジオ `Skills` タブ用のスキル管理・ホストスキル自動検出（`~/.claude/skills` / `~/.codex/skills` / `~/.agents/skills`）＆ワンクリック取込。

use anyhow::{bail, ensure, Context, Result};
use botness_core::config::Home;
use botness_core::prefix::{parse_skill_markdown, scan_skills_dir};
use botness_protocol::{HostSkillSummary, SkillSummary, SkillUpsert};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const MAX_IMPORT_FILE_BYTES: u64 = 2 * 1024 * 1024;
const SKIP_IMPORT_DIRS: [&str; 5] = [".git", "node_modules", "target", "__pycache__", ".venv"];

fn validate_slug(slug: &str) -> Result<()> {
    ensure!(!slug.is_empty() && slug.len() <= 64, "skill ID must be 1..64 characters");
    ensure!(slug.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'), "skill ID may only contain letters, digits, `-`, and `_`");
    Ok(())
}

fn scope_skills_dir(home: &Home, scope: &str) -> Result<PathBuf> {
    if scope.is_empty() || scope == "global" {
        return Ok(home.global_skills_dir());
    }
    ensure!(!scope.contains(['/', '\\', '.']), "invalid skill scope `{scope}`");
    let base = home.deployment_of(scope).map(|(b, _, _, _)| b).unwrap_or_else(|| scope.to_string());
    ensure!(home.bot_dir(&base).is_dir(), "unknown bot `{base}`");
    Ok(home.bot_dir(&base).join("skills"))
}

/// フロントマターの `enabled:` を更新する（`enabled == true` で元々 `enabled:` 行が無ければ余計な行を足さない）
pub fn apply_skill_enabled(slug: &str, raw: &str, enabled: bool) -> String {
    let norm = raw.replace("\r\n", "\n");
    if let Some((fm, rest)) = norm.strip_prefix("---\n").and_then(|r| r.split_once("\n---")) {
        let mut had_key = false;
        let mut lines: Vec<String> = Vec::new();
        for line in fm.lines() {
            let clean = line.split_once(" #").map_or(line, |(l, _)| l).trim();
            if clean.starts_with("enabled:") {
                had_key = true;
                if !enabled {
                    lines.push("enabled: false".to_string());
                }
                continue;
            }
            lines.push(line.to_string());
        }
        if !enabled && !had_key {
            lines.push("enabled: false".to_string());
        }
        return format!("---\n{}\n---{rest}", lines.join("\n"));
    }
    if enabled {
        norm
    } else {
        format!("---\nname: {slug}\nenabled: false\n---\n{norm}")
    }
}

fn collect_scope(dir: &Path, scope: &str) -> Vec<SkillSummary> {
    scan_skills_dir(dir)
        .into_iter()
        .filter_map(|sk| {
            let content = std::fs::read_to_string(&sk.path).ok()?;
            Some(SkillSummary {
                scope: scope.to_string(),
                slug: sk.slug,
                name: sk.name,
                description: sk.description,
                enabled: sk.enabled,
                content,
            })
        })
        .collect()
}

pub fn list_configured_skills(home: &Home) -> Vec<SkillSummary> {
    let mut out = collect_scope(&home.global_skills_dir(), "global");
    let mut seen_bases = std::collections::BTreeSet::new();
    for bot_id in home.list_bots() {
        let base = home.deployment_of(&bot_id).map(|(b, _, _, _)| b).unwrap_or(bot_id);
        if seen_bases.insert(base.clone()) {
            out.extend(collect_scope(&home.bot_dir(&base).join("skills"), &base));
        }
    }
    out
}

fn collect_host_root(root: &Path, source: &str, max_depth: usize, seen_canon: &mut HashSet<PathBuf>, out: &mut Vec<HostSkillSummary>) {
    if !root.is_dir() {
        return;
    }
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let fname = e.file_name().to_string_lossy().to_string();
            if fname.starts_with('.') || SKIP_IMPORT_DIRS.contains(&fname.as_str()) {
                continue;
            }
            let p = e.path();
            if p.is_dir() {
                let skill_md = p.join("SKILL.md");
                if skill_md.is_file() {
                    let Ok(canon) = std::fs::canonicalize(&skill_md) else { continue };
                    if !seen_canon.insert(canon) {
                        continue;
                    }
                    let Ok(text) = std::fs::read_to_string(&skill_md) else { continue };
                    let slug = sanitize_slug(&fname);
                    if slug.is_empty() {
                        continue;
                    }
                    let (name, description, _) = parse_skill_markdown(&slug, &text);
                    out.push(HostSkillSummary {
                        slug,
                        name,
                        description,
                        source: source.to_string(),
                        source_path: p.display().to_string(),
                    });
                } else if depth < max_depth {
                    stack.push((p, depth + 1));
                }
            } else if depth == 0 && p.extension().is_some_and(|x| x == "md") && fname != "README.md" {
                let Ok(canon) = std::fs::canonicalize(&p) else { continue };
                if !seen_canon.insert(canon) {
                    continue;
                }
                let Ok(text) = std::fs::read_to_string(&p) else { continue };
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let slug = sanitize_slug(&stem);
                if slug.is_empty() {
                    continue;
                }
                let (name, description, _) = parse_skill_markdown(&slug, &text);
                out.push(HostSkillSummary {
                    slug,
                    name,
                    description,
                    source: source.to_string(),
                    source_path: p.display().to_string(),
                });
            }
        }
    }
}

fn sanitize_slug(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if (ch == ' ' || ch == '.') && !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let trimmed = out.trim_matches('-');
    trimmed[..trimmed.len().min(64)].to_string()
}

pub fn discover_host_skills() -> Vec<HostSkillSummary> {
    let Some(home_os) = std::env::var_os("HOME") else { return vec![] };
    let home = PathBuf::from(home_os);
    let mut seen = HashSet::new();
    let mut out = Vec::new();

    collect_host_root(&home.join(".claude/skills"), "claude", 1, &mut seen, &mut out);
    collect_host_root(&home.join(".codex/skills"), "codex", 1, &mut seen, &mut out);
    collect_host_root(&home.join(".agents/skills"), "agents", 1, &mut seen, &mut out);

    // ~/ghq/*/*/skills のようなスキルリポジトリも自動検出する
    let ghq_gh = home.join("ghq/github.com");
    if let Ok(owners) = std::fs::read_dir(&ghq_gh) {
        for owner in owners.flatten() {
            let op = owner.path();
            if op.file_name().is_some_and(|n| n == "mikan-919") && op.join("skills").is_dir() {
                collect_host_root(&op.join("skills"), "ghq", 1, &mut seen, &mut out);
            }
        }
    }

    out.sort_by(|a, b| a.slug.cmp(&b.slug).then_with(|| a.source.cmp(&b.source)));
    out
}

pub fn upsert(home: &Home, spec: &SkillUpsert) -> Result<()> {
    let slug = spec.slug.trim();
    validate_slug(slug)?;
    let scope = if spec.scope.trim().is_empty() { "global" } else { spec.scope.trim() };
    let target_base = scope_skills_dir(home, scope)?;
    std::fs::create_dir_all(&target_base)?;

    let prev_scope = spec.previous_scope.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(scope);
    let prev_slug = spec.previous_slug.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(slug);
    let prev_base = scope_skills_dir(home, prev_scope).ok();

    let target_dir = target_base.join(slug);
    if let Some(ref old_base) = prev_base {
        if old_base != &target_base || prev_slug != slug {
            let old_dir = old_base.join(prev_slug);
            let old_flat = old_base.join(format!("{prev_slug}.md"));
            if old_dir.is_dir() && !target_dir.exists() {
                let _ = std::fs::rename(&old_dir, &target_dir);
            } else if old_dir.is_dir() {
                let _ = std::fs::remove_dir_all(&old_dir);
            }
            if old_flat.is_file() {
                let _ = std::fs::remove_file(&old_flat);
            }
        }
    }

    // 単一ファイル形式 `<slug>.md` が残っていれば `<slug>/SKILL.md` 形式へ統一する
    let legacy_flat = target_base.join(format!("{slug}.md"));
    if legacy_flat.is_file() {
        let _ = std::fs::remove_file(&legacy_flat);
    }

    std::fs::create_dir_all(&target_dir)?;
    let final_md = apply_skill_enabled(slug, &spec.content, spec.enabled);
    std::fs::write(target_dir.join("SKILL.md"), final_md)?;
    Ok(())
}

fn copy_skill_tree(src: &Path, dst: &Path, depth: usize) -> Result<()> {
    if depth > 6 {
        return Ok(());
    }
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let fname = e.file_name().to_string_lossy().to_string();
        if fname.starts_with('.') || SKIP_IMPORT_DIRS.contains(&fname.as_str()) {
            continue;
        }
        let sp = e.path();
        let dp = dst.join(&fname);
        if sp.is_dir() {
            copy_skill_tree(&sp, &dp, depth + 1)?;
        } else if sp.is_file() {
            if let Ok(meta) = std::fs::metadata(&sp) {
                if meta.len() <= MAX_IMPORT_FILE_BYTES {
                    std::fs::copy(&sp, &dp)?;
                }
            }
        }
    }
    Ok(())
}

pub fn import_host_skill(home: &Home, scope: &str, source_path: &str, slug_override: Option<&str>) -> Result<String> {
    let scope = if scope.trim().is_empty() { "global" } else { scope.trim() };
    let target_base = scope_skills_dir(home, scope)?;
    let src = PathBuf::from(source_path).canonicalize().with_context(|| format!("skill source not found: `{source_path}`"))?;

    let derived_slug = if src.is_dir() {
        src.file_name().map(|n| sanitize_slug(&n.to_string_lossy())).unwrap_or_default()
    } else {
        src.file_stem().map(|n| sanitize_slug(&n.to_string_lossy())).unwrap_or_default()
    };
    let base_slug = slug_override.map(str::trim).filter(|s| !s.is_empty()).map(sanitize_slug).unwrap_or(derived_slug);
    validate_slug(&base_slug)?;

    std::fs::create_dir_all(&target_base)?;
    let mut slug = base_slug.clone();
    let mut n = 2usize;
    while target_base.join(&slug).exists() || target_base.join(format!("{slug}.md")).exists() {
        slug = format!("{base_slug}-{n}");
        n += 1;
    }

    let dest_dir = target_base.join(&slug);
    if src.is_dir() {
        ensure!(src.join("SKILL.md").is_file(), "`{}` does not contain SKILL.md", src.display());
        copy_skill_tree(&src, &dest_dir, 0)?;
    } else if src.is_file() && src.extension().is_some_and(|x| x == "md") {
        std::fs::create_dir_all(&dest_dir)?;
        std::fs::copy(&src, dest_dir.join("SKILL.md"))?;
    } else {
        bail!("unsupported skill source `{}`", src.display());
    }
    Ok(slug)
}

pub fn delete(home: &Home, scope: &str, slug: &str) -> Result<()> {
    let slug = slug.trim();
    validate_slug(slug)?;
    let scope = if scope.trim().is_empty() { "global" } else { scope.trim() };
    let base = scope_skills_dir(home, scope)?;
    let dir = base.join(slug);
    if dir.is_dir() {
        std::fs::remove_dir_all(&dir)?;
    }
    let flat = base.join(format!("{slug}.md"));
    if flat.is_file() {
        std::fs::remove_file(&flat)?;
    }
    Ok(())
}

/// プロンプト内の `@skill:<name>` トークン（コードブロック外）を取り出す
pub fn extract_skill_mentions(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_fence = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        for tok in line.split_whitespace() {
            let trimmed = tok.trim_matches(|c: char| matches!(c, ',' | '.' | ';' | '!' | '?' | '。' | '、' | ')' | '(' | '[' | ']' | '"' | '\''));
            if let Some(sk) = trimmed.strip_prefix("@skill:") {
                if !sk.is_empty() && !out.iter().any(|x| x == sk) {
                    out.push(sk.to_string());
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upsert_import_toggle_and_merge_skills() {
        let dir = std::env::temp_dir().join(format!("botness-skills-admin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let home = Home::new(dir.join("home"));
        std::fs::create_dir_all(home.bot_dir("coder")).unwrap();
        std::fs::write(home.bot_dir("coder").join("bot.toml"), "name = \"Coder\"\n").unwrap();

        // 1. Import a multi-file host skill directory
        let host_sk = dir.join("host-tdd");
        std::fs::create_dir_all(host_sk.join("references")).unwrap();
        std::fs::write(host_sk.join("SKILL.md"), "---\nname: tdd\ndescription: Test-driven workflow\n---\n# TDD\nWrite failing test first.\n").unwrap();
        std::fs::write(host_sk.join("references/checklist.md"), "- Red\n- Green\n- Refactor\n").unwrap();

        let imported_slug = import_host_skill(&home, "global", &host_sk.display().to_string(), Some("tdd")).unwrap();
        assert_eq!(imported_slug, "tdd");
        assert!(home.global_skills_dir().join("tdd/references/checklist.md").is_file());

        // Visible to bot `coder`
        let active = botness_core::prefix::skills(&home, "coder");
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].name, "tdd");

        // 2. Toggle disabled via upsert
        upsert(
            &home,
            &SkillUpsert {
                scope: "global".into(),
                previous_scope: Some("global".into()),
                previous_slug: Some("tdd".into()),
                slug: "tdd".into(),
                enabled: false,
                content: std::fs::read_to_string(home.global_skills_dir().join("tdd/SKILL.md")).unwrap(),
            },
        )
        .unwrap();
        assert!(botness_core::prefix::skills(&home, "coder").is_empty());
        assert_eq!(list_configured_skills(&home).len(), 1);
        assert!(!list_configured_skills(&home)[0].enabled);
        // Bundled reference file was preserved during SKILL.md edit!
        assert!(home.global_skills_dir().join("tdd/references/checklist.md").is_file());

        assert_eq!(extract_skill_mentions("Run @skill:tdd and `@skill:code-review`."), vec!["tdd".to_string()]);

        delete(&home, "global", "tdd").unwrap();
        assert!(list_configured_skills(&home).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
