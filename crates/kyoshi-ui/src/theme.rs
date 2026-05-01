//! Tuned dark theme for the Kyoshi editor.
//!
//! Installs a single `Visuals` + `Style` snapshot at startup so panels can stay
//! dumb and rely on consistent colors and spacing. The intent is a Rerun-style
//! dense workspace: tighter rows, slightly different fills for side panels vs.
//! the central viewport, and a softer separator stroke so collapsing-section
//! groups read as groups instead of as horizontal rules.

use egui::{Color32, Context, FontId, Stroke, TextStyle, Visuals};

/// Font size used for body text (most labels, list items, drag values).
const BODY_FONT_SIZE: f32 = 12.5;
/// Font size used for section titles and small headings inside panels.
const HEADING_FONT_SIZE: f32 = 13.0;
/// Font size used for the brand label in the top bar.
const BRAND_FONT_SIZE: f32 = 14.0;
/// Font size used for monospace data (log timestamps, breadcrumb separators).
const MONO_FONT_SIZE: f32 = 11.5;
/// Slightly smaller font for muted hint text on the right side of tree rows.
const SMALL_FONT_SIZE: f32 = 11.0;

/// Installs the Kyoshi dark theme into the given [`egui::Context`].
///
/// Loads the phosphor icon font as a fallback for the proportional family,
/// then applies the dark visuals and the tuned spacing/text styles. Idempotent:
/// re-applying with the same context simply overwrites the prior fonts/style.
/// Call once from `KyoshiApp::new`.
pub fn install(ctx: &Context) {
    install_fonts(ctx);
    install_visuals_and_style(ctx);
}

/// Loads the phosphor regular font and registers it as a fallback for the
/// default `Proportional` family. After this call, any text containing
/// phosphor icon strings (e.g. `egui_phosphor::regular::FOLDER`) renders the
/// glyph automatically — no per-call font family override required.
fn install_fonts(ctx: &Context) {
    let mut fonts = egui::FontDefinitions::default();
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    ctx.set_fonts(fonts);
}

/// Applies the tuned dark visuals plus the Rerun-style spacing and text styles.
fn install_visuals_and_style(ctx: &Context) {
    let mut visuals = Visuals::dark();

    // Side panels are a touch darker than the viewport so the workspace reads
    // as zoned (Rerun does this with subtly different fills per region).
    visuals.window_fill = Color32::from_rgb(0x1f, 0x21, 0x25);
    visuals.panel_fill = Color32::from_rgb(0x18, 0x1a, 0x1d);
    visuals.extreme_bg_color = Color32::from_rgb(0x12, 0x14, 0x16);
    visuals.faint_bg_color = Color32::from_rgb(0x22, 0x24, 0x28);

    // Soften separators to barely-visible hairlines.
    visuals.widgets.noninteractive.bg_stroke =
        Stroke::new(1.0, Color32::from_rgb(0x2c, 0x2f, 0x34));
    visuals.window_stroke = Stroke::new(1.0, Color32::from_rgb(0x2c, 0x2f, 0x34));

    // Muted blue accent for selection rows and active controls.
    visuals.selection.bg_fill = Color32::from_rgb(0x2a, 0x4a, 0x7a);
    visuals.selection.stroke = Stroke::new(1.0, Color32::from_rgb(0x6a, 0x9a, 0xd0));
    visuals.hyperlink_color = Color32::from_rgb(0x6a, 0x9a, 0xd0);

    ctx.set_visuals(visuals);

    let mut style = (*ctx.global_style()).clone();

    style.spacing.item_spacing = egui::vec2(6.0, 4.0);
    style.spacing.indent = 14.0;
    style.spacing.button_padding = egui::vec2(6.0, 2.0);
    style.spacing.interact_size.y = 20.0;
    style.spacing.menu_margin = egui::Margin::same(4);

    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(BODY_FONT_SIZE));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(BODY_FONT_SIZE));
    style
        .text_styles
        .insert(TextStyle::Heading, FontId::proportional(HEADING_FONT_SIZE));
    style
        .text_styles
        .insert(TextStyle::Monospace, FontId::monospace(MONO_FONT_SIZE));
    style
        .text_styles
        .insert(TextStyle::Small, FontId::proportional(SMALL_FONT_SIZE));
    // A custom named text style for the brand label so the top bar can
    // distinguish itself from generic headings.
    style.text_styles.insert(
        TextStyle::Name("brand".into()),
        FontId::proportional(BRAND_FONT_SIZE),
    );

    ctx.set_global_style(style);
}
