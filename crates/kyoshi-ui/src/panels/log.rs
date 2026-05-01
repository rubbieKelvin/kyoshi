//! Bottom-panel "Log" tab: editor messages and errors.
//!
//! The log buffer is owned by [`EditorSession`]. This panel is strictly a
//! viewer: it renders entries newest-last, color-codes them by severity, and
//! offers a single `Clear` button.

use egui::{Color32, RichText, ScrollArea, Ui};

use crate::editor_session::{EditorSession, LogLevel};
use crate::ui::icons::Icon;

/// Renders the log panel contents.
pub fn show(ui: &mut Ui, session: &mut EditorSession) {
    ui.horizontal(|row_ui| {
        row_ui.strong(format!("{}  Log", Icon::Log.glyph()));
        row_ui.weak(format!("({} entries)", session.log_entries.len()));
        row_ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |right_ui| {
            if right_ui
                .add_enabled(
                    !session.log_entries.is_empty(),
                    egui::Button::new(RichText::new("Clear").small()),
                )
                .clicked()
            {
                session.clear_log();
            }
        });
    });
    ui.separator();

    if session.log_entries.is_empty() {
        ui.weak("No messages yet.");
        return;
    }

    ScrollArea::vertical()
        .stick_to_bottom(true)
        .show(ui, |scroll_ui| {
            for entry in &session.log_entries {
                draw_log_entry(scroll_ui, entry);
            }
        });
}

/// Renders one log row: severity icon + short level tag + message body.
fn draw_log_entry(ui: &mut Ui, entry: &crate::editor_session::LogEntry) {
    let (level_color, level_icon) = match entry.level {
        LogLevel::Info => (Color32::from_gray(160), Icon::Info),
        LogLevel::Warn => (Color32::from_rgb(0xd0, 0xa0, 0x4a), Icon::Warn),
        LogLevel::Error => (Color32::from_rgb(0xd0, 0x55, 0x55), Icon::Error),
    };
    ui.horizontal(|row_ui| {
        row_ui.add(egui::Label::new(
            RichText::new(level_icon.glyph()).color(level_color),
        ));
        row_ui.add(egui::Label::new(
            RichText::new(entry.level.short_label())
                .monospace()
                .color(level_color),
        ));
        row_ui.add(egui::Label::new(RichText::new(&entry.message)));
    });
}
