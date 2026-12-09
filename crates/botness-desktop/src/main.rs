//! botness-desktop: botnessd に接続する GPUI 製のデスクトップクライアント。
// Windows でコンソールのウィンドウを出さない（GUI サブシステムの exe にする）。ログは起動元が渡した標準エラーがあればそこに出る
#![cfg_attr(windows, windows_subsystem = "windows")]

mod app;
mod assets;
mod bridge;
mod i18n;
mod local;
mod model;
mod settings;
mod keys;
mod term;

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

/// gpui-component の部品（入力欄、スクロールバー、ツールチップなど）も同じ配色にする。テーマを変えるたびに呼ぶ
pub(crate) fn apply_theme(cx: &mut App) {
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
    // 文章の選択は文字の上に塗られるので、半透明にしないと文字が隠れる
    col.selection = c(pal::AMBER).opacity(0.3);
    col.primary = c(pal::TEXT);
    col.primary_foreground = c(pal::BG);
    col.popover = c(pal::SURFACE);
    col.popover_foreground = c(pal::TEXT);
    col.scrollbar = gpui::transparent_black();
    col.scrollbar_thumb = c(pal::LINE);
    col.scrollbar_thumb_hover = c(pal::FAINT);
    col.list_hover = c(pal::HOVER);
    col.list_active = c(pal::SURFACE);
    // 文中の `code` の背景もこの色。既定のままだと地より暗い箱が文の中に穴のように並ぶ
    col.accent = c(pal::SURFACE);
    col.accent_foreground = c(pal::TEXT);
}

/// botness:// のリンクで、このアプリが開くようにする（HKCU なので管理者の権限は要らない）。
/// 起動のたびに書き直すので、exe を動かしても追従する
#[cfg(windows)]
fn register_url_scheme() {
    use std::os::windows::process::CommandExt;
    let Ok(exe) = std::env::current_exe() else { return };
    let key = r"HKCU\Software\Classes\botness";
    let open = format!("\"{}\" \"%1\"", exe.display());
    for args in [
        vec!["add", key, "/ve", "/d", "URL:botness", "/f"],
        vec!["add", key, "/v", "URL Protocol", "/d", "", "/f"],
        vec!["add", &format!(r"{key}\shell\open\command"), "/ve", "/d", &open, "/f"],
    ] {
        let r = std::process::Command::new("reg.exe").args(&args).creation_flags(0x0800_0000).output(); // CREATE_NO_WINDOW
        if !matches!(&r, Ok(o) if o.status.success()) {
            log::warn!("could not register the botness:// URL scheme: {r:?}");
            return;
        }
    }
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    i18n::apply(i18n::saved());
    #[cfg(windows)]
    register_url_scheme();
    // ponytail: すでに開いているアプリがあっても、リンクからはもう 1 つ起動する。1 つにまとめるのは、困ったら足す
    let pair_link = std::env::args().skip(1).find(|a| a.starts_with("botness://pair"));
    let (distro_tx, distro_rx) = std::sync::mpsc::channel();
    let (cmd, ctl, events) = bridge::start(pair_link, distro_rx);
    Application::new().with_assets(assets::Assets).run(move |cx: &mut App| {
        if let Err(e) = cx.text_system().add_fonts(FONTS.iter().map(|f| Cow::Borrowed(*f)).collect()) {
            log::warn!("could not load the bundled fonts: {e:#}");
        }
        gpui_component::init(cx);
        keys::bind(cx);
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
            // Windows では OS のタイトルバーを隠し、アプリの上端の行をタイトルバーにする（app.rs の OWN_TITLEBAR）。題はタスクバーに出る
            titlebar: Some(TitlebarOptions { title: Some("botness".into()), appears_transparent: cfg!(windows), ..Default::default() }),
            app_id: Some("botness-desktop".into()),
            window_min_size: Some(size(px(760.), px(480.))),
            ..Default::default()
        };
        let mut events = Some(events);
        cx.open_window(options, |window, cx| {
            let view = cx.new(|cx| app::BotnessApp::new(cmd.clone(), ctl.clone(), distro_tx.clone(), events.take().unwrap(), window, cx));
            cx.new(|cx| Root::new(view, window, cx))
        })
        .expect("open window");
        cx.activate(true);
    });
}
