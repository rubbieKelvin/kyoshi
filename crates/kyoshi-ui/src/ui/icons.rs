//! Icon mappings backed by `egui-phosphor`.
//!
//! Each variant maps to a constant from [`egui_phosphor::regular`]; the actual
//! glyph string is returned by [`Icon::glyph`] and can be rendered inline with
//! plain text because the phosphor regular font is registered as a fallback in
//! the proportional family by [`crate::theme::install`].

use egui_phosphor::regular as ph;

/// Logical icon kinds drawn before labels in lists, panels, and tree rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// Generic node bullet used for plain leaf nodes in the hierarchy.
    Node,
    /// Folder-ish container used for the rig root section.
    Group,
    /// Spring / physics indicator shown next to nodes with a physics block.
    Spring,
    /// Image / imported asset glyph.
    Image,
    /// Animation / state-machine glyph.
    Animation,
    /// Log / output / message-list glyph.
    Log,
    /// Generic settings / cog glyph.
    Settings,
    /// Back arrow (used by the inspector's "back" button).
    Back,
    /// Disclosure triangle pointing down (expanded tree row).
    DisclosureOpen,
    /// Disclosure triangle pointing right (collapsed tree row).
    DisclosureClosed,
    /// Information-level severity icon (used in log rows).
    Info,
    /// Warning-level severity icon (used in log rows).
    Warn,
    /// Error-level severity icon (used in log rows and the bottom-panel counter).
    Error,
    /// Drop / import hint shown over the viewport canvas.
    DropFile,
}

impl Icon {
    /// Returns the phosphor glyph string used to render this icon.
    pub fn glyph(self) -> &'static str {
        return match self {
            Icon::Node => ph::CIRCLE,
            Icon::Group => ph::FOLDER,
            Icon::Spring => ph::WAVE_SINE,
            Icon::Image => ph::IMAGE,
            Icon::Animation => ph::FILM_STRIP,
            Icon::Log => ph::LIST_BULLETS,
            Icon::Settings => ph::GEAR_SIX,
            Icon::Back => ph::ARROW_LEFT,
            Icon::DisclosureOpen => ph::CARET_DOWN,
            Icon::DisclosureClosed => ph::CARET_RIGHT,
            Icon::Info => ph::INFO,
            Icon::Warn => ph::WARNING,
            Icon::Error => ph::WARNING_OCTAGON,
            Icon::DropFile => ph::DOWNLOAD_SIMPLE,
        };
    }
}
