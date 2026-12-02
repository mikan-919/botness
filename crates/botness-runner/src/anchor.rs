//! ハッシュアンカー編集（仕様 4 章）。行番号は 1-indexed、ハッシュは行内容（改行を除く）の BLAKE3 先頭 4 桁。

use botness_protocol::{AnchorEdit, EditOp, ErrorCode, LineAnchor};

pub fn line_hash(line: &str) -> String {
    blake3::hash(line.as_bytes()).to_hex()[..4].to_string()
}

pub type Err = (ErrorCode, String);

/// ファイル本文を行と改行コードに分解したもの。
pub struct Doc {
    pub lines: Vec<String>,
    pub eol: &'static str,
    pub trailing_eol: bool,
}

impl Doc {
    pub fn parse(bytes: &[u8]) -> Result<Doc, Err> {
        if bytes.contains(&0) {
            return Err((ErrorCode::BinaryFile, "NUL byte found".into()));
        }
        let text = std::str::from_utf8(bytes).map_err(|_| (ErrorCode::BinaryFile, "not valid UTF-8".to_string()))?;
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
        self.lines
            .iter()
            .enumerate()
            .skip(offset.max(1) - 1)
            .take(limit)
            .map(|(i, l)| format!("{}:{}| {}\n", i + 1, line_hash(l), l))
            .collect()
    }
}

fn check(doc: &Doc, a: &LineAnchor) -> Result<usize, Err> {
    let line = doc.lines.get(a.line.wrapping_sub(1)).ok_or_else(|| {
        (ErrorCode::AnchorMismatch, format!("line {} out of range (file has {} lines)", a.line, doc.lines.len()))
    })?;
    let h = line_hash(line);
    if h != a.hash {
        return Err((ErrorCode::AnchorMismatch, format!("line {} hash is {h}, not {} (re-read the file)", a.line, a.hash)));
    }
    Ok(a.line)
}

fn content_lines(c: &str) -> Vec<String> {
    let c = c.strip_suffix('\n').unwrap_or(c);
    c.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect()
}

/// すべてのアンカーを編集前スナップショットで検証してから、末尾行側から逆順に適用する。
/// エラー時は doc を変更しない。
pub fn apply(doc: &mut Doc, edits: &[AnchorEdit]) -> Result<(), Err> {
    let mut spans = Vec::with_capacity(edits.len());
    for e in edits {
        let s = check(doc, &e.start)?;
        let is_insert = matches!(e.edit, EditOp::InsertBefore { .. } | EditOp::InsertAfter { .. });
        let end = match &e.end {
            Some(_) if is_insert => {
                return Err((ErrorCode::AnchorMismatch, "insert_before/insert_after must not have `end`".into()))
            }
            Some(a) => check(doc, a)?,
            None => s,
        };
        if end < s {
            return Err((ErrorCode::AnchorMismatch, format!("end line {end} is before start line {s}")));
        }
        spans.push((s, end, &e.edit));
    }
    spans.sort_by_key(|&(s, _, _)| std::cmp::Reverse(s));
    for w in spans.windows(2) {
        // 降順なので w[0] が後ろ側。区間 [s, end] が重なれば拒否（挿入も 1 行分を占有扱い）
        if w[1].1 >= w[0].0 {
            return Err((ErrorCode::OverlappingEdits, format!("edits overlap around line {}", w[0].0)));
        }
    }
    for (s, end, op) in spans {
        match op {
            EditOp::Replace { content } => drop(doc.lines.splice(s - 1..end, content_lines(content))),
            EditOp::Delete => drop(doc.lines.drain(s - 1..end)),
            EditOp::InsertBefore { content } => drop(doc.lines.splice(s - 1..s - 1, content_lines(content))),
            EditOp::InsertAfter { content } => drop(doc.lines.splice(s..s, content_lines(content))),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(doc: &Doc, n: usize) -> LineAnchor {
        LineAnchor { line: n, hash: line_hash(&doc.lines[n - 1]) }
    }
    fn e(start: LineAnchor, end: Option<LineAnchor>, edit: EditOp) -> AnchorEdit {
        AnchorEdit { start, end, edit }
    }
    fn c(s: &str) -> String {
        s.to_string()
    }

    #[test]
    fn roundtrip_preserves_crlf_and_trailing_newline() {
        for t in ["a\r\nb\r\n", "a\nb", "", "x\n"] {
            assert_eq!(Doc::parse(t.as_bytes()).unwrap().render(), t);
        }
        assert!(Doc::parse(b"a\0b").is_err());
        assert!(Doc::parse(&[0xff, 0xfe]).is_err());
        assert_eq!(Doc::parse(b"").unwrap().lines.len(), 0);
    }

    #[test]
    fn multi_edit_uses_pre_edit_anchors() {
        let mut d = Doc::parse(b"1\n2\n3\n4\n5\n").unwrap();
        let edits = vec![
            e(a(&d, 1), None, EditOp::InsertBefore { content: c("0") }),
            e(a(&d, 2), Some(a(&d, 3)), EditOp::Replace { content: c("two-three") }),
            e(a(&d, 5), None, EditOp::Delete),
        ];
        apply(&mut d, &edits).unwrap();
        assert_eq!(d.render(), "0\n1\ntwo-three\n4\n");
    }

    #[test]
    fn rejects_bad_edits_without_touching_doc() {
        let d0 = || Doc::parse(b"a\nb\nc\n").unwrap();
        let d = d0();
        let bad = LineAnchor { line: 1, hash: "0000".into() };
        let out = LineAnchor { line: 9, hash: "abcd".into() };
        let cases = [
            vec![e(bad, None, EditOp::Delete)],
            vec![e(out, None, EditOp::Delete)],
            vec![e(a(&d, 1), Some(a(&d, 2)), EditOp::InsertAfter { content: c("x") })],
            vec![e(a(&d, 1), Some(a(&d, 2)), EditOp::Delete), e(a(&d, 2), None, EditOp::Replace { content: c("y") })],
            vec![e(a(&d, 2), Some(a(&d, 1)), EditOp::Delete)],
        ];
        for case in cases {
            let mut d = d0();
            assert!(apply(&mut d, &case).is_err(), "{case:?}");
            assert_eq!(d.render(), "a\nb\nc\n");
        }
    }

    #[test]
    fn anchored_format() {
        let d = Doc::parse(b"fn main() {\n}\n").unwrap();
        assert_eq!(d.anchored(2, 10), format!("2:{}| }}\n", line_hash("}")));
    }
}
