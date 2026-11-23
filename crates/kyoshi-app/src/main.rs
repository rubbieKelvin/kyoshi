mod daemon;
mod format;
mod hotkeys;
mod launch;
mod pages;
mod shell;
mod state;
mod tray;

use gpui_kit::*;
use shell::Shell;
use state::AppState;
use tray::TrayAction;

/// Brings the window forward, opening a new one if it was closed. The app keeps running in the menu
/// bar after its window is closed.
fn show_window(cx: &mut App, state: &Entity<AppState>) {
    cx.activate(true);
    if let Some(window) = cx.windows().into_iter().next() {
        let _ = window.update(cx, |_, window, _| window.activate_window());
        return;
    }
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
    let state = state.clone();
    gpui_kit::open_window(options, cx, move |window, cx| {
        cx.new(|cx| Shell::new(state.clone(), window, cx))
    })
    .expect("failed to open the window");
}

fn main() {
    let socket = kyoshi_core::paths::socket_path();

    // start kyoshi daemon if it isn't running
    // the connection retries until it answers
    let start_socket = socket.clone();
    std::thread::spawn(move || {
        if let launch::Launch::Unavailable(why) = launch::ensure_daemon(&start_socket) {
            eprintln!("not starting kyoshid: {why}");
        }
    });

    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);

            // The connection lives on its own thread; updates reach the UI through this channel.
            let (link, updates) = daemon::start(socket);
            let state = cx.new(|_| AppState::new(link));
            state.update(cx, |s, _| {
                s.enable_hotkeys();
                s.enable_tray();
            });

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

            // Hotkey presses and menu clicks arrive on threads of their own; handle them here, on the main one.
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

            let clicks = tray::listen();
            let menu_state = state.clone();

            cx.spawn(async move |cx| {
                while let Ok(id) = clicks.recv().await {
                    let Some(action) = menu_state.update(cx, |s, _| s.tray_action(&id)) else {
                        continue;
                    };
                    match action {
                        TrayAction::Show => cx.update(|cx| show_window(cx, &menu_state)),
                        TrayAction::Quit => {
                            // Offer to stop the daemon too, but only if there is one to stop.
                            let connected = menu_state
                                .update(cx, |s, _| s.connection == daemon::Connection::Connected);
                            let choice = if connected {
                                cx.background_executor()
                                    .spawn(async { launch::ask_quit() })
                                    .await
                            } else {
                                launch::QuitChoice::KeepDaemon
                            };
                            match choice {
                                launch::QuitChoice::Cancel => {}
                                launch::QuitChoice::KeepDaemon => cx.update(|cx| cx.quit()),
                                launch::QuitChoice::StopDaemon => {
                                    menu_state.update(cx, |s, _| {
                                        s.send(kyoshi_core::Command::StopDaemon)
                                    });
                                    cx.background_executor()
                                        .timer(std::time::Duration::from_millis(600))
                                        .await;
                                    cx.update(|cx| cx.quit());
                                }
                            }
                        }
                        other => menu_state.update(cx, |s, cx| {
                            s.on_tray(other);
                            cx.notify();
                        }),
                    }
                }
            })
            .detach();

            show_window(cx, &state);
        });
}
