//! 余白・階層・表の折り返し・インラインコードの呼吸を整えた GPUI 用 GFM Markdown レンダラ。
//!
//! `gpui-component 0.5.1` の標準 `TextView::markdown` にある以下の不具合を解消する:
//! - 非スクロール時に `is_last: true` が全ブロックへ伝播し、段落・箇条書き・コード枠の間隔が 0px になる問題
//! - 見出し（`#`〜`####`）の上余白が 0px で直前の段落や表に張り付く問題
//! - 表の列幅に `relative(文字数)`（5000% 幅など）と `.truncate()` が指定され、親ペインの右端を突き破って全文が切れる問題
//! - 箇条書き項目間の縦余白が 0px で、インラインコード背景の上下が接触する問題
//! - インライン `` `code` `` の左右余白が 0px で文字端と背景枠が密着する問題

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use gpui::prelude::FluentBuilder;
use gpui::{
    div, img, point, px, quad, relative, AnyElement, App, BorderStyle, Bounds, ClipboardItem, Context, CursorStyle, Div, Edges, Element, ElementId, Entity,
    FocusHandle, FontStyle, FontWeight, GlobalElementId, Half, HighlightStyle, Hitbox, HitboxBehavior, Hsla, InspectorElementId, InteractiveElement,
    IntoElement, LayoutId, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, ParentElement, Pixels, Point, SharedString, Size,
    StatefulInteractiveElement, StrikethroughStyle, Styled, StyledImage, StyledText, TextLayout, TextRun, UnderlineStyle, Window,
};
use gpui_component::clipboard::Clipboard;
use gpui_component::highlighter::{HighlightTheme, SyntaxHighlighter};
use gpui_component::input::{self, Rope, Selection};
use gpui_component::tooltip::Tooltip;
use gpui_component::{h_flex, v_flex, ActiveTheme, Icon, IconName};
use markdown::mdast::{self, AlignKind, Node};
use markdown::ParseOptions;

use super::{c, pal};

const KEY_CONTEXT: &str = "TextView";

/// インラインコードの左右に挟む改行禁止スペース（描画時は背景ピルの余白になり、コピー時は自動で除去する）
const CODE_PAD: &str = "\u{00A0}";

#[derive(Clone, Debug, Default, PartialEq)]
struct MarkStyle {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    code_pad: bool,
    link: Option<LinkTarget>,
}

#[derive(Clone, Debug, PartialEq)]
enum LinkTarget {
    Url(SharedString),
    Ref(SharedString),
}

#[derive(Clone, Debug)]
struct SpanRun {
    range: Range<usize>,
    highlight: HighlightStyle,
    mono: bool,
}

#[derive(Clone, Debug)]
struct LinkSpan {
    range: Range<usize>,
    url: SharedString,
}

#[derive(Default, Debug)]
struct LeafSelectionState {
    hovered_offset: Option<usize>,
    selection: Option<Selection>,
}

#[derive(Clone, Debug)]
enum InlinePiece {
    Text(RichSpan),
    Image { url: SharedString, alt: Option<SharedString>, title: Option<SharedString>, link: Option<SharedString> },
}

#[derive(Clone, Debug)]
struct RichSpan {
    text: SharedString,
    runs: Vec<SpanRun>,
    links: Rc<Vec<LinkSpan>>,
    /// コピー時に除外するインラインコード左右パディングのバイト範囲
    pad_ranges: Vec<Range<usize>>,
    sel: Arc<Mutex<LeafSelectionState>>,
}

impl RichSpan {
    fn selected_text(&self) -> String {
        let guard = self.sel.lock().unwrap();
        let Some(sel) = &guard.selection else {
            return String::new();
        };
        let mut s = sel.start.min(sel.end).min(self.text.len());
        let mut e = sel.start.max(sel.end).min(self.text.len());
        while s < self.text.len() && !self.text.is_char_boundary(s) {
            s += 1;
        }
        while e > s && !self.text.is_char_boundary(e) {
            e -= 1;
        }
        if s >= e {
            return String::new();
        }
        strip_pad_bytes(&self.text, s..e, &self.pad_ranges)
    }

    fn display_width(&self) -> usize {
        visual_cols(&self.text)
    }
}

#[derive(Clone, Debug, Default)]
struct RichParagraph {
    pieces: Vec<InlinePiece>,
}

impl RichParagraph {
    fn is_empty(&self) -> bool {
        self.pieces.iter().all(|p| match p {
            InlinePiece::Text(t) => t.text.is_empty(),
            InlinePiece::Image { .. } => false,
        })
    }

    fn display_width(&self) -> usize {
        self.pieces
            .iter()
            .map(|p| match p {
                InlinePiece::Text(t) => t.display_width(),
                InlinePiece::Image { .. } => 20,
            })
            .sum()
    }

    fn selected_text(&self) -> String {
        let mut out = String::new();
        for p in &self.pieces {
            if let InlinePiece::Text(t) = p {
                out.push_str(&t.selected_text());
            }
        }
        out
    }

    fn render(&self, base_id: &str, view_state: &Entity<MdViewState>) -> Div {
        let mut container = div().min_w_0();
        for (ix, piece) in self.pieces.iter().enumerate() {
            match piece {
                InlinePiece::Text(span) => {
                    container = container.child(MdInline {
                        id: SharedString::from(format!("{base_id}-t{ix}")).into(),
                        text: span.text.clone(),
                        runs: span.runs.clone(),
                        links: span.links.clone(),
                        sel: span.sel.clone(),
                        view_state: view_state.clone(),
                        styled_text: StyledText::new(span.text.clone()),
                    });
                }
                InlinePiece::Image { url, alt, title, link } => {
                    let tip = title.clone().or_else(|| alt.clone()).unwrap_or_else(|| url.clone());
                    let link_url = link.clone();
                    container = container.child(
                        img(url.clone())
                            .id(SharedString::from(format!("{base_id}-img{ix}")))
                            .object_fit(ObjectFit::Contain)
                            .max_w(relative(1.))
                            .rounded(px(8.))
                            .my_1()
                            .when(link_url.is_some(), |el| {
                                let url = link_url.unwrap_or_default();
                                el.cursor_pointer().tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx)).on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    cx.open_url(&url);
                                })
                            }),
                    );
                }
            }
        }
        container
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ColAlign {
    Left,
    Center,
    Right,
}

impl From<AlignKind> for ColAlign {
    fn from(a: AlignKind) -> Self {
        match a {
            AlignKind::Center => Self::Center,
            AlignKind::Right => Self::Right,
            AlignKind::Left | AlignKind::None => Self::Left,
        }
    }
}

#[derive(Clone, Debug)]
struct MdCodeBlock {
    lang: Option<SharedString>,
    raw_code: SharedString,
    span: RichSpan,
}

#[derive(Clone, Debug)]
struct MdTable {
    aligns: Vec<ColAlign>,
    rows: Vec<Vec<RichParagraph>>,
    col_fracs: Vec<f32>,
}

#[derive(Clone, Debug)]
struct MdListItem {
    checked: Option<bool>,
    blocks: Vec<MdBlock>,
}

#[derive(Clone, Debug)]
enum MdBlock {
    Paragraph(RichParagraph),
    Heading { level: u8, content: RichParagraph },
    List { ordered: bool, start: u32, items: Vec<MdListItem> },
    Blockquote(Vec<MdBlock>),
    CodeBlock(MdCodeBlock),
    Table(MdTable),
    Divider,
}

#[derive(Clone, Debug, Default)]
struct MdDoc {
    blocks: Vec<MdBlock>,
}

impl MdDoc {
    fn selected_text(&self) -> String {
        collect_blocks_selected(&self.blocks)
    }
}

fn collect_blocks_selected(blocks: &[MdBlock]) -> String {
    let mut parts = Vec::new();
    for b in blocks {
        let s = match b {
            MdBlock::Paragraph(p) | MdBlock::Heading { content: p, .. } => p.selected_text(),
            MdBlock::CodeBlock(cb) => cb.span.selected_text(),
            MdBlock::Blockquote(inner) => collect_blocks_selected(inner),
            MdBlock::List { items, .. } => {
                let mut li_parts = Vec::new();
                for item in items {
                    let t = collect_blocks_selected(&item.blocks);
                    if !t.is_empty() {
                        li_parts.push(t);
                    }
                }
                li_parts.join("\n")
            }
            MdBlock::Table(tbl) => {
                let mut row_lines = Vec::new();
                for row in &tbl.rows {
                    let cells: Vec<String> = row.iter().map(RichParagraph::selected_text).collect();
                    if cells.iter().any(|c| !c.is_empty()) {
                        row_lines.push(cells.join("\t"));
                    }
                }
                row_lines.join("\n")
            }
            MdBlock::Divider => String::new(),
        };
        if !s.is_empty() {
            parts.push(s);
        }
    }
    parts.join("\n")
}

/// 連続する 2 ブロック間の上マージン（px）。
/// 見出しは上のセクションから大きく離し（18〜26px）、直下の本文へは近くに寄せる（8px）ことで視覚的な階層を明確にする。
fn block_top_gap(prev: &MdBlock, curr: &MdBlock, nested: bool) -> f32 {
    if nested {
        return match (prev, curr) {
            (_, MdBlock::Heading { .. }) => 12.,
            (MdBlock::Heading { .. }, _) => 5.,
            _ => 7.,
        };
    }
    match (prev, curr) {
        (_, MdBlock::Heading { level: 1, .. }) => 26.,
        (_, MdBlock::Heading { level: 2, .. }) => 22.,
        (_, MdBlock::Heading { level: 3, .. }) => 18.,
        (_, MdBlock::Heading { .. }) => 14.,
        (MdBlock::Heading { .. }, _) => 8.,
        (_, MdBlock::Table(_) | MdBlock::CodeBlock(_) | MdBlock::Blockquote(_) | MdBlock::Divider) => 15.,
        (MdBlock::Table(_) | MdBlock::CodeBlock(_) | MdBlock::Blockquote(_) | MdBlock::Divider, _) => 15.,
        _ => 12.,
    }
}

/// 表示幅の見積もり（ASCII 1、全角等 2）
fn visual_cols(s: &str) -> usize {
    s.chars().filter(|&ch| ch != '\u{00A0}').map(|ch| if ch.is_ascii() { 1 } else { 2 }).sum()
}

/// 表の各列の相対幅（合計 1.0）を算出する。
/// 短い列が潰れず、長い列も親幅を突き破らず折り返すよう減衰べき乗 `clamp(8..56)^0.70` で正規化する。
fn compute_table_col_fracs(num_cols: usize, rows: &[Vec<RichParagraph>]) -> Vec<f32> {
    if num_cols == 0 {
        return Vec::new();
    }
    let mut max_cols = vec![8usize; num_cols];
    for row in rows {
        for (j, cell) in row.iter().take(num_cols).enumerate() {
            max_cols[j] = max_cols[j].max(cell.display_width());
        }
    }
    let weights: Vec<f32> = max_cols.into_iter().map(|w| (w as f32).clamp(8., 56.).powf(0.70)).collect();
    let total: f32 = weights.iter().sum::<f32>().max(1e-3);
    weights.into_iter().map(|w| w / total).collect()
}

/// コピー文字列からインラインコード用の合成 NBSP パディングバイトを取り除く
fn strip_pad_bytes(text: &str, range: Range<usize>, pad_ranges: &[Range<usize>]) -> String {
    let mut out = String::with_capacity(range.len());
    for (rel_idx, ch) in text[range.clone()].char_indices() {
        let abs_idx = range.start + rel_idx;
        let is_pad = pad_ranges.iter().any(|r| abs_idx >= r.start && abs_idx < r.end);
        if !is_pad {
            out.push(ch);
        }
    }
    out
}

struct ParseCtx<'a> {
    is_dark: bool,
    link_color: Hsla,
    highlight_theme: &'a HighlightTheme,
    defs: HashMap<String, SharedString>,
}

impl ParseCtx<'_> {
    fn code_pill_bg(&self) -> Hsla {
        if self.is_dark {
            gpui::white().opacity(0.095)
        } else {
            gpui::black().opacity(0.07)
        }
    }
}

fn collect_definitions(node: &Node, defs: &mut HashMap<String, SharedString>) {
    match node {
        Node::Root(r) => r.children.iter().for_each(|c| collect_definitions(c, defs)),
        Node::Blockquote(b) => b.children.iter().for_each(|c| collect_definitions(c, defs)),
        Node::List(l) => l.children.iter().for_each(|c| collect_definitions(c, defs)),
        Node::ListItem(li) => li.children.iter().for_each(|c| collect_definitions(c, defs)),
        Node::Definition(d) => {
            defs.insert(d.identifier.to_lowercase(), SharedString::from(d.url.clone()));
        }
        _ => {}
    }
}

#[derive(Default)]
struct InlineBuilder {
    pieces: Vec<InlinePiece>,
    cur_text: String,
    cur_segs: Vec<(Range<usize>, MarkStyle)>,
    cur_pads: Vec<Range<usize>>,
}

impl InlineBuilder {
    fn push_text(&mut self, s: &str, style: &MarkStyle) {
        if s.is_empty() {
            return;
        }
        let start = self.cur_text.len();
        self.cur_text.push_str(s);
        let end = self.cur_text.len();
        if style.code_pad {
            self.cur_pads.push(start..end);
        }
        if let Some((last_range, last_style)) = self.cur_segs.last_mut() {
            if last_style == style && last_range.end == start {
                last_range.end = end;
                return;
            }
        }
        self.cur_segs.push((start..end, style.clone()));
    }

    fn flush_text(&mut self, pctx: &ParseCtx<'_>) {
        if self.cur_text.is_empty() {
            return;
        }
        let text = SharedString::from(std::mem::take(&mut self.cur_text));
        let segs = std::mem::take(&mut self.cur_segs);
        let pad_ranges = std::mem::take(&mut self.cur_pads);
        let mut runs = Vec::with_capacity(segs.len());
        let mut links = Vec::new();
        let pill_bg = pctx.code_pill_bg();

        for (range, st) in segs {
            let mut hl = HighlightStyle::default();
            if st.bold {
                hl.font_weight = Some(FontWeight::SEMIBOLD);
            }
            if st.italic {
                hl.font_style = Some(FontStyle::Italic);
            }
            if st.strike {
                hl.strikethrough = Some(StrikethroughStyle { thickness: px(1.), ..Default::default() });
            }
            if st.code {
                hl.background_color = Some(pill_bg);
            }
            if let Some(target) = &st.link {
                let resolved = match target {
                    LinkTarget::Url(u) => Some(u.clone()),
                    LinkTarget::Ref(id) => pctx.defs.get(&id.to_lowercase()).cloned(),
                };
                if let Some(url) = resolved.filter(|u| !u.is_empty()) {
                    hl.color = Some(pctx.link_color);
                    hl.underline = Some(UnderlineStyle { thickness: px(1.), ..Default::default() });
                    links.push(LinkSpan { range: range.clone(), url });
                }
            }
            runs.push(SpanRun { range, highlight: hl, mono: st.code });
        }

        self.pieces.push(InlinePiece::Text(RichSpan {
            text,
            runs,
            links: Rc::new(links),
            pad_ranges,
            sel: Arc::new(Mutex::new(LeafSelectionState::default())),
        }));
    }

    fn finish(mut self, pctx: &ParseCtx<'_>) -> RichParagraph {
        self.flush_text(pctx);
        RichParagraph { pieces: self.pieces }
    }
}

fn collect_inlines(node: &Node, style: &MarkStyle, b: &mut InlineBuilder, pctx: &ParseCtx<'_>) {
    match node {
        Node::Paragraph(p) => p.children.iter().for_each(|c| collect_inlines(c, style, b, pctx)),
        Node::Text(t) => b.push_text(&t.value, style),
        Node::Strong(s) => {
            let mut next = style.clone();
            next.bold = true;
            s.children.iter().for_each(|c| collect_inlines(c, &next, b, pctx));
        }
        Node::Emphasis(e) => {
            let mut next = style.clone();
            next.italic = true;
            e.children.iter().for_each(|c| collect_inlines(c, &next, b, pctx));
        }
        Node::Delete(d) => {
            let mut next = style.clone();
            next.strike = true;
            d.children.iter().for_each(|c| collect_inlines(c, &next, b, pctx));
        }
        Node::InlineCode(code) => {
            let mut pad_style = style.clone();
            pad_style.code = true;
            pad_style.code_pad = true;
            let mut code_style = style.clone();
            code_style.code = true;
            code_style.code_pad = false;
            b.push_text(CODE_PAD, &pad_style);
            b.push_text(&code.value, &code_style);
            b.push_text(CODE_PAD, &pad_style);
        }
        Node::InlineMath(math) => {
            let mut pad_style = style.clone();
            pad_style.code = true;
            pad_style.code_pad = true;
            let mut code_style = style.clone();
            code_style.code = true;
            b.push_text(CODE_PAD, &pad_style);
            b.push_text(&math.value, &code_style);
            b.push_text(CODE_PAD, &pad_style);
        }
        Node::Link(link) => {
            let mut next = style.clone();
            next.link = Some(LinkTarget::Url(SharedString::from(link.url.clone())));
            link.children.iter().for_each(|c| collect_inlines(c, &next, b, pctx));
        }
        Node::LinkReference(lr) => {
            let mut next = style.clone();
            next.link = Some(LinkTarget::Ref(SharedString::from(lr.identifier.clone())));
            lr.children.iter().for_each(|c| collect_inlines(c, &next, b, pctx));
        }
        Node::Image(im) => {
            b.flush_text(pctx);
            let link = style.link.as_ref().and_then(|t| match t {
                LinkTarget::Url(u) => Some(u.clone()),
                LinkTarget::Ref(id) => pctx.defs.get(&id.to_lowercase()).cloned(),
            });
            b.pieces.push(InlinePiece::Image {
                url: SharedString::from(im.url.clone()),
                alt: (!im.alt.is_empty()).then(|| SharedString::from(im.alt.clone())),
                title: im.title.as_ref().map(|t| SharedString::from(t.clone())),
                link,
            });
        }
        Node::Break(_) => b.push_text("\n", style),
        Node::Html(html) => {
            let trimmed = html.value.trim().to_ascii_lowercase();
            if matches!(trimmed.as_str(), "<br>" | "<br/>" | "<br />") {
                b.push_text("\n", style);
            } else if !trimmed.starts_with('<') || !trimmed.ends_with('>') {
                b.push_text(&html.value, style);
            }
        }
        Node::FootnoteReference(fr) => {
            let mut sup = style.clone();
            sup.italic = true;
            b.push_text(&format!("[{}]", fr.identifier), &sup);
        }
        Node::MdxTextExpression(e) => b.push_text(&e.value, style),
        _ => {}
    }
}

fn parse_rich_children(children: &[Node], pctx: &ParseCtx<'_>) -> RichParagraph {
    let mut b = InlineBuilder::default();
    let base = MarkStyle::default();
    for c in children {
        collect_inlines(c, &base, &mut b, pctx);
    }
    b.finish(pctx)
}

fn build_code_block(code: String, lang: Option<String>, pctx: &ParseCtx<'_>) -> MdCodeBlock {
    let clean = code.trim_end_matches('\n').to_string();
    let lang_shared = lang.map(|s| s.split_whitespace().next().unwrap_or("").trim().to_string()).filter(|s| !s.is_empty()).map(SharedString::from);

    let mut runs = Vec::new();
    if !clean.is_empty() {
        let styles = if let Some(l) = &lang_shared {
            let mut hl = SyntaxHighlighter::new(l);
            hl.update(None, &Rope::from_str(&clean));
            hl.styles(&(0..clean.len()), pctx.highlight_theme)
        } else {
            Vec::new()
        };

        let mut cursor = 0usize;
        for (range, style) in styles {
            let s = range.start.max(cursor).min(clean.len());
            let e = range.end.min(clean.len());
            if s >= e || !clean.is_char_boundary(s) || !clean.is_char_boundary(e) {
                continue;
            }
            if cursor < s {
                runs.push(SpanRun { range: cursor..s, highlight: HighlightStyle::default(), mono: true });
            }
            runs.push(SpanRun { range: s..e, highlight: style, mono: true });
            cursor = e;
        }
        if cursor < clean.len() {
            runs.push(SpanRun { range: cursor..clean.len(), highlight: HighlightStyle::default(), mono: true });
        }
    }

    let raw_shared = SharedString::from(clean);
    MdCodeBlock {
        lang: lang_shared,
        raw_code: raw_shared.clone(),
        span: RichSpan { text: raw_shared, runs, links: Rc::new(Vec::new()), pad_ranges: Vec::new(), sel: Arc::new(Mutex::new(LeafSelectionState::default())) },
    }
}

fn convert_blocks(nodes: &[Node], pctx: &ParseCtx<'_>) -> Vec<MdBlock> {
    let mut out = Vec::new();
    for node in nodes {
        match node {
            Node::Paragraph(p) => {
                let para = parse_rich_children(&p.children, pctx);
                if !para.is_empty() {
                    out.push(MdBlock::Paragraph(para));
                }
            }
            Node::Heading(h) => {
                let content = parse_rich_children(&h.children, pctx);
                out.push(MdBlock::Heading { level: h.depth, content });
            }
            Node::List(list) => {
                let mut items = Vec::new();
                for child in &list.children {
                    if let Node::ListItem(li) = child {
                        items.push(MdListItem { checked: li.checked, blocks: convert_blocks(&li.children, pctx) });
                    }
                }
                if !items.is_empty() {
                    out.push(MdBlock::List { ordered: list.ordered, start: list.start.unwrap_or(1), items });
                }
            }
            Node::Blockquote(bq) => {
                let inner = convert_blocks(&bq.children, pctx);
                if !inner.is_empty() {
                    out.push(MdBlock::Blockquote(inner));
                }
            }
            Node::Code(c) => out.push(MdBlock::CodeBlock(build_code_block(c.value.clone(), c.lang.clone(), pctx))),
            Node::Math(m) => out.push(MdBlock::CodeBlock(build_code_block(m.value.clone(), Some("math".into()), pctx))),
            Node::Yaml(y) => out.push(MdBlock::CodeBlock(build_code_block(y.value.clone(), Some("yaml".into()), pctx))),
            Node::Toml(t) => out.push(MdBlock::CodeBlock(build_code_block(t.value.clone(), Some("toml".into()), pctx))),
            Node::Table(tbl) => {
                let aligns: Vec<ColAlign> = tbl.align.iter().copied().map(ColAlign::from).collect();
                let mut rows: Vec<Vec<RichParagraph>> = Vec::new();
                let mut num_cols = aligns.len();
                for r in &tbl.children {
                    if let Node::TableRow(mdast::TableRow { children, .. }) = r {
                        let cells: Vec<RichParagraph> = children
                            .iter()
                            .filter_map(|c| match c {
                                Node::TableCell(tc) => Some(parse_rich_children(&tc.children, pctx)),
                                _ => None,
                            })
                            .collect();
                        num_cols = num_cols.max(cells.len());
                        rows.push(cells);
                    }
                }
                for row in &mut rows {
                    while row.len() < num_cols {
                        row.push(RichParagraph::default());
                    }
                }
                if !rows.is_empty() && num_cols > 0 {
                    let col_fracs = compute_table_col_fracs(num_cols, &rows);
                    out.push(MdBlock::Table(MdTable { aligns, rows, col_fracs }));
                }
            }
            Node::ThematicBreak(_) => out.push(MdBlock::Divider),
            Node::FootnoteDefinition(fd) => {
                let mut blocks = convert_blocks(&fd.children, pctx);
                if let Some(MdBlock::Paragraph(first)) = blocks.first_mut() {
                    let mut prefix_b = InlineBuilder::default();
                    let st = MarkStyle { italic: true, ..Default::default() };
                    prefix_b.push_text(&format!("[{}]: ", fd.identifier), &st);
                    let mut pref = prefix_b.finish(pctx);
                    pref.pieces.append(&mut first.pieces);
                    *first = pref;
                }
                out.extend(blocks);
            }
            Node::Html(h) => {
                let raw = h.value.trim();
                if !raw.is_empty() && !matches!(raw.to_ascii_lowercase().as_str(), "<br>" | "<br/>" | "<br />") {
                    let mut b = InlineBuilder::default();
                    b.push_text(raw, &MarkStyle::default());
                    out.push(MdBlock::Paragraph(b.finish(pctx)));
                }
            }
            Node::Definition(_) => {}
            _ => {}
        }
    }
    out
}

fn parse_markdown_doc(raw: &str, is_dark: bool, link_color: Hsla, highlight_theme: &HighlightTheme) -> MdDoc {
    let Ok(ast) = markdown::to_mdast(raw, &ParseOptions::gfm()) else {
        let pctx = ParseCtx { is_dark, link_color, highlight_theme, defs: HashMap::new() };
        let mut b = InlineBuilder::default();
        b.push_text(raw, &MarkStyle::default());
        let p = b.finish(&pctx);
        return MdDoc { blocks: if p.is_empty() { vec![] } else { vec![MdBlock::Paragraph(p)] } };
    };

    let mut defs = HashMap::new();
    collect_definitions(&ast, &mut defs);
    let pctx = ParseCtx { is_dark, link_color, highlight_theme, defs };
    let blocks = match &ast {
        Node::Root(r) => convert_blocks(&r.children, &pctx),
        _ => Vec::new(),
    };
    MdDoc { blocks }
}

struct MdViewState {
    source: SharedString,
    is_dark: bool,
    doc: MdDoc,
    focus_handle: FocusHandle,
    bounds: Bounds<Pixels>,
    sel_start: Option<Point<Pixels>>,
    sel_end: Option<Point<Pixels>>,
    is_selecting: bool,
}

impl MdViewState {
    fn new(cx: &mut Context<Self>) -> Self {
        Self {
            source: SharedString::default(),
            is_dark: true,
            doc: MdDoc::default(),
            focus_handle: cx.focus_handle(),
            bounds: Bounds::default(),
            sel_start: None,
            sel_end: None,
            is_selecting: false,
        }
    }

    fn update_bounds(&mut self, bounds: Bounds<Pixels>) {
        if self.bounds.size != bounds.size {
            self.clear_selection();
        }
        self.bounds = bounds;
    }

    fn clear_selection(&mut self) {
        self.sel_start = None;
        self.sel_end = None;
        self.is_selecting = false;
    }

    fn has_selection(&self) -> bool {
        matches!((self.sel_start, self.sel_end), (Some(a), Some(b)) if a != b)
    }

    fn selection_bounds(&self) -> Bounds<Pixels> {
        let (Some(a), Some(b)) = (self.sel_start, self.sel_end) else {
            return Bounds::default();
        };
        let a = a + self.bounds.origin;
        let b = b + self.bounds.origin;
        Bounds { origin: Point { x: a.x.min(b.x), y: a.y.min(b.y) }, size: Size { width: (a.x - b.x).abs(), height: (a.y - b.y).abs() } }
    }
}

/// 選択・リンク・インラインコード等幅フォントに対応するテキスト描画リーフ要素
struct MdInline {
    id: ElementId,
    text: SharedString,
    runs: Vec<SpanRun>,
    links: Rc<Vec<LinkSpan>>,
    sel: Arc<Mutex<LeafSelectionState>>,
    view_state: Entity<MdViewState>,
    styled_text: StyledText,
}

impl IntoElement for MdInline {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl MdInline {
    fn link_at(layout: &TextLayout, links: &[LinkSpan], pos: Point<Pixels>) -> Option<SharedString> {
        let offset = layout.index_for_position(pos).ok()?;
        links.iter().find(|l| l.range.contains(&offset)).map(|l| l.url.clone())
    }

    fn compute_selection(&self, text_layout: &TextLayout, window: &Window, cx: &App) -> (bool, Option<Selection>) {
        let st = self.view_state.read(cx);
        if !st.has_selection() {
            return (false, None);
        }
        let line_height = window.line_height();
        let sel_bounds = st.selection_bounds();

        let mut selection: Option<Selection> = None;
        let mut offset = 0usize;
        for ch in self.text.chars() {
            let next_offset = offset + ch.len_utf8();
            let Some(pos) = text_layout.position_for_index(offset) else {
                offset = next_offset;
                continue;
            };
            let mut char_width = line_height.half();
            if let Some(next_pos) = text_layout.position_for_index(next_offset) {
                if next_pos.y == pos.y {
                    char_width = next_pos.x - pos.x;
                }
            }
            if point_in_selection(pos, char_width, &sel_bounds, line_height) {
                match &mut selection {
                    Some(s) => s.end = next_offset,
                    None => selection = Some((offset..next_offset).into()),
                }
            }
            offset = next_offset;
        }
        (true, selection)
    }

    fn paint_selection(selection: &Selection, text_layout: &TextLayout, bounds: &Bounds<Pixels>, window: &mut Window, cx: &App) {
        let (start, end) = if selection.start <= selection.end { (selection.start, selection.end) } else { (selection.end, selection.start) };
        let (Some(sp), Some(ep)) = (text_layout.position_for_index(start), text_layout.position_for_index(end)) else {
            return;
        };
        let lh = text_layout.line_height();
        let fill = cx.theme().selection;
        if sp.y == ep.y {
            window.paint_quad(quad(
                Bounds::from_corners(sp, point(ep.x, ep.y + lh)),
                px(2.),
                fill,
                Edges::default(),
                gpui::transparent_black(),
                BorderStyle::default(),
            ));
        } else {
            window.paint_quad(quad(
                Bounds::from_corners(sp, point(bounds.right(), sp.y + lh)),
                px(0.),
                fill,
                Edges::default(),
                gpui::transparent_black(),
                BorderStyle::default(),
            ));
            if ep.y > sp.y + lh {
                window.paint_quad(quad(
                    Bounds::from_corners(point(bounds.left(), sp.y + lh), point(bounds.right(), ep.y)),
                    px(0.),
                    fill,
                    Edges::default(),
                    gpui::transparent_black(),
                    BorderStyle::default(),
                ));
            }
            window.paint_quad(quad(
                Bounds::from_corners(point(bounds.left(), ep.y), point(ep.x, ep.y + lh)),
                px(0.),
                fill,
                Edges::default(),
                gpui::transparent_black(),
                BorderStyle::default(),
            ));
        }
    }
}

impl Element for MdInline {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        global_id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let base_style = window.text_style();
        let mono_family = cx.theme().mono_font_family.clone();

        let mut text_runs: Vec<TextRun> = Vec::with_capacity(self.runs.len().max(1));
        let mut ix = 0usize;
        for span in &self.runs {
            if ix < span.range.start {
                text_runs.push(base_style.clone().to_run(span.range.start - ix));
            }
            let mut styled = base_style.clone().highlight(span.highlight);
            if span.mono {
                styled.font_family = mono_family.clone();
            }
            let len = span.range.end.saturating_sub(span.range.start);
            if len > 0 {
                text_runs.push(styled.to_run(len));
            }
            ix = span.range.end;
        }
        if ix < self.text.len() {
            text_runs.push(base_style.to_run(self.text.len() - ix));
        }

        self.styled_text = StyledText::new(self.text.clone()).with_runs(text_runs);
        let (layout_id, _) = self.styled_text.request_layout(global_id, inspector_id, window, cx);
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.styled_text.prepaint(id, inspector_id, bounds, &mut (), window, cx);
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        hitbox: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let current_view = window.current_view();
        let text_layout = self.styled_text.layout().clone();
        self.styled_text.paint(global_id, None, bounds, &mut (), &mut (), window, cx);

        let (has_active_sel, selection) = self.compute_selection(&text_layout, window, cx);
        let mut hovered_prev = {
            let mut guard = self.sel.lock().unwrap();
            guard.selection = selection;
            guard.hovered_offset
        };

        window.set_cursor_style(CursorStyle::IBeam, hitbox);
        if Self::link_at(&text_layout, &self.links, window.mouse_position()).is_some() {
            window.set_cursor_style(CursorStyle::PointingHand, hitbox);
        }

        if let Some(sel) = &selection {
            Self::paint_selection(sel, &text_layout, &bounds, window, cx);
        }

        if !self.links.is_empty() {
            let hb = hitbox.clone();
            let tl = text_layout.clone();
            let sel_arc = self.sel.clone();
            window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
                if !phase.bubble() || !hb.is_hovered(window) {
                    return;
                }
                let updated = tl.index_for_position(ev.position).ok();
                if hovered_prev != updated {
                    hovered_prev = updated;
                    if let Ok(mut g) = sel_arc.lock() {
                        g.hovered_offset = updated;
                    }
                    cx.notify(current_view);
                }
            });

            if !has_active_sel {
                let links = self.links.clone();
                let tl = text_layout;
                window.on_mouse_event(move |ev: &MouseUpEvent, phase, _, cx| {
                    if !bounds.contains(&ev.position) || !phase.bubble() {
                        return;
                    }
                    if let Some(url) = Self::link_at(&tl, &links, ev.position) {
                        cx.stop_propagation();
                        cx.open_url(&url);
                    }
                });
            }
        }
    }
}

fn point_in_selection(pos: Point<Pixels>, char_width: Pixels, bounds: &Bounds<Pixels>, line_height: Pixels) -> bool {
    let (top, bottom, left, right) = (bounds.top(), bounds.bottom(), bounds.left(), bounds.right());
    if pos.y + line_height < top || pos.y >= bottom {
        return false;
    }
    if (bottom - top) <= line_height {
        return pos.x + char_width.half() >= left && pos.x + char_width.half() <= right;
    }
    if pos.y <= top {
        pos.x + char_width.half() >= left
    } else if pos.y + line_height >= bottom {
        pos.x + char_width.half() <= right
    } else {
        true
    }
}

/// GFM Markdown ビュー本体
pub(super) struct MarkdownView {
    id: SharedString,
    raw: SharedString,
    state: Entity<MdViewState>,
    fill_width: bool,
}

impl MarkdownView {
    pub(super) fn new(id: String, text: &str, fill_width: bool, window: &mut Window, cx: &mut App) -> Self {
        let id_shared = SharedString::from(id);
        let raw_shared = SharedString::from(text.to_string());
        let is_dark = cx.theme().is_dark();
        let link_color = cx.theme().link;
        let highlight_theme = cx.theme().highlight_theme.clone();

        let state = window.use_keyed_state(SharedString::from(format!("md-view/{id_shared}")), cx, |_, cx| MdViewState::new(cx));
        let needs_parse = {
            let st = state.read(cx);
            st.source != raw_shared || st.is_dark != is_dark
        };
        if needs_parse {
            let doc = parse_markdown_doc(&raw_shared, is_dark, link_color, &highlight_theme);
            state.update(cx, |st, _| {
                st.source = raw_shared.clone();
                st.is_dark = is_dark;
                st.doc = doc;
                st.clear_selection();
            });
        }

        Self { id: id_shared, raw: raw_shared, state, fill_width }
    }
}

impl IntoElement for MarkdownView {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

fn render_block_list(blocks: &[MdBlock], base_id: &str, depth: usize, fill_width: bool, view_state: &Entity<MdViewState>, cx: &App) -> Div {
    let nested = depth > 0;
    let mut col = v_flex().min_w_0().when(fill_width, |d| d.w_full());
    for (i, block) in blocks.iter().enumerate() {
        let mt = if i == 0 { 0. } else { block_top_gap(&blocks[i - 1], block, nested) };
        let child_id = format!("{base_id}-b{i}");
        let el = render_single_block(block, &child_id, depth, fill_width, view_state, cx);
        col = col.child(
            div()
                .min_w_0()
                .when(fill_width || matches!(block, MdBlock::Table(_) | MdBlock::CodeBlock(_) | MdBlock::Divider | MdBlock::Blockquote(_)), |d| d.w_full())
                .when(mt > 0., |d| d.mt(px(mt)))
                .child(el),
        );
    }
    col
}

fn render_single_block(block: &MdBlock, id: &str, depth: usize, fill_width: bool, view_state: &Entity<MdViewState>, cx: &App) -> AnyElement {
    match block {
        MdBlock::Paragraph(p) => p.render(id, view_state).when(fill_width, |d| d.w_full()).line_height(relative(1.75)).into_any_element(),

        MdBlock::Heading { level, content } => {
            let (size, weight) = match level {
                1 => (px(20.5), FontWeight::BOLD),
                2 => (px(17.), FontWeight::SEMIBOLD),
                3 => (px(15.), FontWeight::SEMIBOLD),
                4 => (px(14.), FontWeight::SEMIBOLD),
                _ => (px(13.5), FontWeight::MEDIUM),
            };
            content
                .render(id, view_state)
                .w_full()
                .text_size(size)
                .font_weight(weight)
                .line_height(relative(1.42))
                .when(*level >= 5, |d| d.text_color(c(pal::MUTED)))
                .when(*level == 1, |d| d.pb_2().border_b_1().border_color(c(pal::LINE).opacity(0.75)))
                .when(*level == 2, |d| d.pb_1().border_b_1().border_color(c(pal::LINE).opacity(0.45)))
                .into_any_element()
        }

        MdBlock::List { ordered, start, items } => {
            let mono = cx.theme().mono_font_family.clone();
            let item_gap = if depth == 0 { 8. } else { 5. };
            v_flex()
                .min_w_0()
                .when(fill_width, |d| d.w_full())
                .gap(px(item_gap))
                .children(items.iter().enumerate().map(|(ix, item)| {
                    let item_id = format!("{id}-li{ix}");
                    let marker: AnyElement = if let Some(checked) = item.checked {
                        div()
                            .flex_none()
                            .mt(px(5.))
                            .mr_2()
                            .size(px(15.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.))
                            .border_1()
                            .when(checked, |d| {
                                d.bg(c(pal::GREEN).opacity(0.22))
                                    .border_color(c(pal::GREEN))
                                    .text_color(c(pal::GREEN))
                                    .child(Icon::new(IconName::Check).size(px(10.)))
                            })
                            .when(!checked, |d| d.border_color(c(pal::FAINT)))
                            .into_any_element()
                    } else if *ordered {
                        div()
                            .flex_none()
                            .min_w(px(22.))
                            .pr_2()
                            .line_height(relative(1.75))
                            .font_family(mono.clone())
                            .text_xs()
                            .text_right()
                            .text_color(c(pal::MUTED))
                            .child(format!("{}.", *start as usize + ix))
                            .into_any_element()
                    } else {
                        let bullet = match depth {
                            0 => "•",
                            1 => "◦",
                            _ => "▪",
                        };
                        div()
                            .flex_none()
                            .w(px(18.))
                            .mr_1()
                            .line_height(relative(1.75))
                            .flex()
                            .justify_center()
                            .text_color(c(pal::MUTED))
                            .child(bullet)
                            .into_any_element()
                    };

                    h_flex()
                        .min_w_0()
                        .when(fill_width, |d| d.w_full())
                        .items_start()
                        .child(marker)
                        .child(render_block_list(&item.blocks, &item_id, depth + 1, fill_width, view_state, cx).flex_1())
                }))
                .into_any_element()
        }

        MdBlock::Blockquote(inner) => div()
            .w_full()
            .min_w_0()
            .border_l_2()
            .border_color(c(pal::MUTED).opacity(0.45))
            .bg(c(pal::SIDEBAR).opacity(0.45))
            .rounded_r(px(8.))
            .pl_4()
            .pr_3()
            .py_2()
            .text_color(c(pal::MUTED))
            .child(render_block_list(inner, id, depth + 1, true, view_state, cx))
            .into_any_element(),

        MdBlock::CodeBlock(cb) => {
            let mono = cx.theme().mono_font_family.clone();
            let lang_label = cb.lang.clone().unwrap_or_else(|| SharedString::from("code"));
            let copy_id = SharedString::from(format!("copy-{id}"));
            v_flex()
                .w_full()
                .min_w_0()
                .rounded(px(10.))
                .bg(c(pal::SIDEBAR))
                .border_1()
                .border_color(c(pal::LINE))
                .overflow_hidden()
                .child(
                    h_flex()
                        .w_full()
                        .h(px(30.))
                        .px_3p5()
                        .justify_between()
                        .items_center()
                        .bg(c(pal::SURFACE).opacity(0.45))
                        .border_b_1()
                        .border_color(c(pal::LINE))
                        .child(div().font_family(mono.clone()).text_xs().text_color(c(pal::MUTED)).child(lang_label))
                        .child(Clipboard::new(copy_id).value(cb.raw_code.clone())),
                )
                .child(div().w_full().min_w_0().px_3p5().py_3().font_family(mono).text_xs().line_height(relative(1.65)).text_color(c(pal::TEXT)).child(
                    MdInline {
                        id: SharedString::from(format!("{id}-code")).into(),
                        text: cb.span.text.clone(),
                        runs: cb.span.runs.clone(),
                        links: cb.span.links.clone(),
                        sel: cb.span.sel.clone(),
                        view_state: view_state.clone(),
                        styled_text: StyledText::new(cb.span.text.clone()),
                    },
                ))
                .into_any_element()
        }

        MdBlock::Table(tbl) => {
            let row_count = tbl.rows.len();
            v_flex()
                .w_full()
                .min_w_0()
                .rounded(px(10.))
                .border_1()
                .border_color(c(pal::LINE))
                .bg(c(pal::BG).opacity(0.35))
                .overflow_hidden()
                .children(tbl.rows.iter().enumerate().map(|(r_ix, row)| {
                    let is_head = r_ix == 0;
                    let is_last_row = r_ix + 1 == row_count;
                    div()
                        .flex()
                        .flex_row()
                        .w_full()
                        .min_w_0()
                        .when(is_head, |d| d.bg(c(pal::SIDEBAR)).font_weight(FontWeight::SEMIBOLD))
                        .when(!is_head && r_ix % 2 == 0, |d| d.bg(c(pal::SIDEBAR).opacity(0.3)))
                        .when(!is_last_row, |d| d.border_b_1().border_color(c(pal::LINE)))
                        .children(row.iter().enumerate().map(|(c_ix, cell)| {
                            let frac = tbl.col_fracs.get(c_ix).copied().unwrap_or(1. / row.len().max(1) as f32);
                            let align = tbl.aligns.get(c_ix).copied().unwrap_or(ColAlign::Left);
                            let is_last_col = c_ix + 1 == row.len();
                            let cell_id = format!("{id}-r{r_ix}c{c_ix}");
                            div()
                                .w(relative(frac))
                                .min_w_0()
                                .px_3p5()
                                .py_2p5()
                                .text_sm()
                                .line_height(relative(1.65))
                                .when(!is_last_col, |d| d.border_r_1().border_color(c(pal::LINE).opacity(0.8)))
                                .when(align == ColAlign::Center, |d| d.text_center())
                                .when(align == ColAlign::Right, |d| d.text_right())
                                .child(cell.render(&cell_id, view_state).w_full())
                        }))
                }))
                .into_any_element()
        }

        MdBlock::Divider => div().w_full().py_1().child(div().w_full().h(px(1.)).bg(c(pal::LINE))).into_any_element(),
    }
}

impl Element for MarkdownView {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone().into())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let (focus_handle, blocks) = {
            let st = self.state.read(cx);
            (st.focus_handle.clone(), st.doc.blocks.clone())
        };
        let state_for_copy = self.state.clone();
        let raw_fallback = self.raw.clone();

        let body = render_block_list(&blocks, &self.id, 0, self.fill_width, &self.state, cx);
        let mut root = div()
            .key_context(KEY_CONTEXT)
            .track_focus(&focus_handle)
            .min_w_0()
            .when(self.fill_width, |d| d.w_full())
            .relative()
            .on_action(move |_: &input::Copy, _, cx| {
                let selected = state_for_copy.read(cx).doc.selected_text();
                let to_copy = if selected.trim().is_empty() { raw_fallback.to_string() } else { selected };
                if !to_copy.is_empty() {
                    cx.write_to_clipboard(ClipboardItem::new_string(to_copy));
                }
            })
            .child(body)
            .into_any_element();

        let layout_id = root.request_layout(window, cx);
        (layout_id, root)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        layout_state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        layout_state.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout_state: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let entity_id = window.current_view();
        self.state.update(cx, |st, _| st.update_bounds(bounds));

        layout_state.paint(window, cx);

        let (is_selecting, has_selection) = {
            let st = self.state.read(cx);
            (st.is_selecting, st.has_selection())
        };

        window.on_mouse_event({
            let state = self.state.clone();
            move |ev: &MouseDownEvent, phase, window, cx| {
                if !bounds.contains(&ev.position) || !phase.bubble() {
                    return;
                }
                let focus = state.read(cx).focus_handle.clone();
                window.focus(&focus);
                state.update(cx, |st, _| {
                    let local = ev.position - st.bounds.origin;
                    st.sel_start = Some(local);
                    st.sel_end = Some(local);
                    st.is_selecting = true;
                });
                cx.notify(entity_id);
            }
        });

        if is_selecting {
            window.on_mouse_event({
                let state = self.state.clone();
                move |ev: &MouseMoveEvent, phase, _, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    state.update(cx, |st, _| {
                        if st.sel_start.is_some() {
                            st.sel_end = Some(ev.position - st.bounds.origin);
                        }
                    });
                    cx.notify(entity_id);
                }
            });

            window.on_mouse_event({
                let state = self.state.clone();
                move |_: &MouseUpEvent, phase, _, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    state.update(cx, |st, _| st.is_selecting = false);
                    cx.notify(entity_id);
                }
            });
        }

        if has_selection {
            window.on_mouse_event({
                let state = self.state.clone();
                move |ev: &MouseDownEvent, _, _, cx| {
                    if bounds.contains(&ev.position) {
                        return;
                    }
                    state.update(cx, |st, _| st.clear_selection());
                    cx.notify(entity_id);
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_theme() -> Arc<HighlightTheme> {
        HighlightTheme::default_dark()
    }

    #[test]
    fn table_col_fractions_sum_to_one_and_never_overflow() {
        let theme = dummy_theme();
        let md = "\
| 入口 | 動作 |
| --- | --- |
| `/arbit [count:1-200=50] [from:メッセージリンク] [mode:auto]` | 範囲内の会話を読み、仲裁 Embed を投稿 |
| `/arbit-mode on\\|off` | チャンネル単位の仲裁モード切替 |
";
        let doc = parse_markdown_doc(md, true, gpui::blue(), &theme);
        assert_eq!(doc.blocks.len(), 1);
        let MdBlock::Table(tbl) = &doc.blocks[0] else {
            panic!("expected table block");
        };
        assert_eq!(tbl.col_fracs.len(), 2);
        let sum: f32 = tbl.col_fracs.iter().sum();
        assert!((sum - 1.0).abs() < 1e-4, "table column fractions must sum to 1.0, got {sum}");
        assert!(tbl.col_fracs.iter().all(|&f| f > 0.1 && f < 0.9));
    }

    #[test]
    fn heading_spacing_binds_heading_to_following_content() {
        let theme = dummy_theme();
        let md = "前文です。\n\n## 何をするプロジェクトか\n\n本文の段落 1。\n\n本文の段落 2。";
        let doc = parse_markdown_doc(md, true, gpui::blue(), &theme);
        assert_eq!(doc.blocks.len(), 4);
        let before_h2 = block_top_gap(&doc.blocks[0], &doc.blocks[1], false);
        let after_h2 = block_top_gap(&doc.blocks[1], &doc.blocks[2], false);
        let between_p = block_top_gap(&doc.blocks[2], &doc.blocks[3], false);
        assert!(before_h2 >= 20.0, "heading should have generous top margin");
        assert!(after_h2 < between_p, "heading should sit closer to its own paragraph than inter-paragraph gap");
        assert!(between_p >= 12.0, "paragraphs must have clear separation");
    }

    #[test]
    fn inline_code_adds_visual_padding_and_strips_on_copy() {
        let theme = dummy_theme();
        let doc = parse_markdown_doc("リポジトリ `/workspace/arbit` を読みました。", true, gpui::blue(), &theme);
        let MdBlock::Paragraph(p) = &doc.blocks[0] else {
            panic!("expected paragraph");
        };
        let InlinePiece::Text(span) = &p.pieces[0] else {
            panic!("expected text piece");
        };
        assert!(span.text.contains("\u{00A0}/workspace/arbit\u{00A0}"));
        let clean = strip_pad_bytes(&span.text, 0..span.text.len(), &span.pad_ranges);
        assert_eq!(clean, "リポジトリ /workspace/arbit を読みました。");
    }

    #[test]
    fn reference_links_and_nested_bold_code_preserve_styles() {
        let theme = dummy_theme();
        let md = "**太字と `code` の共存** と [仕様書][spec]\n\n[spec]: https://example.com/spec";
        let doc = parse_markdown_doc(md, true, gpui::blue(), &theme);
        assert_eq!(doc.blocks.len(), 1);
        let MdBlock::Paragraph(p) = &doc.blocks[0] else {
            panic!("expected paragraph");
        };
        let InlinePiece::Text(span) = &p.pieces[0] else {
            panic!("expected text piece");
        };
        assert_eq!(span.links.len(), 1);
        assert_eq!(span.links[0].url.as_ref(), "https://example.com/spec");
        assert!(span.runs.iter().any(|r| r.mono && r.highlight.font_weight == Some(FontWeight::SEMIBOLD)));
    }
}
