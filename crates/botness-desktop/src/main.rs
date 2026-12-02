//! botness-desktop: botnessd に接続する GPUI 製のデスクトップクライアント。

mod app;
mod bridge;
mod model;

use gpui::*;
use gpui_component::{Root, Theme, ThemeMode};

/// fontconfig が `monospace` に割り当てているフォント（Linux では既定の DejaVu Sans Mono が無い環境がある）
fn system_mono_font() -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None; // macOS と Windows は gpui-component の既定（Menlo / Consolas）
    }
    let out = std::process::Command::new("fc-match").args(["-f", "%{family[0]}", "monospace"]).output().ok()?;
    let name = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !name.is_empty()).then_some(name)
}

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let (cmd, events) = bridge::start();
    Application::new().run(move |cx: &mut App| {
        gpui_component::init(cx);
        Theme::change(ThemeMode::Dark, None, cx);
        if let Some(mono) = system_mono_font() {
            Theme::global_mut(cx).mono_font_family = mono.into();
        }
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1400.), px(900.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions { title: Some("botness".into()), ..Default::default() }),
            app_id: Some("botness-desktop".into()),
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
