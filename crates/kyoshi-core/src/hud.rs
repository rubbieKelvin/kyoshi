use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HudWidgetId {
    Chat,
    Todo,
    Ticker,
    Pomodoro,
    Mascot,
    Answer,
}

impl HudWidgetId {
    pub const ALL: [HudWidgetId; 6] = [
        HudWidgetId::Chat,
        HudWidgetId::Todo,
        HudWidgetId::Ticker,
        HudWidgetId::Pomodoro,
        HudWidgetId::Mascot,
        HudWidgetId::Answer,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HudZone {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    Center,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HudAlign {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HudWidgetConfig {
    pub id: HudWidgetId,
    pub enabled: bool,
    pub zone: HudZone,
    pub align: HudAlign,
    pub order: u32,
    /// Percentage scale (50..=500), 100 is normal.
    pub scale_percent: u32,
    pub font_size_px: Option<u32>,
    pub width_px: Option<u32>,
    pub max_height_px: Option<u32>,
}

impl Default for HudWidgetConfig {
    fn default() -> Self {
        return Self {
            id: HudWidgetId::Chat,
            enabled: true,
            zone: HudZone::BottomLeft,
            align: HudAlign::Start,
            order: 0,
            scale_percent: 100,
            font_size_px: None,
            width_px: None,
            max_height_px: None,
        };
    }
}

impl HudWidgetConfig {
    pub fn default_for(id: HudWidgetId) -> Self {
        return match id {
            HudWidgetId::Ticker => Self {
                id,
                enabled: true,
                zone: HudZone::TopCenter,
                align: HudAlign::Center,
                order: 0,
                scale_percent: 100,
                font_size_px: None,
                width_px: Some(900),
                max_height_px: None,
            },
            HudWidgetId::Todo => Self {
                id,
                enabled: true,
                zone: HudZone::TopLeft,
                align: HudAlign::Start,
                order: 0,
                scale_percent: 100,
                font_size_px: None,
                width_px: None,
                max_height_px: None,
            },
            HudWidgetId::Pomodoro => Self {
                id,
                enabled: true,
                zone: HudZone::TopRight,
                align: HudAlign::End,
                order: 0,
                scale_percent: 100,
                font_size_px: None,
                width_px: None,
                max_height_px: None,
            },
            HudWidgetId::Chat => Self {
                id,
                enabled: true,
                zone: HudZone::BottomLeft,
                align: HudAlign::Start,
                order: 0,
                scale_percent: 100,
                font_size_px: None,
                width_px: Some(380),
                max_height_px: Some(420),
            },
            HudWidgetId::Answer => Self {
                id,
                enabled: true,
                zone: HudZone::BottomCenter,
                align: HudAlign::Center,
                order: 0,
                scale_percent: 100,
                font_size_px: None,
                width_px: None,
                max_height_px: None,
            },
            HudWidgetId::Mascot => Self {
                id,
                enabled: true,
                zone: HudZone::BottomRight,
                align: HudAlign::End,
                order: 0,
                scale_percent: 150,
                font_size_px: None,
                width_px: None,
                max_height_px: None,
            },
        };
    }

    fn normalized(mut self) -> Self {
        self.scale_percent = self.scale_percent.clamp(50, 500);
        self.font_size_px = self.font_size_px.map(|f| f.clamp(10, 120));
        self.width_px = self.width_px.map(|w| w.clamp(120, 3840));
        self.max_height_px = self.max_height_px.map(|h| h.clamp(80, 2160));
        return self;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BrbBackgroundKind {
    Default,
    Color,
    Image,
    Video,
    Webpage,
    Transparent,
}

impl Default for BrbBackgroundKind {
    fn default() -> Self {
        return Self::Default;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BrbBackground {
    pub kind: BrbBackgroundKind,
    /// CSS color/gradient for `Color`, or URL/path for `Image`, `Video`, `Webpage`.
    pub value: String,
    /// CSS object-fit for `Image`/`Video` ("cover" | "contain" | "fill").
    pub fit: String,
    /// Dimming overlay opacity (0..=90 percent) for readability over busy media.
    pub dim_percent: u32,
}

impl Default for BrbBackground {
    fn default() -> Self {
        return Self {
            kind: BrbBackgroundKind::Default,
            value: "#123524".into(),
            fit: "cover".into(),
            dim_percent: 0,
        };
    }
}

impl BrbBackground {
    pub fn normalized(mut self) -> Self {
        self.value = self.value.trim().chars().take(2048).collect();
        self.fit = match self.fit.trim() {
            "contain" => "contain".into(),
            "fill" => "fill".into(),
            _ => "cover".into(),
        };

        self.dim_percent = self.dim_percent.min(90);
        return self;
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct HudLayout {
    pub padding_px: u32,
    pub gap_px: u32,
    pub brb_mascot_scale_percent: u32,
    pub brb_background: BrbBackground,
    pub widgets: Vec<HudWidgetConfig>,
}

impl Default for HudLayout {
    fn default() -> Self {
        return Self {
            padding_px: 24,
            gap_px: 12,
            brb_mascot_scale_percent: 100,
            brb_background: BrbBackground::default(),
            widgets: HudWidgetId::ALL
                .into_iter()
                .map(HudWidgetConfig::default_for)
                .collect(),
        };
    }
}

impl HudLayout {
    /// Ensures every widget exists exactly once and numeric bounds are clamped.
    pub fn normalized(mut self) -> Self {
        self.padding_px = self.padding_px.min(200);
        self.gap_px = self.gap_px.min(120);
        self.brb_mascot_scale_percent = self.brb_mascot_scale_percent.clamp(50, 500);
        self.brb_background = self.brb_background.normalized();
        let mut seen = HashSet::new();
        let mut out = Vec::with_capacity(HudWidgetId::ALL.len());
        for w in self.widgets {
            if seen.insert(w.id) {
                out.push(w.normalized());
            }
        }

        for id in HudWidgetId::ALL {
            if seen.insert(id) {
                out.push(HudWidgetConfig::default_for(id));
            }
        }

        self.widgets = out;
        return self;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_layout_contains_all_widgets_uniquely() {
        let layout = HudLayout::default();
        assert_eq!(layout.widgets.len(), HudWidgetId::ALL.len());
        let ids: HashSet<_> = layout.widgets.iter().map(|w| w.id).collect();
        assert_eq!(ids.len(), HudWidgetId::ALL.len());
    }

    #[test]
    fn normalized_clamps_bounds_deduplicates_and_fills_missing() {
        let layout = HudLayout {
            padding_px: 999,
            gap_px: 500,
            brb_mascot_scale_percent: 999,
            brb_background: BrbBackground {
                kind: BrbBackgroundKind::Image,
                value: "  /media/test.png  ".into(),
                fit: "stretch".into(),
                dim_percent: 150,
            },
            widgets: vec![
                HudWidgetConfig {
                    id: HudWidgetId::Chat,
                    scale_percent: 10,
                    font_size_px: Some(200),
                    width_px: Some(20),
                    max_height_px: Some(9999),
                    ..HudWidgetConfig::default_for(HudWidgetId::Chat)
                },
                HudWidgetConfig {
                    id: HudWidgetId::Todo,
                    scale_percent: 900,
                    ..HudWidgetConfig::default_for(HudWidgetId::Todo)
                },
                HudWidgetConfig::default_for(HudWidgetId::Chat),
            ],
        }
        .normalized();

        assert_eq!(layout.padding_px, 200);
        assert_eq!(layout.gap_px, 120);
        assert_eq!(layout.brb_mascot_scale_percent, 500);
        assert_eq!(layout.brb_background.kind, BrbBackgroundKind::Image);
        assert_eq!(layout.brb_background.value, "/media/test.png");
        assert_eq!(layout.brb_background.fit, "cover");
        assert_eq!(layout.brb_background.dim_percent, 90);
        assert_eq!(layout.widgets.len(), HudWidgetId::ALL.len());
        let chat = layout
            .widgets
            .iter()
            .find(|w| w.id == HudWidgetId::Chat)
            .unwrap();
        assert_eq!(chat.scale_percent, 50);
        assert_eq!(chat.font_size_px, Some(120));
        assert_eq!(chat.width_px, Some(120));
        assert_eq!(chat.max_height_px, Some(2160));
        let todo = layout
            .widgets
            .iter()
            .find(|w| w.id == HudWidgetId::Todo)
            .unwrap();
        assert_eq!(todo.scale_percent, 500);
    }

    #[test]
    fn json_round_trip_preserves_layout() {
        let layout = HudLayout::default();
        let json = serde_json::to_string(&layout).unwrap();
        let parsed: HudLayout = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, layout);
    }
}
