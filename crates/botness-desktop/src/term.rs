//! 人が使う端末の、画面の組み立てとキー入力の変換。端末の状態は vt100 が持つ

use gpui::{FontWeight, HighlightStyle, Hsla, Keystroke, Rgba};
use std::ops::Range;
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

/// キー入力を端末へ送るバイト列にする。app_cursor は矢印キーをアプリケーションモード（ESC O A）で送るか
pub fn key_bytes(k: &Keystroke, app_cursor: bool) -> Option<Vec<u8>> {
    let m = &k.modifiers;
    let arrow = |c: char| Some(if app_cursor { format!("\x1bO{c}") } else { format!("\x1b[{c}") }.into_bytes());
    let b = match k.key.as_str() {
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
        // Ctrl+英字は制御文字（Ctrl+C = 0x03）
        key if m.control && key.len() == 1 && key.as_bytes()[0].is_ascii_alphabetic() => Some(vec![key.as_bytes()[0].to_ascii_lowercase() - b'a' + 1]),
        // 打った文字。Alt 付きなどで文字が来ないときは、1 文字のキー名をそのまま使う
        _ => k.key_char.clone().or_else(|| (k.key.chars().count() == 1).then(|| k.key.clone())).map(String::into_bytes),
    }?;
    // Alt は ESC を前に付ける
    Some(if m.alt && !b.starts_with(b"\x1b") { [vec![0x1b], b].concat() } else { b })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(s: &str) -> Keystroke {
        Keystroke::parse(s).unwrap()
    }

    #[test]
    fn maps_keys_to_bytes() {
        assert_eq!(key_bytes(&key("enter"), false), Some(b"\r".to_vec()));
        assert_eq!(key_bytes(&key("ctrl-c"), false), Some(vec![3]));
        assert_eq!(key_bytes(&key("up"), false), Some(b"\x1b[A".to_vec()));
        assert_eq!(key_bytes(&key("up"), true), Some(b"\x1bOA".to_vec()));
        assert_eq!(key_bytes(&key("alt-b"), false), Some(b"\x1bb".to_vec()));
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
        // カーソルの桁は前景と背景を入れ替える
        assert!(runs.iter().any(|(r, s)| *r == (3..4) && s.color == Some(bg) && s.background_color == Some(fg)));
    }
}
