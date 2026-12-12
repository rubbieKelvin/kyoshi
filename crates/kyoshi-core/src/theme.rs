use serde::{Deserialize, Serialize};

pub const PRESETS: [&str; 3] = ["dark", "light", "contrast"];

const FONT: &str = "-apple-system, \"SF Pro Text\", system-ui, sans-serif";

/// How the overlays look. The pages turn each field into a CSS variable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Theme {
    pub font_family: String,
    /// 100 is normal size.
    pub font_scale_percent: u32,
    pub text_color: String,
    pub accent: String,
    /// Behind cards and banners; usually a translucent colour.
    pub panel_background: String,
    pub corner_radius: u32,
    pub text_shadow: bool,
}

impl Theme {
    /// A named starting point; an unknown name gives `dark`.
    pub fn preset(name: &str) -> Theme {
        let base = Theme {
            font_family: FONT.into(),
            font_scale_percent: 100,
            text_color: "#ffffff".into(),
            accent: "#ff6b4a".into(),
            panel_background: "rgb(10 12 18 / 0.82)".into(),
            corner_radius: 12,
            text_shadow: true,
        };

        return match name.to_lowercase().as_str() {
            "light" => Theme {
                text_color: "#111111".into(),
                accent: "#d9480f".into(),
                panel_background: "rgb(255 255 255 / 0.88)".into(),
                text_shadow: false,
                ..base
            },
            "contrast" => Theme {
                accent: "#ffd600".into(),
                panel_background: "rgb(0 0 0 / 0.94)".into(),
                corner_radius: 4,
                ..base
            },
            _ => base,
        };
    }
}

impl Default for Theme {
    fn default() -> Self {
        return Theme::preset("dark");
    }
}

/// Whether a colour or font value is safe to hand to the overlay pages as a CSS value: short, and
/// made only of letters, digits and the punctuation colours and font lists use.
pub fn is_safe_css(value: &str) -> bool {
    let v = value.trim();
    return !v.is_empty()
        && v.len() <= 120
        && v.chars()
            .all(|c| c.is_ascii_alphanumeric() || " #%.,/()-_\"'".contains(c));
}
