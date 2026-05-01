//! Tiny unicode glyph helpers used as icon stand-ins.
//!
//! We intentionally avoid bundling a custom font in this pass; the editor uses
//! egui's default proportional font which already covers the geometric shapes
//! used here. Each variant maps to a single-character glyph that prefixes a
//! tree row or section title.

/// Logical icon kinds drawn before labels in lists and trees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    /// Generic node / dot bullet.
    Node,
    /// Folder-ish container (used for the rig root section).
    Group,
    /// Spring / physics indicator.
    Spring,
    /// Image / asset glyph.
    Image,
    /// Animation / state-machine glyph.
    Animation,
    /// Log / output glyph.
    Log,
    /// Generic settings / cog.
    Settings,
}

impl Icon {
    /// Returns the unicode glyph used to render this icon.
    pub fn glyph(self) -> &'static str {
        return match self {
            Icon::Node => "\u{25CF}",
            Icon::Group => "\u{25BE}",
            Icon::Spring => "\u{223F}",
            Icon::Image => "\u{25A3}",
            Icon::Animation => "\u{25B6}",
            Icon::Log => "\u{2630}",
            Icon::Settings => "\u{2699}",
        };
    }
}
