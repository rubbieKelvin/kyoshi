mod ui;

use std::sync::Arc;

use gpui::*;
use gpui_component::resizable::*;

use ui::*;

struct KyoshiApp {
    active_bottom_tab: usize,
}

impl Render for KyoshiApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active_tab = self.active_bottom_tab;

        let handle = cx.entity().downgrade();
        let on_tab_select: Arc<dyn Fn(usize, &mut Window, &mut App) + 'static> =
            Arc::new(move |idx, _window, cx| {
                if let Some(view) = handle.upgrade() {
                    view.update(cx, |this, cx| {
                        this.active_bottom_tab = idx;
                        cx.notify();
                    });
                }
            });

        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(0x1e1e1e))
            .child(toolbar())
            .child(
                h_resizable("main-workspace")
                    .size(px(760.))
                    .child(
                        resizable_panel()
                            .size(px(220.))
                            .size_range(px(170.)..px(400.))
                            .child(left_sidebar()),
                    )
                    .child(
                        resizable_panel()
                            .child(
                                v_resizable("center-area")
                                    .size(px(760.))
                                    .child(resizable_panel().child(avatar_viewport()))
                                    .child(
                                        resizable_panel()
                                            .size(px(200.))
                                            .size_range(px(80.)..px(500.))
                                            .child(bottom_panel(
                                                active_tab,
                                                on_tab_select.clone(),
                                            )),
                                    ),
                            ),
                    )
                    .child(
                        resizable_panel()
                            .size(px(260.))
                            .size_range(px(240.)..px(600.))
                            .child(right_inspector()),
                    ),
            )
    }
}

fn main() {
    Application::new()
        .run(|cx: &mut App| {
            gpui_component::init(cx);
            cx.activate(true);
            let bounds = WindowBounds::centered(size(px(1280.), px(800.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(bounds),
                    ..Default::default()
                },
                |_window: &mut Window, cx: &mut App| {
                    cx.new(|_cx: &mut Context<KyoshiApp>| KyoshiApp {
                        active_bottom_tab: 0,
                    })
                },
            )
            .ok();
        });
}
