//! Zed 風の差分表示用パーサーと行内差分ハイライト、および単一ハンク逆適用パッチ抽出。
//! unified diff の行から旧・新の行番号を復元し、対になる削除行と追加行の差分区間を計算する。

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Context,
    Add,
    Del,
    Hunk,
    Meta,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedLine {
    pub old_no: Option<usize>,
    pub new_no: Option<usize>,
    pub kind: LineKind,
    /// `LineKind::Hunk` のときのファイル内ハンク連番（0 始まり）
    pub hunk_ix: Option<usize>,
    /// 先頭の `+` / `-` / ` ` を除いた本文（Hunk / Meta はそのまま）
    pub text: String,
    /// `text` 内の変更箇所（UTF-8 バイト範囲）。Zed の行内差分ハイライトに使う
    pub highlights: Vec<Range<usize>>,
}

impl ParsedLine {
    /// コメントを付けるときの行番号（新行番号、削除行なら旧行番号）
    pub fn comment_line(&self) -> Option<usize> {
        self.new_no.or(self.old_no)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplitRow {
    Hunk(String, Option<usize>),
    Pair { left: Option<ParsedLine>, right: Option<ParsedLine> },
}

/// `@@ -12,4 +15,6 @@ fn foo()` から (old_start, new_start) を取り出す
fn parse_hunk_header(line: &str) -> Option<(usize, usize)> {
    let rest = line.strip_prefix("@@ -")?;
    let (old_part, after_old) = rest.split_once(" +")?;
    let old_start = old_part.split(',').next()?.parse().ok()?;
    let new_part = after_old.split_whitespace().next()?;
    let new_start = new_part.split(',').next()?.parse().ok()?;
    Some((old_start, new_start))
}

/// ファイルの差分行配列 `raw_lines` から `target_hunk` 番目（0 始まり）の単一ハンクを `git apply --reverse` 用パッチとして切り出す
pub fn extract_hunk_patch(file_path: &str, raw_lines: &[String], target_hunk: usize) -> Option<String> {
    let mut cur_hunk: Option<usize> = None;
    let mut hunk_lines: Vec<&str> = Vec::new();
    for line in raw_lines {
        if parse_hunk_header(line).is_some() {
            let next_ix = cur_hunk.map_or(0, |n| n + 1);
            if cur_hunk == Some(target_hunk) {
                break;
            }
            cur_hunk = Some(next_ix);
            if next_ix == target_hunk {
                hunk_lines.push(line.as_str());
            }
            continue;
        }
        if cur_hunk == Some(target_hunk) && (line.starts_with('+') || line.starts_with('-') || line.starts_with(' ') || line.starts_with("\\ No newline")) {
            hunk_lines.push(line.as_str());
        }
    }
    if hunk_lines.is_empty() {
        return None;
    }
    let mut out = format!("diff --git a/{file_path} b/{file_path}\n--- a/{file_path}\n+++ b/{file_path}\n");
    for l in hunk_lines {
        out.push_str(l);
        out.push('\n');
    }
    Some(out)
}

/// unified diff の行配列を、行番号＋行内ハイライト付きの `ParsedLine` に変換する
pub fn parse_unified(raw: &[String]) -> Vec<ParsedLine> {
    let mut out: Vec<ParsedLine> = Vec::with_capacity(raw.len());
    let (mut old_no, mut new_no) = (1usize, 1usize);
    let mut next_hunk_ix = 0usize;
    for l in raw {
        if let Some((o, n)) = parse_hunk_header(l) {
            old_no = o;
            new_no = n;
            let hi = next_hunk_ix;
            next_hunk_ix += 1;
            out.push(ParsedLine { old_no: None, new_no: None, kind: LineKind::Hunk, hunk_ix: Some(hi), text: l.clone(), highlights: vec![] });
        } else if let Some(body) = l.strip_prefix('+') {
            out.push(ParsedLine { old_no: None, new_no: Some(new_no), kind: LineKind::Add, hunk_ix: None, text: body.to_string(), highlights: vec![] });
            new_no += 1;
        } else if let Some(body) = l.strip_prefix('-') {
            out.push(ParsedLine { old_no: Some(old_no), new_no: None, kind: LineKind::Del, hunk_ix: None, text: body.to_string(), highlights: vec![] });
            old_no += 1;
        } else if let Some(body) = l.strip_prefix(' ') {
            out.push(ParsedLine {
                old_no: Some(old_no),
                new_no: Some(new_no),
                kind: LineKind::Context,
                hunk_ix: None,
                text: body.to_string(),
                highlights: vec![],
            });
            old_no += 1;
            new_no += 1;
        } else {
            out.push(ParsedLine { old_no: None, new_no: None, kind: LineKind::Meta, hunk_ix: None, text: l.clone(), highlights: vec![] });
        }
    }
    // 連続する Del ブロックと直後の Add ブロックを 1 対 1 で突き合わせて行内差分ハイライトを付ける
    let mut i = 0;
    while i < out.len() {
        if out[i].kind != LineKind::Del {
            i += 1;
            continue;
        }
        let del_start = i;
        while i < out.len() && out[i].kind == LineKind::Del {
            i += 1;
        }
        let del_end = i;
        let add_start = i;
        while i < out.len() && out[i].kind == LineKind::Add {
            i += 1;
        }
        let add_end = i;
        let pairs = (del_end - del_start).min(add_end - add_start);
        for k in 0..pairs {
            let (dl, al) = intra_line_range(&out[del_start + k].text, &out[add_start + k].text);
            if let Some(r) = dl {
                out[del_start + k].highlights.push(r);
            }
            if let Some(r) = al {
                out[add_start + k].highlights.push(r);
            }
        }
    }
    out
}

/// 2 行の共通接頭辞・共通接尾辞を除いた変更区間（UTF-8 バイト範囲）を返す
pub fn intra_line_range(a: &str, b: &str) -> (Option<Range<usize>>, Option<Range<usize>>) {
    let ac: Vec<(usize, char)> = a.char_indices().collect();
    let bc: Vec<(usize, char)> = b.char_indices().collect();
    let mut prefix = 0;
    while prefix < ac.len() && prefix < bc.len() && ac[prefix].1 == bc[prefix].1 {
        prefix += 1;
    }
    let mut suffix = 0;
    while prefix + suffix < ac.len() && prefix + suffix < bc.len() && ac[ac.len() - 1 - suffix].1 == bc[bc.len() - 1 - suffix].1 {
        suffix += 1;
    }
    let to_range = |s: &str, cs: &[(usize, char)]| -> Option<Range<usize>> {
        let start = if prefix < cs.len() { cs[prefix].0 } else { s.len() };
        let end = if suffix == 0 { s.len() } else { cs[cs.len() - suffix].0 };
        (start < end).then_some(start..end)
    };
    (to_range(a, &ac), to_range(b, &bc))
}

/// Unified の行を Split（左右 2 カラム）表示用の行に変換する
pub fn to_split_rows(lines: &[ParsedLine]) -> Vec<SplitRow> {
    let mut rows = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        match lines[i].kind {
            LineKind::Hunk | LineKind::Meta => {
                rows.push(SplitRow::Hunk(lines[i].text.clone(), lines[i].hunk_ix));
                i += 1;
            }
            LineKind::Context => {
                rows.push(SplitRow::Pair { left: Some(lines[i].clone()), right: Some(lines[i].clone()) });
                i += 1;
            }
            LineKind::Del => {
                let del_start = i;
                while i < lines.len() && lines[i].kind == LineKind::Del {
                    i += 1;
                }
                let del_end = i;
                let add_start = i;
                while i < lines.len() && lines[i].kind == LineKind::Add {
                    i += 1;
                }
                let add_end = i;
                let n = (del_end - del_start).max(add_end - add_start);
                for k in 0..n {
                    let left = (del_start + k < del_end).then(|| lines[del_start + k].clone());
                    let right = (add_start + k < add_end).then(|| lines[add_start + k].clone());
                    rows.push(SplitRow::Pair { left, right });
                }
            }
            LineKind::Add => {
                rows.push(SplitRow::Pair { left: None, right: Some(lines[i].clone()) });
                i += 1;
            }
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_line_numbers_and_intra_line_highlights() {
        let raw: Vec<String> =
            ["@@ -10,3 +10,3 @@ fn add()", " fn add(a: i32, b: i32) -> i32 {", "-    a - b", "+    a + b", " }"].into_iter().map(String::from).collect();
        let parsed = parse_unified(&raw);
        assert_eq!(parsed.len(), 5);
        assert_eq!(parsed[0].hunk_ix, Some(0));
        assert_eq!(parsed[1].old_no, Some(10));
        assert_eq!(parsed[1].new_no, Some(10));
        assert_eq!(parsed[2].kind, LineKind::Del);
        assert_eq!(parsed[2].old_no, Some(11));
        assert_eq!(parsed[2].highlights, vec![6..7]);
        assert_eq!(parsed[3].kind, LineKind::Add);
        assert_eq!(parsed[3].new_no, Some(11));
        assert_eq!(parsed[3].highlights, vec![6..7]);
        let split = to_split_rows(&parsed);
        assert_eq!(split.len(), 4);
    }

    #[test]
    fn extracts_single_hunk_patch_cleanly() {
        let raw: Vec<String> =
            ["@@ -1,2 +1,2 @@", "-old1", "+new1", " ctx", "@@ -20,2 +20,2 @@", " ctx2", "-old2", "+new2"].into_iter().map(String::from).collect();
        let p1 = extract_hunk_patch("src/lib.rs", &raw, 1).unwrap();
        assert!(p1.starts_with("diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -20,2 +20,2 @@\n"));
        assert!(p1.contains("+new2") && !p1.contains("+new1"));
        assert!(extract_hunk_patch("src/lib.rs", &raw, 2).is_none());
    }
}
