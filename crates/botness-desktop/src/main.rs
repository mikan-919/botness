//! botness-desktop: botnessd に接続する GPUI 製のデスクトップクライアント。

mod app;
mod assets;
mod bridge;
mod model;
mod settings;

use app::{c, pal};
use gpui::*;
use gpui_component::{Root, Theme, ThemeMode};
use std::borrow::Cow;

/// IBM Plex（SIL Open Font License、assets/fonts/OFL.txt）を埋め込み、Linux と Windows で同じ見た目にする
const FONTS: [&[u8]; 6] = [
    include_bytes!("../assets/fonts/IBMPlexSans-Regular.ttf"),
    include_bytes!("../assets/fonts/IBMPlexSans-Medium.ttf"),
    include_bytes!("../assets/fonts/IBMPlexSans-SemiBold.ttf"),
    include_bytes!("../assets/fonts/IBMPlexSans-Italic.ttf"),
    include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf"),
    include_bytes!("../assets/fonts/IBMPlexMono-Medium.ttf"),
];

/// gpui-component の部品（入力欄、スクロールバーなど）も同じ配色にする
fn apply_theme(cx: &mut App) {
    Theme::change(ThemeMode::Dark, None, cx);
    let t = Theme::global_mut(cx);
    t.font_family = "IBM Plex Sans".into();
    t.mono_font_family = "IBM Plex Mono".into();
    t.font_size = px(15.);
    t.radius = px(6.);
    t.radius_lg = px(8.);
    t.shadow = false;
    let col = &mut t.colors;
    col.background = c(pal::BG);
    col.foreground = c(pal::TEXT);
    col.muted = c(pal::SURFACE);
    col.muted_foreground = c(pal::FAINT);
    col.border = c(pal::LINE);
    col.input = c(pal::LINE);
    col.ring = c(pal::FAINT);
    col.caret = c(pal::TEXT);
    col.selection = c(pal::LINE);
    col.primary = c(pal::TEXT);
    col.primary_foreground = c(pal::BG);
    col.popover = c(pal::SURFACE);
    col.popover_foreground = c(pal::TEXT);
    col.scrollbar = gpui::transparent_black();
    col.scrollbar_thumb = c(pal::LINE);
    col.scrollbar_thumb_hover = c(pal::FAINT);
    col.list_hover = c(pal::HOVER);
    col.list_active = c(pal::SURFACE);
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let (cmd, events) = bridge::start();
    Application::new().with_assets(assets::Assets).run(move |cx: &mut App| {
        if let Err(e) = cx.text_system().add_fonts(FONTS.iter().map(|f| Cow::Borrowed(*f)).collect()) {
            log::warn!("could not load the bundled fonts: {e:#}");
        }
        gpui_component::init(cx);
        apply_theme(cx);
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1240.), px(820.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some("botness".into()), ..Default::default() }),
            app_id: Some("botness-desktop".into()),
            window_min_size: Some(size(px(760.), px(480.))),
            ..Default::default()
        };
        let mut events = Some(events);
        cx.open_window(options, |window, cx| {
            let view = cx.new(|cx| app::BotnessApp::new(cmd.clone(), events.take().unwrap(), window, cx));
            cx.new(|cx| Root::new(view, window, cx))
        })
        .expect("open window");
        cx.activate(true);
    });
}
