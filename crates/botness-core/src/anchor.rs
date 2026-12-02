//! ハッシュアンカー編集（仕様 4 章）。行番号は 1-indexed、ハッシュは行内容の BLAKE3 先頭 4 桁。

use serde::Deserialize;

pub fn line_hash(line: &str) -> String {
    blake3::hash(line.as_bytes()).to_hex()[..4].to_string()
}

/// ファイル本文を行と改行コードに分解する。NUL を含むものはバイナリとして拒否する。
pub struct Doc {
    pub lines: Vec<String>,
    pub eol: &'static str,
    pub trailing_eol: bool,
}

impl Doc {
    pub fn parse(text: &str) -> Result<Doc, String> {
        if text.contains('\0') {
            return Err("binary_file: NUL byte found".into());
        }
        let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let trailing_eol = text.ends_with('\n');
        let body = text.strip_suffix('\n').unwrap_or(text);
        let body = body.strip_suffix('\r').unwrap_or(body);
        let lines = if text.is_empty() {
            vec![]
        } else {
            body.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect()
        };
        Ok(Doc { lines, eol, trailing_eol })
    }

    pub fn render(&self) -> String {
        let mut s = self.lines.join(self.eol);
        if self.trailing_eol && !self.lines.is_empty() {
            s.push_str(self.eol);
        }
        s
    }

    /// `42:a3f9| fn main() {` 形式。offset は 1-indexed の開始行。
    pub fn anchored(&self, offset: usize, limit: usize) -> String {
        let start = offset.max(1);
        self.lines
            .iter()
            .enumerate()
            .skip(start - 1)
            .take(limit)
            .map(|(i, l)| format!("{}:{}| {}\n", i + 1, line_hash(l), l))
            .collect()
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Replace,
    InsertBefore,
    InsertAfter,
    Delete,
}

/// LLM 向けの引数形式。アンカーは `"42:a3f9"` の文字列で受ける。
#[derive(Debug, Clone, Deserialize)]
pub struct AnchorEdit {
    pub start: String,
    #[serde(default)]
    pub end: Option<String>,
    pub op: Op,
    #[serde(default)]
    pub content: Option<String>,
}

fn check_anchor(doc: &Doc, a: &str) -> Result<usize, String> {
    let (n, h) = a.split_once(':').ok_or_else(|| format!("bad anchor `{a}`, want LINE:HASH"))?;
    let n: usize = n.trim().parse().map_err(|_| format!("bad line number in `{a}`"))?;
    let line = doc
        .lines
        .get(n.wrapping_sub(1))
        .ok_or_else(|| format!("anchor_mismatch: line {n} out of range (file has {} lines)", doc.lines.len()))?;
    if line_hash(line) != h.trim() {
        return Err(format!("anchor_mismatch: line {n} hash is {}, not {} (re-read the file)", line_hash(line), h.trim()));
    }
    Ok(n)
}

fn content_lines(c: &Option<String>) -> Vec<String> {
    let c = c.as_deref().unwrap_or("");
    let c = c.strip_suffix('\n').unwrap_or(c);
    c.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect()
}

/// すべてのアンカーを編集前スナップショットで検証してから、末尾側から順に適用する。
pub fn apply(doc: &mut Doc, edits: &[AnchorEdit]) -> Result<(), String> {
    let mut spans = Vec::with_capacity(edits.len());
    for e in edits {
        let s = check_anchor(doc, &e.start)?;
        let end = match (&e.op, &e.end) {
            (Op::InsertBefore | Op::InsertAfter, Some(_)) => return Err("insert ops must not have `end`".into()),
            (_, Some(a)) => check_anchor(doc, a)?,
            (_, None) => s,
        };
        if end < s {
            return Err(format!("end line {end} is before start line {s}"));
        }
        spans.push((s, end, e));
    }
    spans.sort_by_key(|&(s, _, _)| std::cmp::Reverse(s));
    for w in spans.windows(2) {
        // 降順なので w[0] が後ろ側。区間 [s, end] が重なれば拒否（挿入も 1 行分を占有扱い）
        if w[1].1 >= w[0].0 {
            return Err(format!("overlapping_edits around line {}", w[0].0));
        }
    }
    for (s, end, e) in spans {
        let new = content_lines(&e.content);
        match e.op {
            Op::Replace => drop(doc.lines.splice(s - 1..end, new)),
            Op::Delete => drop(doc.lines.drain(s - 1..end)),
            Op::InsertBefore => drop(doc.lines.splice(s - 1..s - 1, new)),
            Op::InsertAfter => drop(doc.lines.splice(s..s, new)),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(start: &str, end: Option<&str>, op: Op, content: Option<&str>) -> AnchorEdit {
        AnchorEdit { start: start.into(), end: end.map(Into::into), op, content: content.map(Into::into) }
    }

    fn a(doc: &Doc, n: usize) -> String {
        format!("{n}:{}", line_hash(&doc.lines[n - 1]))
    }

    #[test]
    fn roundtrip_preserves_crlf_and_trailing_newline() {
        for t in ["a\r\nb\r\n", "a\nb", "", "x\n"] {
            assert_eq!(Doc::parse(t).unwrap().render(), t);
        }
        assert!(Doc::parse("a\0b").is_err());
        assert_eq!(Doc::parse("").unwrap().lines.len(), 0);
    }

    #[test]
    fn multi_edit_uses_pre_edit_anchors() {
        let mut d = Doc::parse("1\n2\n3\n4\n5\n").unwrap();
        let (l1, l2, l3, l5) = (a(&d, 1), a(&d, 2), a(&d, 3), a(&d, 5));
        apply(
            &mut d,
            &[
                edit(&l1, None, Op::InsertBefore, Some("0")),
                edit(&l2, Some(&l3), Op::Replace, Some("two-three")),
                edit(&l5, None, Op::Delete, None),
                // 4 行目は触らない
            ],
        )
        .unwrap();
        assert_eq!(d.render(), "0\n1\ntwo-three\n4\n");
    }

    #[test]
    fn rejects_bad_edits() {
        let d0 = || Doc::parse("a\nb\nc\n").unwrap();
        let d = d0();
        let (l1, l2) = (a(&d, 1), a(&d, 2));
        let cases = [
            vec![edit("1:0000", None, Op::Delete, None)],
            vec![edit("9:abcd", None, Op::Delete, None)],
            vec![edit(&l1, Some(&l2), Op::InsertAfter, Some("x"))],
            vec![edit(&l1, Some(&l2), Op::Delete, None), edit(&l2, None, Op::Replace, Some("y"))],
            vec![edit(&l2, Some(&l1), Op::Delete, None)],
        ];
        for c in cases {
            let mut d = d0();
            assert!(apply(&mut d, &c).is_err(), "{c:?}");
            assert_eq!(d.render(), "a\nb\nc\n", "doc must stay untouched on error");
        }
    }

    #[test]
    fn anchored_format() {
        let d = Doc::parse("fn main() {\n}\n").unwrap();
        assert_eq!(d.anchored(2, 10), format!("2:{}| }}\n", line_hash("}")));
    }
}
