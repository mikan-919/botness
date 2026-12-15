//! 人が使う端末の、画面の組み立て・キー入力変換・IME 変換ハンドラ・出力中のファイルパス検出。端末の状態は vt100 が持つ

use base64::Engine as _;
use botness_protocol::TuiToDaemon;
use gpui::{Bounds, Context, EntityInputHandler, FontWeight, HighlightStyle, Hsla, Keystroke, Pixels, Point, Rgba, UTF16Selection, Window};
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use tokio::sync::mpsc::UnboundedSender;
use vt100::Color;

/// xterm の 16 色（暗い背景向け）
const ANSI: [u32; 16] = [
    0x1A1C20, 0xD7727C, 0x8FBF8A, 0xE2A54A, 0x6EA3D9, 0xB48EAD, 0x6CB8B0, 0xC8C4BD, //
    0x5D626A, 0xE8909A, 0xA9D4A4, 0xF0C070, 0x8FBBE8, 0xC9A6C2, 0x8CD0C8, 0xE8E4DD,
];

fn rgb(x: u32) -> Hsla {
    Rgba { r: ((x >> 16) & 0xff) as f32 / 255., g: ((x >> 8) & 0xff) as f32 / 255., b: (x & 0xff) as f32 / 255., a: 1. }.into()
}

/// vt100 の色。Default は呼び出し側の色
pub fn color(c: Color, default: Hsla) -> Hsla {
    match c {
        Color::Default => default,
        Color::Idx(i) if i < 16 => rgb(ANSI[i as usize]),
        // 6x6x6 の色の立方体と 24 段の灰色
        Color::Idx(i) if i < 232 => {
            let i = i - 16;
            let v = |n: u8| if n == 0 { 0 } else { 55 + 40 * n as u32 };
            rgb(v(i / 36) << 16 | v(i / 6 % 6) << 8 | v(i % 6))
        }
        Color::Idx(i) => {
            let g = 8 + 10 * (i as u32 - 232);
            rgb(g << 16 | g << 8 | g)
        }
        Color::Rgb(r, g, b) => rgb((r as u32) << 16 | (g as u32) << 8 | b as u32),
    }
}

/// 画面の 1 行を、文字列と色の範囲にする。cursor があればその桁を反転して描く
pub fn row(screen: &vt100::Screen, r: u16, cols: u16, cursor: Option<u16>, fg: Hsla, bg: Hsla) -> (String, Vec<(Range<usize>, HighlightStyle)>) {
    let mut text = String::new();
    let mut runs: Vec<(Range<usize>, HighlightStyle)> = vec![];
    for c in 0..cols {
        let Some(cell) = screen.cell(r, c) else { break };
        if cell.is_wide_continuation() {
            continue;
        }
        let start = text.len();
        let s = cell.contents();
        text.push_str(if s.is_empty() { " " } else { &s });
        let (mut f, mut b) = (color(cell.fgcolor(), fg), color(cell.bgcolor(), bg));
        if cell.inverse() != (cursor == Some(c)) {
            std::mem::swap(&mut f, &mut b);
        }
        let style = HighlightStyle {
            color: Some(f),
            background_color: (b != bg).then_some(b),
            font_weight: cell.bold().then_some(FontWeight::BOLD),
            ..Default::default()
        };
        // 同じ見た目が続く間は 1 つの範囲にまとめる
        match runs.last_mut() {
            Some((range, last)) if *last == style && range.end == start => range.end = text.len(),
            _ => runs.push((start..text.len(), style)),
        }
    }
    (text, runs)
}

/// 制御キー・矢印キー・機能キー・Alt 付きキーだけを端末へ送るバイト列にする。
/// 通常の印字文字（IME 入力を含む）は None を返し、OS の文字イベント（`EntityInputHandler::replace_text_in_range`）に任せることで
/// 日本語 IME 変換と通常キー入力の二重送信を同時に防ぐ。
pub fn non_text_key_bytes(k: &Keystroke, app_cursor: bool) -> Option<Vec<u8>> {
    let m = &k.modifiers;
    if m.platform {
        return None;
    }
    let arrow = |c: char| Some(if app_cursor { format!("\x1bO{c}") } else { format!("\x1b[{c}") }.into_bytes());
    let special = match k.key.as_str() {
        "enter" => Some(b"\r".to_vec()),
        "backspace" => Some(vec![0x7f]),
        "tab" if m.shift => Some(b"\x1b[Z".to_vec()),
        "tab" => Some(b"\t".to_vec()),
        "escape" => Some(vec![0x1b]),
        "up" => arrow('A'),
        "down" => arrow('B'),
        "right" => arrow('C'),
        "left" => arrow('D'),
        "home" => Some(b"\x1b[H".to_vec()),
        "end" => Some(b"\x1b[F".to_vec()),
        "delete" => Some(b"\x1b[3~".to_vec()),
        "pageup" => Some(b"\x1b[5~".to_vec()),
        "pagedown" => Some(b"\x1b[6~".to_vec()),
        "space" if m.control => Some(vec![0]),
        key if m.control && !m.shift && key.len() == 1 && key.as_bytes()[0].is_ascii_alphabetic() => {
            Some(vec![key.as_bytes()[0].to_ascii_lowercase() - b'a' + 1])
        }
        key if m.alt && !m.control => {
            let s = k.key_char.clone().or_else(|| (key.chars().count() == 1).then(|| key.to_string()))?;
            Some(s.into_bytes())
        }
        _ => None,
    }?;
    Some(if m.alt && !special.starts_with(b"\x1b") { [vec![0x1b], special].concat() } else { special })
}

/// 従来の全キー変換（単体テストやフォールバック互換用）
#[allow(dead_code)]
pub fn key_bytes(k: &Keystroke, app_cursor: bool) -> Option<Vec<u8>> {
    if let Some(b) = non_text_key_bytes(k, app_cursor) {
        return Some(b);
    }
    let m = &k.modifiers;
    let b = k.key_char.clone().or_else(|| (k.key.chars().count() == 1).then(|| k.key.clone())).map(String::into_bytes)?;
    Some(if m.alt && !b.starts_with(b"\x1b") { [vec![0x1b], b].concat() } else { b })
}

/// GPUI の `ElementInputHandler` と繋がり、日本語 IME の変換中文字列（preedit）・変換候補窓のカーソル位置・確定文字列の PTY 送信を担うエンティティ
pub struct TermIme {
    pub term_id: String,
    pub preedit: String,
    pub cursor_rect: Rc<Cell<Bounds<Pixels>>>,
    pub sent_counter: Rc<Cell<u64>>,
    pub exited: bool,
    tx: UnboundedSender<TuiToDaemon>,
}

impl TermIme {
    pub fn new(term_id: String, tx: UnboundedSender<TuiToDaemon>) -> Self {
        Self { term_id, preedit: String::new(), cursor_rect: Rc::new(Cell::new(Bounds::default())), sent_counter: Rc::new(Cell::new(0)), exited: false, tx }
    }

    pub fn has_preedit(&self) -> bool {
        !self.preedit.is_empty()
    }
}

fn utf16_to_byte(s: &str, u16_offset: usize) -> usize {
    let mut cur_u16 = 0usize;
    for (byte_ix, ch) in s.char_indices() {
        if cur_u16 >= u16_offset {
            return byte_ix;
        }
        cur_u16 += ch.len_utf16();
    }
    s.len()
}

fn byte_to_utf16(s: &str, byte_offset: usize) -> usize {
    let clamped = byte_offset.min(s.len());
    s[..clamped].encode_utf16().count()
}

impl EntityInputHandler for TermIme {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        let start = utf16_to_byte(&self.preedit, range_utf16.start);
        let end = utf16_to_byte(&self.preedit, range_utf16.end).max(start);
        *adjusted_range = Some(byte_to_utf16(&self.preedit, start)..byte_to_utf16(&self.preedit, end));
        Some(self.preedit[start..end].to_string())
    }

    fn selected_text_range(&mut self, _ignore_disabled_input: bool, _window: &mut Window, _cx: &mut Context<Self>) -> Option<UTF16Selection> {
        let end = self.preedit.encode_utf16().count();
        Some(UTF16Selection { range: end..end, reversed: false })
    }

    fn marked_text_range(&self, _window: &mut Window, _cx: &mut Context<Self>) -> Option<Range<usize>> {
        (!self.preedit.is_empty()).then(|| 0..self.preedit.encode_utf16().count())
    }

    fn unmark_text(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if !self.preedit.is_empty() {
            self.preedit.clear();
            cx.notify();
        }
    }

    fn replace_text_in_range(&mut self, _range_utf16: Option<Range<usize>>, new_text: &str, _window: &mut Window, cx: &mut Context<Self>) {
        self.preedit.clear();
        if !self.exited && !new_text.is_empty() {
            let data = base64::engine::general_purpose::STANDARD.encode(new_text.as_bytes());
            let _ = self.tx.send(TuiToDaemon::TermInput { term_id: self.term_id.clone(), data });
            self.sent_counter.set(self.sent_counter.get().wrapping_add(1));
        }
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range_utf16: Option<Range<usize>>,
        new_text: &str,
        _new_selected_range_utf16: Option<Range<usize>>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.preedit = new_text.to_string();
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let rect = self.cursor_rect.get();
        if f32::from(rect.size.height) > 0. {
            Some(rect)
        } else {
            Some(bounds)
        }
    }

    fn character_index_for_point(&mut self, _point: Point<Pixels>, _window: &mut Window, _cx: &mut Context<Self>) -> Option<usize> {
        Some(self.preedit.encode_utf16().count())
    }
}

/// 端末の 1 行から見つかったクリック可能なファイルパス（と任意の行番号）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TermPathSpan {
    pub byte_range: Range<usize>,
    pub path: String,
    pub line: Option<usize>,
}

const KNOWN_EXTS: &[&str] = &[
    "rs",
    "toml",
    "md",
    "mdx",
    "ts",
    "tsx",
    "js",
    "jsx",
    "mjs",
    "cjs",
    "json",
    "jsonc",
    "py",
    "go",
    "c",
    "cc",
    "cpp",
    "h",
    "hpp",
    "zig",
    "nix",
    "sh",
    "bash",
    "zsh",
    "yml",
    "yaml",
    "css",
    "scss",
    "html",
    "vue",
    "svelte",
    "sql",
    "lock",
    "txt",
    "dockerfile",
    "makefile",
];

fn is_token_delim(ch: char) -> bool {
    ch.is_whitespace()
        || matches!(
            ch,
            '"' | '\'' | '`' | '<' | '>' | '[' | ']' | '{' | '}' | ';' | '|' | '│' | '┃' | '「' | '」' | '『' | '』' | '（' | '）' | '【' | '】' | '、' | '。'
        )
}

/// `src/foo.rs:42:9`、`src/arbit.ts(108,5)`、`./crates/app.rs:12`、`/workspace/arbit/src/index.ts:15` などを抽出する
pub fn find_path_spans(row_text: &str) -> Vec<TermPathSpan> {
    let mut out = Vec::new();
    let mut token_start: Option<usize> = None;

    let mut flush = |start: usize, end: usize| {
        if start >= end {
            return;
        }
        let mut s = start;
        let mut e = end;
        // 外側の丸括弧 `(src/foo.rs:12:3)` や句読点を剥がす
        while s < e && matches!(row_text[s..e].chars().next(), Some('(')) && !row_text[s..e].ends_with(')') {
            s += 1;
        }
        if row_text[s..e].starts_with('(') && row_text[s..e].ends_with(')') {
            let inner = &row_text[s + 1..e - 1];
            // `src/foo.ts(12,3)` ではなく `(src/foo.ts:12)` の場合だけ外す
            if !inner.contains('(') {
                s += 1;
                e -= 1;
            }
        }
        while e > s && matches!(row_text[s..e].chars().next_back(), Some('.' | ',' | ':' | ')')) {
            if row_text[s..e].ends_with(')') && row_text[s..e].contains('(') {
                break;
            }
            let last_len = row_text[s..e].chars().next_back().map_or(1, char::len_utf8);
            e -= last_len;
        }
        if s >= e {
            return;
        }
        let tok = &row_text[s..e];
        if tok.contains("://") || tok.starts_with("git@") || tok.starts_with("/dev/") || tok.starts_with("/proc/") || tok.starts_with("/sys/") {
            return;
        }
        // git diff の `a/src/...` `b/src/...` プレフィックスは `src/...` 部分もそのまま拾えるよう剥がす
        let (tok, s) = if (tok.starts_with("a/") || tok.starts_with("b/")) && tok.len() > 2 && tok[2..].contains('.') { (&tok[2..], s + 2) } else { (tok, s) };

        let (base_path, line) = parse_path_and_line(tok);
        let clean_path = base_path.strip_prefix("./").unwrap_or(base_path);
        if !looks_like_file_path(clean_path) {
            return;
        }
        out.push(TermPathSpan { byte_range: s..e, path: clean_path.to_string(), line });
    };

    for (idx, ch) in row_text.char_indices() {
        if is_token_delim(ch) {
            if let Some(st) = token_start.take() {
                flush(st, idx);
            }
        } else if token_start.is_none() {
            token_start = Some(idx);
        }
    }
    if let Some(st) = token_start {
        flush(st, row_text.len());
    }
    out
}

fn parse_path_and_line(tok: &str) -> (&str, Option<usize>) {
    // `path/to/file.ts(108,5)` または `path/to/file.ts(108)`
    if let Some((base, inside)) = tok.strip_suffix(')').and_then(|t| t.rsplit_once('(')) {
        if let Ok(ln) = inside.split(',').next().unwrap_or("").parse::<usize>() {
            if ln > 0 {
                return (base, Some(ln));
            }
        }
    }
    // `path/to/file.rs:512:9` または `path/to/file.rs:512`
    let parts: Vec<&str> = tok.split(':').collect();
    match parts.as_slice() {
        [base, l, c] if l.parse::<usize>().is_ok() && c.parse::<usize>().is_ok() => (base, l.parse::<usize>().ok().filter(|&n| n > 0)),
        [base, l] if l.parse::<usize>().is_ok() => (base, l.parse::<usize>().ok().filter(|&n| n > 0)),
        _ => (tok, None),
    }
}

fn looks_like_file_path(p: &str) -> bool {
    if p.len() < 3 || p.ends_with('/') || p.starts_with('-') || p.contains("..") {
        return false;
    }
    if !p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '+')) {
        return false;
    }
    let file_name = p.rsplit('/').next().unwrap_or(p);
    let lower_name = file_name.to_ascii_lowercase();
    if matches!(lower_name.as_str(), "cargo.toml" | "cargo.lock" | "dockerfile" | "makefile" | "flake.nix" | "package.json") {
        return true;
    }
    let Some((_, ext)) = file_name.rsplit_once('.') else {
        return false;
    };
    let ext_lc = ext.to_ascii_lowercase();
    if !KNOWN_EXTS.contains(&ext_lc.as_str()) {
        return false;
    }
    // `v0.1.0` のようなバージョン表記を弾く
    p.contains('/') || file_name.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(s: &str) -> Keystroke {
        Keystroke::parse(s).unwrap()
    }

    #[test]
    fn maps_keys_to_bytes_and_separates_ime_printable_chars() {
        assert_eq!(non_text_key_bytes(&key("enter"), false), Some(b"\r".to_vec()));
        assert_eq!(non_text_key_bytes(&key("ctrl-c"), false), Some(vec![3]));
        assert_eq!(non_text_key_bytes(&key("up"), false), Some(b"\x1b[A".to_vec()));
        assert_eq!(non_text_key_bytes(&key("up"), true), Some(b"\x1bOA".to_vec()));
        assert_eq!(non_text_key_bytes(&key("alt-b"), false), Some(b"\x1bb".to_vec()));
        // 印字文字は IME / ElementInputHandler 側で処理するため non_text_key_bytes は None を返す
        assert_eq!(non_text_key_bytes(&key("a"), false), None);
        assert_eq!(key_bytes(&key("a"), false), Some(b"a".to_vec()));
    }

    #[test]
    fn builds_rows_with_colors_and_cursor() {
        let mut p = vt100::Parser::new(2, 6, 0);
        p.process(b"\x1b[31mab\x1b[0mc");
        let (fg, bg) = (rgb(0xffffff), rgb(0));
        let (text, runs) = row(p.screen(), 0, 6, Some(3), fg, bg);
        assert_eq!(text, "abc   ");
        assert_eq!(runs[0].0, 0..2);
        assert_eq!(runs[0].1.color, Some(rgb(ANSI[1])));
        assert!(runs.iter().any(|(r, s)| *r == (3..4) && s.color == Some(bg) && s.background_color == Some(fg)));
    }

    #[test]
    fn detects_compiler_and_ripgrep_file_paths_with_lines() {
        let line = "  --> crates/botness-desktop/src/app.rs:512:9, (src/arbit.ts:108) or src/index.ts(42,5): https://example.com/a.rs:10";
        let spans = find_path_spans(line);
        assert_eq!(spans.len(), 3, "{spans:?}");
        assert_eq!(spans[0].path, "crates/botness-desktop/src/app.rs");
        assert_eq!(spans[0].line, Some(512));
        assert_eq!(spans[1].path, "src/arbit.ts");
        assert_eq!(spans[1].line, Some(108));
        assert_eq!(spans[2].path, "src/index.ts");
        assert_eq!(spans[2].line, Some(42));
    }

    #[test]
    fn utf16_and_byte_conversions_handle_multibyte_japanese() {
        let s = "日本語テスト";
        let b = utf16_to_byte(s, 3);
        assert_eq!(&s[..b], "日本語");
        assert_eq!(byte_to_utf16(s, b), 3);
    }
}
