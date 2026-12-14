//! 内蔵カラーテーマ（T3 Code 風のプリセット切替）。
//! `pal::*` の定数（Graphite の値）をキーとして、選択中テーマの色へリアルタイムに変換する。

use gpui::{rgb, Hsla};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::pal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThemeDef {
    pub id: &'static str,
    pub label: &'static str,
    pub bg: u32,
    pub sidebar: u32,
    pub surface: u32,
    pub hover: u32,
    pub line: u32,
    pub text: u32,
    pub muted: u32,
    pub faint: u32,
    pub amber: u32,
    pub amber_bg: u32,
    pub rose: u32,
    pub green: u32,
    pub add_bg: u32,
    pub del_bg: u32,
    pub add_word_bg: u32,
    pub del_word_bg: u32,
    pub hunk_bg: u32,
}

pub const THEMES: &[ThemeDef] = &[
    ThemeDef {
        id: "graphite",
        label: "Graphite",
        bg: pal::BG,
        sidebar: pal::SIDEBAR,
        surface: pal::SURFACE,
        hover: pal::HOVER,
        line: pal::LINE,
        text: pal::TEXT,
        muted: pal::MUTED,
        faint: pal::FAINT,
        amber: pal::AMBER,
        amber_bg: pal::AMBER_BG,
        rose: pal::ROSE,
        green: pal::GREEN,
        add_bg: pal::ADD_BG,
        del_bg: pal::DEL_BG,
        add_word_bg: pal::ADD_WORD_BG,
        del_word_bg: pal::DEL_WORD_BG,
        hunk_bg: pal::HUNK_BG,
    },
    ThemeDef {
        id: "oled",
        label: "OLED",
        bg: 0x000000,
        sidebar: 0x050507,
        surface: 0x0E0E13,
        hover: 0x0A0A0F,
        line: 0x1C1C24,
        text: 0xF5F5F7,
        muted: 0x9A9AA6,
        faint: 0x62626E,
        amber: 0xF0AB48,
        amber_bg: 0x1C1406,
        rose: 0xEB6F7D,
        green: 0x7EE09B,
        add_bg: 0x07190E,
        del_bg: 0x1E080D,
        add_word_bg: 0x123B20,
        del_word_bg: 0x45121C,
        hunk_bg: 0x080C14,
    },
    ThemeDef {
        id: "slate",
        label: "Slate (Zed)",
        bg: 0x1E2228,
        sidebar: 0x181B20,
        surface: 0x282D36,
        hover: 0x242931,
        line: 0x313742,
        text: 0xECEFF4,
        muted: 0x9AA5B4,
        faint: 0x6B7585,
        amber: 0xE5B567,
        amber_bg: 0x2B251A,
        rose: 0xE06C75,
        green: 0x98C379,
        add_bg: 0x1B2B22,
        del_bg: 0x2F1D22,
        add_word_bg: 0x294A36,
        del_word_bg: 0x522830,
        hunk_bg: 0x212733,
    },
    ThemeDef {
        id: "grove",
        label: "Grove",
        bg: 0x0B110E,
        sidebar: 0x101814,
        surface: 0x19251F,
        hover: 0x15201B,
        line: 0x23332B,
        text: 0xECF4EE,
        muted: 0x95AD9E,
        faint: 0x637A6C,
        amber: 0xE2B159,
        amber_bg: 0x221E12,
        rose: 0xE07A82,
        green: 0x7ED491,
        add_bg: 0x13291B,
        del_bg: 0x2A161A,
        add_word_bg: 0x1F4B2E,
        del_word_bg: 0x4E232A,
        hunk_bg: 0x15221C,
    },
    ThemeDef {
        id: "ocean",
        label: "Ocean",
        bg: 0x090F17,
        sidebar: 0x0E1622,
        surface: 0x162233,
        hover: 0x131E2D,
        line: 0x1F3047,
        text: 0xEDF3FA,
        muted: 0x8FA4BF,
        faint: 0x5E7491,
        amber: 0xE6B45C,
        amber_bg: 0x211D12,
        rose: 0xE47683,
        green: 0x7AD19D,
        add_bg: 0x112722,
        del_bg: 0x2B161E,
        add_word_bg: 0x1D483E,
        del_word_bg: 0x512232,
        hunk_bg: 0x132032,
    },
    ThemeDef {
        id: "ember",
        label: "Ember",
        bg: 0x120E0C,
        sidebar: 0x191310,
        surface: 0x261E19,
        hover: 0x211A16,
        line: 0x342922,
        text: 0xF7EFEA,
        muted: 0xB39E92,
        faint: 0x7E6B60,
        amber: 0xF0AC52,
        amber_bg: 0x2C1F11,
        rose: 0xE57474,
        green: 0x9BC785,
        add_bg: 0x1C2618,
        del_bg: 0x301717,
        add_word_bg: 0x304528,
        del_word_bg: 0x572424,
        hunk_bg: 0x231B16,
    },
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn init() {
    if let Some(id) = botness_client::setting("theme") {
        set_by_id(&id);
    }
}

pub fn current() -> &'static ThemeDef {
    let ix = CURRENT.load(Ordering::Relaxed);
    THEMES.get(ix).unwrap_or(&THEMES[0])
}

pub fn set_by_id(id: &str) -> bool {
    if let Some(ix) = THEMES.iter().position(|t| t.id == id) {
        CURRENT.store(ix, Ordering::Relaxed);
        true
    } else {
        false
    }
}

pub fn select(id: &str) {
    if set_by_id(id) {
        let _ = botness_client::save_setting("theme", id);
    }
}

pub fn cycle() -> &'static ThemeDef {
    let next = (CURRENT.load(Ordering::Relaxed) + 1) % THEMES.len();
    CURRENT.store(next, Ordering::Relaxed);
    let t = &THEMES[next];
    let _ = botness_client::save_setting("theme", t.id);
    t
}

/// `pal::*` の定数を現在テーマの色へ写像して Hsla に変換する
pub fn color(hex: u32) -> Hsla {
    let t = current();
    let mapped = match hex {
        pal::BG => t.bg,
        pal::SIDEBAR => t.sidebar,
        pal::SURFACE => t.surface,
        pal::HOVER => t.hover,
        pal::LINE => t.line,
        pal::TEXT => t.text,
        pal::MUTED => t.muted,
        pal::FAINT => t.faint,
        pal::AMBER => t.amber,
        pal::AMBER_BG => t.amber_bg,
        pal::ROSE => t.rose,
        pal::GREEN => t.green,
        pal::ADD_BG => t.add_bg,
        pal::DEL_BG => t.del_bg,
        pal::ADD_WORD_BG => t.add_word_bg,
        pal::DEL_WORD_BG => t.del_word_bg,
        pal::HUNK_BG => t.hunk_bg,
        other => other,
    };
    rgb(mapped).into()
}
