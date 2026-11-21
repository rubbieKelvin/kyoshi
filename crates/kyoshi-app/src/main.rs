mod daemon;
mod format;
mod hotkeys;
mod pages;
mod shell;
mod state;

use gpui_kit::*;
use shell::Shell;
use state::AppState;

fn main() {
    let socket = kyoshi_core::paths::socket_path();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);

            // The connection lives on its own thread; updates reach the UI through this channel.
            let (link, updates) = daemon::start(socket);
            let state = cx.new(|_| AppState::new(link));
            state.update(cx, |s, _| s.enable_hotkeys());
        let pump = state.clone();
            cx.spawn(async move |cx| {
                while let Ok(update) = updates.recv().await {
                    pump.update(cx, |s, cx| {
                        s.apply(update);
                        cx.notify();
                    });
                }
            })
            .detach();

            // Hotkey presses arrive on their own thread; handle them here, on the main one.
        let presses = hotkeys::listen();
        let hotkey_state = state.clone();
        cx.spawn(async move |cx| {
            while let Ok(id) = presses.recv().await {
                hotkey_state.update(cx, |s, cx| {
                    s.on_hotkey(id);
                    cx.notify();
                });
            }
        })
        .detach();

        cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Kyoshi".into()),
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(1000.), px(680.)),
                    cx,
                ))),
                ..Default::default()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| Shell::new(state.clone(), window, cx))
            })
            .expect("failed to open the window");
            cx.activate(true);
        });
}
