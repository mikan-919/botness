//! `@path` によるファイル添付。パスは Bot のワークスペース（コンテナの /workspace）からの相対パス。
//! 手元から送られたファイルは .attachments/ に置き、同じ `@path` で参照する。

use std::path::{Component, Path};

/// 候補に出すファイル数の上限（巨大なリポジトリで止まらないように）
const MAX_FILES: usize = 20_000;
/// 1 ファイルあたり本文に添える上限
const INLINE_BYTES: usize = 64 * 1024;
pub const UPLOAD_DIR: &str = ".attachments";
pub const MAX_UPLOAD: usize = 10 * 1024 * 1024;

const SKIP_DIRS: [&str; 5] = [".git", "node_modules", "target", ".botness-home", "__pycache__"];

/// ワークスペース以下のファイル（相対パス、/ 区切り、ソート済み）。.attachments 以外の隠しディレクトリは見ない
pub fn list_files(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                if !SKIP_DIRS.contains(&name.as_str()) && (!name.starts_with('.') || name == UPLOAD_DIR) {
                    stack.push(e.path());
                }
            } else if ft.is_file() {
                if let Ok(rel) = e.path().strip_prefix(root) {
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                    if out.len() >= MAX_FILES {
                        out.sort();
                        return out;
                    }
                }
            }
        }
    }
    out.sort();
    out
}

/// ワークスペースの外を指さない相対パスか
fn inside(rel: &str) -> bool {
    !rel.is_empty() && Path::new(rel).components().all(|c| matches!(c, Component::Normal(_)))
}

/// 手元のファイル名を、`@path` に空白なしで書ける名前にする
pub fn safe_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let s: String = base.chars().map(|c| if c.is_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect();
    let s = s.trim_start_matches('.').to_string();
    if s.is_empty() {
        "file".into()
    } else {
        s
    }
}

/// 本文中に `@term`（または `@terminal`）と `@diff` のコンテキストメンションが含まれるかを返す（同名 Bot がいる場合は Bot 宛てを優先）
pub fn has_context_mentions(bots: &[String], text: &str) -> (bool, bool) {
    let mut wants_term = false;
    let mut wants_diff = false;
    let mut prev: Option<char> = None;
    for (i, ch) in text.char_indices() {
        let ok_before = prev.is_none_or(|p| !(p.is_alphanumeric() || p == '_'));
        prev = Some(ch);
        if ch != '@' || !ok_before {
            continue;
        }
        let rest = &text[i + 1..];
        let end = rest.find(|c: char| c.is_whitespace() || "`\"'()<>[]{},;".contains(c)).unwrap_or(rest.len());
        let token = rest[..end].trim_end_matches(['.', ':', '!', '?', '。', '、']);
        if token.is_empty() || bots.iter().any(|b| b == token) {
            continue;
        }
        if matches!(token, "term" | "terminal") {
            wants_term = true;
        } else if token == "diff" {
            wants_diff = true;
        }
    }
    (wants_term, wants_diff)
}

/// 本文中の `@<path>`（ワークスペースにあるファイルで、Bot 名でないもの）を本文の後ろに添える
pub fn expand(root: &Path, bots: &[String], text: &str) -> String {
    let mut seen: Vec<String> = Vec::new();
    let mut prev: Option<char> = None;
    for (i, ch) in text.char_indices() {
        let ok_before = prev.is_none_or(|p| !(p.is_alphanumeric() || p == '_'));
        prev = Some(ch);
        if ch != '@' || !ok_before {
            continue;
        }
        let rest = &text[i + 1..];
        let end = rest.find(|c: char| c.is_whitespace() || "`\"'()<>[]{},;".contains(c)).unwrap_or(rest.len());
        // 文末の句読点は含めない
        let token = rest[..end].trim_end_matches(['.', ':', '!', '?', '。', '、']);
        if token.is_empty() || bots.iter().any(|b| b == token) || !inside(token) || seen.iter().any(|s| s == token) {
            continue;
        }
        if root.join(token).is_file() {
            seen.push(token.to_string());
        }
    }
    let mut out = text.to_string();
    for rel in seen {
        let bytes = std::fs::read(root.join(&rel)).unwrap_or_default();
        let shown = format!("/workspace/{rel}");
        match std::str::from_utf8(&bytes) {
            Ok(s) if !s.contains('\0') => {
                let (body, more) = if s.len() > INLINE_BYTES {
                    let mut cut = INLINE_BYTES;
                    while !s.is_char_boundary(cut) {
                        cut -= 1;
                    }
                    (&s[..cut], format!("\n[truncated: {} of {} bytes shown; read the rest with fs_read]", cut, s.len()))
                } else {
                    (s, String::new())
                };
                out.push_str(&format!("\n\n<attached_file path=\"{shown}\">\n{body}{more}\n</attached_file>"));
            }
            _ => out.push_str(&format!("\n\n<attached_file path=\"{shown}\" bytes=\"{}\">binary file, not inlined</attached_file>", bytes.len())),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_and_expands_workspace_files() {
        let root = std::env::temp_dir().join(format!("botness-attach-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for d in ["src", ".git", "target", ".attachments", ".cache"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(root.join("README"), "readme").unwrap();
        std::fs::write(root.join("coder"), "a file named like a bot").unwrap();
        std::fs::write(root.join(".git/HEAD"), "x").unwrap();
        std::fs::write(root.join("target/big"), "x").unwrap();
        std::fs::write(root.join(".cache/x"), "x").unwrap();
        std::fs::write(root.join(".attachments/log.bin"), [0u8, 1, 2]).unwrap();
        assert_eq!(list_files(&root), vec![".attachments/log.bin", "README", "coder", "src/main.rs"]);

        let bots = vec!["coder".to_string()];
        let out = expand(&root, &bots, "look at @src/main.rs, @README. and @.attachments/log.bin; ping @coder, mail a@README, @../etc/passwd @src/main.rs");
        assert_eq!(out.matches("<attached_file").count(), 3, "{out}");
        assert!(out.contains("path=\"/workspace/src/main.rs\">\nfn main() {}\n\n</attached_file>"), "{out}");
        assert!(out.contains("binary file") && !out.contains("a file named like a bot") && !out.contains("passwd\""), "{out}");
        assert_eq!(expand(&root, &bots, "no files @nope"), "no files @nope");
        assert_eq!(safe_name("C:\\Users\\me\\my report (1).pdf"), "my_report__1_.pdf");
        assert_eq!(safe_name("..."), "file");
        assert_eq!(has_context_mentions(&bots, "fix @term and check @diff."), (true, true));
        assert_eq!(has_context_mentions(&bots, "email foo@term or @coder"), (false, false));
        assert_eq!(has_context_mentions(&["term".into()], "ping @term"), (false, false));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
