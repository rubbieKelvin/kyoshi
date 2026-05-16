use gpui::*;
use gpui_component::v_flex;

const GRID_SPACING: f32 = 40.0;
const GRID_LINES_H: usize = 30;
const GRID_LINES_V: usize = 30;

pub fn avatar_viewport() -> impl IntoElement {
    let horizontal_lines: Vec<_> = (0..GRID_LINES_H)
        .map(|i| {
            let top = px((i as f32 + 1.0) * GRID_SPACING);
            div()
                .absolute()
                .top(top)
                .left(px(0.))
                .right(px(0.))
                .h(px(1.))
                .bg(rgb(0x252525))
                .into_any_element()
        })
        .collect();

    let vertical_lines: Vec<_> = (0..GRID_LINES_V)
        .map(|i| {
            let left = px((i as f32 + 1.0) * GRID_SPACING);
            div()
                .absolute()
                .left(left)
                .top(px(0.))
                .bottom(px(0.))
                .w(px(1.))
                .bg(rgb(0x252525))
                .into_any_element()
        })
        .collect();

    let center_x = px(GRID_SPACING * 7.5);
    let center_y = px(GRID_SPACING * 6.0);

    v_flex()
        .size_full()
        .relative()
        .bg(rgb(0x1e1e1e))
        .overflow_hidden()
        .children(horizontal_lines)
        .children(vertical_lines)
        .child(
            div()
                .absolute()
                .left(center_x)
                .top(px(0.))
                .bottom(px(0.))
                .w(px(1.))
                .bg(rgb(0x333333)),
        )
        .child(
            div()
                .absolute()
                .top(center_y)
                .left(px(0.))
                .right(px(0.))
                .h(px(1.))
                .bg(rgb(0x333333)),
        )
}
