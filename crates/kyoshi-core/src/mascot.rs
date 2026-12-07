use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MascotAction {
    Jump,
    Wave,
    Dance,
    Spin,
    /// Naps until the next action.
    Sleep,
    Nod,
    Laugh,
    Think,
    Surprised,
    Celebrate,
    Type,
    BrushHair,
    Drink,
    Read,
    Inspect,
    Chill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MascotMood {
    #[default]
    Neutral,
    Happy,
    Focused,
    Curious,
    Playful,
    Sleepy,
    Excited,
    Hyped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MascotProp {
    #[default]
    None,
    Laptop,
    Comb,
    WaterBottle,
    Coffee,
    Book,
    MagnifyingGlass,
    Gamepad,
    Headphones,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MascotSpeech {
    pub id: u64,
    pub text: String,
    pub duration_secs: u32,
    pub mood: MascotMood,
}

pub const DEFAULT_MASCOT_MODEL: &str = "AstroNacho_VRM.vrm";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MascotState {
    /// Viewer `!commands` kill switch.
    pub enabled: bool,
    /// Whether the AI director drives reactions and speech bubbles.
    pub ai_enabled: bool,
    /// Full-environment BRB mode on the HUD overlay.
    pub brb_mode: bool,
    pub mood: MascotMood,
    pub prop: MascotProp,
    /// Active VRM model filename under `/mascot/vrms/`.
    pub model: String,
}

impl Default for MascotState {
    fn default() -> Self {
        return Self {
            enabled: true,
            ai_enabled: true,
            brb_mode: false,
            mood: MascotMood::Neutral,
            prop: MascotProp::None,
            model: DEFAULT_MASCOT_MODEL.into(),
        };
    }
}
